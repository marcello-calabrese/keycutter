//! Draws the icon of SPEC.md 3.6 and puts it in the program file as resource 1.

use std::{env, error::Error, fs, path::PathBuf};

const SIZES: [u32; 4] = [16, 32, 48, 256];
/// rgb(255,191,46) and rgb(92,77,41), in the blue, green, red, alpha order of `.ico`.
const YELLOW: [u8; 4] = [46, 191, 255, 255];
const BROWN: [u8; 4] = [41, 77, 92, 255];

/// The colour at a point of the icon, with both coordinates from 0 to 1.
fn colour(x: f32, y: f32) -> [u8; 4] {
    // A rounded square: cut the four corners.
    let radius = 0.18_f32;
    let corner_x = (radius - x).max(x - (1.0 - radius)).max(0.0);
    let corner_y = (radius - y).max(y - (1.0 - radius)).max(0.0);
    if corner_x * corner_x + corner_y * corner_y > radius * radius {
        return [0, 0, 0, 0];
    }
    // The key: a ring on the left, a shaft to the right and two teeth below it.
    let from_bow = (x - 0.31).hypot(y - 0.5);
    let bow = (0.08..=0.19).contains(&from_bow);
    let shaft = (0.45..=0.85).contains(&x) && (0.45..=0.55).contains(&y);
    let teeth =
        ((0.66..=0.72).contains(&x) || (0.78..=0.85).contains(&x)) && (0.5..=0.68).contains(&y);
    if bow || shaft || teeth { BROWN } else { YELLOW }
}

/// One image of the icon: a bitmap header, the pixels bottom row first, and an
/// empty mask (the alpha channel already gives the transparency).
fn bitmap(size: u32) -> Vec<u8> {
    let mut data = Vec::new();
    for value in [40, size, size * 2] {
        data.extend_from_slice(&value.to_le_bytes());
    }
    // One plane, 32 bits per pixel.
    for value in [1_u16, 32] {
        data.extend_from_slice(&value.to_le_bytes());
    }
    data.extend_from_slice(&[0; 24]);
    for row in (0..size).rev() {
        for column in 0..size {
            let x = (column as f32 + 0.5) / size as f32;
            let y = (row as f32 + 0.5) / size as f32;
            data.extend_from_slice(&colour(x, y));
        }
    }
    let mask = size.div_ceil(32) * 4 * size;
    data.extend(std::iter::repeat_n(0, mask as usize));
    data
}

fn icon() -> Vec<u8> {
    let images: Vec<(u32, Vec<u8>)> = SIZES.iter().map(|&s| (s, bitmap(s))).collect();
    let mut file = Vec::new();
    for value in [0_u16, 1, SIZES.len() as u16] {
        file.extend_from_slice(&value.to_le_bytes());
    }
    let mut offset = 6 + 16 * SIZES.len() as u32;
    for (size, image) in &images {
        // In the directory, 256 is written as 0.
        let side = if *size == 256 { 0 } else { *size as u8 };
        file.extend_from_slice(&[side, side, 0, 0]);
        for value in [1_u16, 32] {
            file.extend_from_slice(&value.to_le_bytes());
        }
        for value in [image.len() as u32, offset] {
            file.extend_from_slice(&value.to_le_bytes());
        }
        offset += image.len() as u32;
    }
    for (_, image) in images {
        file.extend(image);
    }
    file
}

fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    let path = PathBuf::from(env::var("OUT_DIR")?).join("keycutter.ico");
    fs::write(&path, icon())?;
    let path = path
        .to_str()
        .ok_or("the build folder path is not Unicode")?;
    winresource::WindowsResource::new()
        .set_icon(path)
        .compile()?;
    Ok(())
}
