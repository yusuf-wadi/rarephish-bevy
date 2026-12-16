//! Small 16 x 16 item icons for the build bar and the R&D board. Base items
//! are plain wood and rope; each tier adds a little AzTech hardware.

use bevy::prelude::*;
use super::canvas::Canvas;
use super::palette::*;

const N: usize = 16;

fn rect(c: &mut Canvas, x0: i32, y0: i32, x1: i32, y1: i32, rgb: Rgb) {
    for y in y0..=y1 {
        for x in x0..=x1 {
            c.set(x, y, rgb, 255);
        }
    }
}

/// A rod from the bottom-left grip to the top-right tip, by tier.
pub fn rod(tier: usize) -> Image {
    let mut c = Canvas::new(N, N);
    let (body, line) = match tier {
        0 => (WOOD[2], FOAM),
        1 => (FOAM, FOAM),
        _ => (AZ_SCREW, AZ_PHOSPHOR),
    };
    c.line(IVec2::new(2, 14), IVec2::new(13, 2), body, 255);
    c.line(IVec2::new(3, 14), IVec2::new(14, 2), body, 255);
    rect(&mut c, 1, 13, 3, 15, if tier == 0 { WOOD[0] } else { INK });
    c.line(IVec2::new(14, 2), IVec2::new(14, 11), line, 200);
    c.set(14, 12, EMBER, 255);
    c.set(14, 13, EMBER, 255);
    if tier >= 1 {
        rect(&mut c, 4, 11, 5, 12, AZ_LO);
    }
    if tier >= 2 {
        c.set(14, 2, AZ_PHOSPHOR, 255);
        c.set(13, 12, AZ_AMBER, 255);
    }
    c.into_image()
}

pub fn bait_tin() -> Image {
    let mut c = Canvas::new(N, N);
    rect(&mut c, 3, 6, 12, 13, AZ_SCREW);
    rect(&mut c, 3, 6, 12, 7, AZ_HI);
    rect(&mut c, 5, 9, 10, 11, EMBER);
    c.line(IVec2::new(6, 4), IVec2::new(9, 5), SHRIMP[2], 255);
    c.into_image()
}

pub fn crt_basket() -> Image {
    let mut c = Canvas::new(N, N);
    for y in 7..14 {
        for x in 2..14 {
            c.set(x, y, if (x + y) % 2 == 0 { WOOD[2] } else { WOOD[1] }, 255);
        }
    }
    rect(&mut c, 4, 3, 11, 8, AZ_CASE);
    rect(&mut c, 5, 4, 10, 7, AZ_SCREEN);
    rect(&mut c, 6, 5, 9, 6, AZ_PHOSPHOR);
    c.into_image()
}

/// A boat by fleet tier: 0 skiff with oars, 1 outboard, 2 trawler, 3 sonar boat.
pub fn boat(tier: usize) -> Image {
    let mut c = Canvas::new(N, N);
    let (x0, x1) = if tier >= 2 { (1, 14) } else { (3, 12) };
    rect(&mut c, x0, 10, x1, 11, WOOD[1]);
    rect(&mut c, x0 + 1, 12, x1 - 1, 12, WOOD[0]);
    rect(&mut c, 0, 13, 15, 13, SHALLOW[1]);
    match tier {
        0 => {
            c.line(IVec2::new(4, 8), IVec2::new(1, 13), WOOD[2], 255);
            c.line(IVec2::new(11, 8), IVec2::new(14, 13), WOOD[2], 255);
        }
        1 => {
            rect(&mut c, 12, 7, 13, 11, AZ_CASE);
            c.set(12, 7, AZ_AMBER, 255);
        }
        _ => {
            rect(&mut c, 5, 6, 10, 9, FOAM);
            rect(&mut c, 6, 7, 7, 8, AZ_SCREEN);
            c.line(IVec2::new(8, 1), IVec2::new(8, 5), INK, 255);
            if tier >= 3 {
                c.set(7, 1, AZ_PHOSPHOR, 255);
                c.set(9, 1, AZ_PHOSPHOR, 255);
                c.set(8, 0, AZ_PHOSPHOR, 255);
            }
        }
    }
    c.into_image()
}

pub fn boots() -> Image {
    let mut c = Canvas::new(N, N);
    rect(&mut c, 4, 3, 8, 11, WOOD[0]);
    rect(&mut c, 4, 11, 12, 13, WOOD[0]);
    rect(&mut c, 4, 3, 8, 4, WOOD[2]);
    rect(&mut c, 4, 13, 12, 13, INK);
    c.into_image()
}

/// The foreman's clipboard: standing orders.
pub fn foreman() -> Image {
    let mut c = Canvas::new(N, N);
    rect(&mut c, 3, 2, 12, 14, WOOD[1]);
    rect(&mut c, 4, 4, 11, 13, FOAM);
    rect(&mut c, 6, 1, 9, 3, AZ_SCREW);
    for y in [6, 8, 10, 12] {
        c.line(IVec2::new(5, y), IVec2::new(10, y), INK, 255);
    }
    c.set(5, 6, EMBER, 255);
    c.into_image()
}

pub fn shrimp_works() -> Image {
    let mut c = Canvas::new(N, N);
    rect(&mut c, 1, 6, 14, 14, AZ_SCREW);
    rect(&mut c, 2, 7, 7, 13, SHALLOW[0]);
    rect(&mut c, 8, 7, 13, 13, SHALLOW[0]);
    c.set(4, 10, SHRIMP[1], 255);
    c.set(10, 9, SHRIMP[1], 255);
    c.line(IVec2::new(7, 2), IVec2::new(7, 6), AZ_LO, 255);
    c.line(IVec2::new(7, 2), IVec2::new(12, 2), AZ_LO, 255);
    c.into_image()
}

/// A short pier for the build bar.
pub fn pier() -> Image {
    let mut c = Canvas::new(N, N);
    rect(&mut c, 0, 0, 15, 9, SHALLOW[1]);
    rect(&mut c, 0, 10, 15, 15, SAND[2]);
    rect(&mut c, 5, 1, 10, 12, WOOD[2]);
    for y in (2..12).step_by(3) {
        c.line(IVec2::new(5, y), IVec2::new(10, y), WOOD[0], 255);
    }
    c.set(6, 0, SAFFRON, 255);
    c.into_image()
}

/// Leasing more coast: a stake with a flag.
pub fn lease() -> Image {
    let mut c = Canvas::new(N, N);
    rect(&mut c, 0, 12, 15, 15, SAND[2]);
    c.line(IVec2::new(6, 2), IVec2::new(6, 13), WOOD[0], 255);
    rect(&mut c, 7, 2, 12, 6, SAFFRON);
    rect(&mut c, 7, 6, 9, 6, EMBER);
    c.into_image()
}
