//! Shrimp pond art: the board sprite (two frames, swapped each harvest tick so
//! the shrimp shuffle about) and the small market icons.

use super::palette::*;
use super::pixel::{grid, image_from_grid};
use bevy::prelude::Image;

fn pal(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' => INK,
        'w' => WOOD[0],
        'W' => WOOD[1],
        'b' => WOOD[2],
        'd' => DEEP[2],
        's' => SHALLOW[0],
        'S' => SHALLOW[1],
        'F' => SHALLOW[2],
        'f' => FOAM,
        'p' => SHRIMP[0],
        'P' => SHRIMP[1],
        'q' => SHRIMP[2],
        'g' => SAFFRON,
        'r' => EMBER,
        'm' => GRASS[2],
        'a' => DEEP[1],
        't' => TEXT[1],
        'T' => TEXT[0],
        'n' => STEPPE[3],
        _ => return None,
    })
}

/// Plank-rimmed pond, 16 x 16, drawn at PIXEL_SCALE on a steppe tile. The
/// little flag on the corner post is the farm's Azerbaijani-tech banner.
const POND_A: [&str; 16] = [
    "...........aaaw.",
    "...........rrrw.",
    "...........mmmw.",
    "..............w.",
    ".oooooooooooooo.",
    "obbbbbbbbbbbbbbo",
    "obWWWWWWWWWWWWbo",
    "obWssssssssssWbo",
    "obWsSqPpSSdSsWbo",
    "obWsSSSpSddSsWbo",
    "obWsFSSSSdqPsWbo",
    "obWsSSSSSSSpsWbo",
    "obWWWWWWWWWWWWbo",
    "owwwwwwwwwwwwwwo",
    ".oooooooooooooo.",
    "................",
];

const POND_B: [&str; 16] = [
    "...........aaaw.",
    "...........rrrw.",
    "...........mmmw.",
    "..............w.",
    ".oooooooooooooo.",
    "obbbbbbbbbbbbbbo",
    "obWWWWWWWWWWWWbo",
    "obWssssssssssWbo",
    "obWsSSSSSqPpsWbo",
    "obWsSSSSdSSpsWbo",
    "obWsFqPddSSSsWbo",
    "obWsSSpSSSSSsWbo",
    "obWWWWWWWWWWWWbo",
    "owwwwwwwwwwwwwwo",
    ".oooooooooooooo.",
    "................",
];

pub const POND_PX: usize = 16;

pub fn pond_frames() -> [Image; 2] {
    [image_from_grid(&grid(&POND_A), pal), image_from_grid(&grid(&POND_B), pal)]
}

/// Curled shrimp, for the biomass readout.
pub fn shrimp_icon() -> Image {
    image_from_grid(&grid(&[
        "....ooooo...",
        "..ooqqPPPo..",
        ".oqPPPPPPPo.",
        "oqPPoooPPPo.",
        "oPPo...oPpo.",
        "oPo...oPPo..",
        ".o...oPpo...",
        "....oPpo.o..",
        "...oPpoopo..",
        "...oppppo...",
        "....oooo....",
        "............",
    ]), pal)
}

/// Chum bucket.
pub fn chum_icon() -> Image {
    image_from_grid(&grid(&[
        "..oooooooo..",
        ".o........o.",
        "o..........o",
        "oooooooooooo",
        "oPpPrpPprPpo",
        ".obbbbbbbbo.",
        ".oWbbbbbbWo.",
        ".oWWWWWWWWo.",
        ".owWWWWWWwo.",
        "..owWWWWwo..",
        "..owwwwwwo..",
        "...oooooo...",
    ]), pal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pond_frames_match_and_differ() {
        let [a, b] = pond_frames();
        assert_eq!((a.width(), a.height()), (POND_PX as u32, 16));
        assert_eq!((b.width(), b.height()), (POND_PX as u32, 16));
        assert_ne!(a.data, b.data, "frames should animate");
        assert!(shrimp_icon().width() == 12 && chum_icon().width() == 12);
    }
}
