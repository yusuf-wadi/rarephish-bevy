use bevy::prelude::*;
use rand::Rng;
use crate::art::palette::{color, WOOD};
use crate::art::terrain;
use crate::components::{DayTint, LoreTint, Tile, TileType, Uncle, WorldBoard};
use crate::constants::*;
use crate::resources::{ActiveLoreEvent, DayNightCycle, LoreEventDirector, TileGrid, WorldSeed};

/// Wooden board frame around the map.
const FRAME_OUTER: Color = color(WOOD[1]);
const FRAME_INNER: Color = color(WOOD[0]);
const FRAME_WIDTH: f32 = 12.0;

/// 8-neighbour offsets used for coast detection.
const NEIGHBOURS: [(i32, i32); 8] = [
    (-1, -1), (0, -1), (1, -1),
    (-1, 0),           (1, 0),
    (-1, 1),  (0, 1),  (1, 1),
];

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

/// World-space center of the board (tiles are centered on whole multiples of TILE_SIZE).
pub fn board_center() -> Vec2 {
    Vec2::splat(-TILE_SIZE / 2.0)
}

pub fn board_size() -> Vec2 {
    Vec2::new(TILE_WIDTH as f32, TILE_HEIGHT as f32) * TILE_SIZE
}

pub fn tile_world_pos(x: usize, y: usize) -> Vec2 {
    Vec2::new(
        (x as f32 - TILE_WIDTH as f32 / 2.0) * TILE_SIZE,
        (y as f32 - TILE_HEIGHT as f32 / 2.0) * TILE_SIZE,
    )
}

/// Inverse of `tile_world_pos`: the tile under a world point, if it's on the map.
pub fn world_to_tile(world: Vec2, grid: &TileGrid) -> Option<UVec2> {
    let x = (world.x / TILE_SIZE + TILE_WIDTH as f32 / 2.0).round() as i32;
    let y = (world.y / TILE_SIZE + TILE_HEIGHT as f32 / 2.0).round() as i32;
    grid.at(x, y).map(|_| UVec2::new(x as u32, y as u32))
}

/// Rolls and spawns the map from the seed's RNG; returns the tile grid.
pub(crate) fn spawn_world(
    commands: &mut Commands,
    world_seed: &mut WorldSeed,
    images: &mut Assets<Image>,
) -> Vec<Vec<TileType>> {
    let tile_types = classify_tiles(&roll_water_grid(world_seed));
    // Kept for pathfinding; a change also re-places the market stall.
    commands.insert_resource(TileGrid(tile_types.clone()));
    let center = board_center();

    // Logic tiles: invisible, used for placement and adjacency.
    for (y, row) in tile_types.iter().enumerate() {
        for (x, &tile_type) in row.iter().enumerate() {
            let pos = tile_world_pos(x, y);
            commands.spawn((
                SpatialBundle::from_transform(Transform::from_xyz(pos.x, pos.y, 0.0)),
                Tile { x, y, tile_type },
            ));
        }
    }

    // The painted board: one texture, drawn at PIXEL_SCALE.
    let board = images.add(terrain::render_board(&tile_types, world_seed.seed).into_image());
    commands.spawn((
        SpriteBundle {
            texture: board,
            sprite: Sprite { custom_size: Some(board_size()), ..default() },
            transform: Transform::from_xyz(center.x, center.y, 0.0),
            ..default()
        },
        WorldBoard,
    ));

    // Wooden frame behind the board, like a game board on a table.
    for (pad, color, z) in [(FRAME_WIDTH, FRAME_OUTER, -0.06), (3.0, FRAME_INNER, -0.03)] {
        commands.spawn((
            SpriteBundle {
                sprite: Sprite { color, custom_size: Some(board_size() + Vec2::splat(pad * 2.0)), ..default() },
                transform: Transform::from_xyz(center.x, center.y, z),
                ..default()
            },
            WorldBoard,
        ));
    }
    tile_types
}

pub fn generate_tilemap(
    mut commands: Commands,
    mut world_seed: ResMut<WorldSeed>,
    mut images: ResMut<Assets<Image>>,
) {
    let _ = spawn_world(&mut commands, &mut world_seed, &mut images);

    // Day/night wash over the board (above uncles, below the UI).
    let center = board_center();
    commands.spawn((
        SpriteBundle {
            sprite: Sprite { color: Color::NONE, custom_size: Some(board_size()), ..default() },
            transform: Transform::from_xyz(center.x, center.y, 8.0),
            ..default()
        },
        DayTint,
    ));
    // Weather wash for lore events (storm gloom, ghostly green).
    commands.spawn((
        SpriteBundle {
            sprite: Sprite { color: Color::NONE, custom_size: Some(board_size()), ..default() },
            transform: Transform::from_xyz(center.x, center.y, 8.5),
            ..default()
        },
        LoreTint,
    ));
}

/// Fades the lore wash toward the running event's color.
pub fn update_lore_tint(
    director: Res<LoreEventDirector>,
    time: Res<Time>,
    mut tint_q: Query<&mut Sprite, With<LoreTint>>,
) {
    let Ok(mut sprite) = tint_q.get_single_mut() else { return };
    let target = match director.current_event {
        ActiveLoreEvent::ZaraWindMaxingStorm => Color::srgba(0.10, 0.14, 0.26, 0.30),
        ActiveLoreEvent::GhostArmyCounterattack => Color::srgba(0.55, 0.90, 0.60, 0.12),
        ActiveLoreEvent::RotterdamCodingShrimp => Color::srgba(0.94, 0.50, 0.42, 0.10),
        _ => Color::srgba(0.0, 0.0, 0.0, 0.0),
    };
    let t = (time.delta_seconds() * 2.0).min(1.0);
    let a = sprite.color.to_srgba();
    let b = target.to_srgba();
    sprite.color = Color::srgba(
        a.red + (b.red - a.red) * t,
        a.green + (b.green - a.green) * t,
        a.blue + (b.blue - a.blue) * t,
        a.alpha + (b.alpha - a.alpha) * t,
    );
}

/// New World despawns the map; this paints a fresh one from the new seed.
pub fn regenerate_world_if_empty(
    mut commands: Commands,
    tiles_q: Query<(), With<Tile>>,
    old_board: Query<Entity, With<WorldBoard>>,
    uncles_q: Query<(), With<Uncle>>,
    mut world_seed: ResMut<WorldSeed>,
    mut images: ResMut<Assets<Image>>,
) {
    if !tiles_q.is_empty() || !uncles_q.is_empty() {
        return;
    }
    for e in old_board.iter() {
        commands.entity(e).despawn_recursive();
    }
    let _ = spawn_world(&mut commands, &mut world_seed, &mut images);
}

/// Indigo at night, a warm wash at dawn and dusk, clear by day.
pub fn day_tint_color(day_progress: f32) -> Color {
    let t = day_progress.rem_euclid(1.0);
    let bump = |c: f32| (-((t - c) / 0.05).powi(2)).exp();
    let warm = bump(DAY_START_TIME) + bump(NIGHT_START_TIME);
    let edge = 0.06;
    let night = if t < DAY_START_TIME - edge || t > NIGHT_START_TIME + edge {
        1.0
    } else if t < DAY_START_TIME + edge {
        1.0 - (t - (DAY_START_TIME - edge)) / (2.0 * edge)
    } else if t > NIGHT_START_TIME - edge {
        (t - (NIGHT_START_TIME - edge)) / (2.0 * edge)
    } else {
        0.0
    };
    let night_rgb = Vec3::new(0.10, 0.12, 0.32);
    let warm_rgb = Vec3::new(0.88, 0.45, 0.25);
    let mix = warm / (warm + night + 1e-4);
    let rgb = night_rgb.lerp(warm_rgb, mix);
    Color::srgba(rgb.x, rgb.y, rgb.z, (0.38 * night + 0.16 * warm).min(0.45))
}

pub fn update_day_tint(cycle: Res<DayNightCycle>, mut tint_q: Query<&mut Sprite, With<DayTint>>) {
    for mut sprite in tint_q.iter_mut() {
        sprite.color = day_tint_color(cycle.day_progress);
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
    fn day_tint_is_clear_at_noon_and_dark_at_midnight() {
        assert!(day_tint_color(0.5).alpha() < 0.01);
        assert!(day_tint_color(0.0).alpha() > 0.3);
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
