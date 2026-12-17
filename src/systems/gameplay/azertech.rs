//! Sprint 6: the Azerbaijan Tech stage and Agartha Ascension.
//!
//! - Lifetime sales move the world through five lore stages.
//! - Selim Kerimov (CEO) stands at his HQ; uncles in his aura fish 1.5x faster
//!   and their fish are 30% calmer.
//! - Khyrsos Mach 2.6 rail-launchers sell hauls sent from within range on the
//!   spot (+25% freshness), but each fragile fish has a 15% chance to vaporize.
//! - Skebob Escape Interceptors (a drone pad upgrade) snatch escaping fish
//!   back into the basket.
//! - At 1B Manats, P (twice) ascends to Agartha: a fresh world, with
//!   God-Frequency CRT Relics kept forever.

use bevy::prelude::*;
use rand::Rng;
use crate::art::{palette, UiAssets, WorldArt};
use crate::components::{haul_multiplier, FloatText, Fish, MarketTile, Uncle, UncleState};
use crate::constants::*;
use crate::events::{CashOutEvent, FishEscapedEvent, HaulDispatchedEvent, ShrimpSoldEvent};
use crate::resources::{
    GameState, KerimovAura, LoreEventDirector, MarketDemand, Progress, Streak, Streaks, WorldSeed, STAGE_NAMES,
};
use crate::systems::tilemap::tile_world_pos;
use super::couriers::{Courier, Site, Stable};
use super::market::sale_value;

/// A Khyrsos rail-launcher's recharge.
#[derive(Component, Default)]
pub struct Launcher {
    pub cooldown: f32,
    /// Recharge for slugs fired at Zara staff (separate from haul launches).
    pub zap: f32,
}

/// A drone pad fitted with a Skebob Escape Interceptor.
#[derive(Component, Default)]
pub struct Interceptor {
    pub cooldown: f32,
}

/// The lore-stage line under the title.
#[derive(Component)]
pub struct StageText;

const KERIMOV_DRAW: Vec2 = Vec2::new(16.0 * PIXEL_SCALE, 24.0 * PIXEL_SCALE);
const LAUNCHER_DRAW: Vec2 = Vec2::new(20.0 * PIXEL_SCALE * 0.9, 22.0 * PIXEL_SCALE * 0.9);

/// Whether `site` can be built now: late-game sites need the Azerbaijan Tech
/// stage, and there's only one Selim Kerimov.
pub fn site_allowed(site: Site, progress: &Progress, kerimov_hired: bool) -> bool {
    (!site.late_game() || progress.azertech()) && !(site == Site::KerimovHq && kerimov_hired)
}

/// Builds Kerimov's HQ or a rail-launcher on (x, y).
pub(crate) fn spawn_site(commands: &mut Commands, world_art: &WorldArt, x: usize, y: usize, site: Site) {
    let pos = tile_world_pos(x, y);
    match site {
        Site::KerimovHq => {
            // A gold carpet under the CEO.
            commands.spawn((
                SpriteBundle {
                    sprite: Sprite { color: palette::GOLD.with_alpha(0.55), custom_size: Some(Vec2::splat(TILE_SIZE * 0.9)), ..default() },
                    transform: Transform::from_xyz(pos.x, pos.y, 0.9),
                    ..default()
                },
                Stable { x, y, site },
            ))
            .with_children(|c| {
                c.spawn(SpriteBundle {
                    texture: world_art.kerimov.clone(),
                    sprite: Sprite { custom_size: Some(KERIMOV_DRAW), ..default() },
                    transform: Transform::from_xyz(0.0, KERIMOV_DRAW.y / 2.0 - TILE_SIZE * 0.35, 1.3),
                    ..default()
                });
            });
        }
        Site::Launcher => {
            commands.spawn((
                SpriteBundle {
                    texture: world_art.launcher.clone(),
                    sprite: Sprite { custom_size: Some(LAUNCHER_DRAW), ..default() },
                    transform: Transform::from_xyz(pos.x, pos.y + LAUNCHER_DRAW.y / 2.0 - TILE_SIZE * 0.45, 2.2),
                    ..default()
                },
                Stable { x, y, site },
                Launcher::default(),
            ));
        }
        Site::GuardPost => super::staff::spawn_guard_post(commands, world_art, x, y),
        Site::Stable | Site::DronePad => unreachable!("couriers::spawn_stable builds these"),
    }
}

/// Keeps the aura resource on Kerimov.
pub fn sync_kerimov_aura(sites_q: Query<&Stable>, mut aura: ResMut<KerimovAura>) {
    let at = sites_q.iter().find(|s| s.site == Site::KerimovHq).map(|s| tile_world_pos(s.x, s.y));
    if aura.0 != at {
        aura.0 = at;
    }
}

/// Counts every gold the market and the shrimp exchange pay toward the stages.
pub fn track_progress(
    mut cash_outs: EventReader<CashOutEvent>,
    mut shrimp: EventReader<ShrimpSoldEvent>,
    mut progress: ResMut<Progress>,
) {
    for ev in cash_outs.read() {
        progress.lifetime_gold += ev.gold_earned as u64;
    }
    for ev in shrimp.read() {
        progress.lifetime_gold += ev.gold_earned as u64;
    }
}

/// True if this fish is too fragile for Mach 2.6.
pub fn fragile(fish: &Fish) -> bool {
    fish.parts.escape_multiplier() >= FRAGILE_ESCAPE_MULT
}

/// Splits a launched haul into survivors and the fish that vaporized.
pub fn launch(fish: Vec<Fish>, rng: &mut impl Rng) -> (Vec<Fish>, Vec<Fish>) {
    fish.into_iter().partition(|f| !(fragile(f) && rng.gen::<f32>() < KHYRSOS_VAPORIZE_CHANCE))
}

/// Hauls sent from within range of a charged rail-launcher are fired straight
/// into the market: sold on the spot with a freshness bonus. Runs before the
/// couriers, so a launched uncle never waits for a horse.
#[allow(clippy::too_many_arguments)]
pub fn launcher_dispatch(
    mut commands: Commands,
    ui: Res<UiAssets>,
    mut dispatched: EventReader<HaulDispatchedEvent>,
    mut uncles_q: Query<&mut Uncle>,
    mut launchers_q: Query<(&Stable, &mut Launcher)>,
    market_q: Query<&MarketTile>,
    (director, demand, progress): (Res<LoreEventDirector>, Res<MarketDemand>, Res<Progress>),
    mut game_state: ResMut<GameState>,
    mut world_seed: ResMut<WorldSeed>,
    mut streaks: ResMut<Streaks>,
    mut cash_outs: EventWriter<CashOutEvent>,
) {
    let Ok(market) = market_q.get_single() else {
        dispatched.clear();
        return;
    };
    let target = market.center();
    let range = KHYRSOS_RANGE_TILES * TILE_SIZE;
    for ev in dispatched.read() {
        let Ok(mut uncle) = uncles_q.get_mut(ev.uncle) else { continue };
        if uncle.state != UncleState::ToMarket {
            continue;
        }
        let home = uncle.home_pos();
        let Some((site, mut launcher)) = launchers_q
            .iter_mut()
            .filter(|(s, l)| l.cooldown <= 0.0 && tile_world_pos(s.x, s.y).distance(home) <= range)
            .min_by(|(a, _), (b, _)| {
                tile_world_pos(a.x, a.y).distance(home).total_cmp(&tile_world_pos(b.x, b.y).distance(home))
            })
        else {
            continue;
        };
        launcher.cooldown = KHYRSOS_COOLDOWN;
        let rail = tile_world_pos(site.x, site.y);
        let (sold, vaporized) = launch(uncle.basket.cash_out(), &mut world_seed.rng);
        uncle.state = UncleState::Fishing;
        uncle.path.clear();
        uncle.pos = home;
        uncle.sprinting = false;
        let (haul, _) = haul_multiplier(&sold);
        let base: u32 = sold.iter().map(|f| f.value).sum();
        let gold = sale_value(
            base,
            haul,
            game_state.multiplier * progress.relic_mult(),
            director.cash_out_mult() * demand.value() * KHYRSOS_FRESHNESS_BONUS,
        );
        if !sold.is_empty() {
            game_state.gold += gold;
            game_state.fish_count += sold.len() as u32;
            game_state.multiplier = (game_state.multiplier + MULTIPLIER_INCREMENT).min(MAX_MULTIPLIER);
            cash_outs.send(CashOutEvent { fish_count: sold.len() as u32, gold_earned: gold });
        }
        streaks.0.push(Streak { from: home, to: rail, color: Color::srgb(0.4, 0.9, 0.85), left: 0.35 });
        streaks.0.push(Streak { from: rail, to: target, color: Color::srgb(1.0, 0.75, 0.3), left: 0.6 });
        let mut label = format!("+{gold}g MACH 2.6 x{:.2}", haul * KHYRSOS_FRESHNESS_BONUS);
        if !vaporized.is_empty() {
            label.push_str(&format!("  {} VAPORIZED", vaporized.len()));
            println!("💨 Khyrsos launch vaporized {} fragile fish", vaporized.len());
        }
        commands.spawn((
            Text2dBundle {
                text: Text::from_section(label, TextStyle { font: ui.display.clone(), font_size: 18.0, color: palette::GOLD }),
                transform: Transform::from_xyz(home.x, home.y + TILE_SIZE, 9.5),
                ..default()
            },
            FloatText(Timer::from_seconds(1.6, TimerMode::Once)),
        ));
    }
}

/// An escaping fish near a charged interceptor is snatched back into its basket.
#[allow(clippy::too_many_arguments)]
pub fn intercept_escapes(
    mut commands: Commands,
    ui: Res<UiAssets>,
    mut escaped: EventReader<FishEscapedEvent>,
    mut pads_q: Query<(&Stable, &mut Interceptor)>,
    mut uncles_q: Query<&mut Uncle>,
    mut couriers_q: Query<&mut Courier>,
    mut streaks: ResMut<Streaks>,
) {
    let range = INTERCEPTOR_RANGE_TILES * TILE_SIZE;
    for ev in escaped.read() {
        let pos = match (uncles_q.get(ev.uncle), couriers_q.get(ev.uncle)) {
            (Ok(u), _) => u.pos,
            (_, Ok(c)) => c.pos,
            _ => continue,
        };
        let Some((pad, mut icpt)) = pads_q
            .iter_mut()
            .find(|(s, i)| i.cooldown <= 0.0 && tile_world_pos(s.x, s.y).distance(pos) <= range)
        else {
            continue;
        };
        let mut fish = ev.fish.clone();
        fish.thrash = None;
        fish.time_alive *= 0.5;
        let back = if let Ok(mut u) = uncles_q.get_mut(ev.uncle) {
            !u.basket.is_full() && {
                u.basket.fish.push(fish);
                true
            }
        } else if let Ok(mut c) = couriers_q.get_mut(ev.uncle) {
            c.cargo.push(fish);
            true
        } else {
            false
        };
        if !back {
            continue;
        }
        icpt.cooldown = INTERCEPTOR_COOLDOWN;
        println!("🛸 Skebob Interceptor snatched back {}", ev.fish.name);
        let from = tile_world_pos(pad.x, pad.y);
        streaks.0.push(Streak { from, to: pos, color: Color::srgb(0.45, 0.95, 1.0), left: 0.5 });
        commands.spawn((
            Text2dBundle {
                text: Text::from_section(
                    "INTERCEPTED",
                    TextStyle { font: ui.display.clone(), font_size: 16.0, color: palette::color(palette::SHALLOW[2]) },
                ),
                transform: Transform::from_xyz(pos.x, pos.y + TILE_SIZE * 0.8, 9.5),
                ..default()
            },
            FloatText(Timer::from_seconds(1.0, TimerMode::Once)),
        ));
    }
}

/// Recharges launchers and interceptors.
pub fn tick_azertech(mut launchers: Query<&mut Launcher>, mut pads: Query<&mut Interceptor>, time: Res<Time>) {
    let dt = time.delta_seconds();
    for mut l in launchers.iter_mut() {
        l.cooldown = (l.cooldown - dt).max(0.0);
    }
    for mut i in pads.iter_mut() {
        i.cooldown = (i.cooldown - dt).max(0.0);
    }
}

/// Draws streaks, Kerimov's aura, interceptor range, and tints charging sites.
#[allow(clippy::too_many_arguments)]
pub fn azertech_visuals(
    mut streaks: ResMut<Streaks>,
    aura: Res<KerimovAura>,
    mut pads_q: Query<(&Stable, &Interceptor, &mut Sprite), Without<Launcher>>,
    mut launchers_q: Query<(&Launcher, &mut Sprite), Without<Interceptor>>,
    mut gizmos: Gizmos,
    time: Res<Time>,
) {
    let dt = time.delta_seconds();
    let t = time.elapsed_seconds();
    streaks.0.retain_mut(|s| {
        s.left -= dt;
        gizmos.line_2d(s.from, s.to, s.color.with_alpha((s.left * 3.0).min(1.0)));
        s.left > 0.0
    });
    if let Some(k) = aura.0 {
        let a = 0.22 + 0.08 * (t * 2.0).sin();
        gizmos.circle_2d(k, KERIMOV_RADIUS_TILES * TILE_SIZE, Color::srgba(0.95, 0.71, 0.27, a));
    }
    for (s, i, mut sprite) in pads_q.iter_mut() {
        let ready = i.cooldown <= 0.0;
        sprite.color = if ready { Color::srgb(0.75, 1.0, 1.0) } else { Color::srgb(0.6, 0.7, 0.75) };
        if ready {
            gizmos.circle_2d(tile_world_pos(s.x, s.y), INTERCEPTOR_RANGE_TILES * TILE_SIZE, Color::srgba(0.45, 0.95, 1.0, 0.12));
        }
    }
    for (l, mut sprite) in launchers_q.iter_mut() {
        sprite.color = if l.cooldown <= 0.0 { Color::WHITE } else { Color::srgb(0.6, 0.6, 0.7) };
    }
}

/// "STAGE 3/5 · CORPORATE WARFARE · 12.4M of 1B Manats" under the title.
pub fn update_stage_text(progress: Res<Progress>, mut q: Query<(&mut Text, &mut Style), With<StageText>>, time: Res<Time>) {
    let Ok((mut text, _)) = q.get_single_mut() else { return };
    let stage = progress.stage();
    let relics = if progress.relics > 0 { format!(" · {} RELICS", progress.relics) } else { String::new() };
    let (value, color) = if progress.can_ascend() {
        let blink = (time.elapsed_seconds() * 3.0) as i32 % 2 == 0;
        (format!("RARE FISH FARM · AGARTHA AWAITS · press P twice to ascend{relics}"), if blink { palette::GOLD } else { palette::TEXT_MAIN })
    } else {
        (
            format!("RARE FISH FARM · STAGE {}/5 · {} · {} OF 1B MANATS{relics}", stage + 1, STAGE_NAMES[stage], short_manats(progress.manats())),
            palette::TEXT_MUTED,
        )
    };
    if text.sections[0].value != value {
        text.sections[0].value = value;
    }
    text.sections[0].style.color = color;
}

/// 12_400_000 -> "12.4M".
pub fn short_manats(m: u64) -> String {
    match m {
        0..=9_999 => m.to_string(),
        10_000..=999_999 => format!("{:.1}K", m as f64 / 1e3),
        1_000_000..=999_999_999 => format!("{:.1}M", m as f64 / 1e6),
        _ => format!("{:.2}B", m as f64 / 1e9),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    #[test]
    fn stages_follow_lifetime_gold() {
        let mut p = Progress::default();
        assert_eq!(p.stage(), 0);
        p.lifetime_gold = 8_000;
        assert_eq!(p.stage(), 2);
        assert!(!p.azertech());
        p.lifetime_gold = 30_000;
        assert!(p.azertech());
        assert!(!p.can_ascend());
        p.lifetime_gold = AGARTHA_LIFETIME_GOLD;
        assert_eq!(p.stage(), 4);
        assert!(p.can_ascend());
        assert_eq!(p.manats(), 1_000_000_000);
        assert_eq!(p.relics_on_ascend(), 1);
        p.relics = 3;
        assert!((p.relic_mult() - 1.3).abs() < 1e-6);
        assert_eq!(short_manats(12_400_000), "12.4M");
    }

    #[test]
    fn late_sites_wait_for_azertech_and_kerimov_is_unique() {
        let mut p = Progress::default();
        assert!(site_allowed(Site::DronePad, &p, false));
        assert!(!site_allowed(Site::Launcher, &p, false));
        p.lifetime_gold = 30_000;
        assert!(site_allowed(Site::KerimovHq, &p, false));
        assert!(!site_allowed(Site::KerimovHq, &p, true));
    }

    #[test]
    fn only_fragile_fish_vaporize_and_about_15_percent_do() {
        let catalog = crate::data_loader::PartCatalog::embedded();
        let mut rng = ChaCha8Rng::seed_from_u64(11);
        let fish: Vec<Fish> = (0..4000)
            .map(|_| super::super::roll_modular_fish(&mut rng, &catalog, 0.0, crate::components::UncleType::Mongolian))
            .collect();
        let fragile_count = fish.iter().filter(|f| fragile(f)).count();
        assert!(fragile_count > 100, "some fish must be fragile ({fragile_count})");
        let (sold, gone) = launch(fish, &mut rng);
        assert!(gone.iter().all(fragile));
        let rate = gone.len() as f32 / fragile_count as f32;
        assert!((0.11..0.19).contains(&rate), "vaporize rate {rate}");
        assert_eq!(sold.len() + gone.len(), 4000);
    }

    #[test]
    fn aura_reaches_five_tiles() {
        let aura = KerimovAura(Some(Vec2::ZERO));
        assert_eq!(aura.speed(Vec2::new(TILE_SIZE * 4.9, 0.0)), KERIMOV_SPEED_MULT);
        assert_eq!(aura.calm(Vec2::new(TILE_SIZE * 5.1, 0.0)), 1.0);
        assert_eq!(KerimovAura(None).speed(Vec2::ZERO), 1.0);
    }
}
