//! The world chart: one pixel per 0.75 degree cell. Charted waters are drawn in
//! the Caspian Dusk palette; the rest of the world is an AzTech survey screen
//! with a dotted coastline. Site, ship and gate icons are small grids drawn on
//! top as UI images.

use std::sync::OnceLock;

use bevy::prelude::*;
use super::canvas::Canvas;
use super::palette::*;
use super::pixel::{grid, image_from_grid};
use crate::systems::gameplay::world::{cell, is_land, Cell, SiteKind, WorldState, WH, WW};

const FOG_SEA: Rgb = [0x1b, 0x24, 0x25];
const FOG_LAND: Rgb = [0x2a, 0x37, 0x38];
const ICE: [Rgb; 2] = [[0xdc, 0xe4, 0xe0], [0xb8, 0xc8, 0xc8]];
const TUNDRA: Rgb = [0x6e, 0x80, 0x5a];

/// Cheap seeded value noise in 0..1 on a lattice of `cell` cells.
fn noise(x: i32, y: i32, cell: i32) -> f32 {
    let h = |i: i32, j: i32| {
        let mut v = (i as u32).wrapping_mul(0x9E37_79B1) ^ (j as u32).wrapping_mul(0x85EB_CA77) ^ 0x5EED;
        v ^= v >> 15;
        v = v.wrapping_mul(0x2C1B_3C6D);
        v ^= v >> 12;
        (v & 0xFFFF) as f32 / 65535.0
    };
    let (gx, gy) = (x.div_euclid(cell), y.div_euclid(cell));
    let (tx, ty) = ((x.rem_euclid(cell)) as f32 / cell as f32, (y.rem_euclid(cell)) as f32 / cell as f32);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (s(tx), s(ty));
    let a = h(gx, gy) * (1.0 - tx) + h(gx + 1, gy) * tx;
    let b = h(gx, gy + 1) * (1.0 - tx) + h(gx + 1, gy + 1) * tx;
    a * (1.0 - ty) + b * ty
}

fn lat_lon(x: usize, y: usize) -> (f32, f32) {
    (80.0 - (y as f32 + 0.5) * 0.75, -180.0 + (x as f32 + 0.5) * 0.75)
}

/// Full-colour terrain for every cell, computed once.
fn charted() -> &'static Vec<Rgb> {
    static BASE: OnceLock<Vec<Rgb>> = OnceLock::new();
    BASE.get_or_init(|| {
        let mut out = vec![[0u8; 3]; WW * WH];
        for y in 0..WH {
            for x in 0..WW {
                let (lat, lon) = lat_lon(x, y);
                let (xi, yi) = (x as i32, y as i32);
                let n = noise(xi, yi, 10);
                let c = if is_land(xi, yi) {
                    let desert = (14.0..33.0).contains(&lat) && (-18.0..60.0).contains(&lon)
                        || (20.0..45.0).contains(&lat) && (50.0..110.0).contains(&lon) && n > 0.45
                        || (-32.0..-18.0).contains(&lat) && (115.0..145.0).contains(&lon)
                        || (25.0..36.0).contains(&lat) && (-118.0..-103.0).contains(&lon);
                    let mut c = if lat.abs() > 62.0 || lat < -58.0 {
                        ICE[((x + y) % 5 == 0) as usize]
                    } else if desert {
                        if n > 0.4 { SAND[2] } else { SAND[1] }
                    } else if lat.abs() < 12.0 {
                        if n > 0.4 { GRASS[0] } else { GRASS[1] }
                    } else if lat.abs() > 50.0 {
                        if n > 0.5 { GRASS[1] } else { TUNDRA }
                    } else if n > 0.55 {
                        GRASS[2]
                    } else {
                        GRASS[1]
                    };
                    // A darker lip where land meets the sea to the south.
                    if !is_land(xi, yi + 1) {
                        c = [(c[0] as u16 * 3 / 4) as u8, (c[1] as u16 * 3 / 4) as u8, (c[2] as u16 * 3 / 4) as u8];
                    }
                    c
                } else {
                    let d = land_distance(xi, yi);
                    match d {
                        1 => SHALLOW[1],
                        2 => SHALLOW[0],
                        3 => if (x + y) % 2 == 0 { SHALLOW[0] } else { DEEP[1] },
                        _ => if noise(xi, yi, 7) < 0.18 { DEEP[0] } else { DEEP[1] },
                    }
                };
                out[y * WW + x] = c;
            }
        }
        out
    })
}

fn land_distance(x: i32, y: i32) -> i32 {
    for r in 1..=3i32 {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) == r && is_land(x + dx, y + dy) {
                    return r;
                }
            }
        }
    }
    4
}

/// Draws the chart for the current state. `preview` is a planned route
/// (amber when in range, red when not); voyages draw their road ahead.
pub fn render_chart(world: &WorldState, preview: Option<(&[IVec2], bool)>) -> Image {
    let base = charted();
    let mut c = Canvas::new(WW, WH);
    for y in 0..WH {
        for x in 0..WW {
            let (xi, yi) = (x as i32, y as i32);
            let rgb = if world.is_revealed(xi, yi) {
                base[y * WW + x]
            } else {
                let land = is_land(xi, yi);
                let mut rgb = if land { FOG_LAND } else { FOG_SEA };
                // Dotted coastline and survey grid.
                if land != is_land(xi, yi - 1) && (x + y) % 2 == 0 {
                    rgb = AZ_HI;
                } else if x % 20 == 0 && y % 20 == 0 {
                    rgb = AZ_CASE;
                }
                // Phosphor rim where the chart ends.
                let edge = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| world.is_revealed(xi + dx, yi + dy));
                if edge && (x + y) % 2 == 0 {
                    rgb = AZ_PHOSPHOR;
                }
                rgb
            };
            c.set(xi, yi, rgb, 255);
        }
    }
    // Canals: blue when open, a red dash while shut.
    for y in 0..WH as i32 {
        for x in 0..WW as i32 {
            if let Cell::Gate(g) = cell(x, y) {
                let rgb = if world.gate_open(g) { SHALLOW[1] } else if (x + y) % 2 == 0 { AZ_RED } else { FOG_LAND };
                c.set(x, y, rgb, 255);
            }
        }
    }
    // Voyages: the road still ahead, dotted.
    for ship in &world.ships {
        if let Some(v) = &ship.voyage {
            let at = v.pos as usize;
            for (i, &(x, y)) in v.path.iter().enumerate().skip(at + 1) {
                if i % 3 == 0 {
                    c.set(x as i32, y as i32, AZ_AMBER, 255);
                }
            }
        }
    }
    if let Some((path, ok)) = preview {
        let rgb = if ok { AZ_AMBER } else { AZ_RED };
        for (i, p) in path.iter().enumerate() {
            if i % 2 == 0 {
                c.set(p.x, p.y, rgb, 255);
            }
        }
    }
    c.into_image()
}

fn icon(rows: &[&str], pal: impl Fn(char) -> Option<Rgb>) -> Image {
    image_from_grid(&grid(rows), pal)
}

/// Icon for a site kind, lit (sighted) or as a dim rumour.
pub fn site_icon(kind: SiteKind, lit: bool) -> Image {
    let dim = |c: Rgb| if lit { c } else { AZ_HI };
    let dark = |c: Rgb| if lit { c } else { AZ_CASE };
    match kind {
        SiteKind::FishGround => icon(&["...ff....", ".fffffff.", "ffoffffFf", ".fffffff.", "...ff...."], move |ch| match ch {
            'f' => Some(dim(RARITY[1])),
            'F' => Some(dark(GRASS[1])),
            'o' => Some(dark(INK)),
            _ => None,
        }),
        SiteKind::Deposit => icon(&["...g...", "..gGg..", ".gGGGg.", "gGGWGGg", ".gGGGg.", "..gGg..", "...g..."], move |ch| match ch {
            'g' => Some(dark(TEAL)),
            'G' => Some(dim(SHALLOW[2])),
            'W' => Some(dim(FOAM)),
            _ => None,
        }),
        SiteKind::Wreck => icon(&["...m.....", "...mmm...", "...m.m...", "...m.....", "wwwwwww..", ".wwwwwwww", "..www...."], move |ch| match ch {
            'm' => Some(dim(WOOD[2])),
            'w' => Some(dark(WOOD[0])),
            _ => None,
        }),
        SiteKind::Port => icon(&["...a...", "..aaa..", "...a...", "a..a..a", "aa.a.aa", ".aaaaa.", "..aaa.."], move |ch| match ch {
            'a' => Some(dim(FOAM)),
            _ => None,
        }),
        SiteKind::ShrimpWorks => icon(&["..ss.....", ".s..sss..", "s..sSSss.", "...sSSSs.", "....sSSs.", ".....ss..", "....s.s.."], move |ch| match ch {
            's' => Some(dim(SHRIMP[1])),
            'S' => Some(dim(SHRIMP[2])),
            _ => None,
        }),
        SiteKind::ZaraRift => icon(&["..ppp..", ".p...p.", "p..q..p", "p.qqq.p", "p..q..p", ".p...p.", "..ppp.."], move |ch| match ch {
            'p' => Some(if lit { AZ_MYST } else { AZ_HI }),
            'q' => Some(dim(EMBER)),
            _ => None,
        }),
        SiteKind::Agartha => icon(&[".aaa.", "a...a", "...a.", "..a..", ".....", "..a.."], |ch| match ch {
            'a' => Some(AZ_AMBER),
            _ => None,
        }),
    }
}

/// HQ: an AzTech console block with an amber screen.
pub fn hq_icon() -> Image {
    icon(&["ttttttt", "tAAAAAt", "tAaaaAt", "tAaaaAt", "tAAAAAt", "ttttttt", "...t...", "..ttt.."], |ch| match ch {
        't' => Some(AZ_HI),
        'A' => Some(AZ_CASE),
        'a' => Some(AZ_AMBER),
        _ => None,
    })
}

/// A survey schooner as seen on the chart.
pub fn ship_marker() -> Image {
    icon(&["...w...", "..ww...", ".wwww..", "bbbbbbb", ".bbbbb."], |ch| match ch {
        'w' => Some(FOAM),
        'b' => Some(WOOD[1]),
        _ => None,
    })
}

/// The survey schooner, big, for the fleet cartridges: old wooden hull,
/// canvas sail, and one AzTech sonar mast.
pub fn ship_card() -> Image {
    icon(
        &[
            "..........a.........",
            ".........ttt........",
            "..........t...w.....",
            "..........t..ww.....",
            "..........t.www.....",
            "..........twwww.....",
            ".........wtwwww.....",
            "........wwtwwwww....",
            ".......wwwtwwwww....",
            "......wwwwtwwwwww...",
            "..........t.........",
            "bbbbbbbbbbbbbbbbbbbb",
            ".BbbbbbbbbbbbbbbbbB.",
            "..BBBBBBBBBBBBBBBB..",
        ],
        |ch| match ch {
            'a' => Some(AZ_AMBER),
            't' => Some(AZ_CASE),
            'w' => Some(FOAM),
            'b' => Some(WOOD[2]),
            'B' => Some(WOOD[0]),
            _ => None,
        },
    )
}

/// A canal lock: shut (red) or open (teal).
pub fn gate_icon(open: bool) -> Image {
    icon(&[".lll.", "l...l", "l...l", "bbbbb", "bbkbb", "bbkbb", "bbbbb"], move |ch| match ch {
        'l' => Some(if open { AZ_HI } else { AZ_SCREW }),
        'b' => Some(if open { TEAL } else { AZ_RED }),
        'k' => Some(AZ_DEEP),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chart_is_one_pixel_per_cell() {
        let w = WorldState::default();
        let img = render_chart(&w, None);
        assert_eq!(img.texture_descriptor.size.width as usize, WW);
        assert_eq!(img.texture_descriptor.size.height as usize, WH);
    }

    #[test]
    fn icons_build() {
        for k in [SiteKind::FishGround, SiteKind::Deposit, SiteKind::Wreck, SiteKind::Port, SiteKind::ShrimpWorks, SiteKind::ZaraRift, SiteKind::Agartha] {
            site_icon(k, true);
            site_icon(k, false);
        }
        hq_icon();
        ship_marker();
        ship_card();
        gate_icon(true);
        gate_icon(false);
    }
}
