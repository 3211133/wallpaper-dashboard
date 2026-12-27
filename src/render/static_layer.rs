//! The static layer cache: the background and the fixed outlines, headings
//! and labels, drawn once per screen size and saved as raw RGB pixels, so
//! the minute-by-minute update only draws what changes on top of a copy.
//!
//! File: `cache/static-<width>x<height>.rgb` in the data folder.
//! Header (little-endian): `WDSL`, format version (u32), key (u64), width
//! (u32), height (u32); then width × height × 3 bytes, row by row from the
//! top. The key covers everything the static layer is drawn from: the
//! layout, the screen size, the bundled font file and the program itself,
//! so any change there makes the file stale and it is drawn again.

use super::canvas::Canvas;
use super::StaticLayerOutcome;
use crate::config::Config;
use crate::layout::Layout;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

type AppResult<T> = Result<T, Box<dyn Error>>;

const MAGIC: &[u8; 4] = b"WDSL";
const FORMAT_VERSION: u32 = 1;
const HEADER_LEN: usize = 24;

pub(super) fn cache_path(dir: &Path, width: u32, height: u32) -> PathBuf {
    dir.join(format!("static-{width}x{height}.rgb"))
}

/// Reads the static layer for this layout and size from `dir`, or draws it
/// with `draw` and saves it. A cache that cannot be read or written never
/// stops the wallpaper from being drawn.
pub(super) fn load_or_create(
    dir: &Path,
    config: &Config,
    layout: &Layout,
    draw: impl FnOnce() -> AppResult<Canvas>,
) -> AppResult<(Canvas, StaticLayerOutcome)> {
    let key = cache_key(config, layout);
    let path = cache_path(dir, config.width, config.height);
    let expected_len = (HEADER_LEN + config.width as usize * config.height as usize * 3) as u64;
    // Check the size first, so a stray file of the wrong size is never read.
    let read = fs::metadata(&path).and_then(|metadata| {
        if metadata.len() == expected_len {
            fs::read(&path)
        } else {
            Ok(Vec::new())
        }
    });
    let reason = match read {
        Ok(bytes) => match decode(bytes, key, config.width, config.height) {
            Ok(pixels) => {
                let mut canvas = draw_target(config, layout);
                canvas.pixels = pixels;
                return Ok((canvas, StaticLayerOutcome::Loaded));
            }
            Err(reason) => reason,
        },
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => "no cache file".to_owned(),
        Err(error) => format!("cannot read {}: {error}", path.display()),
    };
    let canvas = draw()?;
    // Drawn in a fallback face: correct for now, but not worth keeping.
    if crate::platform::system_font::bundled_font_failed() {
        return Ok((
            canvas,
            StaticLayerOutcome::NotSaved(format!("{reason}; the bundled font did not load")),
        ));
    }
    let outcome = match save(dir, &path, key, &canvas) {
        Ok(()) => StaticLayerOutcome::Created(reason),
        Err(error) => StaticLayerOutcome::NotSaved(format!("{reason}; {error}")),
    };
    Ok((canvas, outcome))
}

/// An empty canvas with the layout's text face, for pixels read from the
/// cache.
fn draw_target(config: &Config, layout: &Layout) -> Canvas {
    let mut canvas = Canvas::new(0, 0, layout.background);
    canvas.width = config.width;
    canvas.height = config.height;
    canvas.text_face = Box::leak(layout.font.clone().into_boxed_str());
    canvas
}

/// The pixels, reusing the file's buffer.
fn decode(mut bytes: Vec<u8>, key: u64, width: u32, height: u32) -> Result<Vec<u8>, String> {
    let expected = width as usize * height as usize * 3;
    if bytes.len() < HEADER_LEN || &bytes[..4] != MAGIC {
        return Err("cache file is damaged".to_owned());
    }
    let u32_at = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    if u32_at(4) != FORMAT_VERSION {
        return Err("cache file has another format".to_owned());
    }
    if u64::from_le_bytes(bytes[8..16].try_into().unwrap()) != key {
        return Err("layout, font or program changed".to_owned());
    }
    if (u32_at(16), u32_at(20)) != (width, height) || bytes.len() - HEADER_LEN != expected {
        return Err("cache file is damaged".to_owned());
    }
    bytes.drain(..HEADER_LEN);
    Ok(bytes)
}

fn save(dir: &Path, path: &Path, key: u64, canvas: &Canvas) -> AppResult<()> {
    fs::create_dir_all(dir).map_err(|error| format!("cannot create {}: {error}", dir.display()))?;
    let mut bytes = Vec::with_capacity(HEADER_LEN + canvas.pixels.len());
    bytes.extend_from_slice(MAGIC);
    bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
    bytes.extend_from_slice(&key.to_le_bytes());
    bytes.extend_from_slice(&canvas.width.to_le_bytes());
    bytes.extend_from_slice(&canvas.height.to_le_bytes());
    bytes.extend_from_slice(&canvas.pixels);
    // Another update may be writing the same file; each writes its own
    // temporary file and the rename replaces the old one whole.
    let temp = PathBuf::from(format!("{}.{}.tmp", path.display(), std::process::id()));
    if let Err(error) = fs::write(&temp, &bytes) {
        let _ = fs::remove_file(&temp);
        return Err(format!("cannot write {}: {error}", temp.display()).into());
    }
    fs::rename(&temp, path).map_err(|error| {
        let _ = fs::remove_file(&temp);
        format!("cannot save {}: {error}", path.display())
    })?;
    remove_leftovers(dir);
    Ok(())
}

/// Temporary files of runs that stopped between writing and renaming, and
/// the single text cache file of earlier builds. Only files older than an
/// hour go, so a save in progress in another run is left alone.
pub(super) fn remove_leftovers(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let hour_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(3_600);
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let leftover = name == "text.bin"
            || (name.ends_with(".tmp")
                && (name.starts_with("static-") || name.starts_with("text-")));
        let old = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .is_ok_and(|modified| modified < hour_ago);
        if leftover && old {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// What the static layer is drawn from. Uses FNV-1a so the value stays the
/// same from one build of the program to the next.
pub(super) fn cache_key(config: &Config, layout: &Layout) -> u64 {
    let mut key = Fnv::new();
    key.write(&program_key().to_le_bytes());
    key.write(&config.width.to_le_bytes());
    key.write(&config.height.to_le_bytes());
    key.write(crate::layout::source::to_xml(layout).as_bytes());
    key.finish()
}

/// The program and the bundled font: what every cached drawing depends on.
pub(super) fn program_key() -> u64 {
    let mut key = Fnv::new();
    key.write(env!("CARGO_PKG_VERSION").as_bytes());
    // Any rebuild of the program may draw differently, even at the same
    // version number.
    key.write(file_stamp(std::env::current_exe().ok().as_deref()).as_bytes());
    let font = crate::paths::resource(crate::platform::system_font::BUNDLED_FONT_FILE);
    key.write(file_stamp(Some(&font)).as_bytes());
    // Installed fonts: a layout may name one, and Windows fills glyphs the
    // bundled font lacks from them. Adding or removing a font changes the
    // folder's modification time.
    for fonts in installed_font_folders() {
        key.write(file_stamp(Some(&fonts)).as_bytes());
    }
    key.finish()
}

fn installed_font_folders() -> Vec<PathBuf> {
    let mut folders = Vec::new();
    if let Some(windows) = std::env::var_os("WINDIR") {
        folders.push(PathBuf::from(windows).join("Fonts"));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        folders.push(PathBuf::from(local).join("Microsoft\\Windows\\Fonts"));
    }
    folders
}

/// Size and modification time, or "none" for a missing file.
fn file_stamp(path: Option<&Path>) -> String {
    let Some(metadata) = path.and_then(|path| fs::metadata(path).ok()) else {
        return "none".to_owned();
    };
    let modified = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |time| time.as_nanos());
    format!("{}:{modified}", metadata.len())
}

struct Fnv(u64);

impl Fnv {
    fn new() -> Self {
        Fnv(0xcbf2_9ce4_8422_2325)
    }

    /// Each part is length-prefixed so "ab"+"c" and "a"+"bc" differ.
    fn write(&mut self, bytes: &[u8]) {
        for byte in (bytes.len() as u64).to_le_bytes().iter().chain(bytes) {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }

    fn finish(&self) -> u64 {
        self.0
    }
}
