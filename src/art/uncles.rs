//! Uncle sprites: one shared seated skeleton (20 x 24 px, facing right) plus a
//! per-uncle overlay for hat, face and clothing details, and a per-uncle palette.

use super::palette::*;
use super::pixel::image_from_grid;
use crate::components::UncleType;
use bevy::prelude::Image;

pub const WIDTH: usize = 20;
pub const HEIGHT: usize = 24;

const BASE: [&str; HEIGHT] = [
    "....................",
    "....................",
    "....................",
    "....................",
    "....................",
    ".....oooooooo.......",
    "....osssssssso......",
    "...oSsssssssso......",
    "...oSsssssweso......",
    "...oSSssssseeso.....",
    "...oSSssssssssso....",
    "...oSSsssssssoo.....",
    "....oSSsssssso......",
    ".....ooSSsso........",
    "....occcccccoo......",
    "...occdddccccoo.....",
    "...ocddddcccCCCoo...",
    "...ocdddccccCCCCsso.",
    "...ocCcccppppppppoo.",
    "...oCCcppppppppPPo..",
    "..oxxxxxxxooooPPko..",
    "..oXyyyyyXo..okkkko.",
    "..oXXyyyXXo..ooooo..",
    "...ooooooo..........",
];

const MONGOLIAN: &[&str] = &[
    "         oo         ",
    "        ojo         ",
    "       ohhho        ",
    "      ohhhHHo       ",
    "    ooohhhHHHoo     ",
    "   oFFFFFFFFFFFo    ",
    "   ofFfFfFfFfFFo    ",
    "",
    "",
    "",
    "            mmo     ",
    "          mmmmo     ",
    "",
    "",
    "",
    "",
    "    bbbbbbbB        ",
];

const SOMALI: &[&str] = &[
    "",
    "",
    "",
    "      oooooooo      ",
    "     ohjhjhjhjo     ",
    "    ohhhhhhhhhho    ",
    "    oHhHhHhHhHHo    ",
    "",
    "",
    "",
    "      m     mso     ",
    "     ommmmmmmo      ",
    "     ommmmmmo       ",
    "      ommmmo        ",
    "       dCd          ",
    "",
    "",
    "",
    "        pqpqpq      ",
    "     qpqpqpqpqP     ",
];

const JAPANESE: &[&str] = &[
    "",
    "",
    "      oooooooo      ",
    "     ohhhhhhhho     ",
    "     ohhhhhhhho     ",
    "  ooHHHHHHHHHHHHoo  ",
    "   ooooooooooooo    ",
    "",
    "        ggggggo     ",
    "        gGogGgo     ",
    "",
    "           mmo      ",
    "",
    "",
    "",
    "",
    "      BB BB         ",
    "      bB bB         ",
];

/// Black karakul shapka, a heavy moustache, a red embroidered vest.
const BULGARIAN: &[&str] = &[
    "",
    "",
    "      oooooooo      ",
    "     ohHhHhHhHo     ",
    "    ohhHhhHhhHho    ",
    "   ohhhhhhhhhhhHo   ",
    "   oHhHhHhHhHhHHo   ",
    "",
    "",
    "",
    "          mmmmmo    ",
    "         mmmo mmo   ",
    "",
    "",
    "",
    "    dvdvd           ",
    "    vdvd            ",
    "    dvd             ",
];

fn overlay(uncle: UncleType) -> &'static [&'static str] {
    match uncle {
        UncleType::Mongolian => MONGOLIAN,
        UncleType::Somali => SOMALI,
        UncleType::Japanese => JAPANESE,
        UncleType::Bulgarian => BULGARIAN,
    }
}

fn mongolian(ch: char) -> Option<Rgb> {
    Some(match ch {
        'h' => [0xb8, 0x3a, 0x34],
        'H' => [0x7e, 0x22, 0x2c],
        'j' => EMBER,
        'F' => SAND[2],
        'f' => SAND[0],
        'c' => [0x2b, 0x6f, 0x8a],
        'C' => [0x1d, 0x47, 0x63],
        'd' => TEAL,
        'b' => SAFFRON,
        'B' => WOOD[2],
        'm' => WOOD[0],
        'p' => DEEP[2],
        'P' => DEEP[0],
        'k' => WOOD[1],
        _ => return None,
    })
}

fn somali(ch: char) -> Option<Rgb> {
    Some(match ch {
        's' => STEPPE[1],
        'S' => STEPPE[0],
        'h' => FOAM,
        'H' => SAND[1],
        'j' => TEAL,
        'c' => TEXT[0],
        'C' => TEXT[1],
        'd' => SAND[3],
        'm' => [0x2a, 0x1c, 0x20],
        'p' => GRASS[1],
        'P' => WOOD[1],
        'q' => GRASS[3],
        'k' => WOOD[1],
        _ => return None,
    })
}

fn japanese(ch: char) -> Option<Rgb> {
    Some(match ch {
        'h' => [0xc9, 0xc0, 0x8e],
        'H' => [0x8f, 0x86, 0x5c],
        'g' => INK,
        'G' => SHALLOW[2],
        'c' => [0x6c, 0x7c, 0x4a],
        'C' => [0x4a, 0x56, 0x34],
        'd' => [0x8f, 0xa0, 0x60],
        'b' => [0x4a, 0x56, 0x34],
        'B' => [0xc9, 0xc0, 0x8e],
        'm' => [0x8a, 0x80, 0x80],
        'p' => [0x2f, 0x3a, 0x5e],
        'P' => [0x1d, 0x24, 0x40],
        'k' => SAFFRON,
        _ => return None,
    })
}

fn bulgarian(ch: char) -> Option<Rgb> {
    Some(match ch {
        'h' => [0x2a, 0x22, 0x26],
        'H' => [0x4a, 0x3e, 0x44],
        'm' => [0x2a, 0x1c, 0x20],
        'c' => [0xe8, 0xe0, 0xcc],
        'C' => TEXT[1],
        'd' => [0xb8, 0x2c, 0x30],
        'v' => [0x2f, 0x6a, 0x3c],
        'p' => [0x2a, 0x26, 0x34],
        'P' => INK,
        'k' => WOOD[0],
        _ => return None,
    })
}

fn shared(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' | 'e' => INK,
        's' => [0xe8, 0xb0, 0x80],
        'S' => [0xc4, 0x86, 0x60],
        'w' => FOAM,
        'x' => WOOD[1],
        'X' => WOOD[0],
        'y' => WOOD[2],
        _ => return None,
    })
}

fn palette(uncle: UncleType, ch: char) -> Option<Rgb> {
    let specific = match uncle {
        UncleType::Mongolian => mongolian(ch),
        UncleType::Somali => somali(ch),
        UncleType::Japanese => japanese(ch),
        UncleType::Bulgarian => bulgarian(ch),
    };
    specific.or_else(|| shared(ch))
}

/// The uncle's sprite rows: base skeleton with the overlay stamped on top.
pub fn rows(uncle: UncleType) -> Vec<String> {
    let over = overlay(uncle);
    BASE.iter()
        .enumerate()
        .map(|(y, base_row)| {
            let mut row: Vec<char> = base_row.chars().collect();
            if let Some(o) = over.get(y) {
                for (x, ch) in o.chars().enumerate() {
                    if ch != ' ' && x < WIDTH {
                        row[x] = ch;
                    }
                }
            }
            row.into_iter().collect()
        })
        .collect()
}

pub fn image(uncle: UncleType) -> Image {
    image_from_grid(&rows(uncle), |ch| palette(uncle, ch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_uncle_pixel_has_a_color() {
        for uncle in UncleType::ALL {
            for (y, row) in rows(uncle).iter().enumerate() {
                assert_eq!(row.chars().count(), WIDTH);
                for ch in row.chars().filter(|c| *c != '.') {
                    assert!(palette(uncle, ch).is_some(), "{uncle:?} row {y} uses `{ch}`");
                }
            }
        }
    }
}
