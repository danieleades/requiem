//! Requirement counts at the latest git commit, used to compute status deltas.

use std::{
    collections::BTreeMap,
    io::Write as _,
    path::Path,
    process::{Command, Stdio},
    str, thread,
};

use requiem_core::{Requirement, storage::MarkdownRequirement};

/// Repository-local variables that git exports to hooks and aliases. They
/// would override discovery of the repository that contains the root.
const REPOSITORY_ENV: [&str; 7] = [
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_COMMON_DIR",
    "GIT_INDEX_FILE",
    "GIT_OBJECT_DIRECTORY",
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_PREFIX",
];

/// Counts requirements by kind in the `HEAD` commit of the repository
/// containing `root`.
///
/// Files are selected and parsed as the directory loader does it. The config
/// at `HEAD` is not consulted: it decides whether a store loads, not which
/// requirements are in it.
///
/// Returns `None` when there is no usable baseline: git is not installed,
/// `root` is not in a repository, there are no commits, `HEAD` has no files
/// under `root`, or some of its content is not available in the repository.
pub(super) fn counts_at_head(root: &Path) -> Option<BTreeMap<String, usize>> {
    // Run from inside `root`, ls-tree lists only what is below it.
    let listing = run_git(root, &["ls-tree", "-r", "-z", "HEAD"], Vec::new())?;
    if listing.is_empty() {
        tracing::debug!("HEAD has no files under {}", root.display());
        return None;
    }

    let mut request = Vec::new();
    let mut expected = 0_usize;
    for entry in listing.split(|byte| *byte == 0).filter(|e| !e.is_empty()) {
        if let Some(object) = requested_object(entry)? {
            request.extend_from_slice(&object);
            request.push(b'\n');
            expected += 1;
        }
    }
    if expected == 0 {
        return Some(BTreeMap::new());
    }

    let objects = run_git(
        root,
        &["cat-file", "--batch", "--buffer", "--follow-symlinks"],
        request,
    )?;

    let mut counts = BTreeMap::new();
    let mut remaining = objects.as_slice();
    for _ in 0..expected {
        let (mut content, rest) = split_blob(remaining)?;
        remaining = rest;

        // Files that don't parse are not requirements, as for the loader.
        if let Some(requirement) = MarkdownRequirement::read(&mut content)
            .ok()
            .and_then(|markdown| Requirement::try_from(markdown).ok())
        {
            *counts
                .entry(requirement.hrid().kind().to_string())
                .or_insert(0) += 1;
        }
    }
    Some(counts)
}

/// Returns the object name to request for a `<mode> <type> <oid>\t<path>`
/// entry, or `Some(None)` if the loader would not read the file.
///
/// `None` means the entry has contents that cannot be determined.
#[allow(clippy::option_option)]
fn requested_object(entry: &[u8]) -> Option<Option<Vec<u8>>> {
    let tab = entry.iter().position(|byte| *byte == b'\t')?;
    let (metadata, path) = (str::from_utf8(&entry[..tab]).ok()?, &entry[tab + 1..]);
    let mut fields = metadata.split(' ');
    let (mode, _type, oid) = (fields.next()?, fields.next()?, fields.next()?);

    if path.split(|byte| *byte == b'/').any(|part| part == b".req") {
        return Some(None);
    }
    if mode == "160000" {
        // The loader descends into submodules, but their contents live in
        // another repository.
        return None;
    }

    let name = path.rsplit(|byte| *byte == b'/').next()?;
    if name.len() <= b".md".len() || !name.ends_with(b".md") {
        return Some(None);
    }

    if mode == "120000" {
        // git only follows links that are named by path. Requests are
        // newline-delimited, so a path containing one can't be expressed.
        return (!path.contains(&b'\n')).then(|| Some([b"HEAD:./", path].concat()));
    }
    Some(Some(oid.as_bytes().to_vec()))
}

/// Splits the first blob off `cat-file --batch` output, returning its content
/// and the remaining output.
///
/// Returns `None` for anything else, such as a missing object or a link that
/// leaves the repository.
fn split_blob(output: &[u8]) -> Option<(&[u8], &[u8])> {
    let newline = output.iter().position(|byte| *byte == b'\n')?;
    let header = str::from_utf8(&output[..newline]).ok()?;
    let mut fields = header.rsplit(' ');
    let size: usize = fields.next()?.parse().ok()?;
    if fields.next()? != "blob" {
        return None;
    }

    let (content, rest) = output[newline + 1..].split_at_checked(size)?;
    Some((content, rest.strip_prefix(b"\n")?))
}

/// Runs git in `root` with the given input, returning its output if it
/// succeeds.
fn run_git(root: &Path, args: &[&str], input: Vec<u8>) -> Option<Vec<u8>> {
    let mut command = Command::new("git");
    for variable in REPOSITORY_ENV {
        command.env_remove(variable);
    }
    let mut child = command
        .args(args)
        .current_dir(root)
        // Never fetch missing objects of a partial clone from the network.
        .env("GIT_NO_LAZY_FETCH", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .inspect_err(|error| tracing::debug!("Failed to run git: {error}"))
        .ok()?;

    // Write from another thread: git blocks once its output pipe is full, so
    // writing everything before reading could deadlock.
    let mut stdin = child.stdin.take()?;
    let writer = thread::spawn(move || stdin.write_all(&input));
    let output = child.wait_with_output();
    let written = writer.join();
    let output = output.ok()?;

    if !output.status.success() {
        tracing::debug!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        );
        return None;
    }
    written.ok()?.ok()?;
    Some(output.stdout)
}
