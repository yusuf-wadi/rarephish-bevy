//! Wind Maxers: floating imps from Dimension Z, plus the portal they drift
//! out of. Made-up creatures, drawn in the Caspian Dusk palette.

use super::palette::*;
use super::pixel::{grid, image_from_grid};
use bevy::prelude::Image;

fn pal(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' => INK,
        'v' => UI[3],
        'V' => RARITY[2],
        'L' => [0xc0, 0xa8, 0xff],
        'F' => SHALLOW[2],
        'f' => FOAM,
        'g' => SAFFRON,
        'r' => EMBER,
        's' => SHALLOW[0],
        'p' => SHRIMP[1],
        _ => return None,
    })
}

/// 16 x 16 imp with glowing eyes, a lopsided grin and wind wisps for legs.
const RAIDER: [&str; 16] = [
    "......o.........",
    ".....oLo....o...",
    "....oVVVo..oLo..",
    "...oVVLVVooVVo..",
    "..oVVVVVVVVVVo..",
    "..oVFFoVVFFoVo..",
    "..oVFFoVVFFoVo..",
    "..oVVVVVVVVVVo..",
    "..ovVooooooVvo..",
    "...ovVrrrrVvo...",
    "....ovVVVVvo....",
    ".....ovVVvo.....",
    "...ff.oVVo.ff...",
    "..f..ffoofff.f..",
    ".f....f..f....f.",
    "................",
];

/// Swirling rift they come through.
const PORTAL: [&str; 16] = [
    "................",
    ".....oooooo.....",
    "...ooVVVVVVoo...",
    "..oVVLLLLLLVVo..",
    "..oVLvvvvvvLVo..",
    ".oVLvvssssvvLVo.",
    ".oVLvsFFFFsvLVo.",
    ".oVLvsFffFsvLVo.",
    ".oVLvsFffFsvLVo.",
    ".oVLvsFFFFsvLVo.",
    ".oVLvvssssvvLVo.",
    "..oVLvvvvvvLVo..",
    "..oVVLLLLLLVVo..",
    "...ooVVVVVVoo...",
    ".....oooooo.....",
    "................",
];

pub const RAIDER_PX: usize = 16;

pub fn raider() -> Image {
    image_from_grid(&grid(&RAIDER), pal)
}

pub fn portal() -> Image {
    image_from_grid(&grid(&PORTAL), pal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sprites_are_16px() {
        for img in [raider(), portal()] {
            assert_eq!((img.width(), img.height()), (16, 16));
        }
    }
}
