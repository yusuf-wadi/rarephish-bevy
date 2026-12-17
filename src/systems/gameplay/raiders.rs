//! Wind Maxer raids. Imps from Dimension Z drift out of a rift at the board's
//! edge, float to an uncle or a shrimp pond, grab a fish or some biomass and
//! head home. Click one to bonk it: you get its loot back plus a bounty.

use bevy::prelude::*;
use rand::Rng;
use crate::art::{palette, raider, UiAssets, WorldArt};
use crate::components::{
    FloatText, RaidAlertText, RaidPortal, Raider, RaiderLoot, RaiderState, ShrimpPond, Uncle,
};
use crate::constants::*;
use crate::events::{RaidStartedEvent, RaiderBonkedEvent, RaiderEscapedEvent};
use crate::resources::{ActiveLoreEvent, GameState, LoreEventDirector, RaidDirector, ShrimpMarket, WorldSeed};
use crate::systems::tilemap::tile_world_pos;

const RAIDER_DRAW: f32 = raider::RAIDER_PX as f32 * PIXEL_SCALE;

/// A point on the outer ring of leased tiles, on a random side.
fn edge_point(rng: &mut impl Rng, lease: &crate::resources::LandLease) -> Vec2 {
    let (min, max) = lease.bounds();
    let lo = tile_world_pos(min.x as usize, min.y as usize);
    let hi = tile_world_pos(max.x as usize, max.y as usize);
    let half = (hi - lo) / 2.0;
    let c = (lo + hi) / 2.0;
    let t = rng.gen_range(-1.0..=1.0);
    match rng.gen_range(0..4) {
        0 => c + Vec2::new(-half.x, t * half.y),
        1 => c + Vec2::new(half.x, t * half.y),
        2 => c + Vec2::new(t * half.x, half.y),
        _ => c + Vec2::new(t * half.x, -half.y),
    }
}

/// Moves `pos` toward `goal` by up to `step`. True once it arrives.
pub fn step_toward(pos: &mut Vec2, goal: Vec2, step: f32) -> bool {
    let delta = goal - *pos;
    if delta.length() <= step {
        *pos = goal;
        true
    } else {
        *pos += delta.normalize() * step;
        false
    }
}

/// Opens rifts on a timer (twice as often in a Wind Maxing Storm) and sends
/// raiders at uncles with fish or ponds with biomass to skim.
#[allow(clippy::too_many_arguments)]
pub fn raid_director_system(
    mut commands: Commands,
    mut director: ResMut<RaidDirector>,
    lore: Res<LoreEventDirector>,
    mut world_seed: ResMut<WorldSeed>,
    market: Res<ShrimpMarket>,
    world_art: Res<WorldArt>,
    uncles_q: Query<(Entity, &Uncle)>,
    ponds_q: Query<Entity, With<ShrimpPond>>,
    time: Res<Time>,
    mut started: EventWriter<RaidStartedEvent>,
    lease: Res<crate::resources::LandLease>,
) {
    let storm = lore.is(ActiveLoreEvent::ZaraWindMaxingStorm);
    let speed = if storm { RAID_STORM_SPEEDUP } else { 1.0 };
    director.next_raid.tick(time.delta().mul_f32(speed));
    if !director.next_raid.finished() {
        return;
    }

    let mut targets: Vec<Entity> =
        uncles_q.iter().filter(|(_, u)| !u.basket.fish.is_empty()).map(|(e, _)| e).collect();
    if market.biomass_tons >= 1.0 {
        targets.extend(ponds_q.iter());
    }
    let rng = &mut world_seed.rng;
    if targets.is_empty() {
        // Nothing worth stealing yet; look again soon.
        director.next_raid = Timer::from_seconds(10.0, TimerMode::Once);
        return;
    }

    let count = if storm { 2 } else { 1 };
    for _ in 0..count {
        let target = targets[rng.gen_range(0..targets.len())];
        let home = edge_point(rng, &lease);
        let raider = commands
            .spawn((
                Raider {
                    target,
                    pos: home,
                    home,
                    state: RaiderState::Approaching,
                    loot: RaiderLoot::Nothing,
                    bob_phase: rng.gen_range(0.0..std::f32::consts::TAU),
                },
                SpriteBundle {
                    texture: world_art.raider.clone(),
                    transform: Transform::from_xyz(home.x, home.y, 3.5),
                    sprite: Sprite { custom_size: Some(Vec2::splat(RAIDER_DRAW)), ..default() },
                    ..default()
                },
            ))
            .id();
        commands.spawn((
            SpriteBundle {
                texture: world_art.portal.clone(),
                transform: Transform::from_xyz(home.x, home.y, 3.4),
                sprite: Sprite { custom_size: Some(Vec2::splat(RAIDER_DRAW)), ..default() },
                ..default()
            },
            RaidPortal(raider),
        ));
    }
    started.send(RaidStartedEvent { raiders: count });
    let calm = rng.gen_range(RAID_COOLDOWN_MIN..=RAID_COOLDOWN_MAX);
    director.next_raid = Timer::from_seconds(calm, TimerMode::Once);
}

fn loot_label(loot: &RaiderLoot) -> String {
    match loot {
        RaiderLoot::Nothing => "nothing".to_string(),
        RaiderLoot::Fish { fish, .. } => format!("{} ({}g)", fish.name, fish.value),
        RaiderLoot::Tons(t) => format!("{t:.1}t of shrimp"),
    }
}

/// Flies raiders to their target, lets them grab loot, and sends them home.
pub fn raider_movement_system(
    mut commands: Commands,
    mut raiders_q: Query<(Entity, &mut Raider, &mut Transform, &mut Sprite)>,
    mut uncles_q: Query<&mut Uncle>,
    ponds_q: Query<&ShrimpPond>,
    mut market: ResMut<ShrimpMarket>,
    time: Res<Time>,
    mut escaped: EventWriter<RaiderEscapedEvent>,
) {
    let dt = time.delta_seconds();
    let step = RAIDER_SPEED * dt;
    for (entity, mut raider, mut transform, mut sprite) in raiders_q.iter_mut() {
        let target_pos = if let Ok(u) = uncles_q.get(raider.target) {
            Some(u.pos)
        } else {
            ponds_q.get(raider.target).ok().map(|p| tile_world_pos(p.x, p.y))
        };
        let mut shake = 0.0;

        match raider.state.clone() {
            RaiderState::Approaching => match target_pos {
                // Target gone (new world, load): give up and go home.
                None => raider.state = RaiderState::Fleeing,
                Some(goal) => {
                    let goal = goal + Vec2::new(0.0, TILE_SIZE * 0.35);
                    let mut pos = raider.pos;
                    sprite.flip_x = goal.x < pos.x;
                    if step_toward(&mut pos, goal, step) {
                        raider.state = RaiderState::Stealing(Timer::from_seconds(RAIDER_STEAL_SECONDS, TimerMode::Once));
                    }
                    raider.pos = pos;
                }
            },
            RaiderState::Stealing(mut timer) => {
                timer.tick(time.delta());
                shake = (time.elapsed_seconds() * 40.0).sin() * 2.0;
                if timer.finished() {
                    raider.loot = if let Ok(mut uncle) = uncles_q.get_mut(raider.target) {
                        let best = uncle.basket.fish.iter().enumerate().max_by_key(|(_, f)| f.value).map(|(i, _)| i);
                        match best {
                            Some(i) => RaiderLoot::Fish { fish: uncle.basket.fish.remove(i), from: raider.target },
                            None => RaiderLoot::Nothing,
                        }
                    } else if ponds_q.get(raider.target).is_ok() {
                        let tons = market.biomass_tons.min(RAIDER_POND_TONS);
                        market.biomass_tons -= tons;
                        if tons > 0.0 { RaiderLoot::Tons(tons) } else { RaiderLoot::Nothing }
                    } else {
                        RaiderLoot::Nothing
                    };
                    raider.state = RaiderState::Fleeing;
                } else {
                    raider.state = RaiderState::Stealing(timer);
                }
            }
            RaiderState::Fleeing => {
                let mut pos = raider.pos;
                let home = raider.home;
                sprite.flip_x = home.x < pos.x;
                if step_toward(&mut pos, home, step * 1.15) {
                    escaped.send(RaiderEscapedEvent { loot: loot_label(&raider.loot) });
                    commands.entity(entity).despawn_recursive();
                    continue;
                }
                raider.pos = pos;
            }
        }

        raider.bob_phase += dt * 6.0;
        let bob = raider.bob_phase.sin() * 3.0;
        transform.translation.x = raider.pos.x + shake;
        transform.translation.y = raider.pos.y + bob;
    }
}

/// A bonk: the raider pops, its loot comes back, and you get a bounty.
#[allow(clippy::too_many_arguments)]
pub fn handle_raider_bonks(
    mut commands: Commands,
    mut bonks: EventReader<RaiderBonkedEvent>,
    raiders_q: Query<&Raider>,
    mut uncles_q: Query<&mut Uncle>,
    mut market: ResMut<ShrimpMarket>,
    mut game_state: ResMut<GameState>,
    ui: Res<UiAssets>,
) {
    for ev in bonks.read() {
        let Ok(raider) = raiders_q.get(ev.raider) else { continue };
        let mut reward = RAIDER_BOUNTY;
        match &raider.loot {
            RaiderLoot::Fish { fish, from } => match uncles_q.get_mut(*from) {
                Ok(mut uncle) if !uncle.basket.is_full() => uncle.basket.fish.push(fish.clone()),
                // Basket full or uncle gone: pay the fish out instead.
                _ => reward += fish.value,
            },
            RaiderLoot::Tons(t) => market.biomass_tons += *t,
            RaiderLoot::Nothing => {}
        }
        game_state.gold += reward;
        println!("💥 Bonked a Wind Maxer! +{reward}g, recovered {}", loot_label(&raider.loot));
        commands.spawn((
            Text2dBundle {
                text: Text::from_section(
                    format!("+{reward}g"),
                    TextStyle { font: ui.display.clone(), font_size: 20.0, color: palette::GOLD },
                ),
                transform: Transform::from_xyz(raider.pos.x, raider.pos.y + 20.0, 9.5),
                ..default()
            },
            FloatText(Timer::from_seconds(1.0, TimerMode::Once)),
        ));
        commands.entity(ev.raider).despawn_recursive();
    }
}

/// Closes rifts whose raider is gone.
pub fn close_raid_portals(
    mut commands: Commands,
    portals_q: Query<(Entity, &RaidPortal)>,
    raiders_q: Query<(), With<Raider>>,
) {
    for (entity, portal) in portals_q.iter() {
        if raiders_q.get(portal.0).is_err() {
            commands.entity(entity).despawn_recursive();
        }
    }
}

/// Spins open rifts slowly.
pub fn spin_raid_portals(mut portals_q: Query<&mut Transform, With<RaidPortal>>, time: Res<Time>) {
    for mut t in portals_q.iter_mut() {
        t.rotate_z(time.delta_seconds() * 1.5);
    }
}

pub fn float_text_system(
    mut commands: Commands,
    mut q: Query<(Entity, &mut FloatText, &mut Transform, &mut Text)>,
    time: Res<Time>,
) {
    for (entity, mut ft, mut transform, mut text) in q.iter_mut() {
        ft.0.tick(time.delta());
        transform.translation.y += 30.0 * time.delta_seconds();
        let alpha = 1.0 - ft.0.fraction();
        for section in text.sections.iter_mut() {
            section.style.color.set_alpha(alpha);
        }
        if ft.0.finished() {
            commands.entity(entity).despawn_recursive();
        }
    }
}

/// "2 Wind Maxers raiding · click to bonk" over the board while any are out.
pub fn update_raid_alert(
    raiders_q: Query<&Raider>,
    staff_q: Query<&super::staff::ZaraStaff>,
    mut alert_q: Query<(&mut Text, &mut Visibility), With<RaidAlertText>>,
) {
    let Ok((mut text, mut vis)) = alert_q.get_single_mut() else { return };
    let value = raid_alert_label(raiders_q.iter().count(), staff_q.iter().count());
    if value.is_empty() {
        *vis = Visibility::Hidden;
        return;
    }
    *vis = Visibility::Inherited;
    if text.sections[0].value != value {
        text.sections[0].value = value;
    }
}

/// "2 WIND MAXERS + 3 ZARA STAFF RAIDING · CLICK TO BONK", or "" when the map is clear.
pub fn raid_alert_label(maxers: usize, staff: usize) -> String {
    let plural = |n: usize, one: &str, many: &str| if n == 1 { format!("1 {one}") } else { format!("{n} {many}") };
    let parts: Vec<String> = [
        (maxers > 0).then(|| plural(maxers, "WIND MAXER", "WIND MAXERS")),
        (staff > 0).then(|| format!("{staff} ZARA STAFF")),
    ]
    .into_iter()
    .flatten()
    .collect();
    if parts.is_empty() {
        return String::new();
    }
    format!("{} RAIDING · CLICK TO BONK", parts.join(" + "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raid_alert_counts_both_kinds() {
        assert_eq!(raid_alert_label(0, 0), "");
        assert_eq!(raid_alert_label(1, 0), "1 WIND MAXER RAIDING · CLICK TO BONK");
        assert_eq!(raid_alert_label(2, 3), "2 WIND MAXERS + 3 ZARA STAFF RAIDING · CLICK TO BONK");
    }

    #[test]
    fn step_toward_arrives_without_overshooting() {
        let mut p = Vec2::ZERO;
        assert!(!step_toward(&mut p, Vec2::new(10.0, 0.0), 4.0));
        assert_eq!(p, Vec2::new(4.0, 0.0));
        assert!(step_toward(&mut p, Vec2::new(10.0, 0.0), 8.0));
        assert_eq!(p, Vec2::new(10.0, 0.0));
    }

    #[test]
    fn rifts_open_on_the_board_edge() {
        use rand::SeedableRng;
        let mut rng = rand_chacha::ChaCha8Rng::seed_from_u64(1);
        use crate::systems::tilemap::{board_center, board_size};
        let lease = crate::resources::LandLease { level: LEASE_RINGS.len() - 1 };
        let half = board_size() / 2.0;
        for _ in 0..100 {
            let p = (edge_point(&mut rng, &lease) - board_center()).abs();
            assert!(p.x <= half.x && p.y <= half.y, "inside the board");
            assert!(p.x >= half.x - TILE_SIZE || p.y >= half.y - TILE_SIZE, "on the outer ring");
        }
    }
}
