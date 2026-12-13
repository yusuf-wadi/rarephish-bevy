use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use crate::components::{Tile, TileType, Uncle, UncleType, UncleBasket, SelectedUncleMarker};
use crate::art::UiAssets;
use crate::constants::*;
use crate::resources::{GameState, SelectedUncle};

/// Uncle sprite size on the board (20 x 24 px art at 2x).
const UNCLE_DRAW_SIZE: Vec2 = Vec2::new(40.0, 48.0);
/// Lift the sprite so the bucket sits on the tile and the hat pokes above it.
const UNCLE_DRAW_LIFT: f32 = 6.0;

/// Spawns an uncle entity on a tile, drawn with its pixel-art sprite.
fn spawn_uncle(
    commands: &mut Commands,
    ui: &UiAssets,
    uncle_type: UncleType,
    world_x: f32,
    world_y: f32,
    tile_x: usize,
    tile_y: usize,
) {
    let uncle = Uncle {
        uncle_type,
        x: tile_x,
        y: tile_y,
        fishing_timer: Timer::from_seconds(
            uncle_type.speed_ms() as f32 / 1000.0,
            TimerMode::Repeating,
        ),
        basket: UncleBasket::new(uncle_type.basket_capacity()),
    };

    commands.spawn((
        uncle,
        SpriteBundle {
            texture: ui.uncle(uncle_type),
            transform: Transform::from_xyz(world_x, world_y + UNCLE_DRAW_LIFT, 2.0),
            sprite: Sprite { custom_size: Some(UNCLE_DRAW_SIZE), ..default() },
            ..default()
        },
    ));
}

fn point_in_square(point: Vec2, center: Vec2, half_size: f32) -> bool {
    point.x >= center.x - half_size
        && point.x <= center.x + half_size
        && point.y >= center.y - half_size
        && point.y <= center.y + half_size
}

/// Handles mouse clicks for placing uncles OR selecting placed uncles
pub fn handle_uncle_placement(
    mouse_button: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
    tiles_q: Query<(&Tile, &Transform)>,
    uncles_q: Query<(Entity, &Uncle, &Transform), Without<Tile>>,
    mut commands: Commands,
    ui: Res<UiAssets>,
    mut game_state: ResMut<GameState>,
    selected_uncle: Res<SelectedUncle>,
    selected_marker_q: Query<Entity, With<SelectedUncleMarker>>,
) {
    if !mouse_button.just_pressed(MouseButton::Left) {
        return;
    }

    let window = windows.single();
    let (camera, camera_transform) = camera_q.single();

    let Some(cursor_position) = window.cursor_position() else { return };
    let Some(world_pos) = camera.viewport_to_world_2d(camera_transform, cursor_position) else { return };

    // First check if clicking an existing uncle
    for (uncle_entity, _uncle, uncle_transform) in uncles_q.iter() {
        if point_in_square(world_pos, uncle_transform.translation.truncate(), UNCLE_SPRITE_SIZE / 2.0) {
            for entity in selected_marker_q.iter() {
                commands.entity(entity).remove::<SelectedUncleMarker>();
            }
            commands.entity(uncle_entity).insert(SelectedUncleMarker);
            return;
        }
    }

    // Not clicking uncle, try to place new one
    for (tile, tile_transform) in tiles_q.iter() {
        if !point_in_square(world_pos, tile_transform.translation.truncate(), TILE_SIZE / 2.0) {
            continue;
        }

        // Uncles can only fish from land that touches water.
        if tile.tile_type != TileType::CoastalLand {
            return;
        }

        let is_occupied = uncles_q.iter().any(|(_, u, _)| u.x == tile.x && u.y == tile.y);
        if is_occupied {
            return;
        }

        let cost = selected_uncle.uncle_type.cost();
        if game_state.gold < cost {
            return;
        }

        game_state.gold -= cost;
        spawn_uncle(
            &mut commands,
            &ui,
            selected_uncle.uncle_type,
            tile_transform.translation.x,
            tile_transform.translation.y,
            tile.x,
            tile.y,
        );
        return;
    }
}
