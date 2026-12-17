//! Zara employees: invented retail staff from Dimension Z ("zara with a z from
//! a different dimension") who walk onto the map to raid uncle baskets and
//! shrimp ponds, then walk home with the loot.
//!
//! - Four roles unlock with the lore stages: Stockroom Clerks from the start,
//!   Visual Merchandisers (ponds) at stage 2, Floor Managers (hurry nearby
//!   staff) at stage 3 and a Regional Director at stage 4. Raids grow and staff
//!   get tougher every stage; a Wind Maxing Storm brings them twice as often.
//! - Click staff to bonk them (1 damage). AzTech Guard Posts send a guard out
//!   to fight anyone near the post; Khyrsos rail-launchers fire slugs at staff
//!   in range; Skebob Escape Interceptors snatch loot back from fleeing staff;
//!   the Bulgarian Ghost Army fires everyone on the spot.
//! - A fired employee drops the loot and pays a bounty.
//!
//! It's an idle game, so nothing here needs the player: defenses fight on
//! their own, every raid ends with a report ("Zara took X, your defenses
//! stopped Y"), and raids that happened while the game was closed are
//! resolved on load from the defenses you'd built (`offline_raids`). Clicking
//! staff is a small optional bonus.

use bevy::prelude::*;
use rand::Rng;
use crate::art::staff::StaffLook;
use crate::art::{palette, UiAssets, WorldArt};
use crate::components::{Fish, FloatText, MarketTile, ShrimpPond, TileType, Uncle};
use crate::constants::*;
use crate::events::{NewswireEvent, StaffHitEvent};
use crate::resources::{ActiveLoreEvent, GameState, LandLease, LoreEventDirector, Progress, Roads, ShrimpMarket, Streak, Streaks, TileGrid, WorldSeed};
use crate::systems::tilemap::{tile_world_pos, world_to_tile};
use super::azertech::{Interceptor, Launcher};
use super::couriers::{Site, Stable};
use super::market::{find_path, walk_cost, Mover};
use super::raiders::step_toward;

/// Staff and guards are drawn at this size, feet on their position.
pub const STAFF_DRAW: Vec2 = Vec2::new(16.0 * PIXEL_SCALE * 0.85, 22.0 * PIXEL_SCALE * 0.85);
const POST_DRAW: f32 = 16.0 * PIXEL_SCALE * 0.9;
const BAR_W: f32 = 26.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaffRole {
    Clerk,
    Merchandiser,
    FloorManager,
    RegionalDirector,
}

impl StaffRole {
    pub fn name(self) -> &'static str {
        match self {
            StaffRole::Clerk => "Stockroom Clerk",
            StaffRole::Merchandiser => "Visual Merchandiser",
            StaffRole::FloorManager => "Floor Manager",
            StaffRole::RegionalDirector => "Regional Director",
        }
    }

    pub fn look(self) -> StaffLook {
        match self {
            StaffRole::Clerk => StaffLook::Clerk,
            StaffRole::Merchandiser => StaffLook::Merchandiser,
            StaffRole::FloorManager => StaffLook::FloorManager,
            StaffRole::RegionalDirector => StaffLook::RegionalDirector,
        }
    }

    pub fn base_hp(self) -> u32 {
        match self {
            StaffRole::Clerk => 2,
            StaffRole::Merchandiser => 3,
            StaffRole::FloorManager => 6,
            StaffRole::RegionalDirector => 14,
        }
    }

    /// Walking speed in px/s.
    pub fn speed(self) -> f32 {
        match self {
            StaffRole::Clerk => 58.0,
            StaffRole::Merchandiser => 50.0,
            StaffRole::FloorManager => 44.0,
            StaffRole::RegionalDirector => 36.0,
        }
    }

    /// Fish taken from a basket (best first).
    pub fn grabs(self) -> usize {
        match self {
            StaffRole::Clerk | StaffRole::Merchandiser => 1,
            StaffRole::FloorManager => 2,
            StaffRole::RegionalDirector => 3,
        }
    }

    pub fn bounty(self) -> u32 {
        match self {
            StaffRole::Clerk => 20,
            StaffRole::Merchandiser => 30,
            StaffRole::FloorManager => 60,
            StaffRole::RegionalDirector => 180,
        }
    }

    /// Hit points at a lore stage (0-based).
    pub fn hp_at(self, stage: usize) -> u32 {
        (self.base_hp() as f32 * (1.0 + STAFF_HP_PER_STAGE * stage as f32)).round() as u32
    }
}

/// Who walks in for a raid at this lore stage. A Regional Director leads from
/// stage 4, a Floor Manager from stage 3; the rest are Clerks, plus
/// Merchandisers from stage 2 when there are ponds to skim.
pub fn wave_roles(stage: usize, ponds: bool, rng: &mut impl Rng) -> Vec<StaffRole> {
    let stage = stage.min(4);
    let n = STAFF_WAVE_SIZE[stage];
    let mut roles = Vec::with_capacity(n);
    if stage >= 3 {
        roles.push(StaffRole::RegionalDirector);
    }
    if stage >= 2 {
        roles.push(StaffRole::FloorManager);
    }
    while roles.len() < n {
        let merch = stage >= 1 && ponds && rng.gen_bool(0.4);
        roles.push(if merch { StaffRole::Merchandiser } else { StaffRole::Clerk });
    }
    roles.truncate(n);
    roles
}

#[derive(Clone, Debug, PartialEq)]
pub enum StaffLoot {
    Nothing,
    Fish { fish: Vec<Fish>, from: Entity },
    Tons(f32),
}

impl StaffLoot {
    pub fn label(&self) -> String {
        match self {
            StaffLoot::Nothing => "nothing".into(),
            StaffLoot::Fish { fish, .. } if fish.len() == 1 => format!("{} ({}g)", fish[0].name, fish[0].value),
            StaffLoot::Fish { fish, .. } => format!("{} fish ({}g)", fish.len(), fish.iter().map(|f| f.value).sum::<u32>()),
            StaffLoot::Tons(t) => format!("{t:.1}t of shrimp"),
        }
    }

    pub fn is_some(&self) -> bool {
        !matches!(self, StaffLoot::Nothing)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum StaffState {
    /// Walking the path in, then closing on the target.
    Approaching,
    Stealing(f32),
    /// Walking home along the path, with or without loot.
    Leaving,
}

/// A Zara employee on the map.
#[derive(Component, Debug)]
pub struct ZaraStaff {
    pub role: StaffRole,
    pub hp: u32,
    pub max_hp: u32,
    pub pos: Vec2,
    /// Tile they walked in from, and leave by.
    pub entry: IVec2,
    pub target: Entity,
    pub path: Vec<IVec2>,
    pub state: StaffState,
    pub loot: StaffLoot,
    pub walk: f32,
    /// Seconds of white hit flash left.
    pub flash: f32,
}

/// Their health bar's fill.
#[derive(Component)]
pub struct StaffBar;

/// An AzTech guard, stationed at a Guard Post.
#[derive(Component, Debug)]
pub struct Guard {
    pub post: Vec2,
    pub pos: Vec2,
    pub cooldown: f32,
    pub walk: f32,
}

/// A brief burst where a hit lands.
#[derive(Component)]
pub struct HitSpark(pub f32);

/// When the next staff raid walks in, and the tally for the raid on the map.
#[derive(Resource)]
pub struct StaffDirector {
    pub next: Timer,
    pub tally: Option<RaidTally>,
}

impl Default for StaffDirector {
    fn default() -> Self {
        Self { next: Timer::from_seconds(STAFF_FIRST_SECONDS, TimerMode::Once), tally: None }
    }
}

/// How the current raid is going, for the report when it ends.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RaidTally {
    pub sent: usize,
    pub stopped: usize,
    pub fish_lost: usize,
    pub gold_lost: u32,
    pub tons_lost: f32,
}

impl RaidTally {
    pub fn lose(&mut self, loot: &StaffLoot) {
        match loot {
            StaffLoot::Fish { fish, .. } => {
                self.fish_lost += fish.len();
                self.gold_lost += fish.iter().map(|f| f.value).sum::<u32>();
            }
            StaffLoot::Tons(t) => self.tons_lost += t,
            StaffLoot::Nothing => {}
        }
    }

    /// "RAID OVER · stopped 3/4 · Zara took 2 fish (140g)".
    pub fn report(&self) -> String {
        format!("RAID OVER · defenses stopped {}/{} · {}", self.stopped, self.sent, took(self.fish_lost, self.gold_lost, self.tons_lost))
    }
}

/// "Zara took 2 fish (140g) and 12.0t of shrimp", or "Zara took nothing".
pub fn took(fish: usize, gold: u32, tons: f32) -> String {
    let mut parts = Vec::new();
    if fish > 0 {
        parts.push(format!("{fish} fish ({gold}g)"));
    }
    if tons >= 0.05 {
        parts.push(format!("{tons:.1}t of shrimp"));
    }
    if parts.is_empty() {
        "Zara took nothing".into()
    } else {
        format!("Zara took {}", parts.join(" and "))
    }
}

/// What the defenses add up to, for raids resolved while the game was closed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Defenses {
    pub guards: usize,
    pub launchers: usize,
    pub interceptors: usize,
}

impl Defenses {
    /// Chance one employee at `stage` is stopped before getting away with loot.
    pub fn stop_chance(&self, role: StaffRole, stage: usize) -> f32 {
        let power = self.guards as f32 * 2.0 + self.launchers as f32 * 4.0 + self.interceptors as f32 * 1.5;
        if power <= 0.0 {
            return 0.0;
        }
        (power / (power + role.hp_at(stage) as f32 * 0.6)).min(0.95)
    }
}

/// While-you-were-away report.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OfflineReport {
    pub raids: usize,
    pub tally: RaidTally,
    /// Bounties the defenses earned (half the usual: nobody was watching).
    pub bounty: u32,
}

impl OfflineReport {
    pub fn summary(&self) -> String {
        format!(
            "WHILE YOU WERE AWAY · {} Zara raid{} · {} · your defenses stopped {} of {} staff (+{}g)",
            self.raids,
            if self.raids == 1 { "" } else { "s" },
            took(self.tally.fish_lost, self.tally.gold_lost, self.tally.tons_lost),
            self.tally.stopped,
            self.tally.sent,
            self.bounty
        )
    }
}

/// Resolves the raids of `away_secs` with the game closed. Baskets and pond
/// biomass don't grow offline, so all Zara can take is what was left out:
/// sell before you go and they only find the ponds.
pub fn offline_raids(
    away_secs: f32,
    stage: usize,
    defenses: Defenses,
    baskets: &mut [Vec<Fish>],
    biomass: &mut f32,
    rng: &mut impl Rng,
) -> OfflineReport {
    let stage = stage.min(4);
    let away = away_secs.clamp(0.0, OFFLINE_CAP_SECONDS);
    let raids = ((away - STAFF_FIRST_SECONDS).max(0.0) / STAFF_WAVE_GAP[stage]).ceil() as usize;
    let mut report = OfflineReport { raids, ..default() };
    for _ in 0..raids {
        for role in wave_roles(stage, *biomass >= 1.0, rng) {
            report.tally.sent += 1;
            if rng.gen::<f32>() < defenses.stop_chance(role, stage) {
                report.tally.stopped += 1;
                report.bounty += role.bounty() / 2;
                continue;
            }
            if role == StaffRole::Merchandiser && *biomass >= 1.0 {
                let tons = biomass.min(MERCH_POND_TONS * (1.0 + 0.25 * stage as f32));
                *biomass -= tons;
                report.tally.tons_lost += tons;
                continue;
            }
            let Some(basket) = baskets.iter_mut().filter(|b| !b.is_empty()).max_by_key(|b| b.iter().map(|f| f.value).sum::<u32>())
            else {
                continue;
            };
            for _ in 0..role.grabs() {
                let Some(i) = basket.iter().enumerate().max_by_key(|(_, f)| f.value).map(|(i, _)| i) else { break };
                let fish = basket.remove(i);
                report.tally.fish_lost += 1;
                report.tally.gold_lost += fish.value;
            }
        }
    }
    report
}

/// Leased land tiles on the outer ring, where staff walk in.
pub fn entry_tiles(grid: &TileGrid, lease: &LandLease) -> Vec<IVec2> {
    let (min, max) = lease.bounds();
    let mut out = Vec::new();
    for y in min.y..=max.y {
        for x in min.x..=max.x {
            let edge = x == min.x || x == max.x || y == min.y || y == max.y;
            if edge && matches!(grid.at(x as i32, y as i32), Some(TileType::InlandLand) | Some(TileType::CoastalLand)) {
                out.push(IVec2::new(x as i32, y as i32));
            }
        }
    }
    out
}

fn compass(entry: IVec2, lease: &LandLease) -> &'static str {
    let (min, max) = lease.bounds();
    if entry.x as u32 == min.x {
        "west"
    } else if entry.x as u32 == max.x {
        "east"
    } else if entry.y as u32 == min.y {
        "south"
    } else {
        "north"
    }
}

/// Builds an AzTech Guard Post on (x, y) with its guard.
pub(crate) fn spawn_guard_post(commands: &mut Commands, world_art: &WorldArt, x: usize, y: usize) {
    let pos = tile_world_pos(x, y);
    commands.spawn((
        SpriteBundle {
            texture: world_art.guard_post.clone(),
            sprite: Sprite { custom_size: Some(Vec2::splat(POST_DRAW)), ..default() },
            transform: Transform::from_xyz(pos.x, pos.y + POST_DRAW / 2.0 - TILE_SIZE * 0.45, 2.1),
            ..default()
        },
        Stable { x, y, site: Site::GuardPost },
    ));
    let at = pos + Vec2::new(TILE_SIZE * 0.3, -TILE_SIZE * 0.2);
    commands.spawn((
        SpriteBundle {
            texture: world_art.staff_frame(StaffLook::Guard, 0),
            sprite: Sprite { custom_size: Some(STAFF_DRAW), ..default() },
            transform: Transform::from_xyz(at.x, at.y + STAFF_DRAW.y / 2.0, 3.3),
            ..default()
        },
        Guard { post: at, pos: at, cooldown: 0.0, walk: 0.0 },
    ));
}

/// Sends a raid of Zara staff in on a timer that shortens every lore stage.
#[allow(clippy::too_many_arguments)]
pub fn staff_director_system(
    mut commands: Commands,
    mut director: ResMut<StaffDirector>,
    lore: Res<LoreEventDirector>,
    progress: Res<Progress>,
    mut world_seed: ResMut<WorldSeed>,
    (market, grid, lease, roads): (Res<ShrimpMarket>, Res<TileGrid>, Res<LandLease>, Res<Roads>),
    world_art: Res<WorldArt>,
    uncles_q: Query<(Entity, &Uncle)>,
    ponds_q: Query<(Entity, &ShrimpPond)>,
    market_q: Query<&MarketTile>,
    time: Res<Time>,
    mut news: EventWriter<NewswireEvent>,
) {
    let storm = lore.is(ActiveLoreEvent::ZaraWindMaxingStorm);
    director.next.tick(time.delta().mul_f32(if storm { RAID_STORM_SPEEDUP } else { 1.0 }));
    if !director.next.finished() {
        return;
    }
    let stage = progress.stage().min(4);
    let rich: Vec<(Entity, &Uncle)> = uncles_q.iter().filter(|(_, u)| !u.basket.fish.is_empty()).collect();
    let ponds: Vec<(Entity, &ShrimpPond)> = if market.biomass_tons >= 1.0 { ponds_q.iter().collect() } else { vec![] };
    let entries = entry_tiles(&grid, &lease);
    if (rich.is_empty() && ponds.is_empty()) || entries.is_empty() {
        // Nothing worth taking yet; look again soon.
        director.next = Timer::from_seconds(10.0, TimerMode::Once);
        return;
    }

    let pond_tiles: Vec<IVec2> = ponds_q.iter().map(|(_, p)| IVec2::new(p.x as i32, p.y as i32)).collect();
    let cost = walk_cost(&grid.0, &pond_tiles, &roads.0, &lease, market_q.get_single().ok().copied(), Mover::Walker);
    let rng = &mut world_seed.rng;
    let roles = wave_roles(stage, !ponds.is_empty(), rng);
    // The whole raid walks in from one side.
    let entry = entries[rng.gen_range(0..entries.len())];
    let mut sent = Vec::new();
    for (i, role) in roles.iter().copied().enumerate() {
        let to_pond = (role == StaffRole::Merchandiser || rich.is_empty()) && !ponds.is_empty();
        let (target, goal) = if to_pond {
            let (e, p) = ponds[rng.gen_range(0..ponds.len())];
            (e, IVec2::new(p.x as i32, p.y as i32))
        } else if role == StaffRole::RegionalDirector {
            // Directors go for the fattest basket.
            let (e, u) = rich.iter().max_by_key(|(_, u)| u.basket.fish.iter().map(|f| f.value).sum::<u32>()).unwrap();
            (*e, IVec2::new(u.x as i32, u.y as i32))
        } else {
            let (e, u) = rich[rng.gen_range(0..rich.len())];
            (e, IVec2::new(u.x as i32, u.y as i32))
        };
        let path = find_path(&cost, entry, &[goal]).unwrap_or_default();
        let hp = role.hp_at(stage);
        // Spread the group out a little along the edge.
        let jitter = Vec2::new(rng.gen_range(-12.0..12.0), (i as f32 - 1.0) * 10.0);
        let pos = tile_world_pos(entry.x as usize, entry.y as usize) + jitter;
        commands
            .spawn((
                ZaraStaff {
                    role,
                    hp,
                    max_hp: hp,
                    pos,
                    entry,
                    target,
                    path,
                    state: StaffState::Approaching,
                    loot: StaffLoot::Nothing,
                    walk: rng.gen_range(0.0..1.0),
                    flash: 0.0,
                },
                SpriteBundle {
                    texture: world_art.staff_frame(role.look(), 0),
                    sprite: Sprite { custom_size: Some(STAFF_DRAW), ..default() },
                    transform: Transform::from_xyz(pos.x, pos.y + STAFF_DRAW.y / 2.0, 3.4),
                    ..default()
                },
            ))
            .with_children(|c| {
                let y = STAFF_DRAW.y / 2.0 + 6.0;
                c.spawn(SpriteBundle {
                    sprite: Sprite { color: palette::BG.with_alpha(0.85), custom_size: Some(Vec2::new(BAR_W + 2.0, 5.0)), ..default() },
                    transform: Transform::from_xyz(0.0, y, 0.1),
                    ..default()
                });
                c.spawn((
                    SpriteBundle {
                        sprite: Sprite { color: palette::color(palette::RARITY[2]), custom_size: Some(Vec2::new(BAR_W, 3.0)), ..default() },
                        transform: Transform::from_xyz(0.0, y, 0.2),
                        ..default()
                    },
                    StaffBar,
                ));
            });
        sent.push(role);
    }

    let tally = director.tally.get_or_insert_with(RaidTally::default);
    tally.sent += sent.len();
    news.send(NewswireEvent { text: format!("ZARA RAID from the {}: {}", compass(entry, &lease), crew_label(&sent)), color: palette::ALERT });
    let gap = STAFF_WAVE_GAP[stage] * rng.gen_range(0.85..1.15);
    director.next = Timer::from_seconds(gap, TimerMode::Once);
}

/// "Floor Manager + 2 Stockroom Clerks".
pub fn crew_label(roles: &[StaffRole]) -> String {
    let order = [StaffRole::RegionalDirector, StaffRole::FloorManager, StaffRole::Merchandiser, StaffRole::Clerk];
    order
        .iter()
        .filter_map(|r| {
            let n = roles.iter().filter(|x| *x == r).count();
            match n {
                0 => None,
                1 => Some(r.name().to_string()),
                _ => Some(format!("{n} {}s", r.name())),
            }
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

/// Walks staff in, lets them rummage, and walks them home with the loot.
#[allow(clippy::too_many_arguments)]
pub fn staff_movement_system(
    mut commands: Commands,
    mut staff_q: Query<(Entity, &mut ZaraStaff)>,
    mut uncles_q: Query<(Entity, &mut Uncle)>,
    ponds_q: Query<(Entity, &ShrimpPond)>,
    (grid, lease, roads, market_q): (Res<TileGrid>, Res<LandLease>, Res<Roads>, Query<&MarketTile>),
    mut market: ResMut<ShrimpMarket>,
    progress: Res<Progress>,
    time: Res<Time>,
    mut news: EventWriter<NewswireEvent>,
    mut director: ResMut<StaffDirector>,
) {
    let dt = time.delta_seconds();
    // Floor Managers hurry everyone near them along.
    let managers: Vec<Vec2> =
        staff_q.iter().filter(|(_, s)| s.role == StaffRole::FloorManager).map(|(_, s)| s.pos).collect();
    let pond_tiles: Vec<IVec2> = ponds_q.iter().map(|(_, p)| IVec2::new(p.x as i32, p.y as i32)).collect();
    let cost = walk_cost(&grid.0, &pond_tiles, &roads.0, &lease, market_q.get_single().ok().copied(), Mover::Walker);

    for (entity, mut s) in staff_q.iter_mut() {
        s.flash = (s.flash - dt).max(0.0);
        let hurried = s.role != StaffRole::FloorManager
            && managers.iter().any(|m| m.distance(s.pos) <= MANAGER_AURA_TILES * TILE_SIZE);
        let mut step = s.role.speed() * dt * if hurried { MANAGER_HURRY } else { 1.0 };
        // Staff sneak up behind an uncle (the side away from the water).
        let target_pos = uncles_q
            .get(s.target)
            .map(|(_, u)| u.pos + Vec2::new(if u.faces_left { 0.6 } else { -0.6 } * TILE_SIZE, -TILE_SIZE * 0.1))
            .ok()
            .or_else(|| ponds_q.get(s.target).ok().map(|(_, p)| tile_world_pos(p.x, p.y)));

        match s.state.clone() {
            StaffState::Approaching => {
                // Nothing left to take (sold, gone): head home.
                let worth = match uncles_q.get(s.target) {
                    Ok((_, u)) => !u.basket.fish.is_empty(),
                    Err(_) => target_pos.is_some() && market.biomass_tons >= 1.0,
                };
                if !worth {
                    leave(&mut s, &cost, &grid);
                    continue;
                }
                let moved = follow_path(&mut s, step);
                if moved {
                    s.walk += dt * 6.0;
                    continue;
                }
                let goal = target_pos.unwrap();
                let mut pos = s.pos;
                if step_toward(&mut pos, goal, step) {
                    s.state = StaffState::Stealing(STAFF_STEAL_SECONDS);
                } else {
                    s.walk += dt * 6.0;
                }
                s.pos = pos;
            }
            StaffState::Stealing(left) => {
                let left = left - dt;
                if left > 0.0 {
                    s.state = StaffState::Stealing(left);
                    continue;
                }
                s.loot = if let Ok((e, mut uncle)) = uncles_q.get_mut(s.target) {
                    let mut taken = Vec::new();
                    for _ in 0..s.role.grabs() {
                        let best = uncle.basket.fish.iter().enumerate().max_by_key(|(_, f)| f.value).map(|(i, _)| i);
                        match best {
                            Some(i) => taken.push(uncle.basket.fish.remove(i)),
                            None => break,
                        }
                    }
                    if taken.is_empty() { StaffLoot::Nothing } else { StaffLoot::Fish { fish: taken, from: e } }
                } else if ponds_q.get(s.target).is_ok() {
                    let want = MERCH_POND_TONS * (1.0 + 0.25 * progress.stage() as f32);
                    let tons = market.biomass_tons.min(want);
                    market.biomass_tons -= tons;
                    if tons > 0.0 { StaffLoot::Tons(tons) } else { StaffLoot::Nothing }
                } else {
                    StaffLoot::Nothing
                };
                leave(&mut s, &cost, &grid);
            }
            StaffState::Leaving => {
                step *= 1.1;
                if follow_path(&mut s, step) {
                    s.walk += dt * 7.0;
                    continue;
                }
                let home = tile_world_pos(s.entry.x as usize, s.entry.y as usize);
                let mut pos = s.pos;
                let gone = step_toward(&mut pos, home, step);
                s.pos = pos;
                s.walk += dt * 7.0;
                if gone {
                    if let Some(t) = director.tally.as_mut() {
                        t.lose(&s.loot);
                    }
                    if s.loot.is_some() {
                        news.send(NewswireEvent {
                            text: format!("{} walked off with {}", s.role.name(), s.loot.label()),
                            color: palette::ALERT,
                        });
                        println!("🛍 A Zara {} got away with {}", s.role.name(), s.loot.label());
                    }
                    commands.entity(entity).despawn_recursive();
                }
            }
        }
    }
}

/// Plans the walk home from wherever they stand.
fn leave(s: &mut ZaraStaff, cost: &super::market::StepCost, grid: &TileGrid) {
    let from = world_to_tile(s.pos, grid).map(|t| t.as_ivec2()).unwrap_or(s.entry);
    s.path = find_path(cost, from, &[s.entry]).unwrap_or_default();
    s.state = StaffState::Leaving;
}

/// Walks toward the next path tile; true while there's path left.
fn follow_path(s: &mut ZaraStaff, step: f32) -> bool {
    let Some(&next) = s.path.first() else { return false };
    let goal = tile_world_pos(next.x as usize, next.y as usize);
    let mut pos = s.pos;
    if step_toward(&mut pos, goal, step) {
        s.path.remove(0);
    }
    s.pos = pos;
    true
}

/// Guards walk out to the nearest staff near their post and swing at them.
pub fn guard_system(
    mut guards_q: Query<&mut Guard>,
    staff_q: Query<(Entity, &ZaraStaff)>,
    time: Res<Time>,
    mut hits: EventWriter<StaffHitEvent>,
) {
    let dt = time.delta_seconds();
    let range = GUARD_RANGE_TILES * TILE_SIZE;
    for mut g in guards_q.iter_mut() {
        g.cooldown = (g.cooldown - dt).max(0.0);
        let post = g.post;
        let foe = staff_q
            .iter()
            .filter(|(_, s)| s.pos.distance(post) <= range)
            .min_by(|(_, a), (_, b)| a.pos.distance(g.pos).total_cmp(&b.pos.distance(g.pos)));
        let goal = foe.map(|(_, s)| s.pos).unwrap_or(post);
        let mut pos = g.pos;
        let near = pos.distance(goal) <= 16.0;
        if !near {
            step_toward(&mut pos, goal, GUARD_SPEED * dt);
            g.walk += dt * 7.0;
        }
        g.pos = pos;
        if let (Some((e, _)), true) = (foe, near) {
            if g.cooldown <= 0.0 {
                g.cooldown = GUARD_HIT_SECONDS;
                hits.send(StaffHitEvent { staff: e, damage: GUARD_DAMAGE });
            }
        }
    }
}

/// Khyrsos launchers fire slugs at staff in range; Skebob Interceptors snatch
/// loot back from staff walking it home.
#[allow(clippy::too_many_arguments)]
pub fn staff_defenses(
    mut commands: Commands,
    ui: Res<UiAssets>,
    mut launchers_q: Query<(&Stable, &mut Launcher)>,
    mut pads_q: Query<(&Stable, &mut Interceptor)>,
    mut staff_q: Query<(Entity, &mut ZaraStaff)>,
    mut uncles_q: Query<&mut Uncle>,
    mut market: ResMut<ShrimpMarket>,
    mut game_state: ResMut<GameState>,
    mut streaks: ResMut<Streaks>,
    time: Res<Time>,
    mut hits: EventWriter<StaffHitEvent>,
) {
    let dt = time.delta_seconds();
    for (site, mut l) in launchers_q.iter_mut() {
        l.zap = (l.zap - dt).max(0.0);
        if l.zap > 0.0 {
            continue;
        }
        let rail = tile_world_pos(site.x, site.y);
        let foe = staff_q
            .iter()
            .filter(|(_, s)| s.pos.distance(rail) <= KHYRSOS_RANGE_TILES * TILE_SIZE)
            .min_by(|(_, a), (_, b)| a.pos.distance(rail).total_cmp(&b.pos.distance(rail)));
        if let Some((e, s)) = foe {
            l.zap = LAUNCHER_ZAP_COOLDOWN;
            let at = s.pos + Vec2::Y * STAFF_DRAW.y * 0.5;
            streaks.0.push(Streak { from: rail + Vec2::Y * TILE_SIZE * 0.6, to: at, color: Color::srgb(1.0, 0.75, 0.3), left: 0.3 });
            hits.send(StaffHitEvent { staff: e, damage: LAUNCHER_ZAP_DAMAGE });
        }
    }
    for (pad, mut icpt) in pads_q.iter_mut() {
        if icpt.cooldown > 0.0 {
            continue;
        }
        let at = tile_world_pos(pad.x, pad.y);
        let Some((_, mut s)) = staff_q
            .iter_mut()
            .find(|(_, s)| s.state == StaffState::Leaving && s.loot.is_some() && s.pos.distance(at) <= INTERCEPTOR_RANGE_TILES * TILE_SIZE)
        else {
            continue;
        };
        icpt.cooldown = INTERCEPTOR_COOLDOWN;
        let loot = std::mem::replace(&mut s.loot, StaffLoot::Nothing);
        let paid = return_loot(loot, &mut uncles_q, &mut market);
        game_state.gold += paid;
        streaks.0.push(Streak { from: at, to: s.pos, color: Color::srgb(0.45, 0.95, 1.0), left: 0.5 });
        float(&mut commands, &ui, s.pos + Vec2::Y * STAFF_DRAW.y, "LOOT RECOVERED".into(), palette::color(palette::SHALLOW[2]));
    }
}

/// Puts loot back: fish into the basket they came from (or paid out if it's
/// full or gone), tons back into the ponds. Returns gold paid out.
fn return_loot(loot: StaffLoot, uncles_q: &mut Query<&mut Uncle>, market: &mut ShrimpMarket) -> u32 {
    match loot {
        StaffLoot::Nothing => 0,
        StaffLoot::Tons(t) => {
            market.biomass_tons += t;
            0
        }
        StaffLoot::Fish { fish, from } => {
            let mut paid = 0;
            let mut uncle = uncles_q.get_mut(from).ok();
            for f in fish {
                match uncle.as_mut() {
                    Some(u) if !u.basket.is_full() => u.basket.fish.push(f),
                    _ => paid += f.value,
                }
            }
            paid
        }
    }
}

fn float(commands: &mut Commands, ui: &UiAssets, at: Vec2, label: String, color: Color) {
    commands.spawn((
        Text2dBundle {
            text: Text::from_section(label, TextStyle { font: ui.display.clone(), font_size: 18.0, color }),
            transform: Transform::from_xyz(at.x, at.y + 8.0, 9.5),
            ..default()
        },
        FloatText(Timer::from_seconds(1.2, TimerMode::Once)),
    ));
}

/// Applies every hit. At zero HP an employee is fired: loot drops back and the
/// bounty is paid.
#[allow(clippy::too_many_arguments)]
pub fn apply_staff_hits(
    mut commands: Commands,
    ui: Res<UiAssets>,
    world_art: Res<WorldArt>,
    mut hits: EventReader<StaffHitEvent>,
    mut staff_q: Query<&mut ZaraStaff>,
    mut uncles_q: Query<&mut Uncle>,
    mut market: ResMut<ShrimpMarket>,
    mut game_state: ResMut<GameState>,
    mut news: EventWriter<NewswireEvent>,
    mut director: ResMut<StaffDirector>,
) {
    for ev in hits.read() {
        let Ok(mut s) = staff_q.get_mut(ev.staff) else { continue };
        if s.hp == 0 {
            continue;
        }
        s.hp = s.hp.saturating_sub(ev.damage);
        s.flash = 0.15;
        let at = s.pos + Vec2::Y * STAFF_DRAW.y * 0.55;
        commands.spawn((
            SpriteBundle {
                texture: world_art.hit_spark.clone(),
                sprite: Sprite { custom_size: Some(Vec2::splat(9.0 * PIXEL_SCALE)), ..default() },
                transform: Transform::from_xyz(at.x, at.y, 9.0),
                ..default()
            },
            HitSpark(0.18),
        ));
        if s.hp > 0 {
            continue;
        }
        if let Some(t) = director.tally.as_mut() {
            t.stopped += 1;
        }
        let loot = std::mem::replace(&mut s.loot, StaffLoot::Nothing);
        let label = loot.label();
        let had = loot.is_some();
        let reward = s.role.bounty() + return_loot(loot, &mut uncles_q, &mut market);
        game_state.gold += reward;
        float(&mut commands, &ui, at, format!("FIRED +{reward}g"), palette::GOLD);
        let text = if had {
            format!("{} fired · {label} recovered · +{reward}g", s.role.name())
        } else {
            format!("{} fired · +{reward}g", s.role.name())
        };
        println!("📋 {text}");
        news.send(NewswireEvent { text, color: palette::GOLD });
        commands.entity(ev.staff).despawn_recursive();
    }
}

/// Once the last employee of a raid is gone, posts the raid report.
pub fn raid_report_system(
    mut director: ResMut<StaffDirector>,
    staff_q: Query<(), With<ZaraStaff>>,
    mut news: EventWriter<NewswireEvent>,
) {
    if director.tally.is_none() || !staff_q.is_empty() {
        return;
    }
    let tally = director.tally.take().unwrap();
    let clean = tally.fish_lost == 0 && tally.tons_lost < 0.05;
    println!("📋 {}", tally.report());
    news.send(NewswireEvent { text: tally.report(), color: if clean { palette::GOOD } else { palette::ALERT } });
}

/// Walk frames, facing, hit flash, health bars and guard poses.
#[allow(clippy::type_complexity)]
pub fn staff_visuals(
    world_art: Res<WorldArt>,
    mut staff_q: Query<(&ZaraStaff, &mut Transform, &mut Sprite, &mut Handle<Image>, &Children), Without<Guard>>,
    mut bars_q: Query<(&mut Sprite, &mut Transform), (With<StaffBar>, Without<ZaraStaff>, Without<Guard>)>,
    mut guards_q: Query<(&Guard, &mut Transform, &Sprite, &mut Handle<Image>), Without<ZaraStaff>>,
    mut sparks_q: Query<(Entity, &mut HitSpark, &mut Sprite), (Without<ZaraStaff>, Without<Guard>, Without<StaffBar>)>,
    mut commands: Commands,
    time: Res<Time>,
) {
    let t = time.elapsed_seconds();
    for (s, mut tf, mut sprite, mut tex, children) in staff_q.iter_mut() {
        let walking = !matches!(s.state, StaffState::Stealing(_));
        let frame = if walking { (s.walk as usize) % 2 } else { 0 };
        let want = world_art.staff_frame(s.role.look(), frame);
        if *tex != want {
            *tex = want;
        }
        let shake = if matches!(s.state, StaffState::Stealing(_)) { (t * 40.0).sin() * 1.5 } else { 0.0 };
        tf.translation.x = s.pos.x + shake;
        tf.translation.y = s.pos.y + STAFF_DRAW.y / 2.0 + if walking && frame == 1 { 2.0 } else { 0.0 };
        // Draw lower staff in front.
        tf.translation.z = 5.6 - s.pos.y * 0.0001;
        let goal = match (&s.state, s.path.first()) {
            (_, Some(n)) => tile_world_pos(n.x as usize, n.y as usize).x,
            (StaffState::Leaving, None) => tile_world_pos(s.entry.x as usize, s.entry.y as usize).x,
            _ => s.pos.x,
        };
        if (goal - s.pos.x).abs() > 1.0 {
            sprite.flip_x = goal < s.pos.x;
        }
        sprite.color = if s.flash > 0.0 { Color::srgb(3.0, 3.0, 3.0) } else { Color::WHITE };
        for &c in children.iter() {
            if let Ok((mut bar, mut btf)) = bars_q.get_mut(c) {
                let frac = s.hp as f32 / s.max_hp.max(1) as f32;
                bar.custom_size = Some(Vec2::new(BAR_W * frac, 3.0));
                btf.translation.x = -BAR_W * (1.0 - frac) / 2.0;
                // Loot carriers' bars go ember so you know who to chase.
                bar.color = if s.loot.is_some() { palette::ALERT } else { palette::color(palette::RARITY[2]) };
            }
        }
    }
    for (g, mut tf, sprite, mut tex) in guards_q.iter_mut() {
        let moving = g.pos.distance(g.post) > 2.0;
        let frame = if moving { (g.walk as usize) % 2 } else { 0 };
        let want = world_art.staff_frame(StaffLook::Guard, frame);
        if *tex != want {
            *tex = want;
        }
        let lunge = if g.cooldown > GUARD_HIT_SECONDS - 0.12 { 3.0 } else { 0.0 };
        tf.translation.x = g.pos.x + if sprite.flip_x { -lunge } else { lunge };
        tf.translation.y = g.pos.y + STAFF_DRAW.y / 2.0 + if frame == 1 { 2.0 } else { 0.0 };
        tf.translation.z = 5.5 - g.pos.y * 0.0001;
    }
    let dt = time.delta_seconds();
    for (e, mut spark, mut sprite) in sparks_q.iter_mut() {
        spark.0 -= dt;
        sprite.color = Color::WHITE.with_alpha((spark.0 / 0.18).clamp(0.0, 1.0));
        if spark.0 <= 0.0 {
            commands.entity(e).despawn_recursive();
        }
    }
}

/// Guards face whoever they're walking toward.
pub fn guard_facing(mut guards_q: Query<(&Guard, &mut Sprite)>, staff_q: Query<&ZaraStaff>) {
    for (g, mut sprite) in guards_q.iter_mut() {
        let foe = staff_q
            .iter()
            .filter(|s| s.pos.distance(g.post) <= GUARD_RANGE_TILES * TILE_SIZE)
            .min_by(|a, b| a.pos.distance(g.pos).total_cmp(&b.pos.distance(g.pos)));
        let goal = foe.map(|s| s.pos).unwrap_or(g.post);
        if (goal.x - g.pos.x).abs() > 2.0 {
            sprite.flip_x = goal.x < g.pos.x;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    #[test]
    fn raids_grow_and_new_roles_unlock_with_the_stages() {
        let mut rng = ChaCha8Rng::seed_from_u64(3);
        let first = wave_roles(0, true, &mut rng);
        assert_eq!(first, vec![StaffRole::Clerk]);
        for _ in 0..50 {
            assert!(wave_roles(1, true, &mut rng).iter().all(|r| matches!(r, StaffRole::Clerk | StaffRole::Merchandiser)));
            // No ponds, no merchandisers.
            assert!(wave_roles(1, false, &mut rng).iter().all(|r| *r == StaffRole::Clerk));
        }
        let corp = wave_roles(2, false, &mut rng);
        assert_eq!(corp.len(), 3);
        assert_eq!(corp[0], StaffRole::FloorManager);
        let late = wave_roles(4, true, &mut rng);
        assert_eq!(late.len(), 5);
        assert_eq!(&late[..2], &[StaffRole::RegionalDirector, StaffRole::FloorManager]);
        for s in 0..4 {
            assert!(STAFF_WAVE_GAP[s + 1] < STAFF_WAVE_GAP[s]);
        }
    }

    #[test]
    fn staff_get_tougher_every_stage() {
        assert_eq!(StaffRole::Clerk.hp_at(0), 2);
        assert_eq!(StaffRole::Clerk.hp_at(4), 5);
        assert_eq!(StaffRole::RegionalDirector.hp_at(3), 29);
        for r in [StaffRole::Clerk, StaffRole::Merchandiser, StaffRole::FloorManager, StaffRole::RegionalDirector] {
            assert!(r.hp_at(4) > r.hp_at(0));
        }
    }

    fn fish(value: u32) -> Fish {
        let catalog = crate::data_loader::PartCatalog::embedded();
        let mut rng = ChaCha8Rng::seed_from_u64(value as u64);
        let mut f = super::super::roll_modular_fish(&mut rng, &catalog, 0.0, crate::components::UncleType::Mongolian);
        f.value = value;
        f
    }

    #[test]
    fn offline_raids_take_only_what_was_left_out() {
        let mut rng = ChaCha8Rng::seed_from_u64(9);
        // Sold up and no ponds: nothing to lose, however long you're gone.
        let mut empty: Vec<Vec<Fish>> = vec![vec![]];
        let mut tons = 0.0;
        let r = offline_raids(8.0 * 3600.0, 2, Defenses::default(), &mut empty, &mut tons, &mut rng);
        assert!(r.raids > 0);
        assert_eq!((r.tally.fish_lost, r.tally.gold_lost), (0, 0));
        // A short break is inside the grace period.
        let mut baskets = vec![vec![fish(10), fish(90)]];
        let r = offline_raids(60.0, 0, Defenses::default(), &mut baskets, &mut tons, &mut rng);
        assert_eq!(r.raids, 0);
        assert_eq!(baskets[0].len(), 2);
        // Undefended: the best fish goes first.
        let r = offline_raids(STAFF_FIRST_SECONDS + 1.0, 0, Defenses::default(), &mut baskets, &mut tons, &mut rng);
        assert_eq!(r.raids, 1);
        assert_eq!(r.tally.gold_lost, 90);
        assert_eq!(baskets[0].len(), 1);
    }

    #[test]
    fn defenses_stop_more_staff_offline() {
        let strong = Defenses { guards: 3, launchers: 2, interceptors: 1 };
        assert_eq!(Defenses::default().stop_chance(StaffRole::Clerk, 0), 0.0);
        assert!(strong.stop_chance(StaffRole::Clerk, 0) > 0.8);
        assert!(strong.stop_chance(StaffRole::RegionalDirector, 4) < strong.stop_chance(StaffRole::Clerk, 4));
        let run = |d: Defenses| {
            let mut rng = ChaCha8Rng::seed_from_u64(4);
            let mut baskets: Vec<Vec<Fish>> = (0..3).map(|_| (0..5).map(|i| fish(10 + i)).collect()).collect();
            let mut tons = 100.0;
            offline_raids(STAFF_FIRST_SECONDS + 100.0, 3, d, &mut baskets, &mut tons, &mut rng)
        };
        let (none, some) = (run(Defenses::default()), run(strong));
        assert_eq!(none.tally.stopped, 0);
        assert!(some.tally.stopped * 2 >= some.tally.sent, "{some:?}");
        assert!(some.tally.gold_lost < none.tally.gold_lost);
        assert!(some.bounty > 0);
        assert!(some.summary().starts_with("WHILE YOU WERE AWAY"));
    }

    #[test]
    fn raid_report_reads_naturally() {
        let mut t = RaidTally { sent: 4, stopped: 3, ..default() };
        assert_eq!(t.report(), "RAID OVER · defenses stopped 3/4 · Zara took nothing");
        t.lose(&StaffLoot::Fish { fish: vec![fish(100), fish(40)], from: Entity::PLACEHOLDER });
        assert_eq!(t.report(), "RAID OVER · defenses stopped 3/4 · Zara took 2 fish (140g)");
    }

    #[test]
    fn crew_labels_read_naturally() {
        let roles = [StaffRole::Clerk, StaffRole::FloorManager, StaffRole::Clerk];
        assert_eq!(crew_label(&roles), "Floor Manager + 2 Stockroom Clerks");
        assert_eq!(StaffLoot::Tons(12.5).label(), "12.5t of shrimp");
    }

    #[test]
    fn staff_enter_on_the_lease_edge_over_land() {
        let mut tiles = vec![vec![TileType::InlandLand; TILE_WIDTH]; TILE_HEIGHT];
        for row in tiles.iter_mut() {
            row[0] = TileType::Water;
        }
        let grid = TileGrid(tiles);
        let lease = LandLease { level: 0 };
        let (min, max) = lease.bounds();
        let entries = entry_tiles(&grid, &lease);
        assert!(!entries.is_empty());
        for e in entries {
            let edge = e.x as u32 == min.x || e.x as u32 == max.x || e.y as u32 == min.y || e.y as u32 == max.y;
            assert!(edge);
            assert_ne!(grid.at(e.x, e.y), Some(TileType::Water));
        }
    }
}
