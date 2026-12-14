//! Zara Wind Maxing turbines. During a Zara Wind Maxing Storm, turbines from
//! the other-dimension Zara rise near working uncles. Inside a turbine's gale
//! uncles fish and walk at 30% speed and their fish get restless twice as fast.
//! Click a turbine three times to topple it for a bounty; the storm's end (or
//! the Bulgarian Ghost Army) clears them all.

use bevy::prelude::*;
use rand::Rng;
use crate::art::{palette, UiAssets, WorldArt};
use crate::art::zara::BLADES_PX;
use crate::components::{FloatText, Uncle};
use crate::constants::*;
use crate::events::TurbineHitEvent;
use crate::resources::{ActiveLoreEvent, GameState, LandLease, LoreEventDirector, WindField, WorldSeed};
use crate::systems::tilemap::tile_world_pos;

#[derive(Component, Debug)]
pub struct ZaraTurbine {
    pub hp: u8,
    pub pos: Vec2,
    /// Seconds of hit wobble left.
    pub wobble: f32,
    /// Seconds since it rose (it grows in).
    pub age: f32,
}

#[derive(Component)]
pub struct TurbineBlades;

/// Mast drawn 12 x 24 px at this scale; the hub sits 3.5 px below its top.
const MAST_SCALE: f32 = PIXEL_SCALE * 1.1;
const MAST_DRAW: Vec2 = Vec2::new(12.0 * MAST_SCALE, 24.0 * MAST_SCALE);
const HUB_LIFT: f32 = (12.0 - 3.5) * MAST_SCALE;
/// The mast's base stands on the tile; its center is this far up.
const MAST_LIFT: f32 = MAST_DRAW.y / 2.0 - TILE_SIZE * 0.3;

/// Picks where the next turbine rises: a couple of tiles from a random uncle,
/// so it gets in someone's way, or anywhere on leased land.
pub fn turbine_spot(rng: &mut impl Rng, uncles: &[(usize, usize)], lease: &LandLease, taken: &[Vec2]) -> Option<Vec2> {
    let (min, max) = lease.bounds();
    for _ in 0..12 {
        let (x, y) = if uncles.is_empty() {
            (rng.gen_range(min.x..max.x) as i32, rng.gen_range(min.y..max.y) as i32)
        } else {
            let (ux, uy) = uncles[rng.gen_range(0..uncles.len())];
            (ux as i32 + rng.gen_range(-2..=2), uy as i32 + rng.gen_range(-2..=2))
        };
        if x < 0 || y < 0 || !lease.contains(x as usize, y as usize) {
            continue;
        }
        let at = tile_world_pos(x as usize, y as usize);
        if taken.iter().all(|t| t.distance(at) > TILE_SIZE * 2.0) {
            return Some(at);
        }
    }
    None
}

/// Raises turbines while the storm blows, clears them after, and publishes
/// where they stand for the systems that feel the wind.
#[allow(clippy::too_many_arguments)]
pub fn turbine_system(
    mut commands: Commands,
    director: Res<LoreEventDirector>,
    world_art: Res<WorldArt>,
    lease: Res<LandLease>,
    mut world_seed: ResMut<WorldSeed>,
    mut wind: ResMut<WindField>,
    mut turbines_q: Query<(Entity, &mut ZaraTurbine)>,
    uncles_q: Query<&Uncle>,
    time: Res<Time>,
    mut spawn_timer: Local<f32>,
) {
    let dt = time.delta_seconds();
    if !director.is(ActiveLoreEvent::ZaraWindMaxingStorm) {
        for (e, _) in turbines_q.iter() {
            commands.entity(e).despawn_recursive();
        }
        wind.0.clear();
        // The first turbine rises a couple of seconds into the next storm.
        *spawn_timer = TURBINE_SPAWN_SECONDS - 2.0;
        return;
    }
    for (_, mut t) in turbines_q.iter_mut() {
        t.age += dt;
        t.wobble = (t.wobble - dt).max(0.0);
    }
    wind.0 = turbines_q.iter().map(|(_, t)| t.pos).collect();
    // The clock only runs while there's room, so a toppled turbine buys a
    // full TURBINE_SPAWN_SECONDS of calm.
    if wind.0.len() >= TURBINE_MAX {
        *spawn_timer = 0.0;
        return;
    }
    *spawn_timer += dt;
    if *spawn_timer < TURBINE_SPAWN_SECONDS {
        return;
    }
    *spawn_timer = 0.0;
    let uncles: Vec<(usize, usize)> = uncles_q.iter().map(|u| (u.x, u.y)).collect();
    let Some(pos) = turbine_spot(&mut world_seed.rng, &uncles, &lease, &wind.0) else { return };
    spawn_turbine(&mut commands, &world_art, pos);
}

fn spawn_turbine(commands: &mut Commands, world_art: &WorldArt, pos: Vec2) {
    commands
        .spawn((
            SpriteBundle {
                texture: world_art.turbine_mast.clone(),
                sprite: Sprite { custom_size: Some(MAST_DRAW), ..default() },
                transform: Transform::from_xyz(pos.x, pos.y + MAST_LIFT, 3.3).with_scale(Vec3::new(1.0, 0.0, 1.0)),
                ..default()
            },
            ZaraTurbine { hp: TURBINE_HP, pos, wobble: 0.0, age: 0.0 },
        ))
        .with_children(|m| {
            m.spawn((
                SpriteBundle {
                    texture: world_art.turbine_blades.clone(),
                    sprite: Sprite { custom_size: Some(Vec2::splat(BLADES_PX as f32 * MAST_SCALE * 0.9)), ..default() },
                    transform: Transform::from_xyz(0.0, HUB_LIFT, 0.05),
                    ..default()
                },
                TurbineBlades,
            ));
        });
}

/// Topples a turbine after TURBINE_HP clicks.
pub fn handle_turbine_hits(
    mut commands: Commands,
    mut hits: EventReader<TurbineHitEvent>,
    mut turbines_q: Query<&mut ZaraTurbine>,
    mut game_state: ResMut<GameState>,
    ui: Res<UiAssets>,
) {
    for ev in hits.read() {
        let Ok(mut t) = turbines_q.get_mut(ev.turbine) else { continue };
        t.hp = t.hp.saturating_sub(1);
        t.wobble = 0.35;
        let (label, color) = if t.hp == 0 {
            game_state.gold += TURBINE_BOUNTY;
            commands.entity(ev.turbine).despawn_recursive();
            (format!("TOPPLED +{TURBINE_BOUNTY}g"), palette::GOLD)
        } else {
            (format!("CLANG {}/{}", TURBINE_HP - t.hp, TURBINE_HP), palette::TEXT_MAIN)
        };
        commands.spawn((
            Text2dBundle {
                text: Text::from_section(label, TextStyle { font: ui.display.clone(), font_size: 18.0, color }),
                transform: Transform::from_xyz(t.pos.x, t.pos.y + MAST_DRAW.y + 6.0, 9.5),
                ..default()
            },
            FloatText(Timer::from_seconds(1.0, TimerMode::Once)),
        ));
    }
}

/// Grows turbines in, spins the rotors, wobbles them when hit, and outlines the
/// gale each one throws.
pub fn turbine_visuals(
    mut masts: Query<(&ZaraTurbine, &mut Transform, &Children), Without<TurbineBlades>>,
    mut blades: Query<&mut Transform, With<TurbineBlades>>,
    mut gizmos: Gizmos,
    time: Res<Time>,
) {
    let t = time.elapsed_seconds();
    for (turbine, mut tf, children) in masts.iter_mut() {
        let grow = (turbine.age / 0.8).min(1.0);
        tf.scale.y = grow;
        // Grow up from the base.
        tf.translation.y = turbine.pos.y + MAST_LIFT - MAST_DRAW.y / 2.0 * (1.0 - grow);
        let wobble = if turbine.wobble > 0.0 { (turbine.wobble * 60.0).sin() * 0.12 } else { 0.0 };
        tf.rotation = Quat::from_rotation_z(wobble);
        // Fewer hit points, slower spin.
        let speed = 4.0 + 2.0 * turbine.hp as f32;
        for &c in children.iter() {
            if let Ok(mut b) = blades.get_mut(c) {
                b.rotation = Quat::from_rotation_z(-t * speed);
            }
        }
        let pulse = 0.18 + 0.08 * (t * 3.0).sin();
        gizmos.circle_2d(turbine.pos, TURBINE_RADIUS_TILES * TILE_SIZE * grow, Color::srgba(0.75, 0.66, 1.0, pulse));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    #[test]
    fn turbines_rise_near_uncles_and_apart() {
        let mut rng = ChaCha8Rng::seed_from_u64(5);
        let lease = LandLease::default();
        let (min, _) = lease.bounds();
        let home = (min.x as usize + 4, min.y as usize + 4);
        let mut taken = vec![];
        for _ in 0..3 {
            let at = turbine_spot(&mut rng, &[home], &lease, &taken).expect("room for three");
            assert!(at.distance(tile_world_pos(home.0, home.1)) <= TILE_SIZE * 3.0);
            assert!(taken.iter().all(|t: &Vec2| t.distance(at) > TILE_SIZE * 2.0));
            taken.push(at);
        }
    }

    #[test]
    fn the_gale_slows_and_has_an_edge() {
        let wind = WindField(vec![Vec2::ZERO]);
        assert_eq!(wind.slow(Vec2::new(TILE_SIZE * 3.0, 0.0)), TURBINE_SLOW);
        assert_eq!(wind.slow(Vec2::new(TILE_SIZE * 4.0, 0.0)), 1.0);
    }
}
