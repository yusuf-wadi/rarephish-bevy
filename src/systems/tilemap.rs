use bevy::prelude::*;
use rand::Rng;
use crate::art::palette::{color, WOOD};
use crate::art::terrain;
use crate::components::{DayTint, LoreTint, Tile, TileType, Uncle, WorldBoard};
use crate::constants::*;
use crate::resources::{ActiveLoreEvent, DayNightCycle, LandLease, LoreEventDirector, TileGrid, WorldSeed};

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

/// The first water row of each column. Smooth 1-D value noise gives bays and
/// headlands; the columns around each dock slot are flattened so every pier
/// has open water on both sides. Same seed, same coastline.
pub fn shore_rows(world_seed: &mut WorldSeed) -> Vec<usize> {
    let lattice: Vec<f32> = (0..TILE_WIDTH / SHORE_CELL + 2).map(|_| world_seed.rng.gen::<f32>()).collect();
    let smooth = |t: f32| t * t * (3.0 - 2.0 * t);
    let mut rows: Vec<usize> = (0..TILE_WIDTH)
        .map(|x| {
            let fx = x as f32 / SHORE_CELL as f32;
            let (i, t) = (fx as usize, smooth(fx.fract()));
            let v = lattice[i] * (1.0 - t) + lattice[i + 1] * t;
            let jitter = (world_seed.rng.gen::<f32>() - 0.5) * SHORE_JITTER;
            (SHORE_ROW + (v - 0.5) * 2.0 * SHORE_WOBBLE + jitter).round().clamp(SHORE_MIN as f32, SHORE_MAX as f32) as usize
        })
        .collect();
    for &dx in DOCK_XS.iter() {
        let r = rows[dx];
        for x in dx.saturating_sub(1)..=(dx + 1).min(TILE_WIDTH - 1) {
            rows[x] = r;
        }
    }
    rows
}

/// First pass: decide Water vs land for every tile. Sea above the shoreline,
/// beach and village below.
fn roll_water_grid(world_seed: &mut WorldSeed) -> Vec<Vec<bool>> {
    let shore = shore_rows(world_seed);
    (0..TILE_HEIGHT).map(|y| (0..TILE_WIDTH).map(|x| y >= shore[x]).collect()).collect()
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

/// Dark wash over land that isn't leased yet.
#[derive(Component)]
pub struct LockedOverlay;

/// One pixel per tile: clear where leased, dim where locked, with a saffron
/// line just outside the leased edge.
pub fn locked_overlay_image(lease: &LandLease) -> Image {
    use bevy::render::render_asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
    let (w, h) = (TILE_WIDTH, TILE_HEIGHT);
    let mut data = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            if lease.contains(x, y) {
                continue;
            }
            // Image rows run top-down; tile rows bottom-up.
            let i = ((h - 1 - y) * w + x) * 4;
            data[i..i + 4].copy_from_slice(&[10, 6, 16, 215]);
        }
    }
    Image::new(
        Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Redraws the locked wash and a border round the lease whenever it grows.
pub fn sync_locked_overlay(
    mut commands: Commands,
    lease: Res<LandLease>,
    mut images: ResMut<Assets<Image>>,
    old: Query<Entity, With<LockedOverlay>>,
    mut gizmos: Gizmos,
    added_board: Query<(), Added<WorldBoard>>,
) {
    let (min, max) = lease.bounds();
    let lo = tile_world_pos(min.x as usize, min.y as usize) - Vec2::splat(TILE_SIZE / 2.0);
    let hi = tile_world_pos(max.x as usize, max.y as usize) + Vec2::splat(TILE_SIZE / 2.0);
    if lease.next_cost().is_some() {
        gizmos.rect_2d((lo + hi) / 2.0, 0.0, hi - lo, crate::art::palette::GOLD.with_alpha(0.6));
    }
    if !lease.is_changed() && added_board.is_empty() {
        return;
    }
    for e in old.iter() {
        commands.entity(e).despawn_recursive();
    }
    let center = board_center();
    commands.spawn((
        SpriteBundle {
            texture: images.add(locked_overlay_image(&lease)),
            sprite: Sprite { custom_size: Some(board_size()), ..default() },
            transform: Transform::from_xyz(center.x, center.y, 7.5),
            ..default()
        },
        LockedOverlay,
    ));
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
    fn coast_has_sea_on_top_and_village_below() {
        use rand::SeedableRng;
        for seed in 0..20 {
            let mut ws = WorldSeed { seed, rng: rand_chacha::ChaCha8Rng::seed_from_u64(seed) };
            let t = classify_tiles(&roll_water_grid(&mut ws));
            for x in 0..TILE_WIDTH {
                assert_eq!(t[TILE_HEIGHT - 1][x], TileType::Water, "seed {seed} col {x}: no sea");
                assert_eq!(t[0][x], TileType::InlandLand, "seed {seed} col {x}: no village");
            }
            for &(px, py) in VILLAGE_PLOT_ROWS.iter().flat_map(|&y| [(MARKET_AT.0, y)]).collect::<Vec<_>>().iter() {
                assert_eq!(t[py][px], TileType::InlandLand);
            }
        }
    }

    #[test]
    fn every_dock_slot_has_a_beach_and_open_water() {
        use rand::SeedableRng;
        for seed in 0..20 {
            let mut ws = WorldSeed { seed, rng: rand_chacha::ChaCha8Rng::seed_from_u64(seed) };
            let t = classify_tiles(&roll_water_grid(&mut ws));
            for i in 0..DOCK_XS.len() {
                let site = crate::systems::gameplay::dock_site(&t, i);
                let (x, y) = (site.x as usize, site.y as usize);
                assert_eq!(t[y][x], TileType::CoastalLand, "seed {seed} dock {i}");
                for dy in 1..=PIER_TILES {
                    for dx in [x - 1, x, x + 1] {
                        assert_eq!(t[y + dy][dx], TileType::Water, "seed {seed} dock {i}: land beside the pier");
                    }
                }
            }
        }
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
