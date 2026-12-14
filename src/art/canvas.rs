//! A tiny RGBA pixel canvas for art that is computed rather than drawn as a grid
//! (terrain, fishing lines). Coordinates are image-space: (0, 0) is top-left.

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use super::palette::Rgb;

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

impl Canvas {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, data: vec![0; width * height * 4] }
    }

    pub fn set(&mut self, x: i32, y: i32, rgb: Rgb, alpha: u8) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let i = (y as usize * self.width + x as usize) * 4;
        self.data[i..i + 3].copy_from_slice(&rgb);
        self.data[i + 3] = alpha;
    }

    #[cfg(test)]
    pub fn get(&self, x: usize, y: usize) -> [u8; 4] {
        let i = (y * self.width + x) * 4;
        [self.data[i], self.data[i + 1], self.data[i + 2], self.data[i + 3]]
    }

    /// Bresenham line, inclusive of both ends.
    pub fn line(&mut self, from: IVec2, to: IVec2, rgb: Rgb, alpha: u8) {
        let (mut x, mut y) = (from.x, from.y);
        let dx = (to.x - x).abs();
        let dy = -(to.y - y).abs();
        let sx = if x < to.x { 1 } else { -1 };
        let sy = if y < to.y { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set(x, y, rgb, alpha);
            if x == to.x && y == to.y {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    /// Outline of an axis-aligned ellipse.
    pub fn ellipse(&mut self, center: Vec2, radii: Vec2, rgb: Rgb, alpha: u8) {
        let steps = 48;
        for i in 0..steps {
            let a = i as f32 / steps as f32 * std::f32::consts::TAU;
            let p = center + Vec2::new(a.cos() * radii.x, a.sin() * radii.y);
            self.set(p.x.round() as i32, p.y.round() as i32, rgb, alpha);
        }
    }

    pub fn into_image(self) -> Image {
        Image::new(
            Extent3d { width: self.width as u32, height: self.height as u32, depth_or_array_layers: 1 },
            TextureDimension::D2,
            self.data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD | RenderAssetUsages::MAIN_WORLD,
        )
    }
}
