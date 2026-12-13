//! Turns text pixel grids into textures. Each character is one pixel; `.` and
//! ` ` are transparent. Editing a sprite means editing its grid.

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use super::palette::Rgb;

pub fn image_from_grid(rows: &[String], palette: impl Fn(char) -> Option<Rgb>) -> Image {
    let height = rows.len();
    let width = rows.iter().map(|r| r.chars().count()).max().unwrap_or(0);
    let mut data = vec![0u8; width * height * 4];
    for (y, row) in rows.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if ch == '.' || ch == ' ' {
                continue;
            }
            let Some(rgb) = palette(ch) else {
                warn!("pixel grid uses unknown color key `{ch}`");
                continue;
            };
            let i = (y * width + x) * 4;
            data[i..i + 3].copy_from_slice(&rgb);
            data[i + 3] = 255;
        }
    }
    Image::new(
        Extent3d { width: width as u32, height: height as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
    )
}

pub fn grid(rows: &[&str]) -> Vec<String> {
    rows.iter().map(|r| r.to_string()).collect()
}
