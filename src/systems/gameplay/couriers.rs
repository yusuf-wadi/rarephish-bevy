//! Couriers. Tier 2: 5G Horses. A stable on the steppe keeps one horse. When a
//! haul is sent and a horse is free, the uncle stays fishing: the horse rides
//! out on land (faster on Steppe Roads), collects the basket, sells it at the
//! market and rides home. Tier 3: Skebob Air-Fryer drones fly from a drone pad
//! in straight lines over water and ponds; they're slowed in a Zara storm.
//! Drones get the job first. Fish keep getting restless in transit.

use bevy::prelude::*;
use crate::art::{palette, UiAssets, WorldArt};
use crate::components::{haul_multiplier, Fish, FloatText, MarketTile, ShrimpPond, Uncle, UncleState};
use crate::constants::*;
use crate::events::{CashOutEvent, FishEscapedEvent, HaulDispatchedEvent};
use crate::resources::{ActiveLoreEvent, GameState, LandLease, LoreEventDirector, MarketDemand, Roads, TileGrid, WindField, WorldSeed};
use crate::systems::tilemap::{tile_world_pos, world_to_tile};
use super::escape::roll_escapes;
use super::market::{find_path, on_road, sale_value, walk_cost, Mover};

/// A one-tile building on the steppe: a 5G Horse stable or a Skebob drone pad
/// (each with its courier), Kerimov's HQ, or a Khyrsos rail-launcher.
#[derive(Component, Clone, Copy, Debug)]
pub struct Stable {
    pub x: usize,
    pub y: usize,
    pub site: Site,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    Stable,
    DronePad,
    KerimovHq,
    Launcher,
    /// AzTech Guard Post: one guard who fights Zara staff nearby.
    GuardPost,
}

impl Site {
    pub fn cost(self) -> u32 {
        match self {
            Site::Stable => HORSE_STABLE_COST,
            Site::DronePad => DRONE_PAD_COST,
            Site::KerimovHq => KERIMOV_COST,
            Site::Launcher => KHYRSOS_COST,
            Site::GuardPost => GUARD_POST_COST,
        }
    }

    /// Needs the Azerbaijan Tech stage.
    pub fn late_game(self) -> bool {
        matches!(self, Site::KerimovHq | Site::Launcher)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CourierKind {
    Horse,
    Drone,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CourierState {
    Idle,
    /// Riding out to collect this uncle's basket.
    ToPickup(Entity),
    ToMarket,
    Returning,
}

/// A 5G Horse or a Skebob drone.
#[derive(Component, Debug)]
pub struct Courier {
    pub kind: CourierKind,
    pub stable: IVec2,
    pub pos: Vec2,
    pub path: Vec<IVec2>,
    pub state: CourierState,
    pub cargo: Vec<Fish>,
}

/// "3" over a horse carrying three fish.
#[derive(Component)]
pub struct CargoBadge;

/// A paved Steppe Road tile's sprite.
#[derive(Component)]
pub struct RoadTile(pub IVec2);

const HORSE_DRAW: Vec2 = Vec2::new(24.0 * PIXEL_SCALE * 0.8, 19.0 * PIXEL_SCALE * 0.8);
const DRONE_DRAW: Vec2 = Vec2::new(22.0 * PIXEL_SCALE * 0.8, 14.0 * PIXEL_SCALE * 0.8);
/// Drones fly this high above the ground (and their shadow).
const DRONE_ALTITUDE: f32 = 18.0;

/// Builds a stable with its horse, or a drone pad with its drone, at (x, y).
pub(crate) fn spawn_stable(commands: &mut Commands, world_art: &WorldArt, ui: &UiAssets, x: usize, y: usize, kind: CourierKind) -> Entity {
    let pos = tile_world_pos(x, y);
    let drone = kind == CourierKind::Drone;
    let (home_art, art, draw) = if drone {
        (world_art.drone_pad.clone(), world_art.drone.clone(), DRONE_DRAW)
    } else {
        (world_art.stable.clone(), world_art.horse.clone(), HORSE_DRAW)
    };
    let home = commands.spawn((
        SpriteBundle {
            texture: home_art,
            sprite: Sprite { custom_size: Some(Vec2::splat(TILE_SIZE)), ..default() },
            transform: Transform::from_xyz(pos.x, pos.y, 1.0),
            ..default()
        },
        Stable { x, y, site: if drone { Site::DronePad } else { Site::Stable } },
    )).id();
    commands
        .spawn((
            SpriteBundle {
                texture: art,
                sprite: Sprite { custom_size: Some(draw), ..default() },
                // Drones fly over everything; horses ride among the uncles.
                transform: Transform::from_xyz(pos.x, pos.y + 6.0, if drone { 3.6 } else { 2.4 }),
                visibility: Visibility::Hidden,
                ..default()
            },
            Courier { kind, stable: IVec2::new(x as i32, y as i32), pos, path: vec![], state: CourierState::Idle, cargo: vec![] },
        ))
        .with_children(|h| {
            h.spawn((
                Text2dBundle {
                    text: Text::from_section("", TextStyle { font: ui.display.clone(), font_size: 15.0, color: palette::GOLD }),
                    transform: Transform::from_xyz(0.0, draw.y / 2.0 + 8.0, 0.1),
                    ..default()
                },
                CargoBadge,
            ));
        });
    home
}

/// The drop-off a drone flies to: the nearest one as the crow flies.
pub fn nearest_drop_off(market: &MarketTile, from: Vec2) -> IVec2 {
    market
        .drop_offs()
        .into_iter()
        .min_by(|a, b| {
            let da = tile_world_pos(a.x as usize, a.y as usize).distance_squared(from);
            let db = tile_world_pos(b.x as usize, b.y as usize).distance_squared(from);
            da.total_cmp(&db)
        })
        .unwrap_or(IVec2::new(market.x as i32, market.y as i32))
}

/// Travel time in seconds for a horse along `path`, or a drone straight to its end.
pub fn trip_seconds(kind: CourierKind, from: Vec2, path: &[IVec2]) -> f32 {
    match kind {
        CourierKind::Drone => {
            let end = path.last().map_or(from, |t| tile_world_pos(t.x as usize, t.y as usize));
            end.distance(from) / (DRONE_SPEED_TILES * TILE_SIZE)
        }
        CourierKind::Horse => path.len() as f32 / HORSE_SPEED_TILES,
    }
}

/// Paves a road tile (sprite + pathing).
pub(crate) fn spawn_road(commands: &mut Commands, world_art: &WorldArt, roads: &mut Roads, at: IVec2) {
    if !roads.0.insert(at) {
        return;
    }
    let pos = tile_world_pos(at.x as usize, at.y as usize);
    commands.spawn((
        SpriteBundle {
            texture: world_art.road.clone(),
            sprite: Sprite { custom_size: Some(Vec2::splat(TILE_SIZE)), ..default() },
            transform: Transform::from_xyz(pos.x, pos.y, 0.4),
            ..default()
        },
        RoadTile(at),
    ));
}

/// When a haul is sent and a courier is free, it takes the job and the uncle
/// keeps fishing. A free drone always can (it flies); a horse needs a land
/// route to both the uncle and the market. Whoever gets there first goes.
/// Sprints stay on foot: the uncle is already running.
#[allow(clippy::too_many_arguments)]
pub fn assign_couriers(
    mut dispatched: EventReader<HaulDispatchedEvent>,
    mut uncles_q: Query<&mut Uncle>,
    mut couriers_q: Query<&mut Courier>,
    market_q: Query<&MarketTile>,
    ponds_q: Query<&ShrimpPond>,
    grid: Res<TileGrid>,
    roads: Res<Roads>,
    lease: Res<LandLease>,
) {
    let Ok(&market) = market_q.get_single() else {
        dispatched.clear();
        return;
    };
    let ponds: Vec<IVec2> = ponds_q.iter().map(|p| IVec2::new(p.x as i32, p.y as i32)).collect();
    let cost = walk_cost(&grid.0, &ponds, &roads.0, &lease, Some(market), Mover::Horse);
    for ev in dispatched.read() {
        let Ok(mut uncle) = uncles_q.get_mut(ev.uncle) else { continue };
        if uncle.state != UncleState::ToMarket || uncle.sprinting {
            continue;
        }
        let home = IVec2::new(uncle.x as i32, uncle.y as i32);
        let horse_ok = cost(home).is_some() && find_path(&cost, home, &market.drop_offs()).is_some();
        // Fastest idle courier that can get to the uncle.
        let best = couriers_q
            .iter_mut()
            .filter(|c| c.state == CourierState::Idle)
            .filter_map(|c| {
                let path = match c.kind {
                    CourierKind::Drone => Some(vec![home]),
                    CourierKind::Horse if horse_ok => find_path(&cost, c.stable, &[home]),
                    CourierKind::Horse => None,
                }?;
                let secs = trip_seconds(c.kind, c.pos, &path);
                Some((c, path, secs))
            })
            .min_by(|a, b| a.2.total_cmp(&b.2));
        let Some((mut courier, path, _)) = best else { continue };
        courier.path = path;
        courier.state = CourierState::ToPickup(ev.uncle);
        // The uncle stays put and keeps fishing.
        uncle.state = UncleState::Fishing;
        uncle.path.clear();
        uncle.pos = uncle.home_pos();
        uncle.awaiting_courier = true;
    }
}

/// Rides horses along their paths, handles pickup, sale and return, and rolls
/// escapes for fish in the saddle.
#[allow(clippy::too_many_arguments)]
pub fn courier_system(
    mut commands: Commands,
    ui: Res<UiAssets>,
    mut couriers_q: Query<(Entity, &mut Courier)>,
    mut uncles_q: Query<&mut Uncle>,
    market_q: Query<&MarketTile>,
    ponds_q: Query<&ShrimpPond>,
    (grid, roads, lease, director): (Res<TileGrid>, Res<Roads>, Res<LandLease>, Res<LoreEventDirector>),
    (demand, wind, progress): (Res<MarketDemand>, Res<WindField>, Res<crate::resources::Progress>),
    mut game_state: ResMut<GameState>,
    mut world_seed: ResMut<WorldSeed>,
    time: Res<Time>,
    mut cash_outs: EventWriter<CashOutEvent>,
    mut escaped: EventWriter<FishEscapedEvent>,
) {
    let market = market_q.get_single().ok().copied();
    let ponds: Vec<IVec2> = ponds_q.iter().map(|p| IVec2::new(p.x as i32, p.y as i32)).collect();
    let dt = time.delta_seconds();
    for (entity, mut c) in couriers_q.iter_mut() {
        // Cargo gets restless too.
        let mut cargo = std::mem::take(&mut c.cargo);
        let calm = {
            let anchors: f32 = cargo.iter().map(|f| f.anchor()).sum();
            (1.0 - anchors).max(1.0 - MAX_ANCHOR_CALM)
        };
        let gale = if wind.gusts(c.pos) { TURBINE_ESCAPE_MULT } else { 1.0 };
        for fish in roll_escapes(&mut cargo, &mut world_seed.rng, director.escape_mult() * calm * gale, false, 1.0, dt) {
            escaped.send(FishEscapedEvent { uncle: entity, fish });
        }
        c.cargo = cargo;

        if c.state == CourierState::Idle {
            continue;
        }
        // Ride or fly.
        let drone = c.kind == CourierKind::Drone;
        let storm = director.is(ActiveLoreEvent::ZaraWindMaxingStorm);
        let mut budget = dt;
        while budget > 0.0 {
            let Some(&next) = c.path.first() else { break };
            let goal = tile_world_pos(next.x as usize, next.y as usize);
            let v = if drone {
                DRONE_SPEED_TILES * TILE_SIZE * if storm { DRONE_STORM_MULT } else { 1.0 }
            } else {
                let paved = on_road(&grid, &roads, c.pos) && on_road(&grid, &roads, goal);
                HORSE_SPEED_TILES * TILE_SIZE * if paved { ROAD_HORSE_SPEED_MULT } else { 1.0 } * wind.slow(c.pos)
            };
            let to_go = goal - c.pos;
            if to_go.length() <= v * budget {
                budget -= to_go.length() / v;
                c.pos = goal;
                c.path.remove(0);
            } else {
                c.pos += to_go.normalize() * v * budget;
                budget = 0.0;
            }
        }
        if !c.path.is_empty() {
            continue;
        }
        let here = world_to_tile(c.pos, &grid).map_or(c.stable, |t| t.as_ivec2());
        let cost = walk_cost(&grid.0, &ponds, &roads.0, &lease, market, Mover::Horse);
        let stable = c.stable;
        let home_path = |from: IVec2| if drone { vec![stable] } else { find_path(&cost, from, &[stable]).unwrap_or_default() };
        match c.state {
            CourierState::ToPickup(uncle_e) => {
                let fish = uncles_q.get_mut(uncle_e).ok().map(|mut u| {
                    u.awaiting_courier = false;
                    u.basket.cash_out()
                });
                let to_market = market.and_then(|m| {
                    if drone { Some(vec![nearest_drop_off(&m, c.pos)]) } else { find_path(&cost, here, &m.drop_offs()) }
                });
                match (fish, to_market) {
                    (Some(fish), Some(path)) if !fish.is_empty() => {
                        c.cargo = fish;
                        c.path = path;
                        c.state = CourierState::ToMarket;
                    }
                    (Some(fish), _) => {
                        // Nothing to carry, or no way there: hand the fish back and go home.
                        if let Ok(mut u) = uncles_q.get_mut(uncle_e) {
                            u.basket.fish = fish;
                        }
                        c.path = home_path(here);
                        c.state = CourierState::Returning;
                    }
                    (None, _) => {
                        c.path = home_path(here);
                        c.state = CourierState::Returning;
                    }
                }
            }
            CourierState::ToMarket => {
                let (haul, _) = haul_multiplier(&c.cargo);
                let base: u32 = c.cargo.iter().map(|f| f.value).sum();
                let fish_count = c.cargo.len() as u32;
                c.cargo.clear();
                if fish_count > 0 {
                    let gold = sale_value(base, haul, game_state.multiplier * progress.relic_mult(), director.cash_out_mult() * demand.value());
                    game_state.gold += gold;
                    game_state.fish_count += fish_count;
                    game_state.multiplier = (game_state.multiplier + MULTIPLIER_INCREMENT).min(MAX_MULTIPLIER);
                    cash_outs.send(CashOutEvent { fish_count, gold_earned: gold });
                    commands.spawn((
                        Text2dBundle {
                            text: Text::from_section(
                                format!("+{gold}g  {} x{haul:.2}", if drone { "SKEBOB" } else { "5G" }),
                                TextStyle { font: ui.display.clone(), font_size: 20.0, color: palette::GOLD },
                            ),
                            transform: Transform::from_xyz(c.pos.x, c.pos.y + TILE_SIZE, 9.5),
                            ..default()
                        },
                        FloatText(Timer::from_seconds(1.6, TimerMode::Once)),
                    ));
                }
                c.path = home_path(here);
                c.state = CourierState::Returning;
            }
            CourierState::Returning => {
                c.state = CourierState::Idle;
                c.pos = tile_world_pos(c.stable.x as usize, c.stable.y as usize);
            }
            CourierState::Idle => {}
        }
    }
}

/// Horse sprites: hidden in the stable, galloping (bob, facing) on the road.
/// Drones hover with a rotor shimmer.
pub fn courier_visuals(
    mut q: Query<(&Courier, &mut Transform, &mut Sprite, &mut Visibility, &Children)>,
    mut badges: Query<&mut Text, With<CargoBadge>>,
    time: Res<Time>,
) {
    let t = time.elapsed_seconds();
    for (c, mut tf, mut sprite, mut vis, children) in q.iter_mut() {
        let out = c.state != CourierState::Idle;
        *vis = if out { Visibility::Visible } else { Visibility::Hidden };
        let dx = c.pos.x - tf.translation.x;
        if dx.abs() > 0.01 {
            // The art faces right.
            sprite.flip_x = dx < 0.0;
        }
        let drone = c.kind == CourierKind::Drone;
        let bob = match (out, drone) {
            (false, _) => 0.0,
            (true, false) => (t * 18.0).sin().abs() * 3.0,
            (true, true) => DRONE_ALTITUDE + (t * 4.0).sin() * 3.0,
        };
        if drone && out {
            // Rotor shimmer.
            sprite.flip_x = (t * 20.0) as i32 % 2 == 0;
        }
        tf.translation.x = c.pos.x;
        tf.translation.y = c.pos.y + 6.0 + bob;
        let thrash = c.cargo.iter().any(|f| f.thrash.is_some()) && (t * 10.0) as i32 % 2 == 0;
        sprite.color = if thrash { Color::srgb(1.0, 0.45, 0.4) } else { Color::WHITE };
        for &ch in children.iter() {
            if let Ok(mut text) = badges.get_mut(ch) {
                text.sections[0].value = if c.cargo.is_empty() { String::new() } else { c.cargo.len().to_string() };
            }
        }
    }
}

/// Road painting: with Road chosen (6), hold the left button and sweep over
/// leased land to pave it, ROAD_COST a tile.
#[allow(clippy::too_many_arguments)]
pub fn paint_roads(
    mut commands: Commands,
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<crate::resources::Pointer>,
    menu: Res<crate::resources::TileMenu>,
    selected: Res<crate::resources::SelectedBuild>,
    world_art: Res<WorldArt>,
    (grid, lease): (Res<TileGrid>, Res<LandLease>),
    mut roads: ResMut<Roads>,
    mut game_state: ResMut<GameState>,
    blockers: (Query<&ShrimpPond>, Query<&MarketTile>, Query<&Stable>),
) {
    if selected.0 != crate::resources::BuildSelection::Road || !mouse.pressed(MouseButton::Left) {
        return;
    }
    if pointer.over_ui || menu.tile.is_some() {
        return;
    }
    let Some(tile) = pointer.tile else { return };
    let at = tile.as_ivec2();
    if can_pave(&grid, &lease, &roads, &blockers, at) && game_state.gold >= ROAD_COST {
        game_state.gold -= ROAD_COST;
        spawn_road(&mut commands, &world_art, &mut roads, at);
    }
}

/// Land, leased, not already paved, and nothing built on it.
pub(crate) fn can_pave(
    grid: &TileGrid,
    lease: &LandLease,
    roads: &Roads,
    (ponds, market, stables): &(Query<&ShrimpPond>, Query<&MarketTile>, Query<&Stable>),
    at: IVec2,
) -> bool {
    let (x, y) = (at.x as usize, at.y as usize);
    let land = matches!(
        grid.at(at.x, at.y),
        Some(crate::components::TileType::CoastalLand | crate::components::TileType::InlandLand)
    );
    land && lease.contains(x, y)
        && !roads.0.contains(&at)
        && !ponds.iter().any(|p| p.x == x && p.y == y)
        && !market.iter().any(|m| m.covers(x, y))
        && !stables.iter().any(|s| s.x == x && s.y == y)
}
