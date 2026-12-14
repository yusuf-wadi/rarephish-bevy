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

/// Skebob Air-Fryer drone: a fryer basket with four rotors, fries glowing
/// in the window.
const DRONE: [&str; 14] = [
    "FFFFFF..........FFFFFF",
    "..oso............oso..",
    "...soooooooooooooos...",
    "....oKKKKKKKKKKKKo....",
    "....oKkkkkkkkkkkKo....",
    "....oKkooooooookKo....",
    "....oKkoCgCgCgokKo....",
    "....oKkoggCggCokKo....",
    "....oKkooooooookKo....",
    "....oKkkkkkkkrkkKo....",
    "....oKkkkkkkkkkkKo....",
    ".....oooooooooooo.....",
    "......oo......oo......",
    "......................",
];

/// Drone pad: a concrete square with a painted H.
const PAD: [&str; 16] = [
    "oooooooooooooooo",
    "ommmmmmmmmmmmmmo",
    "omMMMMMMMMMMMMmo",
    "omMyyMMMMMMyyMmo",
    "omMyyMMMMMMyyMmo",
    "omMyyMMMMMMyyMmo",
    "omMyyMMMMMMyyMmo",
    "omMyyyyyyyyyyMmo",
    "omMyyyyyyyyyyMmo",
    "omMyyMMMMMMyyMmo",
    "omMyyMMMMMMyyMmo",
    "omMyyMMMMMMyyMmo",
    "omMyyMMMMMMyyMmo",
    "omMMMMMMMMMMMMmo",
    "ommmmmmmmmmmmmmo",
    "oooooooooooooooo",
];

fn drone_pal(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' => INK,
        'F' => [0xd8, 0xd4, 0xcc],
        's' => [0xc8, 0xcc, 0xd4],
        'K' => UI[3],
        'k' => UI[2],
        'C' => EMBER,
        'g' => SAFFRON,
        'r' => [0x6c, 0xe0, 0x8c],
        'm' => [0x6a, 0x66, 0x6e],
        'M' => [0x8c, 0x88, 0x8e],
        'y' => SAFFRON,
        _ => return None,
    })
}

pub fn drone() -> Image {
    image_from_grid(&grid(&DRONE), drone_pal)
}

pub fn drone_pad() -> Image {
    image_from_grid(&grid(&PAD), drone_pal)
}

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
        assert_eq!((super::drone().width(), super::drone().height()), (22, 14));
        assert_eq!((super::drone_pad().width(), super::drone_pad().height()), (16, 16));
    }
}
