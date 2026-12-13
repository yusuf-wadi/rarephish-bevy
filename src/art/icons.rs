//! Small pixel icons for the UI. They replace emoji, which the bundled fonts can't draw.

use super::palette::*;
use super::pixel::{grid, image_from_grid};
use bevy::prelude::Image;

fn pal(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' => INK,
        'g' => SAFFRON,
        'G' => [0xff, 0xe0, 0x90],
        'w' => WOOD[1],
        'f' => SHALLOW[1],
        'F' => SHALLOW[2],
        'm' => RARITY[1],
        'n' => STEPPE[3],
        'N' => SAND[3],
        'b' => WOOD[2],
        'B' => WOOD[1],
        't' => TEXT[1],
        'T' => TEXT[0],
        _ => return None,
    })
}

pub fn coin() -> Image {
    image_from_grid(&grid(&[
        "...oooooo...",
        "..oggggGGo..",
        ".oggggwgGGo.",
        "oggggwwwgggo",
        "ogggwwgggggo",
        "oggggwwggggo",
        "oggggggwwggo",
        "ogggggwwgggo",
        "ogggwwwggggo",
        ".ogggwggggo.",
        "..oggggggo..",
        "...oooooo...",
    ]), pal)
}

pub fn fish() -> Image {
    image_from_grid(&grid(&[
        "................",
        "......ooooo.....",
        "o...ooFFFFFoo...",
        "oo.oFFFFFFFFFo..",
        "ofooffffffoFFFo.",
        "offoffffffffffo.",
        "ofooffffffffffo.",
        "oo.offfffffffo..",
        "o...ooffffffoo..",
        "......ooooo.....",
        "................",
    ]), pal)
}

pub fn multiplier() -> Image {
    image_from_grid(&grid(&[
        "............",
        ".oo......oo.",
        "omMo....omMo",
        ".omMo..omMo.",
        "..omMoomMo..",
        "...ommmmo...",
        "...ommmmo...",
        "..omMoomMo..",
        ".omMo..omMo.",
        "omMo....omMo",
        ".oo......oo.",
        "............",
    ]), |c| if c == 'M' { Some(GRASS[1]) } else { pal(c) })
}

pub fn moon() -> Image {
    image_from_grid(&grid(&[
        "....oooo....",
        "..oonNNo....",
        ".onnNNo.....",
        ".onNNo......",
        "onnNo.......",
        "onnNo.......",
        "onnNo.......",
        "onnNNo......",
        ".onnNNo...o.",
        ".onnnNNoooo.",
        "..oonnnnoo..",
        "....oooo....",
    ]), pal)
}

pub fn sun() -> Image {
    image_from_grid(&grid(&[
        ".....oo.....",
        ".o...gg...o.",
        "..o.oooo.o..",
        "...ogggGo...",
        "..ogggggGo..",
        "oogggggggGoo",
        "oogggggggGoo",
        "..ogggggGo..",
        "...oggggo...",
        "..o.oooo.o..",
        ".o...gg...o.",
        ".....oo.....",
    ]), pal)
}

pub fn lock() -> Image {
    image_from_grid(&grid(&[
        "...oooo...",
        "..ottttTo.",
        ".oto..otTo",
        ".oto..otTo",
        "oooooooooo",
        "otttttttTo",
        "otttoottTo",
        "otttootTTo",
        "otttttttTo",
        "oooooooooo",
    ]), pal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_build() {
        for img in [coin(), fish(), multiplier(), moon(), sun(), lock()] {
            assert!(img.width() >= 10 && img.height() >= 10);
        }
    }
}
