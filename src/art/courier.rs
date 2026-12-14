//! Courier art: the 5G Horse (antenna on its head, a basket strapped to the
//! saddle), its stable, and paved Steppe Road tiles.

use super::palette::*;
use super::pixel::{grid, image_from_grid};
use bevy::prelude::Image;

fn pal(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' => INK,
        'b' => WOOD[1],
        'B' => WOOD[0],
        'l' => WOOD[2],
        'W' => WOOD[1],
        'w' => WOOD[2],
        'F' => FOAM,
        'g' => SAFFRON,
        'C' => SHALLOW[1],
        's' => [0xc8, 0xcc, 0xd4],
        't' => TEAL,
        'r' => EMBER,
        _ => return None,
    })
}

/// Road tiles use their own keys (b is brown on the horse, sand here).
fn road_pal(ch: char) -> Option<Rgb> {
    Some(match ch {
        'a' => SAND[0],
        'b' => SAND[1],
        'c' => SAND[2],
        'j' => STEPPE[0],
        _ => return None,
    })
}

const HORSE: [&str; 19] = [
    "....................s...",
    "...................sts..",
    "....................s...",
    "..................oBBo..",
    ".................oBbbbo.",
    "................oBbbFbbo",
    "...............oBbbbbbbo",
    "..ooo.........oBbbbollo.",
    ".oBBBo.......oBbbbo.oo..",
    "oBo.oBoooooooBbbbbo.....",
    "o...obbbbbbbbbbbbo......",
    "....obbgggggbbbbbbo.....",
    "....obbgCCCgbbbbbbo.....",
    "....obbgggggbbbbbbo.....",
    "....obbbbbbbbbbbbbo.....",
    "....obboooooooobbbo.....",
    "...obbo.......obo.bo....",
    "...oBo........oBo.oBo...",
    "...oo.........oo...oo...",
];

const STABLE: [&str; 16] = [
    "......ost.......",
    ".......s........",
    ".......s........",
    "....ooooooo.....",
    "...orrrrrrro....",
    "..orrrrrrrrro...",
    ".orrrrrrrrrrro..",
    "ooooooooooooooo.",
    ".oWWWWWWWWWWWo..",
    ".oWwWoooooWwWo..",
    ".oWWWoBBBoWWWo..",
    ".oWwWoBlBoWwWo..",
    ".oWWWoBBBoWWWo..",
    ".oWwWoBBBoWwWo..",
    ".oWWWoBBBoWWWo..",
    ".ooooooooooooo..",
];

const ROAD: [&str; 16] = [
    "abbbbcbjabcabbbj",
    "bbbbcbajbabbbbcj",
    "bbbcabbjcbbbbcbj",
    "jjjjjjjjjjjjjjjj",
    "acbjbbcbbbbjbbab",
    "cabjbcbbbacjabbc",
    "bbbjcbbabcajbbcb",
    "jjjjjjjjjjjjjjjj",
    "bbcabbajbbbbcbaj",
    "babbabcjbbbcabbj",
    "cbabbcbjbbabbabj",
    "jjjjjjjjjjjjjjjj",
    "bbbjbbabcabjbcbb",
    "bbcjabbabbbjcbba",
    "bcajbacbbbbjbabb",
    "jjjjjjjjjjjjjjjj",
];

pub fn horse() -> Image {
    image_from_grid(&grid(&HORSE), pal)
}

pub fn stable() -> Image {
    image_from_grid(&grid(&STABLE), pal)
}

pub fn road() -> Image {
    image_from_grid(&grid(&ROAD), road_pal)
}

#[cfg(test)]
mod tests {
    #[test]
    fn sprite_sizes() {
        assert_eq!((super::horse().width(), super::horse().height()), (24, 19));
        assert_eq!((super::stable().width(), super::stable().height()), (16, 16));
        assert_eq!((super::road().width(), super::road().height()), (16, 16));
    }
}
