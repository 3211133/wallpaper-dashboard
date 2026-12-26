use std::error::Error;
use std::ffi::c_void;
use std::ptr;

type AppResult<T> = Result<T, Box<dyn Error>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

/// Typeface, weight (100 thin .. 400 regular .. 700 bold) and alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextStyle {
    pub face: &'static str,
    pub weight: i32,
    pub align: TextAlign,
}

/// Bundled retro face for Japanese text, loaded for this process only.
pub const BUNDLED_FACE: &str = "DotGothic16";
pub const BUNDLED_FONT_FILE: &str = "fonts/DotGothic16-Regular.ttf";
/// Used when the bundled font file cannot be loaded.
const FALLBACK_FACE: &str = "Yu Gothic UI";

impl TextStyle {
    pub const fn regular(align: TextAlign) -> Self {
        Self {
            face: BUNDLED_FACE,
            weight: 400,
            align,
        }
    }
}

/// Registers the bundled font (relative to the working directory, like the
/// layout and data files) once per process. Nothing is installed in Windows.
#[cfg(windows)]
static BUNDLED_FONT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

/// True once this process has tried to register the bundled font and
/// failed, so text fell back to another face. Never registers it itself:
/// a run whose text all comes from the cache does not need the font.
pub fn bundled_font_failed() -> bool {
    #[cfg(windows)]
    {
        BUNDLED_FONT.get() == Some(&false)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
fn bundled_font_loaded() -> bool {
    *BUNDLED_FONT.get_or_init(|| {
        #[link(name = "gdi32")]
        unsafe extern "system" {
            fn AddFontResourceExW(name: *const u16, flags: u32, reserved: *mut c_void) -> i32;
        }
        const FR_PRIVATE: u32 = 0x10;
        let path = crate::paths::resource(BUNDLED_FONT_FILE);
        if !path.is_file() {
            return false;
        }
        let wide: Vec<u16> = path
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain([0])
            .collect();
        // SAFETY: `wide` is a NUL-terminated path; FR_PRIVATE limits the font to this process.
        unsafe { AddFontResourceExW(wide.as_ptr(), FR_PRIVATE, ptr::null_mut()) > 0 }
    })
}

/// The part of the canvas `draw_text` reads and writes back: every pixel
/// outside it is left alone, and inside it the result depends only on these
/// pixels and the text, font, size, color and alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextRegion {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
}

/// `None` when nothing would be drawn.
pub fn text_region(
    canvas_width: u32,
    canvas_height: u32,
    x: i32,
    y: i32,
    max_width: i32,
    font_height: i32,
    value: &str,
) -> Option<TextRegion> {
    if value.is_empty() || max_width <= 0 || font_height <= 0 || x >= canvas_width as i32 {
        return None;
    }
    let left = x.max(0);
    let top = y.max(0);
    if top >= canvas_height as i32 {
        return None;
    }
    let width = max_width.min(canvas_width as i32 - left);
    // Room for descenders and for fonts whose glyphs reach below the em box.
    let height = (font_height * 3 / 2 + 8).min(canvas_height as i32 - top);
    (width > 0 && height > 0).then_some(TextRegion {
        left,
        top,
        width,
        height,
    })
}

#[cfg(windows)]
#[allow(clippy::too_many_arguments)]
pub fn draw_text(
    pixels: &mut [u8],
    canvas_width: u32,
    canvas_height: u32,
    x: i32,
    y: i32,
    max_width: i32,
    font_height: i32,
    color: [u8; 3],
    value: &str,
    style: TextStyle,
) -> AppResult<()> {
    let Some(TextRegion {
        left,
        top,
        width: region_width,
        height: region_height,
    }) = text_region(
        canvas_width,
        canvas_height,
        x,
        y,
        max_width,
        font_height,
        value,
    )
    else {
        return Ok(());
    };

    #[repr(C)]
    struct BitmapInfoHeader {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bit_count: u16,
        compression: u32,
        size_image: u32,
        x_pels_per_meter: i32,
        y_pels_per_meter: i32,
        colors_used: u32,
        colors_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo {
        header: BitmapInfoHeader,
        colors: [u32; 1],
    }

    #[repr(C)]
    struct Rect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateCompatibleDC(dc: *mut c_void) -> *mut c_void;
        fn CreateDIBSection(
            dc: *mut c_void,
            info: *const BitmapInfo,
            usage: u32,
            bits: *mut *mut c_void,
            section: *mut c_void,
            offset: u32,
        ) -> *mut c_void;
        fn SelectObject(dc: *mut c_void, object: *mut c_void) -> *mut c_void;
        fn DeleteObject(object: *mut c_void) -> i32;
        fn DeleteDC(dc: *mut c_void) -> i32;
        fn CreateFontW(
            height: i32,
            width: i32,
            escapement: i32,
            orientation: i32,
            weight: i32,
            italic: i32,
            underline: i32,
            strike_out: i32,
            char_set: u32,
            out_precision: u32,
            clip_precision: u32,
            quality: u32,
            pitch_and_family: u32,
            face_name: *const u16,
        ) -> *mut c_void;
        fn SetBkMode(dc: *mut c_void, mode: i32) -> i32;
        fn SetTextColor(dc: *mut c_void, color: u32) -> u32;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn DrawTextW(
            dc: *mut c_void,
            text: *const u16,
            length: i32,
            rect: *mut Rect,
            flags: u32,
        ) -> i32;
    }

    struct GdiDc(*mut c_void);
    impl Drop for GdiDc {
        fn drop(&mut self) {
            // SAFETY: this handle was returned by CreateCompatibleDC and is released once.
            unsafe { DeleteDC(self.0) };
        }
    }

    struct GdiObject(*mut c_void);
    impl Drop for GdiObject {
        fn drop(&mut self) {
            // SAFETY: this handle was returned by a GDI object constructor and is released once.
            unsafe { DeleteObject(self.0) };
        }
    }

    let info = BitmapInfo {
        header: BitmapInfoHeader {
            size: std::mem::size_of::<BitmapInfoHeader>() as u32,
            width: region_width,
            height: -region_height,
            planes: 1,
            bit_count: 32,
            compression: 0,
            size_image: 0,
            x_pels_per_meter: 0,
            y_pels_per_meter: 0,
            colors_used: 0,
            colors_important: 0,
        },
        colors: [0],
    };

    // SAFETY: all handles and pointers are checked, the DIB is top-down 32bpp, and the selected
    // font/bitmap are restored before their owning GDI handles are dropped.
    unsafe {
        let dc = CreateCompatibleDC(ptr::null_mut());
        if dc.is_null() {
            return Err("CreateCompatibleDC failed".into());
        }
        let dc = GdiDc(dc);
        let mut dib_bits = ptr::null_mut();
        let bitmap = CreateDIBSection(dc.0, &info, 0, &mut dib_bits, ptr::null_mut(), 0);
        if bitmap.is_null() || dib_bits.is_null() {
            return Err("CreateDIBSection failed".into());
        }
        let bitmap = GdiObject(bitmap);
        let old_bitmap = SelectObject(dc.0, bitmap.0);
        if old_bitmap.is_null() || old_bitmap as isize == -1 {
            return Err("SelectObject failed for the text bitmap".into());
        }

        let source_pixels = pixels.as_ptr();
        let output = dib_bits.cast::<u8>();
        for row in 0..region_height as usize {
            for column in 0..region_width as usize {
                let source =
                    (((top as usize + row) * canvas_width as usize) + left as usize + column) * 3;
                let target = (row * region_width as usize + column) * 4;
                *output.add(target) = *source_pixels.add(source + 2);
                *output.add(target + 1) = *source_pixels.add(source + 1);
                *output.add(target + 2) = *source_pixels.add(source);
                *output.add(target + 3) = 0;
            }
        }

        let face_name = if style.face == BUNDLED_FACE && !bundled_font_loaded() {
            FALLBACK_FACE
        } else {
            style.face
        };
        let face: Vec<u16> = face_name.encode_utf16().chain([0]).collect();
        let font = CreateFontW(
            -font_height,
            0,
            0,
            0,
            style.weight,
            0,
            0,
            0,
            1,
            0,
            0,
            4,
            0,
            face.as_ptr(),
        );
        if font.is_null() {
            SelectObject(dc.0, old_bitmap);
            return Err("CreateFontW failed".into());
        }
        let font = GdiObject(font);
        let old_font = SelectObject(dc.0, font.0);
        if old_font.is_null() || old_font as isize == -1 {
            SelectObject(dc.0, old_bitmap);
            return Err("SelectObject failed for the text font".into());
        }

        SetBkMode(dc.0, 1);
        SetTextColor(
            dc.0,
            u32::from(color[0]) | (u32::from(color[1]) << 8) | (u32::from(color[2]) << 16),
        );
        let wide_text: Vec<u16> = value.encode_utf16().collect();
        let mut rect = Rect {
            left: 0,
            top: 0,
            right: region_width,
            bottom: region_height,
        };
        const DT_SINGLELINE: u32 = 0x0020;
        const DT_END_ELLIPSIS: u32 = 0x8000;
        const DT_NOPREFIX: u32 = 0x0800;
        const DT_CENTER: u32 = 0x0001;
        const DT_RIGHT: u32 = 0x0002;
        let drawn = DrawTextW(
            dc.0,
            wide_text.as_ptr(),
            wide_text.len() as i32,
            &mut rect,
            DT_SINGLELINE
                | DT_END_ELLIPSIS
                | DT_NOPREFIX
                | match style.align {
                    TextAlign::Left => 0,
                    TextAlign::Center => DT_CENTER,
                    TextAlign::Right => DT_RIGHT,
                },
        );

        SelectObject(dc.0, old_font);
        SelectObject(dc.0, old_bitmap);
        if drawn == 0 {
            return Err("DrawTextW failed".into());
        }

        let output_pixels = dib_bits.cast::<u8>();
        let destination = pixels.as_mut_ptr();
        for row in 0..region_height as usize {
            for column in 0..region_width as usize {
                let target =
                    (((top as usize + row) * canvas_width as usize) + left as usize + column) * 3;
                let source = (row * region_width as usize + column) * 4;
                *destination.add(target) = *output_pixels.add(source + 2);
                *destination.add(target + 1) = *output_pixels.add(source + 1);
                *destination.add(target + 2) = *output_pixels.add(source);
            }
        }
        drop(font);
        drop(bitmap);
        drop(dc);
    }

    Ok(())
}

#[cfg(not(windows))]
#[allow(clippy::too_many_arguments)]
pub fn draw_text(
    _pixels: &mut [u8],
    _canvas_width: u32,
    _canvas_height: u32,
    _x: i32,
    _y: i32,
    _max_width: i32,
    _font_height: i32,
    _color: [u8; 3],
    _value: &str,
    _style: TextStyle,
) -> AppResult<()> {
    Err("system font drawing is supported only on Windows".into())
}
