//! Modular fish sprites. Each fish is four stacked layers, looked up by part id:
//! aura (behind), tail, species body, tech mod. Tails and mods attach at sockets
//! that each species defines. Unknown part ids (new entries in fish_parts.ron
//! without art yet) draw nothing, or a plain body for an unknown species.

use std::collections::HashMap;
use bevy::prelude::*;
use super::canvas::Canvas;
use super::palette::*;
use crate::components::Fish;

/// Body layer canvas.
const W: i32 = 32;
const H: i32 = 16;
/// Final sprite: the body layer plus a 4 px margin for aura effects.
pub const SPRITE_W: usize = 40;
pub const SPRITE_H: usize = 24;
const MARGIN: i32 = 4;

const SILVER: [Rgb; 3] = [[0x5a, 0x66, 0x60], [0x93, 0xa0, 0x88], [0xd0, 0xd8, 0xc0]];
const PERCH: [Rgb; 3] = [[0x4a, 0x56, 0x34], [0x8f, 0xa0, 0x40], [0xd8, 0xc8, 0x60]];
const BELUGA: [Rgb; 3] = [[0x8a, 0x90, 0xa0], [0xc8, 0xcc, 0xd4], [0xf0, 0xf0, 0xf0]];
const STURGEON: [Rgb; 3] = [[0x3a, 0x34, 0x40], [0x6a, 0x60, 0x6a], [0x9a, 0x90, 0x8a]];
const EEL: [Rgb; 3] = [[0x1d, 0x47, 0x63], [0x2f, 0x7f, 0x8f], [0x93, 0xd8, 0xc0]];
const CARP: [Rgb; 3] = [[0x2a, 0x1c, 0x30], [0x4d, 0x3d, 0x57], [0x7a, 0x60, 0x80]];
const CHROME: [Rgb; 3] = [[0x6a, 0x78, 0x90], [0xb8, 0xc8, 0xd8], [0xff, 0xff, 0xff]];
const STONE: Rgb = [0x8a, 0x90, 0xa0];
const IRON: Rgb = [0xd8, 0xe0, 0xe8];

/// A layer: RGBA pixels on the 32 x 16 body canvas.
struct Layer {
    px: Vec<Option<(Rgb, u8)>>,
}

impl Layer {
    fn new() -> Self {
        Self { px: vec![None; (W * H) as usize] }
    }
    fn set(&mut self, x: i32, y: i32, rgb: Rgb) {
        self.set_a(x, y, rgb, 255);
    }
    fn set_a(&mut self, x: i32, y: i32, rgb: Rgb, a: u8) {
        if (0..W).contains(&x) && (0..H).contains(&y) {
            self.px[(y * W + x) as usize] = Some((rgb, a));
        }
    }
    fn filled(&self, x: i32, y: i32) -> bool {
        (0..W).contains(&x) && (0..H).contains(&y) && self.px[(y * W + x) as usize].is_some()
    }
    fn line(&mut self, from: (i32, i32), to: (i32, i32), rgb: Rgb) {
        let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs()).max(1);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let x = from.0 as f32 + (to.0 - from.0) as f32 * t;
            let y = from.1 as f32 + (to.1 - from.1) as f32 * t;
            self.set(x.round() as i32, y.round() as i32, rgb);
        }
    }
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, rgb: Rgb) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(x, y, rgb);
            }
        }
    }
    /// 1 px Ink outline around everything drawn so far.
    fn outlined(mut self) -> Self {
        let mut edge = Vec::new();
        for y in 0..H {
            for x in 0..W {
                if !self.filled(x, y)
                    && [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| self.filled(x + dx, y + dy))
                {
                    edge.push((x, y));
                }
            }
        }
        for (x, y) in edge {
            self.set(x, y, INK);
        }
        self
    }
}

fn in_ellipse(x: i32, y: i32, cx: f32, cy: f32, rx: f32, ry: f32) -> bool {
    let dx = (x as f32 + 0.5 - cx) / rx;
    let dy = (y as f32 + 0.5 - cy) / ry;
    dx * dx + dy * dy <= 1.0
}

fn eel_center(x: i32) -> f32 {
    8.0 + 2.2 * ((x - 4) as f32 / 3.2).sin()
}

struct Species {
    mask: fn(i32, i32) -> bool,
    ramp: [Rgb; 3],
    tail: (i32, i32),
    tech: (i32, i32),
    eye: (i32, i32),
}

fn species(id: &str) -> Species {
    match id {
        "river_perch" => Species { mask: |x, y| in_ellipse(x, y, 18.0, 8.5, 9.0, 4.5), ramp: PERCH, tail: (9, 8), tech: (17, 4), eye: (24, 7) },
        "baku_beluga" => Species {
            mask: |x, y| in_ellipse(x, y, 17.0, 8.5, 10.0, 4.5) || in_ellipse(x, y, 27.0, 9.0, 4.0, 1.6),
            ramp: BELUGA, tail: (7, 8), tech: (15, 4), eye: (24, 7),
        },
        "sturgeon" => Species {
            mask: |x, y| in_ellipse(x, y, 17.0, 8.5, 10.0, 3.8) || in_ellipse(x, y, 27.0, 9.5, 3.5, 1.4),
            ramp: STURGEON, tail: (7, 8), tech: (16, 5), eye: (24, 8),
        },
        "signal_eel" => Species {
            mask: |x, y| (4..=28).contains(&x) && (y as f32 + 0.5 - eel_center(x)).abs() < 2.2,
            ramp: EEL, tail: (4, 8), tech: (16, 5), eye: (27, 7),
        },
        "abyssal_carp" => Species { mask: |x, y| in_ellipse(x, y, 18.0, 8.5, 7.0, 5.5), ramp: CARP, tail: (11, 8), tech: (17, 3), eye: (22, 7) },
        // steppe_minnow, and the fallback for species without art yet
        _ => Species { mask: |x, y| in_ellipse(x, y, 18.0, 8.0, 8.0, 3.5), ramp: SILVER, tail: (10, 8), tech: (18, 4), eye: (23, 7) },
    }
}

fn body(id: &str, chrome: bool) -> Layer {
    let sp = species(id);
    let ramp = if chrome { CHROME } else { sp.ramp };
    let mut l = Layer::new();
    for y in 0..H {
        for x in 0..W {
            if (sp.mask)(x, y) {
                let t = (y - 3) as f32 / 10.0;
                let c = if t < 0.3 { ramp[2] } else if t < 0.7 { ramp[1] } else { ramp[0] };
                l.set(x, y, c);
            }
        }
    }
    match id {
        "river_perch" => {
            for bx in [14, 18, 22] {
                for y in 0..H {
                    if l.filled(bx, y) {
                        l.set(bx, y, ramp[0]);
                    }
                }
            }
            for x in (14..22).step_by(2) {
                l.set(x, 3, ramp[1]);
                l.set(x + 1, 2, ramp[1]);
            }
        }
        "sturgeon" => {
            for x in (10..25).step_by(3) {
                l.set(x, 4, STURGEON[2]);
                l.set(x, 5, [0xc8, 0xc0, 0xb0]);
            }
        }
        "abyssal_carp" => {
            l.line((23, 4), (26, 1), CARP[2]);
            l.line((26, 1), (28, 2), CARP[2]);
            l.set(28, 3, SAFFRON);
            l.set(29, 3, [0xff, 0xf0, 0xa0]);
        }
        "signal_eel" => {
            for x in (6..27).step_by(4) {
                l.set(x, eel_center(x) as i32, SHALLOW[2]);
            }
        }
        _ => {}
    }
    let mut l = l.outlined();
    let (ex, ey) = sp.eye;
    l.set(ex, ey, if id == "abyssal_carp" { SAFFRON } else { FOAM });
    l.set(ex, ey + 1, INK);
    l
}

fn tail(id: &str, (tx, ty): (i32, i32)) -> Layer {
    let mut l = Layer::new();
    match id {
        "fin" => {
            for y in -4..=4 {
                let reach = 4 - (y as i32).abs() / 2;
                for x in (tx - reach)..=(tx + 1) {
                    if x >= tx - 4 + (y as i32).abs() / 2 {
                        l.set(x, ty + y, SILVER[1]);
                    }
                }
            }
            return l.outlined();
        }
        "fan_tail" => {
            for y in -6..=6 {
                for x in (tx - 6 + (y as i32).abs() / 3)..=tx {
                    l.set_a(x, ty + y, [0xc8, 0xe0, 0xd8], 200);
                }
            }
            for k in [-4, 0, 4] {
                l.line((tx, ty), (tx - 6, ty + k), SHALLOW[2]);
            }
        }
        "antenna_tail" => {
            l.line((tx, ty), (tx - 6, ty - 5), TEXT[1]);
            l.line((tx, ty), (tx - 5, ty + 3), TEXT[1]);
            l.set(tx - 7, ty - 6, TEAL);
            l.set(tx - 6, ty - 6, [0xc0, 0xff, 0xf0]);
        }
        "rosary_tail" => {
            for (i, (x, y)) in [(tx - 1, ty), (tx - 3, ty + 1), (tx - 5, ty + 1), (tx - 6, ty - 1)].into_iter().enumerate() {
                l.rect(x - 1, y - 1, x, y, WOOD[if i % 2 == 1 { 2 } else { 1 }]);
            }
            l.line((tx - 7, ty - 1), (tx - 8, ty + 3), EMBER);
        }
        "fiber_tail" => {
            // Optic whiskers that fan out and glow at the ends: a stabilising anchor.
            for (k, tip) in [(-5, TEAL), (-2, [0xc0, 0xff, 0xf0]), (2, SAFFRON), (5, TEAL)] {
                l.line((tx, ty), (tx - 7, ty + k), UI[3]);
                l.set(tx - 8, ty + k, tip);
            }
            l.rect(tx - 1, ty - 1, tx, ty + 1, IRON);
        }
        "obsidian_tail" => {
            for y in -5i32..=5 {
                for x in (tx - 6)..=tx {
                    if (x - tx).abs() >= (y as i32).abs() / 2 + (if y.abs() < 2 { 3 } else { 0 }) || (x - tx).abs() < 2 {
                        l.set(x, ty + y, UI[1]);
                    }
                }
            }
            l.line((tx - 1, ty - 1), (tx - 5, ty - 4), RARITY[2]);
            return l.outlined();
        }
        _ => {}
    }
    l
}

fn tech_mod(id: &str, (mx, my): (i32, i32), sp: &Species) -> Layer {
    let mut l = Layer::new();
    match id {
        "air_fryer" => {
            l.rect(mx - 3, my - 3, mx + 2, my, UI[2]);
            l.rect(mx - 2, my - 2, mx + 1, my - 1, UI[3]);
            l.set(mx + 1, my - 2, EMBER);
            let mut l = l.outlined();
            l.set_a(mx - 2, my - 6, FOAM, 140);
            l.set_a(mx - 2, my - 5, FOAM, 140);
            l.set_a(mx, my - 7, FOAM, 140);
            l.set_a(mx, my - 6, FOAM, 140);
            return l;
        }
        "turbine" => {
            l.rect(mx - 3, my + 2, mx + 3, my + 5, STONE);
            l.rect(mx + 3, my + 2, mx + 4, my + 5, UI[2]);
            l.line((mx - 3, my + 3), (mx + 2, my + 3), IRON);
            let mut l = l.outlined();
            l.set(mx - 4, my + 4, EMBER);
            l.set(mx - 5, my + 4, SAFFRON);
            return l;
        }
        "prayer_bead" => {
            let gx = sp.eye.0 - 3;
            for y in (my + 1..my + 9).step_by(2) {
                l.set(gx, y, WOOD[2]);
                l.set(gx - 1, y + 1, WOOD[1]);
            }
        }
        "fiber_optic" => {
            // A bundle of light strands off the back, each tip glowing a different colour.
            let tips = [TEAL, SAFFRON, SHRIMP[1], [0xc0, 0xff, 0xf0]];
            for (i, tip) in tips.into_iter().enumerate() {
                let dx = i as i32 * 2 - 3;
                let top = my - 4 - (i as i32 % 2);
                l.line((mx, my), (mx + dx, top), UI[3]);
                l.set(mx + dx, top, tip);
                l.set_a(mx + dx, top - 1, tip, 120);
            }
            l.rect(mx - 1, my - 1, mx + 1, my, IRON);
            return l;
        }
        "magma_core" => {
            let cx = sp.tail.0 + 8;
            for (x, y) in [(cx, 10), (cx + 1, 11), (cx + 2, 10), (cx + 3, 11), (cx + 1, 9), (cx + 4, 10)] {
                l.set(x, y, EMBER);
            }
            l.set(cx + 2, 11, SAFFRON);
        }
        _ => {}
    }
    l
}

/// Aura effects, drawn straight onto the final sprite canvas (behind the fish).
fn aura(id: &str, c: &mut Canvas) {
    // Canvas coords: body canvas origin is at (MARGIN, MARGIN).
    let o = MARGIN;
    match id {
        "five_g" => {
            for r in [6.0f32, 9.0, 12.0] {
                for i in 0..24 {
                    let a = (i as f32 / 23.0 - 0.5) * 2.1; // about ±60°
                    let p = Vec2::new(30.0 + o as f32, 6.0 + o as f32) + Vec2::new(a.cos(), a.sin()) * r;
                    c.set(p.x as i32, p.y as i32, TEAL, (200.0 - r * 10.0) as u8);
                }
            }
        }
        "uncle_blessed" => {
            c.ellipse(Vec2::new(16.0 + o as f32, 8.0 + o as f32), Vec2::new(14.0, 9.0), SAFFRON, 110);
            for (x, y) in [(4, 0), (30, 0), (36, 18), (2, 20)] {
                c.set(x, y, SAFFRON, 220);
            }
        }
        "hollow_earth" => {
            for y in 12..24 {
                for x in 4..36 {
                    if in_ellipse(x, y, 20.0, 18.0, 15.0, 6.0) {
                        c.set(x, y, EMBER, 50);
                    }
                }
            }
            for (x, y) in [(10, 22), (16, 23), (24, 22), (22, 1), (32, 20)] {
                c.set(x, y, EMBER, 230);
                c.set(x, y - 1, SAFFRON, 180);
            }
        }
        "caspian_mirror" => {
            for (x, y) in [(5, 4), (34, 6), (31, 20)] {
                for (dx, dy) in [(-1, 0), (0, 0), (1, 0), (0, -1), (0, 1)] {
                    c.set(x + dx, y + dy, [0xff, 0xff, 0xff], 200);
                }
            }
        }
        _ => {}
    }
}

/// Alpha-blends a layer onto the final canvas at the body origin.
fn stamp(c: &mut Canvas, layer: &Layer) {
    for y in 0..H {
        for x in 0..W {
            let Some((rgb, a)) = layer.px[(y * W + x) as usize] else { continue };
            let (cx, cy) = (x + MARGIN, y + MARGIN);
            if a == 255 {
                c.set(cx, cy, rgb, 255);
                continue;
            }
            let i = (cy as usize * c.width + cx as usize) * 4;
            let (dst, da) = ([c.data[i], c.data[i + 1], c.data[i + 2]], c.data[i + 3] as f32 / 255.0);
            let sa = a as f32 / 255.0;
            let out_a = sa + da * (1.0 - sa);
            let mut out = [0u8; 3];
            for k in 0..3 {
                out[k] = ((rgb[k] as f32 * sa + dst[k] as f32 * da * (1.0 - sa)) / out_a.max(1e-4)) as u8;
            }
            c.set(cx, cy, out, (out_a * 255.0) as u8);
        }
    }
}

/// The full fish sprite (40 x 24 px), from its four part ids.
pub fn render_parts(aura_id: &str, tail_id: &str, species_id: &str, mod_id: &str) -> Canvas {
    let sp = species(species_id);
    let mut c = Canvas::new(SPRITE_W, SPRITE_H);
    aura(aura_id, &mut c);
    stamp(&mut c, &tail(tail_id, sp.tail));
    stamp(&mut c, &body(species_id, aura_id == "caspian_mirror"));
    stamp(&mut c, &tech_mod(mod_id, sp.tech, &sp));
    c
}

pub fn render_fish(fish: &Fish) -> Image {
    let p = &fish.parts;
    render_parts(&p.aura.id, &p.tail.id, &p.species.id, &p.tech_mod.id).into_image()
}

/// Fish sprites already uploaded, keyed by part signature, so a basket redraw
/// never re-renders a fish it has drawn before.
#[derive(Resource, Default)]
pub struct FishSprites(HashMap<String, Handle<Image>>);

impl FishSprites {
    pub fn get_or_render(&mut self, fish: &Fish, images: &mut Assets<Image>) -> Handle<Image> {
        self.0
            .entry(fish.signature.clone())
            .or_insert_with(|| images.add(render_fish(fish)))
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data_loader::PartCatalog;

    fn opaque(c: &Canvas) -> usize {
        c.data.chunks(4).filter(|p| p[3] > 0).count()
    }

    #[test]
    fn every_shipped_part_changes_the_sprite() {
        let cat = PartCatalog::embedded();
        let base = opaque(&render_parts("plain", "fin", "steppe_minnow", "none"));
        for a in cat.auras.iter().filter(|p| p.id != "plain") {
            assert_ne!(render_parts(&a.id, "fin", "steppe_minnow", "none").data, render_parts("plain", "fin", "steppe_minnow", "none").data, "aura {}", a.id);
        }
        for t in cat.tails.iter().filter(|p| p.id != "fin") {
            assert_ne!(render_parts("plain", &t.id, "steppe_minnow", "none").data, render_parts("plain", "fin", "steppe_minnow", "none").data, "tail {}", t.id);
        }
        for m in cat.tech_mods.iter().filter(|p| p.id != "none") {
            assert_ne!(render_parts("plain", "fin", "steppe_minnow", &m.id).data, render_parts("plain", "fin", "steppe_minnow", "none").data, "mod {}", m.id);
        }
        for s in cat.species.iter().filter(|p| p.id != "steppe_minnow") {
            assert_ne!(opaque(&render_parts("plain", "fin", &s.id, "none")), base, "species {}", s.id);
        }
    }

    #[test]
    fn unknown_parts_still_draw_a_fish() {
        assert!(opaque(&render_parts("??", "??", "??", "??")) > 50);
    }
}
