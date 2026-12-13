use bevy::prelude::*;
use rand::Rng;
use crate::components::{Tile, TileType};
use crate::constants::*;
use crate::resources::WorldSeed;

use crate::art::palette::{color, GRASS, SHALLOW, STEPPE, WOOD};

const WATER_COLOR: Color = color(SHALLOW[0]);
/// Sage grass: where uncles can stand and fish.
const COASTAL_LAND_COLOR: Color = color(GRASS[2]);
/// Terracotta steppe: interior plots, reserved for future buildings.
const INLAND_LAND_COLOR: Color = color(STEPPE[2]);
/// Wooden board frame around the map.
const FRAME_OUTER: Color = color(WOOD[1]);
const FRAME_INNER: Color = color(WOOD[0]);
const FRAME_WIDTH: f32 = 10.0;

/// 8-neighbour offsets used for coast detection.
const NEIGHBOURS: [(i32, i32); 8] = [
    (-1, -1), (0, -1), (1, -1),
    (-1, 0),           (1, 0),
    (-1, 1),  (0, 1),  (1, 1),
];

pub fn tile_color(tile_type: TileType) -> Color {
    match tile_type {
        TileType::Water => WATER_COLOR,
        TileType::CoastalLand => COASTAL_LAND_COLOR,
        TileType::InlandLand => INLAND_LAND_COLOR,
    }
}

/// First pass: decide Water vs land for every tile, row by row.
/// The RNG is drawn once per tile in the same order as before, so a given seed
/// still produces the same coastline.
fn roll_water_grid(world_seed: &mut WorldSeed) -> Vec<Vec<bool>> {
    let center_x = TILE_WIDTH as f32 / 2.0;
    let center_y = TILE_HEIGHT as f32 / 2.0;

    let mut is_water = vec![vec![false; TILE_WIDTH]; TILE_HEIGHT];
    for (y, row) in is_water.iter_mut().enumerate() {
        for (x, cell) in row.iter_mut().enumerate() {
            let noise = world_seed.rng.gen::<f32>();
            let dist_from_center = (
                (x as f32 - center_x).powi(2) + (y as f32 - center_y).powi(2)
            ).sqrt();
            *cell = noise < WATER_THRESHOLD || dist_from_center < CENTER_WATER_RADIUS;
        }
    }
    is_water
}

/// Second pass: split land into coastal (touches water) and inland.
pub fn classify_tiles(is_water: &[Vec<bool>]) -> Vec<Vec<TileType>> {
    let height = is_water.len() as i32;
    is_water
        .iter()
        .enumerate()
        .map(|(y, row)| {
            let width = row.len() as i32;
            row.iter()
                .enumerate()
                .map(|(x, &water)| {
                    if water {
                        return TileType::Water;
                    }
                    let touches_water = NEIGHBOURS.iter().any(|&(dx, dy)| {
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        nx >= 0 && nx < width && ny >= 0 && ny < height
                            && is_water[ny as usize][nx as usize]
                    });
                    if touches_water {
                        TileType::CoastalLand
                    } else {
                        TileType::InlandLand
                    }
                })
                .collect()
        })
        .collect()
}

pub fn generate_tilemap(
    mut commands: Commands,
    mut world_seed: ResMut<WorldSeed>,
) {
    let tile_types = classify_tiles(&roll_water_grid(&mut world_seed));

    // Wooden frame behind the board, like a game board on a table.
    let board = Vec2::new(TILE_WIDTH as f32, TILE_HEIGHT as f32) * TILE_SIZE;
    let center = Vec2::splat(-TILE_SIZE / 2.0);
    for (pad, color, z) in [(FRAME_WIDTH, FRAME_OUTER, -0.06), (3.0, FRAME_INNER, -0.03)] {
        commands.spawn(SpriteBundle {
            sprite: Sprite { color, custom_size: Some(board + Vec2::splat(pad * 2.0)), ..default() },
            transform: Transform::from_xyz(center.x, center.y, z),
            ..default()
        });
    }

    for (y, row) in tile_types.iter().enumerate() {
        for (x, &tile_type) in row.iter().enumerate() {
            let world_x = (x as f32 - (TILE_WIDTH as f32 / 2.0)) * TILE_SIZE;
            let world_y = (y as f32 - (TILE_HEIGHT as f32 / 2.0)) * TILE_SIZE;

            commands.spawn((
                SpriteBundle {
                    sprite: Sprite {
                        color: tile_color(tile_type),
                        custom_size: Some(Vec2::new(TILE_SIZE - 1.0, TILE_SIZE - 1.0)),
                        ..default()
                    },
                    transform: Transform::from_xyz(world_x, world_y, 0.0),
                    ..default()
                },
                Tile {
                    x,
                    y,
                    tile_type,
                },
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn land_next_to_water_is_coastal_and_interior_is_inland() {
        // W . . . .
        // . . . . .
        // . . . . .
        let w = true;
        let l = false;
        let grid = vec![
            vec![w, l, l, l, l],
            vec![l, l, l, l, l],
            vec![l, l, l, l, l],
        ];
        let t = classify_tiles(&grid);
        assert_eq!(t[0][0], TileType::Water);
        assert_eq!(t[0][1], TileType::CoastalLand);
        assert_eq!(t[1][1], TileType::CoastalLand); // diagonal counts
        assert_eq!(t[0][2], TileType::InlandLand);
        assert_eq!(t[2][4], TileType::InlandLand);
    }

    #[test]
    fn map_edges_do_not_count_as_water() {
        let grid = vec![vec![false; 3]; 3];
        let t = classify_tiles(&grid);
        assert!(t.iter().flatten().all(|&tt| tt == TileType::InlandLand));
    }

    #[test]
    fn same_seed_gives_same_map() {
        use rand::SeedableRng;
        let seeded = |seed| WorldSeed { seed, rng: rand_chacha::ChaCha8Rng::seed_from_u64(seed) };
        let mut a = seeded(42);
        let mut b = seeded(42);
        assert_eq!(classify_tiles(&roll_water_grid(&mut a)), classify_tiles(&roll_water_grid(&mut b)));
    }
}
