//! Rod, line, bobber and selection-bracket art for uncles on the board.
//!
//! The rod overlay covers the uncle's tile and its 8 neighbours (48 x 48 px,
//! image-space), so the line can reach the center of the water tile the uncle
//! faces.

use bevy::prelude::*;
use super::canvas::Canvas;
use super::palette::*;
use super::terrain::TILE_PX;

/// Overlay size: 3 x 3 tiles.
pub const OVERLAY_PX: usize = TILE_PX * 3;
/// Where the uncle sprite's top-left sits relative to its tile's top-left (px).
pub const SPRITE_OFFSET: IVec2 = IVec2::new(-2, -9);
/// The rod hand inside the 20 x 24 uncle sprite, facing right.
const HAND: IVec2 = IVec2::new(17, 17);
const SPRITE_W: i32 = 20;

/// Preferred order when an uncle has several water neighbours: sideways first,
/// then diagonals, then straight up or down. World coords (y up).
pub const FACING_ORDER: [IVec2; 8] = [
    IVec2::new(1, 0),
    IVec2::new(-1, 0),
    IVec2::new(1, -1),
    IVec2::new(-1, -1),
    IVec2::new(1, 1),
    IVec2::new(-1, 1),
    IVec2::new(0, -1),
    IVec2::new(0, 1),
];

pub fn faces_left(facing: IVec2) -> bool {
    facing.x < 0
}

/// Rod tiers from the R&D gear lane: cane, fiberglass, fiber-optic.
pub const ROD_TIERS: usize = 3;

/// Rod, line, bobber and ripple for an uncle fishing toward `facing` (world
/// coords). Tier 0 is a cane pole and a cork; fiberglass adds a cream rod and a
/// reel; fiber-optic adds a lit phosphor tip, a glowing line and an LED bobber.
pub fn rod_overlay(facing: IVec2, tier: usize) -> Image {
    let mut c = Canvas::new(OVERLAY_PX, OVERLAY_PX);
    let tile = IVec2::splat(TILE_PX as i32);
    let left = faces_left(facing);
    let hand_x = if left { SPRITE_W - 1 - HAND.x } else { HAND.x };
    let hand = tile + SPRITE_OFFSET + IVec2::new(hand_x, HAND.y);

    // Image space flips y.
    let dir = IVec2::new(facing.x, -facing.y);
    let water = tile + tile / 2 + dir * TILE_PX as i32;
    let side = if left { -1 } else { 1 };
    let tip = if dir.x == 0 {
        hand + IVec2::new(side * 6, -9 + dir.y * 4)
    } else {
        hand + IVec2::new(side * 8, -9 + dir.y * 4)
    };

    let (rod, line) = match tier {
        0 => (WOOD[2], (FOAM, 170)),
        1 => (FOAM, (FOAM, 190)),
        _ => (AZ_SCREW, (AZ_PHOSPHOR, 200)),
    };
    c.line(hand, tip, rod, 255);
    c.set(tip.x, tip.y, if tier >= 2 { AZ_PHOSPHOR } else { INK }, 255);
    if tier >= 1 {
        // Reel at the hand.
        c.set(hand.x - side, hand.y - 1, INK, 255);
        c.set(hand.x - side, hand.y, AZ_LO, 255);
    }
    c.line(tip, water - IVec2::Y, line.0, line.1);
    c.ellipse(water.as_vec2() + Vec2::new(-0.5, 0.5), Vec2::new(3.0, 1.5), SHALLOW[2], 200);
    for (dx, dy) in [(-1, -1), (0, -1), (-1, 0), (0, 0)] {
        c.set(water.x + dx, water.y + dy, EMBER, 255);
    }
    c.set(water.x - 1, water.y - 2, FOAM, 255);
    c.set(water.x, water.y - 2, FOAM, 255);
    if tier >= 2 {
        // LED on the bobber.
        c.set(water.x - 1, water.y - 2, AZ_AMBER, 255);
        c.set(water.x, water.y - 2, AZ_AMBER, 255);
    }
    c.into_image()
}

/// Saffron corner brackets for the selected uncle's tile.
pub fn selection_bracket() -> Image {
    let mut c = Canvas::new(TILE_PX, TILE_PX);
    let n = TILE_PX as i32 - 1;
    for k in 0..4 {
        for (x, y) in [(k, 0), (0, k), (n - k, 0), (n, k), (k, n), (0, n - k), (n - k, n), (n, n - k)] {
            c.set(x, y, SAFFRON, 255);
        }
    }
    c.into_image()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bobber_center(img: &Image) -> IVec2 {
        let w = img.width() as usize;
        let data = &img.data;
        for y in 0..img.height() as usize {
            for x in 0..w {
                let i = (y * w + x) * 4;
                if data[i..i + 3] == EMBER {
                    return IVec2::new(x as i32, y as i32);
                }
            }
        }
        panic!("no bobber drawn");
    }

    #[test]
    fn bobber_lands_on_the_faced_tile() {
        for facing in FACING_ORDER {
            let p = bobber_center(&rod_overlay(facing, 0));
            let tile = p / TILE_PX as i32 - IVec2::ONE;
            assert_eq!(tile, IVec2::new(facing.x, -facing.y), "facing {facing:?}");
        }
    }
}
