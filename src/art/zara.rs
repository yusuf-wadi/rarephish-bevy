//! Zara Wind Maxing turbines: a white mast with Dimension Z violet trim, and a
//! three-blade rotor drawn separately so it can spin. Invented hardware from
//! the other-dimension Zara; no real-world branding.

use super::palette::*;
use super::pixel::{grid, image_from_grid};
use bevy::prelude::Image;

fn pal(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' => INK,
        'W' => [0xe4, 0xe0, 0xe8],
        'w' => [0xb4, 0xae, 0xbe],
        'V' => RARITY[2],
        'L' => [0xc0, 0xa8, 0xff],
        _ => return None,
    })
}

/// 12 x 24 mast with the nacelle (hub) at the top.
const MAST: [&str; 24] = [
    "....oooo....",
    "...oWWWWo...",
    "..oWVVVVWo..",
    "..oWVLLVWo..",
    "..oWVVVVWo..",
    "...oWWWWo...",
    "....oWWo....",
    "....oWwo....",
    "....oWwo....",
    "....oWwo....",
    "....oWwo....",
    "....oWwo....",
    "...oWWwwo...",
    "...oWWwwo...",
    "...oWWwwo...",
    "...oWVVwo...",
    "...oWWwwo...",
    "...oWWwwo...",
    "..oWWWwwwo..",
    "..oWWWwwwo..",
    "..oWWVVwwo..",
    "..oWWWwwwo..",
    ".ooooooooooo",
    "oVVVVVVVVVVo",
];

pub fn mast() -> Image {
    image_from_grid(&grid(&MAST), pal)
}

/// Size of the rotor image (square).
pub const BLADES_PX: usize = 25;

/// Rows of the rotor: three tapering blades 120 degrees apart, violet tips.
pub fn blade_rows() -> Vec<String> {
    let c = (BLADES_PX / 2) as f32;
    let mut rows = Vec::with_capacity(BLADES_PX);
    for y in 0..BLADES_PX {
        let mut row = String::with_capacity(BLADES_PX);
        for x in 0..BLADES_PX {
            let (dx, dy) = (x as f32 - c, c - y as f32);
            let r = (dx * dx + dy * dy).sqrt();
            let ch = if r <= 1.6 {
                'V'
            } else if r > c + 0.5 {
                '.'
            } else {
                let a = dy.atan2(dx);
                // Distance to the nearest blade axis (blades at 90, 210, 330 deg).
                let near = (0..3)
                    .map(|i| {
                        let axis = std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 3.0;
                        let d = (a - axis).rem_euclid(std::f32::consts::TAU);
                        d.min(std::f32::consts::TAU - d)
                    })
                    .fold(f32::MAX, f32::min);
                // Blades taper: wide at the hub, thin at the tip.
                let half_width = (2.2 - r * 0.09).max(0.7) / r.max(1.0);
                if near <= half_width {
                    if r > c - 2.5 { 'V' } else { 'W' }
                } else if near <= half_width + 0.9 / r.max(1.0) {
                    'o'
                } else {
                    '.'
                }
            };
            row.push(ch);
        }
        rows.push(row);
    }
    rows
}

pub fn blades() -> Image {
    image_from_grid(&blade_rows(), pal)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turbine_art_sizes_and_three_blades() {
        assert_eq!((mast().width(), mast().height()), (12, 24));
        let rows = blade_rows();
        assert_eq!(rows.len(), BLADES_PX);
        assert!(rows.iter().all(|r| r.len() == BLADES_PX));
        // Straight up from the hub is a blade; straight down is not.
        let c = BLADES_PX / 2;
        assert_ne!(rows[2].as_bytes()[c], b'.');
        assert_eq!(rows[BLADES_PX - 3].as_bytes()[c], b'.');
    }
}
