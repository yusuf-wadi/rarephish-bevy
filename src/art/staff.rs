//! Zara employees from Dimension Z ("zara with a z from a different
//! dimension"): invented retail staff who walk in to raid baskets and ponds,
//! plus the Azerbaijan Technology guard who walks them back out. Original
//! sprites in the Caspian Dusk palette; no real-world logos or uniforms.

use super::palette::*;
use super::pixel::{grid, image_from_grid};
use bevy::prelude::Image;

#[cfg(test)]
pub const STAFF_W: usize = 16;
pub const STAFF_H: usize = 22;

fn pal(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' => INK,
        's' => SAND[2],
        'S' => SAND[1],
        't' => STEPPE[1],
        'T' => STEPPE[0],
        'h' => [0x2a, 0x1c, 0x20],
        'H' => WOOD[0],
        'y' => STEPPE[3],
        // Dimension Z uniform: near-black with violet trim.
        'k' => [0x2a, 0x22, 0x30],
        'K' => [0x45, 0x3c, 0x50],
        'v' => UI[3],
        'V' => RARITY[2],
        'L' => [0xc0, 0xa8, 0xff],
        'w' => FOAM,
        'W' => [0xb4, 0xae, 0xbe],
        'b' => SAND[1],
        'B' => SAND[0],
        'g' => SAFFRON,
        'r' => EMBER,
        'c' => [0xe6, 0xd8, 0xc0],
        'C' => [0xb0, 0x9e, 0x86],
        'd' => DEEP[0],
        'D' => DEEP[1],
        'e' => TEAL,
        _ => return None,
    })
}

/// Stockroom Clerk: black tee, violet lanyard, a stolen shopping bag.
const CLERK: [&str; 22] = [
    "................",
    "......oooo......",
    ".....ohhhho.....",
    "....ohhhhhho....",
    "....ohssssho....",
    "....osososso....",
    "....ossssSso....",
    ".....ossrso.....",
    "......osso......",
    "....okkVkkko....",
    "...okkkVkkkkoo..",
    "..okKkkLkkkocCo.",
    "..okKkVwVkkocCCo",
    "..oskkkkkkkocCCo",
    "..oso.kkkkkooooo",
    "..oo.oddddo.....",
    ".....oddDdo.....",
    ".....oddoDdo....",
    ".....odo.oDo....",
    "....okko.okko...",
    "....oooo.oooo...",
    "................",
];

/// Visual Merchandiser: sandy blazer, measuring tape of violet pins.
const MERCH: [&str; 22] = [
    "................",
    ".....oooooo.....",
    "....oyyyyyyo....",
    "...oyyyyyyyyo...",
    "...oyyssssyyo...",
    "...oysosossyo...",
    "...oyssssSsyo...",
    "...oyossrsoyo...",
    "....oo.ss.oo....",
    "....obbwwbbo....",
    "...obbbwVbbbo...",
    "..obBbbwwbbBbo..",
    "..oBbVgVgVgVBo..",
    "..osbbbwwbbbso..",
    "..oo.obbbbo.oo..",
    ".....oKKKKo.....",
    ".....oKKvKo.....",
    ".....oKKoKKo....",
    ".....oKo.oKo....",
    "....okko.okko...",
    "....oooo.oooo...",
    "................",
];

/// Floor Manager: suit, violet tie, a headset with a violet mic.
const MANAGER: [&str; 22] = [
    "................",
    "......oooo......",
    ".....oHHHHo.....",
    "....oHHHHHHo....",
    "....oHttttHo..o.",
    "....otototto.oVo",
    "....otttttTokoo.",
    ".....ottTto.o...",
    "......otto......",
    "....okkwVwkko...",
    "...okkkwVwkkko..",
    "..okKkkwVwkkKko.",
    "..okKkkkVkkkKko.",
    "..okKkLgkkkkKko.",
    "..otokkkkkkkoto.",
    "..oo.okkkkko.oo.",
    ".....okkvkko....",
    ".....okko.kko...",
    ".....oko..oko...",
    "....okko..okko..",
    "....oooo..oooo..",
    "................",
];

/// Regional Director: long coat, shades, an ember briefcase.
const DIRECTOR: [&str; 22] = [
    "......oooo......",
    ".....oWWWWo.....",
    "....oWWWWWWo....",
    "....oWsssssWo...",
    "....okkkkkkko...",
    "....oskkoskko...",
    "....osssssSso...",
    ".....osSSso.....",
    "......osso......",
    "...oKKKwVwKKo...",
    "..oKKKKwVwKKKo..",
    ".oKKKKKwVwKKKKo.",
    ".oKKvKKKVKKKvKo.",
    ".oKKvKgKKKKKvKo.",
    ".oKKvKKKKKKKvKoo",
    ".oKKvKKKKKKKvoro",
    ".oKKKKKKKKKKKorg",
    "..oooKKKKKoooorr",
    "....okko.okko.oo",
    "....okko.okko...",
    "....oooo.oooo...",
    "................",
];

/// Azerbaijan Technology security: navy uniform, gold cap badge, teal baton.
const GUARD: [&str; 22] = [
    "................",
    ".....oooooo.....",
    "....oddddddo....",
    "...odgddddddo...",
    "..oooooooooooo..",
    "....otttttto....",
    "....otototto....",
    "....ottttTto....",
    ".....ottTto.....",
    "......otto......",
    "....oDDeeDDo....",
    "...oDDDDDDDDo...",
    "..oDDgDDDDDDDo..",
    "..oDDDDDDDDDDoo.",
    "..otoyyyyyyoteo.",
    "..ooodddddoooeo.",
    ".....oddddo..eo.",
    ".....oddoddo.oo.",
    ".....odo.odo....",
    "....okko.okko...",
    "....oooo.oooo...",
    "................",
];

/// The second walk frame: the legs step together. Only columns 4..13 of the
/// bottom rows change, so coats and briefcases stay put.
fn stride(rows: &[&str; STAFF_H], pants: char, dark: char) -> Vec<String> {
    let mut out = grid(rows);
    let feet = [format!("..o{pants}{dark}{pants}o.."), ".okkkkko.".to_string(), ".ooooooo.".to_string()];
    for (i, row) in out.iter_mut().skip(STAFF_H - 4).take(3).enumerate() {
        row.replace_range(4..13, &feet[i]);
    }
    out
}

/// Which sprite to draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StaffLook {
    Clerk,
    Merchandiser,
    FloorManager,
    RegionalDirector,
    Guard,
}

impl StaffLook {
    pub const ALL: [StaffLook; 5] =
        [StaffLook::Clerk, StaffLook::Merchandiser, StaffLook::FloorManager, StaffLook::RegionalDirector, StaffLook::Guard];

    fn rows(self) -> (&'static [&'static str; STAFF_H], char, char) {
        match self {
            StaffLook::Clerk => (&CLERK, 'd', 'D'),
            StaffLook::Merchandiser => (&MERCH, 'K', 'v'),
            StaffLook::FloorManager => (&MANAGER, 'k', 'v'),
            StaffLook::RegionalDirector => (&DIRECTOR, 'k', 'K'),
            StaffLook::Guard => (&GUARD, 'd', 'D'),
        }
    }
}

/// Both walk frames for one look.
pub fn frames(look: StaffLook) -> [Image; 2] {
    let (rows, pants, dark) = look.rows();
    [image_from_grid(&grid(rows), pal), image_from_grid(&stride(rows, pants, dark), pal)]
}


/// Azerbaijan Technology guard booth: teal roof, gold emblem, a lit window.
const POST: [&str; 16] = [
    "................",
    "......oooo......",
    "....ooeeeeoo....",
    "..ooeeeeeeeeoo..",
    ".oeeeeeeeeeeeeo.",
    "oooooooooooooooo",
    ".oDDDDDDDDDDDDo.",
    ".oDooooooDDgDDo.",
    ".oDoccccoDgggDo.",
    ".oDoccccoDDgDDo.",
    ".oDoccccoDDDDDo.",
    ".oDooooooDDDDDo.",
    ".oDDDDDDDDDDDDo.",
    ".odddddddddddddo",
    "oooooooooooooooo",
    "................",
];

pub fn guard_post() -> Image {
    image_from_grid(&grid(&POST), pal)
}

/// A small white pixel burst drawn where a hit lands.
const HIT: [&str; 9] = [
    "....o....",
    ".o..w..o.",
    "..o.w.o..",
    "...www...",
    "owwwgwwwo",
    "...www...",
    "..o.w.o..",
    ".o..w..o.",
    "....o....",
];

pub fn hit_spark() -> Image {
    image_from_grid(&grid(&HIT), pal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_look_has_two_16x22_frames() {
        for look in StaffLook::ALL {
            for img in frames(look) {
                assert_eq!((img.width(), img.height()), (STAFF_W as u32, STAFF_H as u32));
            }
        }
    }

    #[test]
    fn grids_use_only_known_colors() {
        for look in StaffLook::ALL {
            let (rows, ..) = look.rows();
            for row in rows.iter() {
                assert_eq!(row.len(), STAFF_W);
                assert!(row.chars().all(|c| c == '.' || pal(c).is_some()), "{look:?}: {row}");
            }
        }
    }
}
