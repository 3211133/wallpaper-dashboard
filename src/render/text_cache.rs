//! Finished text and icons, kept between updates. Windows takes most of the
//! drawing time to lay out and smooth the letters, and the supersampled
//! weather and device icons are the next largest cost, yet headlines,
//! events, labels and forecasts stay the same for hours. Each drawn string is saved with the pixels it
//! produced; when the same string is drawn again over the same pixels, with
//! the same font, size, color and alignment, the saved pixels are copied in
//! instead. The result is the same, pixel for pixel.
//!
//! File: `cache/text-<width>x<height>.bin` in the data folder. Header (little-endian):
//! `WDTC`, format version (u32), key (u64), entry count (u32); then for each
//! entry its key (u64), byte length (u32) and the RGB pixels of its region.
//! The header key covers the program and the bundled font file, so a new
//! build or font starts afresh. Each save keeps only the strings the latest
//! picture used.

use crate::platform::system_font::TextRegion;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashMap;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

const MAGIC: &[u8; 4] = b"WDTC";
const FORMAT_VERSION: u32 = 1;

pub(super) struct TextCache {
    path: PathBuf,
    key: u64,
    /// From the file, not yet used by this picture.
    stored: HashMap<u64, Vec<u8>>,
    /// Used by this picture, from the file or drawn now.
    used: HashMap<u64, Vec<u8>>,
    pub(super) hits: usize,
    pub(super) misses: usize,
}

impl TextCache {
    /// Reads `path`; a missing, damaged or stale file gives an empty cache.
    pub(super) fn load(path: PathBuf, key: u64) -> Self {
        // A text cache is a few MB at 4K; anything far larger is not ours.
        const MAX_LEN: u64 = 256 << 20;
        let stored = fs::metadata(&path)
            .ok()
            .filter(|metadata| metadata.len() <= MAX_LEN)
            .and_then(|_| fs::read(&path).ok())
            .and_then(|bytes| decode(&bytes, key))
            .unwrap_or_default();
        TextCache {
            path,
            key,
            stored,
            used: HashMap::new(),
            hits: 0,
            misses: 0,
        }
    }

    /// `drawing` describes everything the drawing depends on besides the
    /// pixels under `region` (text and its style, or an icon's shapes).
    pub(super) fn entry_key(
        drawing: impl Hash,
        region: TextRegion,
        pixels: &[u8],
        canvas_width: u32,
    ) -> u64 {
        let mut hasher = DefaultHasher::new();
        drawing.hash(&mut hasher);
        let TextRegion {
            left,
            top,
            width,
            height,
        } = region;
        (left, top, width, height).hash(&mut hasher);
        for row in region_rows(region, canvas_width) {
            hasher.write(&pixels[row]);
        }
        hasher.finish()
    }

    /// Copies the saved result into `pixels`; false when there is none.
    pub(super) fn restore(
        &mut self,
        key: u64,
        region: TextRegion,
        pixels: &mut [u8],
        canvas_width: u32,
    ) -> bool {
        let expected = region.width as usize * region.height as usize * 3;
        let saved = match self.used.get(&key) {
            Some(saved) => saved,
            None => match self.stored.remove(&key) {
                Some(saved) => self.used.entry(key).or_insert(saved),
                None => return false,
            },
        };
        if saved.len() != expected {
            return false;
        }
        let row_bytes = region.width as usize * 3;
        for (index, row) in region_rows(region, canvas_width).enumerate() {
            pixels[row].copy_from_slice(&saved[index * row_bytes..(index + 1) * row_bytes]);
        }
        self.hits += 1;
        true
    }

    /// Keeps what was just drawn into `region`.
    pub(super) fn remember(
        &mut self,
        key: u64,
        region: TextRegion,
        pixels: &[u8],
        canvas_width: u32,
    ) {
        let mut saved = Vec::with_capacity(region.width as usize * region.height as usize * 3);
        for row in region_rows(region, canvas_width) {
            saved.extend_from_slice(&pixels[row]);
        }
        self.used.insert(key, saved);
        self.misses += 1;
    }

    /// Writes the strings this picture used, when anything was drawn anew
    /// or something in the file went unused.
    pub(super) fn save(&self) -> Result<(), String> {
        if self.misses == 0 && self.stored.is_empty() {
            return Ok(());
        }
        // Text drawn in a fallback face must not be reused once the bundled
        // font loads again.
        if crate::platform::system_font::bundled_font_failed() {
            return Err("the bundled font did not load".to_owned());
        }
        let mut bytes = Vec::new();
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        bytes.extend_from_slice(&self.key.to_le_bytes());
        bytes.extend_from_slice(&(self.used.len() as u32).to_le_bytes());
        for (key, saved) in &self.used {
            bytes.extend_from_slice(&key.to_le_bytes());
            bytes.extend_from_slice(&(saved.len() as u32).to_le_bytes());
            bytes.extend_from_slice(saved);
        }
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir)
                .map_err(|error| format!("cannot create {}: {error}", dir.display()))?;
        }
        let temp = PathBuf::from(format!(
            "{}.{}.tmp",
            self.path.display(),
            std::process::id()
        ));
        if let Err(error) = fs::write(&temp, &bytes) {
            let _ = fs::remove_file(&temp);
            return Err(format!("cannot write {}: {error}", temp.display()));
        }
        fs::rename(&temp, &self.path).map_err(|error| {
            let _ = fs::remove_file(&temp);
            format!("cannot save {}: {error}", self.path.display())
        })
    }
}

/// One file per screen size: `update` draws every monitor in one run, and
/// with a single file each monitor would throw away the other's text.
pub(super) fn cache_path(dir: &Path, width: u32, height: u32) -> PathBuf {
    dir.join(format!("text-{width}x{height}.bin"))
}

/// Byte ranges of the region's rows in an RGB canvas.
fn region_rows(
    region: TextRegion,
    canvas_width: u32,
) -> impl Iterator<Item = std::ops::Range<usize>> {
    let row_bytes = region.width as usize * 3;
    (0..region.height as usize).map(move |row| {
        let start =
            ((region.top as usize + row) * canvas_width as usize + region.left as usize) * 3;
        start..start + row_bytes
    })
}

fn decode(bytes: &[u8], key: u64) -> Option<HashMap<u64, Vec<u8>>> {
    let take = |at: &mut usize, count: usize| -> Option<&[u8]> {
        let part = bytes.get(*at..at.checked_add(count)?)?;
        *at += count;
        Some(part)
    };
    let mut at = 0;
    if take(&mut at, 4)? != MAGIC {
        return None;
    }
    let u32_at =
        |at: &mut usize| take(at, 4).map(|part| u32::from_le_bytes(part.try_into().unwrap()));
    let u64_at =
        |at: &mut usize| take(at, 8).map(|part| u64::from_le_bytes(part.try_into().unwrap()));
    if u32_at(&mut at)? != FORMAT_VERSION || u64_at(&mut at)? != key {
        return None;
    }
    let count = u32_at(&mut at)?;
    let mut entries = HashMap::new();
    for _ in 0..count {
        let entry_key = u64_at(&mut at)?;
        let length = u32_at(&mut at)? as usize;
        entries.insert(entry_key, take(&mut at, length)?.to_vec());
    }
    (at == bytes.len()).then_some(entries)
}
