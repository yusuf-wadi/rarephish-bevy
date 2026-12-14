//! The Rare Fish Market stall: striped awning, little fish sign, a counter
//! with the day's catch laid out.

use super::palette::*;
use super::pixel::{grid, image_from_grid};
use bevy::prelude::Image;

fn pal(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' => INK,
        'g' => SAFFRON,
        'r' => EMBER,
        'w' => WOOD[0],
        'W' => WOOD[1],
        'b' => WOOD[2],
        'S' => [0xc8, 0xcc, 0xd4],
        's' => [0x8a, 0x90, 0xa0],
        'F' => SHALLOW[1],
        'T' => TEXT[0],
        _ => return None,
    })
}

const STALL: [&str; 16] = [
    "................",
    ".oooooooooooooo.",
    "ogrgrgrgrgrgrgro",
    "ogrgrgrgrgrgrgro",
    "orgrgrgrgrgrgrgo",
    ".oooooooooooooo.",
    "..ow..oooo..wo..",
    "..ow.oFFFFo.wo..",
    "..ow.oFoFFo.wo..",
    "..ow..oooo..wo..",
    "oooooooooooooooo",
    "obSSsbbbbSSsbbbo",
    "oWWWWWWWWWWWWWWo",
    "oWwWWWWwWWWWwWWo",
    "owwwwwwwwwwwwwwo",
    "oooooooooooooooo",
];

pub fn stall() -> Image {
    image_from_grid(&grid(&STALL), pal)
}

#[cfg(test)]
mod tests {
    #[test]
    fn stall_is_one_tile() {
        let img = super::stall();
        assert_eq!((img.width(), img.height()), (16, 16));
    }
}
