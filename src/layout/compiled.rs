//! The compiled layout: a validated, normalized copy of the layout XML.
//! `render` and `update` read only this file, so a half-edited source never
//! reaches the scheduled wallpaper task.

use crate::layout::source::{read_file_with_content, to_xml};
use crate::layout::Layout;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type AppResult<T> = Result<T, Box<dyn Error>>;
pub const IR_VERSION: &str = "3";

/// Reads a compiled (or source) layout and returns it with a content fingerprint.
pub fn read_file(path: &Path) -> AppResult<(Layout, String)> {
    let (layout, content) = read_file_with_content(path)
        .map_err(|error| format!("cannot use compiled layout: {error}"))?;
    Ok((layout, fingerprint(content.as_bytes())))
}

pub fn write_file(path: &Path, layout: &Layout) -> AppResult<()> {
    let content = to_xml(layout);
    let temporary = sibling_path(path, "tmp");
    let backup = sibling_path(path, "bak");

    if !path.exists() && backup.exists() {
        fs::rename(&backup, path).map_err(|error| {
            format!(
                "cannot restore previous compiled layout {}: {error}",
                path.display()
            )
        })?;
    }
    if temporary.exists() {
        fs::remove_file(&temporary)?;
    }
    fs::write(&temporary, content.as_bytes()).map_err(|error| {
        format!(
            "cannot write temporary compiled layout {}: {error}",
            temporary.display()
        )
    })?;

    if path.exists() {
        if backup.exists() {
            fs::remove_file(&backup)?;
        }
        if let Err(error) = fs::rename(path, &backup) {
            let _ = fs::remove_file(&temporary);
            return Err(format!(
                "cannot preserve existing layout {}: {error}",
                path.display()
            )
            .into());
        }
    }
    if let Err(error) = fs::rename(&temporary, path) {
        if backup.exists() {
            let _ = fs::rename(&backup, path);
        }
        let _ = fs::remove_file(&temporary);
        return Err(format!(
            "cannot finalize compiled layout {}: {error}",
            path.display()
        )
        .into());
    }
    if backup.exists() {
        fs::remove_file(&backup)?;
    }
    Ok(())
}

fn fingerprint(content: &[u8]) -> String {
    let mut hash = 0xcbf29ce484222325u64;
    for byte in content {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{hash:016x}")
}

fn sibling_path(path: &Path, suffix: &str) -> PathBuf {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy())
        .unwrap_or_else(|| "layout.xml".into());
    path.with_file_name(format!("{name}.{suffix}"))
}
