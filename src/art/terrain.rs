//! Renders the whole board as one 16 px-per-tile texture: textured ground,
//! sandy beaches and foam along every shoreline, shallow vs deep water, and
//! seeded decorations. Purely cosmetic: `TileType` still drives the rules.

use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use super::canvas::Canvas;
use super::palette::*;
use crate::components::TileType;

pub const TILE_PX: usize = 16;
/// How far (in pixels) a beach reaches inland from the water's edge.
const BEACH_PX: f32 = 4.2;
const WET_SAND_PX: f32 = 1.5;
const FOAM_PX: f32 = 1.5;
const GLINT_PX: f32 = 2.5;
const SEARCH: i32 = 6;

/// Decorations use their own stream so art never shifts gameplay rolls.
pub fn decoration_rng(seed: u64) -> ChaCha8Rng {
    ChaCha8Rng::seed_from_u64(seed ^ 0x5EED_0A27_C0A5_7000)
}

fn pick<R: Rng>(rng: &mut R, ramp: &[Rgb], weights: &[f32]) -> Rgb {
    let mut r = rng.gen::<f32>() * weights.iter().sum::<f32>();
    for (c, w) in ramp.iter().zip(weights) {
        r -= w;
        if r < 0.0 {
            return *c;
        }
    }
    *ramp.last().unwrap()
}

/// `tiles[y][x]` uses world rows (y = 0 is the bottom row on screen).
/// The returned canvas is image-space (row 0 at the top).
pub fn render_board(tiles: &[Vec<TileType>], seed: u64) -> Canvas {
    let th = tiles.len();
    let tw = tiles.first().map_or(0, |r| r.len());
    let (w, h) = (tw * TILE_PX, th * TILE_PX);
    let mut rng = decoration_rng(seed);
    let mut c = Canvas::new(w, h);

    let tile_at = |tx: i32, ty_img: i32| -> Option<TileType> {
        if tx < 0 || ty_img < 0 || tx >= tw as i32 || ty_img >= th as i32 {
            return None;
        }
        Some(tiles[th - 1 - ty_img as usize][tx as usize])
    };

    // Pass 1: ground texture per tile.
    for ty in 0..th as i32 {
        for tx in 0..tw as i32 {
            let tile = tile_at(tx, ty).unwrap();
            let ox = tx * TILE_PX as i32;
            let oy = ty * TILE_PX as i32;
            let put = |c: &mut Canvas, x: i32, y: i32, rgb: Rgb| c.set(ox + x, oy + y, rgb, 255);
            let n = TILE_PX as i32;
            match tile {
                TileType::Water => {
                    let shallow = (-1..=1).any(|dy| (-1..=1).any(|dx| {
                        matches!(tile_at(tx + dx, ty + dy), Some(t) if t != TileType::Water)
                    }));
                    for y in 0..n {
                        for x in 0..n {
                            let rgb = if shallow {
                                pick(&mut rng, &SEA_SHALLOW[..2], &[0.12, 0.88])
                            } else {
                                pick(&mut rng, &SEA_DEEP, &[0.08, 0.84, 0.08])
                            };
                            put(&mut c, x, y, rgb);
                        }
                    }
                    let glint = if shallow { SEA_SHALLOW[2] } else { SEA_DEEP[2] };
                    for _ in 0..2 {
                        let (gx, gy) = (rng.gen_range(2..n - 6), rng.gen_range(3..n - 3));
                        for k in 0..3 {
                            put(&mut c, gx + k, gy, glint);
                        }
                    }
                }
                TileType::CoastalLand => {
                    // Shore flats: pale ground, grey-olive tufts, now and then red saltwort.
                    for y in 0..n {
                        for x in 0..n {
                            let rgb = pick(&mut rng, &SCRUB[1..3], &[0.55, 0.45]);
                            put(&mut c, x, y, rgb);
                        }
                    }
                    for _ in 0..3 {
                        let (gx, gy) = (rng.gen_range(1..n - 1), rng.gen_range(2..n));
                        put(&mut c, gx, gy - 1, SCRUB[3]);
                        put(&mut c, gx - 1, gy - 1, SCRUB[3]);
                        put(&mut c, gx + 1, gy - 1, SCRUB[3]);
                        put(&mut c, gx, gy - 2, SCRUB[3]);
                        put(&mut c, gx, gy, SCRUB[0]);
                    }
                    if rng.gen::<f32>() < 0.25 {
                        let (sx, sy) = (rng.gen_range(2..n - 2), rng.gen_range(2..n - 2));
                        put(&mut c, sx, sy, SALTWORT);
                        put(&mut c, sx + 1, sy, SALTWORT);
                    }
                }
                TileType::InlandLand => {
                    // Limestone semi-desert: ochre-beige ground, hairline cracks,
                    // pale stones and the odd wormwood tuft.
                    for y in 0..n {
                        for x in 0..n {
                            let rgb = pick(&mut rng, &LIMESTONE[1..3], &[0.5, 0.5]);
                            put(&mut c, x, y, rgb);
                        }
                    }
                    if rng.gen::<f32>() < 0.35 {
                        let (mut cx, cy) = (rng.gen_range(1..n - 6), rng.gen_range(2..n - 2));
                        let mut y = cy;
                        for _ in 0..5 {
                            put(&mut c, cx, y, LIMESTONE[0]);
                            cx += 1;
                            y = (y + rng.gen_range(-1..=1)).clamp(0, n - 1);
                        }
                    }
                    for _ in 0..2 {
                        let (gx, gy) = (rng.gen_range(1..n - 2), rng.gen_range(1..n - 1));
                        put(&mut c, gx, gy, LIMESTONE[3]);
                        put(&mut c, gx + 1, gy, LIMESTONE[3]);
                        put(&mut c, gx, gy + 1, LIMESTONE[0]);
                        put(&mut c, gx + 1, gy + 1, LIMESTONE[0]);
                    }
                    if rng.gen::<f32>() < 0.3 {
                        let (gx, gy) = (rng.gen_range(1..n - 1), rng.gen_range(2..n));
                        put(&mut c, gx, gy - 1, SCRUB[3]);
                        put(&mut c, gx - 1, gy - 1, SCRUB[3]);
                        put(&mut c, gx + 1, gy - 1, SCRUB[3]);
                        put(&mut c, gx, gy, SCRUB[0]);
                    }
                }
            }
        }
    }

    // Pass 2: shorelines, by pixel distance to the other side of the water line.
    let water_px = |x: i32, y: i32| -> Option<bool> {
        tile_at(x.div_euclid(TILE_PX as i32), y.div_euclid(TILE_PX as i32)).map(|t| t == TileType::Water)
    };
    for y in 0..h as i32 {
        for x in 0..w as i32 {
            let here_water = water_px(x, y).unwrap();
            let mut best = f32::MAX;
            for dy in -SEARCH..=SEARCH {
                for dx in -SEARCH..=SEARCH {
                    if water_px(x + dx, y + dy) == Some(!here_water) {
                        best = best.min(((dx * dx + dy * dy) as f32).sqrt());
                    }
                }
            }
            if here_water {
                if best <= FOAM_PX {
                    c.set(x, y, FOAM, 255);
                } else if best <= GLINT_PX && rng.gen::<bool>() {
                    c.set(x, y, SEA_SHALLOW[2], 255);
                }
            } else {
                let coastal = tile_at(x / TILE_PX as i32, y / TILE_PX as i32) == Some(TileType::CoastalLand);
                if best <= WET_SAND_PX {
                    c.set(x, y, SHELL_SAND[0], 255);
                } else if best <= BEACH_PX {
                    c.set(x, y, pick(&mut rng, &SHELL_SAND[1..4], &[0.15, 0.7, 0.15]), 255);
                } else if coastal && best <= BEACH_PX + 1.0 {
                    c.set(x, y, SCRUB[3], 255);
                }
            }
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use TileType::*;

    fn sample() -> Vec<Vec<TileType>> {
        vec![
            vec![Water, CoastalLand, InlandLand],
            vec![Water, CoastalLand, InlandLand],
        ]
    }

    #[test]
    fn same_seed_same_board() {
        let a = render_board(&sample(), 7);
        let b = render_board(&sample(), 7);
        assert_eq!(a.data, b.data);
        assert_eq!((a.width, a.height), (48, 32));
    }

    #[test]
    fn beach_and_foam_hug_the_shore() {
        let c = render_board(&sample(), 1);
        // Pixel right at the water edge on the land side is wet sand.
        assert_eq!(&c.get(16, 8)[..3], &SHELL_SAND[0]);
        // Pixel right at the edge on the water side is foam.
        assert_eq!(&c.get(15, 8)[..3], &FOAM);
        // Far inland stays steppe-colored (no sand).
        let p = c.get(40, 8);
        assert!(!SHELL_SAND.iter().any(|s| s == &p[..3]));
    }
}
