//! CLI-specific input and output placement around ix-cli-kit's stream contract.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use ix_cli_kit::streams::{Diagnostics, Record};
use ix_trace_rs::implements;

/// Read a `--data` argument: a filesystem path or `-` for stdin.
///
/// JSON parse errors surface as an invalid-request outcome at the caller.
pub fn read_data(arg: &str) -> anyhow::Result<serde_json::Value> {
    let bytes = if arg == "-" {
        let mut buf = Vec::new();
        std::io::stdin().read_to_end(&mut buf)?;
        buf
    } else {
        std::fs::read(Path::new(arg))?
    };
    Ok(serde_json::from_slice(&bytes)?)
}

/// Read a `<doc|->` positional argument as a UTF-8 string.
pub fn read_text(arg: &str) -> anyhow::Result<String> {
    if arg == "-" {
        let mut text = String::new();
        std::io::stdin().read_to_string(&mut text)?;
        Ok(text)
    } else {
        Ok(std::fs::read_to_string(Path::new(arg))?)
    }
}

/// Write primary subcommand output either to stdout or to `--out`.
pub fn write_primary(out_path: Option<&Path>, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(path) = out_path {
        write_file(path, bytes)
    } else {
        ix_cli_kit::streams::write_primary_stdout(bytes)
    }
}

/// Write `bytes` to a file the caller owns, replacing it in one step.
///
/// The content is complete and synced in a temporary file beside the target
/// before that file is renamed over it, so a failed write leaves the target as
/// it was. An existing target keeps its mode, a symbolic link stays a link, and
/// a target the caller may not write is refused. A target that is not a regular
/// file holds nothing to lose and is written directly.
#[implements("FR-051-AC-1")]
#[implements("FR-051-AC-2")]
#[implements("FR-051-AC-3")]
#[implements("FR-051-AC-4")]
#[implements("FR-051-AC-5")]
#[implements("FR-051-AC-6")]
#[implements("FR-051-AC-8")]
pub fn write_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let existing = match fs::metadata(path) {
        Ok(metadata) if !metadata.is_file() => return fs::write(path, bytes),
        Ok(metadata) => Some(metadata),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(error),
    };
    let target = link_target(path)?;
    if existing.is_some() {
        // Renaming over a file needs no permission on it: ask for it here.
        OpenOptions::new()
            .write(true)
            .open(&target)
            .map_err(|error| unchanged(path, "cannot be opened for writing", error))?;
    }
    let directory = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or(Path::new("."));

    let mut builder = tempfile::Builder::new();
    builder.prefix(".quire-").suffix(".tmp");
    #[cfg(unix)]
    if existing.is_none() {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(fs::Permissions::from_mode(0o666));
    }
    // Dropping `staged` on any error below removes the temporary file.
    let mut staged = builder.tempfile_in(directory).map_err(|error| {
        let step = format!(
            "cannot create a temporary file in '{}'",
            directory.display()
        );
        unchanged(path, &step, error)
    })?;

    staged
        .write_all(bytes)
        .and_then(|()| match &existing {
            Some(metadata) => keep_attributes(staged.as_file(), metadata),
            None => Ok(()),
        })
        .and_then(|()| staged.as_file().sync_all())
        .map_err(|error| unchanged(path, "the new content could not be written", error))?;
    staged
        .persist(&target)
        .map_err(|error| unchanged(path, "the new content could not replace it", error.error))?;
    Ok(())
}

/// The file a chain of symbolic links names, which may not exist yet.
fn link_target(path: &Path) -> io::Result<PathBuf> {
    let mut target = path.to_path_buf();
    // The depth the Linux kernel follows before it reports a loop.
    for _ in 0..40 {
        match fs::symlink_metadata(&target) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                let next = fs::read_link(&target)?;
                target = match target.parent() {
                    Some(parent) => parent.join(next),
                    None => next,
                };
            }
            Ok(_) => return Ok(target),
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(target),
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::other(format!(
        "'{}' is a symbolic link loop",
        path.display()
    )))
}

/// Give the replacement the owner and mode of the file it replaces.
fn keep_attributes(staged: &fs::File, existing: &fs::Metadata) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{fchown, MetadataExt};
        // Only a privileged process may give a file away, so a refusal leaves
        // the writer as the owner. Ownership goes first: it clears mode bits.
        let _ = fchown(staged, None, Some(existing.gid()));
        let _ = fchown(staged, Some(existing.uid()), None);
    }
    staged.set_permissions(existing.permissions())
}

/// An error that keeps the kind of `error` and says `path` was not touched.
fn unchanged(path: &Path, step: &str, error: io::Error) -> io::Error {
    io::Error::new(
        error.kind(),
        format!("'{}' is unchanged: {step}: {error}", path.display()),
    )
}

/// Emit engine diagnostics through the shared record renderer.
pub fn emit_quire_diagnostics<'a, I>(out: Diagnostics, iter: I)
where
    I: IntoIterator<Item = &'a quire_rs::Diagnostic>,
{
    for diagnostic in iter {
        let json = diagnostic.to_json();
        let kind = json
            .get("kind")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("Diagnostic");
        let message = diagnostic.to_string();
        Record::error(kind, &message).emit(out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn read_data_from_file() {
        use std::io::Write;
        let mut file = tempfile::NamedTempFile::new().unwrap();
        writeln!(file, "{{\"x\": 1}}").unwrap();
        let value = read_data(file.path().to_str().unwrap()).unwrap();
        assert_eq!(value["x"], serde_json::json!(1));
    }
}
