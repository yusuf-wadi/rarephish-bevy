//! Docks and village plots: a plain wooden pier with an old kerosene lamp,
//! stakes where a pier could go, and corner marks on free building plots.

use bevy::prelude::*;
use super::canvas::Canvas;
use super::palette::*;
use super::terrain::TILE_PX;
use crate::constants::PIER_TILES;

/// Pier art: one tile wide plus posts, running from the middle of the beach
/// tile out over PIER_TILES of water. Image space: row 0 is the sea end.
pub const PIER_W: usize = 20;
pub const PIER_H: usize = TILE_PX * PIER_TILES + TILE_PX / 2;

const DECK_L: i32 = 3;
const DECK_R: i32 = 16;

fn posts(c: &mut Canvas, alpha: u8) {
    let h = PIER_H as i32;
    for y in (2..h - 6).step_by(16) {
        for (x0, x1) in [(1, 3), (DECK_R, DECK_R + 2)] {
            for x in x0..=x1 {
                for dy in 0..5 {
                    c.set(x, y + dy, if dy == 0 { WOOD[1] } else { WOOD[0] }, alpha);
                }
            }
        }
        // Water lapping at the post.
        c.set(0, y + 5, SHALLOW[2], alpha / 2);
        c.set(DECK_R + 3, y + 5, SHALLOW[2], alpha / 2);
    }
}

/// A built dock.
pub fn pier() -> Image {
    let mut c = Canvas::new(PIER_W, PIER_H);
    let h = PIER_H as i32;
    // Shadow on the water, east side.
    for y in 2..h - 6 {
        c.set(DECK_R + 1, y, DEEP[0], 110);
    }
    posts(&mut c, 255);
    // Deck planks, two pixels each, with dark seams.
    for y in 0..h {
        for x in DECK_L..=DECK_R {
            let seam = y % 3 == 2;
            let edge = x == DECK_L || x == DECK_R;
            let rgb = if seam || edge {
                WOOD[0]
            } else if (y / 3 + x / 7) % 2 == 0 {
                WOOD[2]
            } else {
                WOOD[1]
            };
            c.set(x, y, rgb, 255);
        }
        // Worn nail heads.
        if y % 3 == 0 {
            c.set(DECK_L + 2, y, WOOD[0], 255);
            c.set(DECK_R - 2, y, WOOD[0], 255);
        }
    }
    // Old kerosene lamp on a pole at the sea end.
    for y in 1..7 {
        c.set(DECK_L + 1, y, INK, 255);
    }
    c.set(DECK_L, 0, SAFFRON, 255);
    c.set(DECK_L + 1, 0, SAFFRON, 255);
    c.set(DECK_L + 2, 0, SAFFRON, 255);
    c.set(DECK_L + 1, 1, FOAM, 255);
    // Coiled rope by the landing.
    for (x, y) in [(DECK_R - 3, h - 12), (DECK_R - 2, h - 12), (DECK_R - 4, h - 11), (DECK_R - 1, h - 11), (DECK_R - 3, h - 10), (DECK_R - 2, h - 10)] {
        c.set(x, y, SAND[3], 255);
    }
    c.into_image()
}

/// An empty dock slot: four stakes and a slack rope.
pub fn dock_plot() -> Image {
    let mut c = Canvas::new(PIER_W, PIER_H);
    let h = PIER_H as i32;
    for (x, y) in [(2, 4), (DECK_R + 1, 4), (2, h - 10), (DECK_R + 1, h - 10)] {
        for dy in 0..5 {
            c.set(x, y + dy, if dy == 0 { WOOD[2] } else { WOOD[0] }, 230);
        }
    }
    for y in (6..h - 9).step_by(2) {
        c.set(2, y, FOAM, 150);
        c.set(DECK_R + 1, y, FOAM, 150);
    }
    for x in (3..=DECK_R).step_by(2) {
        c.set(x, 5, FOAM, 150);
    }
    c.into_image()
}

/// Corner marks on a free village plot.
pub fn plot() -> Image {
    let mut c = Canvas::new(TILE_PX, TILE_PX);
    let n = TILE_PX as i32 - 2;
    for k in 0..3 {
        for (x, y) in [(1 + k, 1), (1, 1 + k), (n - k, 1), (n, 1 + k), (1 + k, n), (1, n - k), (n - k, n), (n, n - k)] {
            c.set(x, y, SAND[3], 140);
        }
    }
    c.into_image()
}
