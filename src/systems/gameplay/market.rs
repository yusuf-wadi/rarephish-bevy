//! The Rare Fish Market: where it stands, how uncles path to it, and the walk
//! there and back. Fish can't escape on the walk, but a far stall keeps the
//! uncle off the water (and in reach of raiders) for longer.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use bevy::prelude::*;
use crate::components::{MarketTile, RodOverlay, ShrimpPond, TileType, Uncle, UncleTrip};
use crate::constants::*;
use crate::art::{palette, UiAssets, WorldArt};
use crate::components::FloatText;
use crate::events::CashOutEvent;
use super::placement::UNCLE_DRAW_LIFT;
use crate::resources::{GameState, LoreEventDirector, TileGrid};
use crate::systems::tilemap::tile_world_pos;

/// Places the stall whenever a map is rolled (start, New World, load).
pub fn sync_market_stall(
    mut commands: Commands,
    grid: Res<TileGrid>,
    old: Query<Entity, With<MarketTile>>,
    world_art: Res<WorldArt>,
) {
    if !grid.is_changed() || grid.0.is_empty() {
        return;
    }
    for e in old.iter() {
        commands.entity(e).despawn_recursive();
    }
    let at = choose_market_tile(&grid.0);
    let pos = tile_world_pos(at.x as usize, at.y as usize);
    commands.spawn((
        SpriteBundle {
            texture: world_art.market.clone(),
            sprite: Sprite { custom_size: Some(Vec2::splat(TILE_SIZE)), ..default() },
            transform: Transform::from_xyz(pos.x, pos.y, 1.0),
            ..default()
        },
        MarketTile { x: at.x as usize, y: at.y as usize },
    ));
}

/// The inland tile nearest the board's middle, or failing that the nearest
/// coast tile: somewhere every uncle can reach without too long a wade.
pub fn choose_market_tile(tiles: &[Vec<TileType>]) -> IVec2 {
    let h = tiles.len() as f32;
    let w = tiles.first().map_or(0, |r| r.len()) as f32;
    let center = Vec2::new((w - 1.0) / 2.0, (h - 1.0) / 2.0);
    let best = |want: TileType| {
        tiles
            .iter()
            .enumerate()
            .flat_map(|(y, row)| row.iter().enumerate().map(move |(x, t)| (x, y, *t)))
            .filter(|(_, _, t)| *t == want)
            .min_by(|a, b| {
                let da = Vec2::new(a.0 as f32, a.1 as f32).distance_squared(center);
                let db = Vec2::new(b.0 as f32, b.1 as f32).distance_squared(center);
                da.total_cmp(&db)
            })
            .map(|(x, y, _)| IVec2::new(x as i32, y as i32))
    };
    best(TileType::InlandLand).or_else(|| best(TileType::CoastalLand)).unwrap_or(IVec2::ZERO)
}

/// Cheapest 4-way route from `from` to `to`: land costs 1, water WADE_PATH_COST,
/// pond tiles POND_PATH_COST. Returns the tiles to walk, excluding `from`.
pub fn find_path(tiles: &[Vec<TileType>], ponds: &[IVec2], from: IVec2, to: IVec2) -> Vec<IVec2> {
    let h = tiles.len() as i32;
    let w = tiles.first().map_or(0, |r| r.len()) as i32;
    let inside = |p: IVec2| p.x >= 0 && p.y >= 0 && p.x < w && p.y < h;
    if !inside(from) || !inside(to) {
        return vec![to];
    }
    let idx = |p: IVec2| (p.y * w + p.x) as usize;
    let cost = |p: IVec2| {
        if ponds.contains(&p) {
            POND_PATH_COST
        } else if tiles[p.y as usize][p.x as usize] == TileType::Water {
            WADE_PATH_COST
        } else {
            1
        }
    };
    let mut dist = vec![u32::MAX; (w * h) as usize];
    let mut prev = vec![None; (w * h) as usize];
    let mut heap = BinaryHeap::new();
    dist[idx(from)] = 0;
    heap.push(Reverse((0u32, from.x, from.y)));
    while let Some(Reverse((d, x, y))) = heap.pop() {
        let p = IVec2::new(x, y);
        if p == to {
            break;
        }
        if d > dist[idx(p)] {
            continue;
        }
        for step in [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y] {
            let n = p + step;
            if !inside(n) {
                continue;
            }
            let nd = d + cost(n);
            if nd < dist[idx(n)] {
                dist[idx(n)] = nd;
                prev[idx(n)] = Some(p);
                heap.push(Reverse((nd, n.x, n.y)));
            }
        }
    }
    let mut path = vec![to];
    let mut at = to;
    while let Some(p) = prev[idx(at)] {
        if p == from {
            break;
        }
        path.push(p);
        at = p;
    }
    path.reverse();
    path
}

/// Sends an uncle off to the market with their basket. False if they're
/// already on the road or have nothing to sell.
pub fn send_to_market(uncle: &mut Uncle, grid: &TileGrid, market: IVec2, ponds: &[IVec2]) -> bool {
    if uncle.trip != UncleTrip::Fishing || uncle.basket.fish.is_empty() {
        return false;
    }
    uncle.path = find_path(&grid.0, ponds, IVec2::new(uncle.x as i32, uncle.y as i32), market);
    uncle.trip = UncleTrip::ToMarket;
    true
}

fn is_water(grid: &TileGrid, world: Vec2) -> bool {
    // Inverse of tile_world_pos.
    let x = (world.x / TILE_SIZE + TILE_WIDTH as f32 / 2.0).round() as i32;
    let y = (world.y / TILE_SIZE + TILE_HEIGHT as f32 / 2.0).round() as i32;
    grid.0.get(y as usize).and_then(|r| r.get(x as usize)).is_some_and(|t| *t == TileType::Water)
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
    director: Res<LoreEventDirector>,
    mut game_state: ResMut<GameState>,
    time: Res<Time>,
    mut cash_outs: EventWriter<CashOutEvent>,
) {
    let Ok(market) = market_q.get_single() else { return };
    let market = IVec2::new(market.x as i32, market.y as i32);
    for mut uncle in uncles_q.iter_mut() {
        if uncle.trip == UncleTrip::Fishing {
            continue;
        }
        let speed = uncle.uncle_type.walk_speed() * uncle.mood.speed_mult() * TILE_SIZE;
        let mut budget = time.delta_seconds();
        while budget > 0.0 {
            let Some(&next) = uncle.path.first() else { break };
            let goal = tile_world_pos(next.x as usize, next.y as usize);
            let wading = is_water(&grid, uncle.pos) || is_water(&grid, goal);
            let v = speed * if wading { WADE_SPEED_MULT } else { 1.0 };
            let to_go = goal - uncle.pos;
            let reach = v * budget;
            if to_go.length() <= reach {
                budget -= to_go.length() / v;
                uncle.pos = goal;
                uncle.path.remove(0);
            } else {
                let step = to_go.normalize() * reach;
                uncle.pos += step;
                budget = 0.0;
            }
        }
        if !uncle.path.is_empty() {
            continue;
        }
        match uncle.trip {
            UncleTrip::ToMarket => {
                // Sell whatever survived the walk.
                let base: u32 = uncle.basket.total_value();
                let fish_count = uncle.basket.fish.len() as u32;
                uncle.basket.cash_out();
                if fish_count > 0 {
                    let gold = (base as f32 * game_state.multiplier * director.cash_out_mult()) as u32;
                    game_state.gold += gold;
                    game_state.fish_count += fish_count;
                    game_state.multiplier = (game_state.multiplier + MULTIPLIER_INCREMENT).min(MAX_MULTIPLIER);
                    cash_outs.send(CashOutEvent { fish_count, gold_earned: gold });
                    commands.spawn((
                        Text2dBundle {
                            text: Text::from_section(
                                format!("+{gold}g"),
                                TextStyle { font: ui.display.clone(), font_size: 20.0, color: palette::GOLD },
                            ),
                            transform: Transform::from_xyz(uncle.pos.x, uncle.pos.y + TILE_SIZE, 9.5),
                            ..default()
                        },
                        FloatText(Timer::from_seconds(1.2, TimerMode::Once)),
                    ));
                }
                let ponds: Vec<IVec2> = ponds_q.iter().map(|p| IVec2::new(p.x as i32, p.y as i32)).collect();
                let home = IVec2::new(uncle.x as i32, uncle.y as i32);
                uncle.path = find_path(&grid.0, &ponds, market, home);
                uncle.trip = UncleTrip::Returning;
            }
            UncleTrip::Returning => {
                uncle.trip = UncleTrip::Fishing;
                uncle.fishing_timer.reset();
            }
            UncleTrip::Fishing => {}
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
        let walking = uncle.trip != UncleTrip::Fishing;
        let bob = if walking { (time.elapsed_seconds() * 14.0).sin().abs() * 3.0 } else { 0.0 };
        let before = transform.translation.truncate();
        transform.translation.x = uncle.pos.x;
        transform.translation.y = uncle.pos.y + lift + bob;
        // Walkers draw above uncles who are fishing.
        transform.translation.z = if walking { 2.6 } else { 2.0 };
        let dx = transform.translation.x - before.x;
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

    #[test]
    fn walks_around_water_when_land_is_close_enough() {
        let g = grid(&["c~~c", "cccc"]);
        let path = find_path(&g, &[], IVec2::new(0, 0), IVec2::new(3, 0));
        // Around the bottom (5 land steps) beats wading two water tiles (3+3+1).
        assert_eq!(path, vec![IVec2::new(0, 1), IVec2::new(1, 1), IVec2::new(2, 1), IVec2::new(3, 1), IVec2::new(3, 0)]);
    }

    #[test]
    fn wades_when_there_is_no_land_route() {
        let g = grid(&["c~c"]);
        assert_eq!(find_path(&g, &[], IVec2::new(0, 0), IVec2::new(2, 0)), vec![IVec2::new(1, 0), IVec2::new(2, 0)]);
    }

    #[test]
    fn market_prefers_central_inland() {
        let g = grid(&["ccccc", "c~i~c", "ccccc"]);
        assert_eq!(choose_market_tile(&g), IVec2::new(2, 1));
        let coast_only = grid(&["c~c"]);
        assert_eq!(choose_market_tile(&coast_only), IVec2::new(0, 0));
    }
}
