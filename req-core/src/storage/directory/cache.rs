//! A cache of requirement outlines, in `.req/cache`.
//!
//! The cache is disposable. An entry is only used if the file's metadata is
//! unchanged, and if anything is wrong with the cache the files are read
//! instead.
//!
//! Entries are divided into shards by file name. Shards are loaded in parallel,
//! and a change to a file only rewrites its own shard.

use std::{
    borrow::Cow,
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use borsh::{BorshDeserialize, BorshSerialize};
use rayon::iter::{IndexedParallelIterator, IntoParallelRefIterator, ParallelIterator};
use xxhash_rust::xxh3::{xxh3_64, xxh3_128_with_seed};

use crate::{Outline, storage::write_atomically};

const SHARDS: usize = 256;

/// Files changed this recently are not cached, because another change could
/// leave the same timestamp. Some filesystems only store even seconds.
const SETTLING_TIME: Duration = Duration::from_secs(3);

/// What a file holds: `None` if it isn't a requirement.
type Content = Option<Outline>;

/// Returns the outline in each file, in order, calling `read` for those that
/// aren't in the cache of the store at `root`.
pub(super) fn read_outlines<E: Send>(
    root: &Path,
    files: &[PathBuf],
    read: impl Fn(&Path) -> Result<Content, E> + Sync,
) -> Vec<Result<Content, E>> {
    let program = match program() {
        Ok(program) => program,
        Err(error) => {
            tracing::warn!("Cannot use the cache: {error}");
            return files.par_iter().map(|path| read(path)).collect();
        }
    };
    let directory = root.join(".req/cache");
    if let Err(error) = create(&directory) {
        tracing::warn!("Cannot write to {}: {error}", directory.display());
    }

    let mut shards = vec![Vec::new(); SHARDS];
    for (index, path) in files.iter().enumerate() {
        let name = path.strip_prefix(root).unwrap_or(path).to_string_lossy();
        shards[shard_number(&name)].push(File { index, name, path });
    }

    let settled = nanoseconds(SystemTime::now() - SETTLING_TIME);
    let mut contents: Vec<_> = shards
        .par_iter()
        .enumerate()
        .flat_map_iter(|(number, files)| {
            let shard = directory.join(format!("{number:02x}"));
            read_shard(&shard, program, files, settled, &read)
        })
        .collect();
    contents.sort_unstable_by_key(|(index, _)| *index);
    contents.into_iter().map(|(_, content)| content).collect()
}

#[derive(Debug, Clone)]
struct File<'a> {
    index: usize,
    /// The path relative to the root.
    name: Cow<'a, str>,
    path: &'a Path,
}

/// Identifies the running program. Another build may parse files differently or
/// have another cache format.
fn program() -> io::Result<u64> {
    let stamp = Stamp::of(&std::env::current_exe()?)?;
    Ok(xxh3_64(&borsh::to_vec(&stamp)?))
}

/// Create the cache directory, hidden from git and from other users, who may
/// not be allowed to read every requirement.
fn create(directory: &Path) -> io::Result<()> {
    let ignore = directory.join(".gitignore");
    if ignore.exists() {
        return Ok(());
    }
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.recursive(true).create(directory)?;
    write_atomically(&ignore, b"*\n")
}

#[allow(clippy::cast_possible_truncation)]
fn shard_number(name: &str) -> usize {
    xxh3_64(name.as_bytes()) as usize % SHARDS
}

/// Returns the index and content of each file, and brings the shard up to date.
fn read_shard<E>(
    shard: &Path,
    program: u64,
    files: &[File],
    settled: u128,
    read: impl Fn(&Path) -> Result<Content, E>,
) -> Vec<(usize, Result<Content, E>)> {
    let mut cached = load(shard, program).unwrap_or_default();
    let mut changed = false;

    let mut stamps = Vec::with_capacity(files.len());
    let mut contents = Vec::with_capacity(files.len());
    for file in files {
        // Taken before reading, so that a change in between is noticed.
        let stamp = Stamp::of(file.path)
            .ok()
            .filter(|stamp| stamp.changed < settled);
        let content = match cached.remove(file.name.as_ref()) {
            Some((cached_stamp, content)) if Some(&cached_stamp) == stamp.as_ref() => Ok(content),
            outdated => {
                let content = read(file.path);
                changed |= outdated.is_some() || (stamp.is_some() && content.is_ok());
                content
            }
        };
        stamps.push(stamp);
        contents.push((file.index, content));
    }

    // What is left belongs to files that no longer exist.
    if changed || !cached.is_empty() {
        let entries: Vec<_> = files
            .iter()
            .zip(&stamps)
            .zip(&contents)
            .filter_map(|((file, stamp), (_, content))| {
                Some((&file.name, stamp.as_ref()?, content.as_ref().ok()?))
            })
            .collect();
        if let Err(error) = save(shard, program, &entries) {
            tracing::debug!("Cannot write {}: {error}", shard.display());
        }
    }
    contents
}

/// Read a shard, or `None` if it is missing, damaged, or from another program.
fn load(shard: &Path, program: u64) -> Option<HashMap<String, (Stamp, Content)>> {
    let bytes = fs::read(shard).ok()?;
    let (checksum, entries) = bytes.split_first_chunk()?;
    if *checksum != checksum_of(program, entries) {
        return None;
    }
    let entries: Vec<(String, Stamp, Content)> = borsh::from_slice(entries).ok()?;
    Some(
        entries
            .into_iter()
            .map(|(name, stamp, content)| (name, (stamp, content)))
            .collect(),
    )
}

fn save(shard: &Path, program: u64, entries: &[(&Cow<str>, &Stamp, &Content)]) -> io::Result<()> {
    let entries = borsh::to_vec(entries)?;
    write_atomically(
        shard,
        &[&checksum_of(program, &entries)[..], &entries].concat(),
    )
}

fn checksum_of(program: u64, entries: &[u8]) -> [u8; 16] {
    xxh3_128_with_seed(entries, program).to_le_bytes()
}

/// File metadata that changes whenever the content does.
#[derive(Debug, PartialEq, Eq, BorshSerialize, BorshDeserialize)]
struct Stamp {
    size: u64,
    /// In nanoseconds. On Unix this is the time of the last change to the
    /// content or metadata, which programs can't set.
    changed: u128,
    /// Zero if not on Unix.
    inode: u64,
}

impl Stamp {
    fn of(path: &Path) -> io::Result<Self> {
        let metadata = fs::metadata(path)?;
        #[cfg(unix)]
        let (changed, inode) = {
            use std::os::unix::fs::MetadataExt;
            let seconds = u128::try_from(metadata.ctime()).unwrap_or_default();
            let nanoseconds = u128::try_from(metadata.ctime_nsec()).unwrap_or_default();
            (seconds * 1_000_000_000 + nanoseconds, metadata.ino())
        };
        #[cfg(not(unix))]
        let (changed, inode) = (nanoseconds(metadata.modified()?), 0);
        Ok(Self {
            size: metadata.len(),
            changed,
            inode,
        })
    }
}

fn nanoseconds(time: SystemTime) -> u128 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, convert::Infallible, thread::sleep};

    use tempfile::TempDir;

    use super::*;
    use crate::{Requirement, storage::markdown};

    const UUID: &str = "12b3f5c5-b1a8-4aa8-a882-20ff1c2aab53";

    fn requirement(title: &str) -> String {
        format!(
            "---\n_version: '1'\nuuid: {UUID}\ncreated: 2025-07-14T07:15:00.123Z\ntags:\n- \
             a\nparents:\n- uuid: {UUID}\n  fingerprint: x\n  hrid: auth-USR-002\n---\n# USR-001 \
             {title}\n\nBody\n"
        )
    }

    /// Two files and the shard that holds them, some time after they changed.
    struct Fixture {
        tmp: TempDir,
        program: u64,
        settled: u128,
    }

    impl Fixture {
        fn new() -> Self {
            let tmp = TempDir::new().unwrap();
            fs::write(tmp.path().join("a.md"), requirement("A")).unwrap();
            fs::write(tmp.path().join("b.md"), "Not a requirement").unwrap();
            Self {
                tmp,
                program: 1,
                settled: u128::MAX,
            }
        }

        fn shard(&self) -> PathBuf {
            self.tmp.path().join("shard")
        }

        /// Read the files through the cache. Returns those that were really
        /// read, and all the content.
        fn read(&self, names: &[&str]) -> (Vec<String>, String) {
            let paths: Vec<_> = names
                .iter()
                .map(|name| self.tmp.path().join(name))
                .collect();
            let files: Vec<_> = names
                .iter()
                .zip(&paths)
                .enumerate()
                .map(|(index, (name, path))| File {
                    index,
                    name: Cow::Borrowed(*name),
                    path,
                })
                .collect();
            let read = RefCell::new(Vec::new());
            let contents = read_shard(&self.shard(), self.program, &files, self.settled, |path| {
                let name = path.file_name().unwrap().to_string_lossy().into_owned();
                read.borrow_mut().push(name);
                let text = fs::read_to_string(path).unwrap();
                Ok::<_, Infallible>(markdown::parse(&text).ok().map(Requirement::into_outline))
            });
            (read.into_inner(), format!("{contents:?}"))
        }
    }

    #[test]
    fn contents_are_in_the_order_of_the_files() {
        let tmp = TempDir::new().unwrap();
        let files: Vec<_> = (0..1000)
            .map(|number| tmp.path().join(format!("{number}.md")))
            .collect();
        let contents = read_outlines(tmp.path(), &files, |path| Err(path.to_path_buf()));
        let paths: Vec<_> = contents.into_iter().map(Result::unwrap_err).collect();
        assert_eq!(paths, files);
    }

    #[cfg(unix)]
    #[test]
    fn other_users_cannot_read_the_cache() {
        use std::os::unix::fs::PermissionsExt;

        let tmp = TempDir::new().unwrap();
        let cache = tmp.path().join("cache");
        create(&cache).unwrap();
        let mode = fs::metadata(&cache).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }

    #[test]
    fn unchanged_files_are_read_once() {
        let fixture = Fixture::new();
        let (read, expected) = fixture.read(&["a.md", "b.md"]);
        assert_eq!(read, ["a.md", "b.md"]);
        assert!(expected.contains("07:15:00.123"), "{expected}");
        assert_eq!(fixture.read(&["a.md", "b.md"]), (Vec::new(), expected));
    }

    #[test]
    fn changed_files_are_read_again() {
        let fixture = Fixture::new();
        fixture.read(&["a.md", "b.md"]);

        // The same size and modification time.
        let path = fixture.tmp.path().join("a.md");
        let modified = fs::metadata(&path).unwrap().modified().unwrap();
        sleep(Duration::from_millis(20));
        fs::write(&path, requirement("Z")).unwrap();
        if cfg!(unix) {
            let file = fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(modified).unwrap();
        }

        let (read, content) = fixture.read(&["a.md", "b.md"]);
        assert_eq!(read, ["a.md"]);
        assert!(content.contains("\"Z\""), "{content}");
        assert_eq!(fixture.read(&["a.md", "b.md"]).0, [""; 0]);
    }

    #[test]
    fn recently_changed_files_are_not_cached() {
        let mut fixture = Fixture::new();
        fixture.settled = 0;
        fixture.read(&["a.md"]);
        assert!(!fixture.shard().exists());
        assert_eq!(fixture.read(&["a.md"]).0, ["a.md"]);
    }

    #[test]
    fn another_program_reads_every_file() {
        let mut fixture = Fixture::new();
        fixture.read(&["a.md", "b.md"]);
        fixture.program = 2;
        assert_eq!(fixture.read(&["a.md", "b.md"]).0, ["a.md", "b.md"]);
        assert_eq!(fixture.read(&["a.md", "b.md"]).0, [""; 0]);
    }

    #[test]
    fn deleted_files_are_dropped() {
        let fixture = Fixture::new();
        fixture.read(&["a.md", "b.md"]);
        fixture.read(&["b.md"]);
        assert_eq!(load(&fixture.shard(), fixture.program).unwrap().len(), 1);
    }

    #[test]
    fn damaged_shards_are_replaced() {
        let fixture = Fixture::new();
        let (_, expected) = fixture.read(&["a.md"]);
        let good = fs::read(fixture.shard()).unwrap();

        let mut flipped = good.clone();
        *flipped.last_mut().unwrap() ^= 1;
        for damaged in [&[][..], &good[..good.len() / 2], &flipped] {
            fs::write(fixture.shard(), damaged).unwrap();
            assert_eq!(
                fixture.read(&["a.md"]),
                (vec!["a.md".to_string()], expected.clone())
            );
            assert_eq!(fs::read(fixture.shard()).unwrap(), good);
        }
    }
}
