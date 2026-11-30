// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 Agent-IX

//! Build-time transport of authored Markdown records for self-test reports.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ix_trace_rs::implements;

/// Write a deterministic Rust table with exact document text and repository-relative paths.
#[implements("FR-047-AC-9", "FR-047-AC-13")]
pub(crate) fn embed_documents(
    manifest_dir: &Path,
    directory: &str,
    prefix: Option<&str>,
    constant: &str,
    output: &Path,
) -> io::Result<()> {
    let mut paths = Vec::new();
    collect_documents(&manifest_dir.join(directory), prefix, &mut paths)?;
    paths.sort();
    let mut generated = format!("const {constant}: &[(&str, &str)] = &[\n");
    for path in paths {
        println!("cargo:rerun-if-changed={}", path.display());
        let relative = path.strip_prefix(manifest_dir).map_err(io::Error::other)?;
        let relative = relative
            .to_str()
            .ok_or_else(|| io::Error::other("document path is not UTF-8"))?
            .replace('\\', "/");
        let content = fs::read_to_string(&path)?;
        generated.push_str(&format!("    ({relative:?}, {content:?}),\n"));
    }
    generated.push_str("];\n");
    fs::write(output, generated)
}

#[implements("FR-047-AC-9", "FR-047-AC-13")]
fn collect_documents(
    directory: &Path,
    prefix: Option<&str>,
    paths: &mut Vec<PathBuf>,
) -> io::Result<()> {
    println!("cargo:rerun-if-changed={}", directory.display());
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        let metadata = fs::symlink_metadata(&path)?;
        if metadata.file_type().is_symlink() {
            return Err(io::Error::other(format!(
                "symlink is not allowed in embedded documents: {}",
                path.display()
            )));
        }
        if metadata.is_dir() {
            collect_documents(&path, prefix, paths)?;
        } else if metadata.is_file()
            && path.extension().is_some_and(|extension| extension == "md")
            && prefix.is_none_or(|prefix| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.starts_with(prefix))
            })
        {
            paths.push(path);
        }
    }
    Ok(())
}
