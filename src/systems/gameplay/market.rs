//! The Rare Fish Market: a 2x2 hall on the steppe, A* paths to its 12 drop-off
//! tiles, and the walk there and back. Fish keep getting restless on the way,
//! so a far market costs fish as well as time.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use bevy::prelude::*;
use crate::components::{haul_multiplier, MarketTile, RodOverlay, ShrimpPond, TileType, Uncle, UncleMood, UncleState};
use crate::constants::*;
use crate::art::{palette, UiAssets, WorldArt};
use crate::components::FloatText;
use crate::events::CashOutEvent;
use super::placement::UNCLE_DRAW_LIFT;
use crate::resources::{GameState, LandLease, LoreEventDirector, Roads, TileGrid};
use crate::systems::tilemap::{tile_world_pos, world_to_tile};

/// Places the hall whenever a map is rolled (start, New World, load).
pub fn sync_market_stall(
    mut commands: Commands,
    grid: Res<TileGrid>,
    lease: Res<LandLease>,
    mut site: ResMut<crate::resources::MarketSite>,
    old: Query<Entity, With<MarketTile>>,
    world_art: Res<WorldArt>,
) {
    if !grid.is_changed() || grid.0.is_empty() {
        return;
    }
    for e in old.iter() {
        commands.entity(e).despawn_recursive();
    }
    let at = site
        .0
        .take()
        .filter(|&p| market_fits(&grid.0, &lease, p, TileType::InlandLand) || market_fits(&grid.0, &lease, p, TileType::CoastalLand))
        .unwrap_or_else(|| {
            let home = IVec2::new(MARKET_AT.0 as i32, MARKET_AT.1 as i32);
            if market_fits(&grid.0, &lease, home, TileType::InlandLand) { home } else { choose_market_site(&grid.0, &lease) }
        });
    spawn_market(&mut commands, &world_art, MarketTile { x: at.x as usize, y: at.y as usize });
}

pub(crate) fn spawn_market(commands: &mut Commands, world_art: &WorldArt, market: MarketTile) {
    let c = market.center();
    commands.spawn((
        SpriteBundle {
            texture: world_art.market.clone(),
            sprite: Sprite { custom_size: Some(Vec2::splat(TILE_SIZE * 2.0)), ..default() },
            transform: Transform::from_xyz(c.x, c.y, 1.0),
            ..default()
        },
        market,
    ));
}

/// True if a 2x2 hall with lower-left (x, y) fits on leased steppe.
pub fn market_fits(tiles: &[Vec<TileType>], lease: &LandLease, at: IVec2, want: TileType) -> bool {
    (0..2).all(|dy| {
        (0..2).all(|dx| {
            let (x, y) = (at.x + dx, at.y + dy);
            x >= 0
                && y >= 0
                && lease.contains(x as usize, y as usize)
                && tiles.get(y as usize).and_then(|r| r.get(x as usize)) == Some(&want)
        })
    })
}

/// The 2x2 of steppe nearest the middle of the leased land, or failing that any
/// 2x2 of land: somewhere every uncle can reach without too long a wade.
pub fn choose_market_site(tiles: &[Vec<TileType>], lease: &LandLease) -> IVec2 {
    let (min, max) = lease.bounds();
    let center = (min.as_vec2() + max.as_vec2()) / 2.0 - Vec2::splat(0.5);
    let sites = |want: TileType| {
        (min.y as i32..max.y as i32)
            .flat_map(move |y| (min.x as i32..max.x as i32).map(move |x| IVec2::new(x, y)))
            .filter(move |&p| market_fits(tiles, lease, p, want))
            .min_by(|a, b| a.as_vec2().distance_squared(center).total_cmp(&b.as_vec2().distance_squared(center)))
    };
    sites(TileType::InlandLand)
        .or_else(|| sites(TileType::CoastalLand))
        .unwrap_or(center.round().as_ivec2())
}

/// What a step onto a tile costs: roads ROAD_PATH_COST, land LAND_PATH_COST,
/// wading WADE_PATH_COST, ponds POND_PATH_COST. None for tiles that can't be
/// walked on.
pub type StepCost<'a> = dyn Fn(IVec2) -> Option<u32> + 'a;

/// Who is moving: uncles wade if they must; horses keep to land.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mover {
    Walker,
    Horse,
}

/// Step costs over leased land and water, never through the hall itself.
pub fn walk_cost<'a>(
    tiles: &'a [Vec<TileType>],
    ponds: &'a [IVec2],
    roads: &'a std::collections::HashSet<IVec2>,
    lease: &'a LandLease,
    market: Option<MarketTile>,
    mover: Mover,
) -> impl Fn(IVec2) -> Option<u32> + 'a {
    move |p: IVec2| {
        if p.x < 0 || p.y < 0 || !lease.contains(p.x as usize, p.y as usize) {
            return None;
        }
        if market.is_some_and(|m| m.covers(p.x as usize, p.y as usize)) {
            return None;
        }
        let tile = *tiles.get(p.y as usize)?.get(p.x as usize)?;
        let wet = ponds.contains(&p) || tile == TileType::Water;
        if wet && mover == Mover::Horse {
            return None;
        }
        Some(if ponds.contains(&p) {
            POND_PATH_COST
        } else if tile == TileType::Water {
            WADE_PATH_COST
        } else if roads.contains(&p) {
            ROAD_PATH_COST
        } else {
            LAND_PATH_COST
        })
    }
}

/// A* over 4-way steps from `from` to the cheapest of `goals`. Returns the tiles
/// to walk (excluding `from`), or None when no goal can be reached.
pub fn find_path(cost: &StepCost, from: IVec2, goals: &[IVec2]) -> Option<Vec<IVec2>> {
    let goals: Vec<IVec2> = goals.iter().copied().filter(|g| cost(*g).is_some() || *g == from).collect();
    if goals.is_empty() {
        return None;
    }
    if goals.contains(&from) {
        return Some(vec![]);
    }
    // Manhattan distance at the cheapest step cost keeps A* exact.
    let h = |p: IVec2| {
        ROAD_PATH_COST * goals.iter().map(|g| (g.x - p.x).unsigned_abs() + (g.y - p.y).unsigned_abs()).min().unwrap_or(0)
    };
    let mut g_score: std::collections::HashMap<IVec2, u32> = std::collections::HashMap::new();
    let mut prev: std::collections::HashMap<IVec2, IVec2> = std::collections::HashMap::new();
    let mut open = BinaryHeap::new();
    g_score.insert(from, 0);
    open.push(Reverse((h(from), 0u32, from.x, from.y)));
    while let Some(Reverse((_, g, x, y))) = open.pop() {
        let p = IVec2::new(x, y);
        if goals.contains(&p) {
            let mut path = vec![p];
            let mut at = p;
            while let Some(&q) = prev.get(&at) {
                if q == from {
                    break;
                }
                path.push(q);
                at = q;
            }
            path.reverse();
            return Some(path);
        }
        if g > *g_score.get(&p).unwrap_or(&u32::MAX) {
            continue;
        }
        for step in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
            let n = p + step;
            let Some(c) = cost(n) else { continue };
            let ng = g + c;
            if ng < *g_score.get(&n).unwrap_or(&u32::MAX) {
                g_score.insert(n, ng);
                prev.insert(n, p);
                open.push(Reverse((ng + h(n), ng, n.x, n.y)));
            }
        }
    }
    None
}

/// Sends an uncle off to the market with their basket. False if they're
/// already on the road, have nothing to sell, or can't reach it.
pub fn send_to_market(
    uncle: &mut Uncle,
    grid: &TileGrid,
    market: MarketTile,
    ponds: &[IVec2],
    roads: &Roads,
    lease: &LandLease,
) -> bool {
    if uncle.state != UncleState::Fishing || uncle.basket.fish.is_empty() || uncle.mood.is_asleep() || uncle.awaiting_courier {
        return false;
    }
    let cost = walk_cost(&grid.0, ponds, &roads.0, lease, Some(market), Mover::Walker);
    let Some(path) = find_path(&cost, IVec2::new(uncle.x as i32, uncle.y as i32), &market.drop_offs()) else {
        return false;
    };
    uncle.path = path;
    uncle.state = UncleState::ToMarket;
    true
}

/// Emergency Sprint: calms every thrashing fish and runs for the market at 2x.
/// Burnout follows the sale. False if there's nothing to save or they can't go.
pub fn start_sprint(
    uncle: &mut Uncle,
    grid: &TileGrid,
    market: MarketTile,
    ponds: &[IVec2],
    roads: &Roads,
    lease: &LandLease,
) -> bool {
    if uncle.sprinting || uncle.basket.fish.is_empty() || matches!(uncle.mood, UncleMood::Burnout(_)) {
        return false;
    }
    match uncle.state {
        UncleState::Returning => return false,
        UncleState::Fishing => {
            if uncle.mood == UncleMood::Dozing {
                uncle.mood = UncleMood::Awake;
            }
            if !send_to_market(uncle, grid, market, ponds, roads, lease) {
                return false;
            }
        }
        UncleState::ToMarket => {}
    }
    for fish in uncle.basket.fish.iter_mut() {
        fish.thrash = None;
    }
    uncle.sprinting = true;
    true
}

pub(crate) fn on_road(grid: &TileGrid, roads: &Roads, world: Vec2) -> bool {
    world_to_tile(world, grid).is_some_and(|t| roads.0.contains(&t.as_ivec2()))
}

pub(crate) fn is_water(grid: &TileGrid, world: Vec2) -> bool {
    world_to_tile(world, grid).is_some_and(|t| grid.at(t.x as i32, t.y as i32) == Some(TileType::Water))
}

/// Gold for a basket sold right now: base x Haul Multiplier x run multiplier x lore.
pub fn sale_value(base: u32, haul: f32, run_mult: f32, lore_mult: f32) -> u32 {
    (base as f32 * haul * run_mult * lore_mult) as u32
}

/// Walks uncles along their path; sells at the market, then heads home.
#[allow(clippy::too_many_arguments)]
pub fn uncle_trip_system(
    mut commands: Commands,
    ui: Res<UiAssets>,
    mut uncles_q: Query<&mut Uncle>,
    market_q: Query<&MarketTile>,
    ponds_q: Query<&ShrimpPond>,
    grid: Res<TileGrid>,
    lease: Res<LandLease>,
    roads: Res<Roads>,
    director: Res<LoreEventDirector>,
    mut game_state: ResMut<GameState>,
    time: Res<Time>,
    mut cash_outs: EventWriter<CashOutEvent>,
    (demand, wind, progress): (Res<crate::resources::MarketDemand>, Res<crate::resources::WindField>, Res<crate::resources::Progress>),
) {
    let market = market_q.get_single().ok().copied();
    for mut uncle in uncles_q.iter_mut() {
        if uncle.state == UncleState::Fishing {
            continue;
        }
        let sprint = if uncle.sprinting { SPRINT_SPEED_MULT } else { 1.0 };
        let speed = uncle.walk_speed() * uncle.mood.speed_mult() * sprint * wind.slow(uncle.pos) * TILE_SIZE;
        let mut budget = time.delta_seconds();
        while budget > 0.0 {
            let goal = match uncle.path.first() {
                Some(&next) => tile_world_pos(next.x as usize, next.y as usize),
                // Last few steps home: onto their crew spot on the tile.
                None if uncle.state == UncleState::Returning && uncle.pos != uncle.home_pos() => uncle.home_pos(),
                None => break,
            };
            let wading = is_water(&grid, uncle.pos) || is_water(&grid, goal);
            let paved = on_road(&grid, &roads, uncle.pos) && on_road(&grid, &roads, goal);
            let v = speed * if wading { WADE_SPEED_MULT } else if paved { ROAD_WALK_SPEED_MULT } else { 1.0 };
            let to_go = goal - uncle.pos;
            let reach = v * budget;
            if to_go.length() <= reach {
                budget -= to_go.length() / v;
                uncle.pos = goal;
                if !uncle.path.is_empty() {
                    uncle.path.remove(0);
                }
            } else {
                let step = to_go.normalize() * reach;
                uncle.pos += step;
                budget = 0.0;
            }
        }
        if !uncle.path.is_empty() || (uncle.state == UncleState::Returning && uncle.pos != uncle.home_pos()) {
            continue;
        }
        match uncle.state {
            UncleState::ToMarket => {
                // Sell whatever survived the walk.
                let (haul, combo) = haul_multiplier(&uncle.basket.fish);
                let base: u32 = uncle.basket.total_value();
                let fish_count = uncle.basket.fish.len() as u32;
                uncle.basket.cash_out();
                if fish_count > 0 {
                    let gold = sale_value(base, haul, game_state.multiplier * progress.relic_mult(), director.cash_out_mult() * demand.value());
                    game_state.gold += gold;
                    game_state.fish_count += fish_count;
                    game_state.record_sale();
                    cash_outs.send(CashOutEvent { fish_count, gold_earned: gold });
                    let label = match combo {
                        Some(tag) => format!("+{gold}g  x{haul:.2} {} COMBO", tag.label().to_uppercase()),
                        None => format!("+{gold}g  x{haul:.2}"),
                    };
                    commands.spawn((
                        Text2dBundle {
                            text: Text::from_section(
                                label,
                                TextStyle { font: ui.display.clone(), font_size: 20.0, color: palette::GOLD },
                            ),
                            transform: Transform::from_xyz(uncle.pos.x, uncle.pos.y + TILE_SIZE, 9.5),
                            ..default()
                        },
                        FloatText(Timer::from_seconds(1.6, TimerMode::Once)),
                    ));
                }
                if uncle.sprinting {
                    uncle.sprinting = false;
                    uncle.mood = UncleMood::Burnout(BURNOUT_SECONDS);
                }
                let ponds: Vec<IVec2> = ponds_q.iter().map(|p| IVec2::new(p.x as i32, p.y as i32)).collect();
                let home = IVec2::new(uncle.x as i32, uncle.y as i32);
                let here = world_to_tile(uncle.pos, &grid).map_or(home, |t| t.as_ivec2());
                let cost = walk_cost(&grid.0, &ponds, &roads.0, &lease, market, Mover::Walker);
                uncle.path = find_path(&cost, here, &[home]).unwrap_or_else(|| vec![home]);
                uncle.state = UncleState::Returning;
            }
            UncleState::Returning => {
                uncle.state = UncleState::Fishing;
                uncle.fishing_timer.reset();
            }
            UncleState::Fishing => {}
        }
    }
}

/// Moves uncle sprites to where they stand, faces them the way they walk, and
/// hides the rod while they're away from the water.
pub fn uncle_trip_visuals(
    mut uncles_q: Query<(&Uncle, &mut Transform, &mut Sprite, &Children), Changed<Uncle>>,
    mut rods: Query<&mut Visibility, With<RodOverlay>>,
    time: Res<Time>,
) {
    let lift = UNCLE_DRAW_LIFT;
    for (uncle, mut transform, mut sprite, children) in uncles_q.iter_mut() {
        let walking = uncle.state != UncleState::Fishing;
        let t = time.elapsed_seconds();
        let bob_rate = if uncle.sprinting { 26.0 } else { 14.0 };
        let bob = if walking { (t * bob_rate).sin().abs() * 3.0 } else { 0.0 };
        // A thrashing basket shakes the whole uncle.
        let shake = if uncle.has_thrashing_fish() { (t * 55.0).sin() * 3.0 } else { 0.0 };
        let before = transform.translation.truncate();
        transform.translation.x = uncle.pos.x + shake;
        transform.translation.y = uncle.pos.y + lift + bob;
        // Walkers draw above uncles who are fishing.
        transform.translation.z = if walking { 2.6 } else { 2.0 - uncle.slot as f32 * 0.01 };
        let dx = transform.translation.x - shake - before.x;
        sprite.flip_x = if walking && dx.abs() > 0.01 { dx < 0.0 } else if walking { sprite.flip_x } else { uncle.faces_left };
        for &child in children.iter() {
            if let Ok(mut vis) = rods.get_mut(child) {
                *vis = if walking { Visibility::Hidden } else { Visibility::Inherited };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TileType::*;

    fn grid(rows: &[&str]) -> Vec<Vec<TileType>> {
        rows.iter()
            .map(|r| r.chars().map(|c| match c { '~' => Water, 'c' => CoastalLand, _ => InlandLand }).collect())
            .collect()
    }

    fn all() -> LandLease {
        LandLease { level: LEASE_RINGS.len() - 1 }
    }

    #[test]
    fn walks_around_water_when_land_is_close_enough() {
        let g = grid(&["c~~c", "cccc"]);
        let lease = all();
        let roads = Default::default();
        let cost = walk_cost(&g, &[], &roads, &lease, None, Mover::Walker);
        let path = find_path(&cost, IVec2::new(0, 0), &[IVec2::new(3, 0)]).unwrap();
        // Around the bottom (5 land steps) beats wading two water tiles.
        assert_eq!(path, vec![IVec2::new(0, 1), IVec2::new(1, 1), IVec2::new(2, 1), IVec2::new(3, 1), IVec2::new(3, 0)]);
    }

    #[test]
    fn wades_when_there_is_no_land_route() {
        let g = grid(&["c~c"]);
        let lease = all();
        let roads = Default::default();
        let cost = walk_cost(&g, &[], &roads, &lease, None, Mover::Walker);
        assert_eq!(find_path(&cost, IVec2::new(0, 0), &[IVec2::new(2, 0)]), Some(vec![IVec2::new(1, 0), IVec2::new(2, 0)]));
        // Horses never wade.
        let horse = walk_cost(&g, &[], &roads, &lease, None, Mover::Horse);
        assert_eq!(find_path(&horse, IVec2::new(0, 0), &[IVec2::new(2, 0)]), None);
    }

    #[test]
    fn heads_for_the_nearest_drop_off_and_never_through_the_hall() {
        let g = grid(&["iiiiii", "iiiiii", "iiiiii", "iiiiii", "iiiiii"]);
        let lease = all();
        let market = MarketTile { x: 2, y: 1 };
        assert_eq!(market.drop_offs().len(), 12);
        let roads = Default::default();
        let cost = walk_cost(&g, &[], &roads, &lease, Some(market), Mover::Walker);
        let path = find_path(&cost, IVec2::new(5, 4), &market.drop_offs()).unwrap();
        assert!(path.iter().all(|p| !market.covers(p.x as usize, p.y as usize)));
        assert!(market.drop_offs().contains(path.last().unwrap()));
        assert_eq!(path.len(), 2, "(4, 3) is a corner drop-off two steps away");
    }

    #[test]
    fn locked_land_is_off_limits() {
        // Default lease on the full canvas: (0, 0) is outside the starter basin.
        let g = vec![vec![InlandLand; TILE_WIDTH]; TILE_HEIGHT];
        let lease = LandLease::default();
        let roads = Default::default();
        let cost = walk_cost(&g, &[], &roads, &lease, None, Mover::Walker);
        assert_eq!(cost(IVec2::new(0, 0)), None);
        let (min, _) = lease.bounds();
        assert_eq!(find_path(&cost, min.as_ivec2(), &[IVec2::new(0, 0)]), None);
    }

    #[test]
    fn paths_bend_onto_roads() {
        // Along the top row: 6 plain steps (24). Down onto the road below,
        // along it and back up: 2 + 6x2 + 4 = 18, so the road wins.
        let g = grid(&["iiiiiii", "iiiiiii"]);
        let lease = all();
        let roads: std::collections::HashSet<IVec2> = (0..7).map(|x| IVec2::new(x, 1)).collect();
        let cost = walk_cost(&g, &[], &roads, &lease, None, Mover::Horse);
        let path = find_path(&cost, IVec2::new(0, 0), &[IVec2::new(6, 0)]).unwrap();
        assert_eq!(path.iter().filter(|p| p.y == 1).count(), 7, "rides the road: {path:?}");
    }

    #[test]
    fn market_prefers_central_steppe() {
        let lease = all();
        let mut g = vec![vec![CoastalLand; TILE_WIDTH]; TILE_HEIGHT];
        for (x, y) in [(10, 10), (11, 10), (10, 11), (11, 11), (23, 15), (24, 15), (23, 16), (24, 16)] {
            g[y][x] = InlandLand;
        }
        assert_eq!(choose_market_site(&g, &lease), IVec2::new(23, 15));
    }

    #[test]
    fn haul_combos_pay_more() {
        assert_eq!(sale_value(100, 1.45, 1.0, 1.0), 145);
        assert_eq!(sale_value(100, 2.0, 1.5, 0.5), 150);
    }

    #[test]
    fn haul_bonus_starts_with_the_second_fish() {
        use crate::components::{haul_multiplier, LoreTag, UncleType};
        let mut rng = <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(3);
        let mut fish = crate::systems::gameplay::roll_modular_fish(
            &mut rng,
            &crate::data_loader::PartCatalog::embedded(),
            0.0,
            UncleType::Mongolian,
        );
        for p in [&mut fish.parts.aura, &mut fish.parts.tech_mod, &mut fish.parts.species, &mut fish.parts.tail] {
            p.tag = LoreTag::Standard;
        }
        assert_eq!(haul_multiplier(&[]).0, 1.0);
        assert_eq!(haul_multiplier(&[fish.clone()]).0, 1.0);
        assert!((haul_multiplier(&vec![fish.clone(); 2]).0 - 1.15).abs() < 1e-6);
        assert!((haul_multiplier(&vec![fish; 5]).0 - 1.6).abs() < 1e-6);
    }
}

/// Keeps the payroll counts behind rising prices current, and cools the sale
/// streak once sales stop.
pub fn economy_tick(
    time: Res<Time>,
    mut game_state: ResMut<GameState>,
    uncles: Query<&Uncle>,
    ponds: Query<(), With<ShrimpPond>>,
) {
    let crew = uncles.iter().filter(|u| !u.hand).count() as u32;
    let pond_count = ponds.iter().count() as u32;
    if game_state.crew != crew {
        game_state.crew = crew;
    }
    if game_state.ponds != pond_count {
        game_state.ponds = pond_count;
    }
    let dt = time.delta_seconds();
    game_state.since_sale += dt;
    if game_state.since_sale > STREAK_GRACE_SECONDS && game_state.multiplier > 1.0 {
        game_state.multiplier = (game_state.multiplier - STREAK_COOL_PER_SECOND * dt).max(1.0);
    }
}
