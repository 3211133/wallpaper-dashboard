//! Image output: PNG (compressed, the default) or 24-bit BMP, chosen by the
//! file extension. Written to a temporary file and renamed into place, so the
//! wallpaper never points at a half-written image.

use super::canvas::Canvas;
use std::error::Error;
use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

type AppResult<T> = Result<T, Box<dyn Error>>;

pub(super) fn write_image_atomic(canvas: &Canvas, path: &Path) -> AppResult<()> {
    let temp_path = PathBuf::from(format!("{}.tmp", path.display()));
    let is_png = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("png"));
    let written = if is_png {
        write_png(canvas, &temp_path)
    } else {
        write_bmp(canvas, &temp_path)
    };
    if let Err(error) = written {
        let _ = fs::remove_file(&temp_path);
        return Err(error);
    }
    fs::rename(&temp_path, path)
        .map_err(|error| format!("cannot finalize {}: {error}", path.display()).into())
}

fn write_png(canvas: &Canvas, temp_path: &Path) -> AppResult<()> {
    let file = File::create(temp_path)
        .map_err(|error| format!("cannot create {}: {error}", temp_path.display()))?;
    let mut encoder = png::Encoder::new(BufWriter::new(file), canvas.width, canvas.height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    // Flat panels and text compress well even at the fast setting; this runs
    // every minute, so favor speed over the last few percent of size.
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&canvas.pixels)?;
    writer.finish()?;
    Ok(())
}

fn write_bmp(canvas: &Canvas, temp_path: &Path) -> AppResult<()> {
    let row_size = (canvas.width as usize * 3 + 3) & !3;
    let image_size = row_size
        .checked_mul(canvas.height as usize)
        .ok_or("image size overflow")?;
    let file_size = 54usize
        .checked_add(image_size)
        .ok_or("file size overflow")?;
    if file_size > u32::MAX as usize {
        return Err("BMP exceeds the format's 4 GiB limit".into());
    }

    let file = File::create(temp_path)
        .map_err(|error| format!("cannot create {}: {error}", temp_path.display()))?;
    let mut writer = BufWriter::new(file);
    writer.write_all(b"BM")?;
    write_u32(&mut writer, file_size as u32)?;
    write_u16(&mut writer, 0)?;
    write_u16(&mut writer, 0)?;
    write_u32(&mut writer, 54)?;
    write_u32(&mut writer, 40)?;
    write_i32(&mut writer, canvas.width as i32)?;
    write_i32(&mut writer, canvas.height as i32)?;
    write_u16(&mut writer, 1)?;
    write_u16(&mut writer, 24)?;
    write_u32(&mut writer, 0)?;
    write_u32(&mut writer, image_size as u32)?;
    write_i32(&mut writer, 2835)?;
    write_i32(&mut writer, 2835)?;
    write_u32(&mut writer, 0)?;
    write_u32(&mut writer, 0)?;

    let padding = vec![0; row_size - canvas.width as usize * 3];
    for y in (0..canvas.height as usize).rev() {
        let start = y * canvas.width as usize * 3;
        let (row, _) = canvas.pixels[start..start + canvas.width as usize * 3].as_chunks::<3>();
        for pixel in row {
            writer.write_all(&[pixel[2], pixel[1], pixel[0]])?;
        }
        writer.write_all(&padding)?;
    }
    writer.flush()?;
    Ok(())
}

fn write_u16(writer: &mut impl Write, value: u16) -> std::io::Result<()> {
    writer.write_all(&value.to_le_bytes())
}

fn write_u32(writer: &mut impl Write, value: u32) -> std::io::Result<()> {
    writer.write_all(&value.to_le_bytes())
}

fn write_i32(writer: &mut impl Write, value: i32) -> std::io::Result<()> {
    writer.write_all(&value.to_le_bytes())
}
