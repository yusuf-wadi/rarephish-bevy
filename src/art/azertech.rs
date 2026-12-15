//! Azerbaijan Tech stage art: Selim Kerimov, the (fictional) CEO who stands at
//! his HQ in a navy suit and gold tie, the Khyrsos Mach 2.6 rail-launcher, and
//! the Azerbaijan Technology emblem (an invented corporate mark: a teal fish
//! with a flame tail in a gold-rimmed badge).

use super::palette::*;
use super::pixel::{grid, image_from_grid};
use bevy::prelude::Image;

fn pal(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' => INK,
        'H' => [0x2a, 0x22, 0x26],
        's' => [0xe8, 0xb0, 0x80],
        'G' => [0x24, 0x24, 0x30],
        'g' => SHALLOW[2],
        't' => [0xb0, 0x60, 0x50],
        'N' => [0x23, 0x2e, 0x55],
        'n' => [0x33, 0x44, 0x78],
        'w' => FOAM,
        'y' => SAFFRON,
        'K' => WOOD[0],
        'P' => [0x18, 0x14, 0x1c],
        'C' => TEAL,
        'W' => [0xd8, 0xdc, 0xe4],
        'R' => EMBER,
        'M' => UI[3],
        'm' => UI[2],
        _ => return None,
    })
}

/// 16 x 24: sunglasses, slicked hair, navy suit, gold tie, briefcase.
const KERIMOV: [&str; 24] = [
    "................",
    "......oooo......",
    ".....oHHHHo.....",
    "....oHHHHHHo....",
    "....oHssssHo....",
    "....osGGGGso....",
    "....osGgGgso....",
    "....ossssss.....",
    ".....osttso.....",
    "......osso......",
    "....oNNwwNNo....",
    "...oNNNwyNNNo...",
    "...oNnNwyNnNo...",
    "...oNnNNyNnNo...",
    "...oNnNNyNnNo...",
    "...osNNNNNNso...",
    "....oNNNNNNoKo..",
    "....oNNNoNNoKKo.",
    "....oNNo.oNNoKo.",
    "....oNNo.oNNoo..",
    "....oNNo.oNNo...",
    "....oPPo.oPPo...",
    "...oPPPo.oPPPo..",
    "...ooooo.ooooo..",
];

/// 20 x 22: a magnetic rail on a steel base, coils glowing teal and ember.
const LAUNCHER: [&str; 22] = [
    "................oo..",
    "...............oCCo.",
    "..............oCWCo.",
    ".............oCWCo..",
    "............oRWRo...",
    "...........oCWCo....",
    "..........oRWRo.....",
    ".........oCWCo......",
    "........oRWRo.......",
    ".......oCWCo........",
    "......oRWRo.........",
    ".....oCWCo..........",
    "....oRWRo...........",
    "...oCWCo............",
    "...oWWo.............",
    "..oMMMMo............",
    ".oMmmmmMo...........",
    "oMmmGmmmMoooooooo...",
    "oMmmmmmmMMMMMMMMMo..",
    "oMMMMMMMMmmGmmGmmo..",
    "oMmmmmmmmmmmmmmmMo..",
    "oooooooooooooooooo..",
];

/// 20 x 20 emblem for the dashboard.
const EMBLEM: [&str; 20] = [
    "........oooo........",
    "......ooGGGGoo......",
    "....ooGgggggGGoo....",
    "..ooGgnnnnnnnngGoo..",
    ".oGgnnnnnnnnnnnngGo.",
    ".oGnnnnnnnnnnnnnnGo.",
    "oGgnnnnnTTTTnnnnngGo",
    "oGnnnnTTttttTTnnnnGo",
    "oGnnyTttwottttTnnrGo",
    "oGnnnTttttttttTnrRGo",
    "oGnnnTttttttttTrRYGo",
    "oGnnnnTTttttTTnnrRGo",
    "oGgnnnnnTTTTnnnnnrGo",
    ".oGnncnnnnnnnnncnnGo",
    ".oGgnccnnnnnnnccngGo",
    "..ooGgnccccccccgGoo.",
    "....ooGgggggGGoo....",
    "......ooGGGGoo......",
    "........oooo........",
    "....................",
];

fn emblem_pal(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' => INK,
        'G' => SAFFRON,
        'g' => [0xb0, 0x7a, 0x2c],
        'n' => [0x1d, 0x24, 0x40],
        'T' => SHALLOW[0],
        't' => SHALLOW[1],
        'w' => FOAM,
        'y' => SHALLOW[2],
        'r' => EMBER,
        'R' => [0xf0, 0x8c, 0x3c],
        'Y' => SAFFRON,
        'c' => [0x2f, 0x6f, 0x7f],
        _ => return None,
    })
}

pub fn emblem() -> Image {
    image_from_grid(&grid(&EMBLEM), emblem_pal)
}

pub fn kerimov() -> Image {
    image_from_grid(&grid(&KERIMOV), pal)
}

pub fn launcher() -> Image {
    image_from_grid(&grid(&LAUNCHER), pal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_pixel_has_a_color() {
        for rows in [&KERIMOV[..], &LAUNCHER[..]] {
            for row in rows {
                for ch in row.chars().filter(|c| *c != '.') {
                    assert!(pal(ch).is_some(), "missing `{ch}`");
                }
            }
        }
        assert_eq!((kerimov().width(), kerimov().height()), (16, 24));
        assert_eq!((launcher().width(), launcher().height()), (20, 22));
        for ch in EMBLEM.iter().flat_map(|r| r.chars()).filter(|c| *c != '.') {
            assert!(emblem_pal(ch).is_some(), "emblem `{ch}`");
        }
        assert_eq!((emblem().width(), emblem().height()), (20, 20));
    }
}
