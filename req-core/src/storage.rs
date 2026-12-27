//! Filesystem storage: the directory store, markdown serialization, and
//! HRID/path mapping.

use std::{
    io::{self, Write},
    path::Path,
};

mod config;
pub mod directory;
pub mod markdown;
mod path_parser;

pub use config::{ConfigError, config_path, load_config, save_config};
pub use directory::{AcceptResult, Directory, LenientLoad, LoadProblems};
pub use markdown::{LoadError, MarkdownRequirement};
pub use path_parser::{construct_path_from_hrid, hrid_from_path};

/// Write a file so that a crash can't leave it truncated.
///
/// A temporary file in the same directory is renamed over the destination,
/// which is atomic on both Unix and Windows. There is deliberately no fsync:
/// power loss is not worth the cost for text files typically tracked in git.
fn write_atomically(path: &Path, content: &[u8]) -> io::Result<()> {
    let directory = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let mut file = tempfile::NamedTempFile::new_in(directory)?;
    file.write_all(content)?;

    // Temporary files are private to their owner, so keep the permissions of
    // the file being replaced, or use the usual ones for a new file.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let permissions = std::fs::metadata(path).map_or_else(
            |_| std::fs::Permissions::from_mode(0o644),
            |metadata| metadata.permissions(),
        );
        file.as_file().set_permissions(permissions)?;
    }

    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}
