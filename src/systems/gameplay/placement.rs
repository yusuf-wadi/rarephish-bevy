use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use crate::components::{Tile, TileType, Uncle, UncleType, UncleBasket, SelectedUncleMarker};
use crate::constants::*;
use crate::resources::{GameState, SelectedUncle};

/// Spawns an uncle entity at a given position with sprite support
fn spawn_uncle(
    commands: &mut Commands,
    asset_server: &Res<AssetServer>,
    uncle_type: UncleType,
    world_x: f32,
    world_y: f32,
    tile_x: usize,
    tile_y: usize,
) {
    let speed_ms = uncle_type.speed_ms();
    let basket_capacity = uncle_type.basket_capacity();

    let uncle = Uncle {
        uncle_type,
        x: tile_x,
        y: tile_y,
        fishing_timer: Timer::from_seconds(
            speed_ms as f32 / 1000.0,
            TimerMode::Repeating,
        ),
        basket: UncleBasket::new(basket_capacity),
    };

    if let Some(asset_path) = uncle_type.asset_path() {
        commands.spawn((
            uncle,
            SpriteBundle {
                texture: asset_server.load(asset_path),
                transform: Transform::from_xyz(world_x, world_y, 2.0),
                sprite: Sprite {
                    custom_size: Some(Vec2::new(UNCLE_SPRITE_SIZE, UNCLE_SPRITE_SIZE)),
                    ..default()
                },
                ..default()
            },
        ));
    } else {
        let uncle_entity = commands.spawn((
            uncle,
            SpriteBundle {
                sprite: Sprite {
                    color: uncle_type.color(),
                    custom_size: Some(Vec2::new(UNCLE_SPRITE_SIZE, UNCLE_SPRITE_SIZE)),
                    ..default()
                },
                transform: Transform::from_xyz(world_x, world_y, 2.0),
                ..default()
            },
        )).id();

        commands.entity(uncle_entity).with_children(|parent| {
            parent.spawn(Text2dBundle {
                text: Text::from_section(
                    uncle_type.letter(),
                    TextStyle {
                        font_size: 24.0,
                        color: Color::srgb(0.1, 0.1, 0.15),
                        ..default()
                    },
                ),
                transform: Transform::from_xyz(0.0, 0.0, 0.1),
                ..default()
            });
        });
    }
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
    asset_server: Res<AssetServer>,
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
            &asset_server,
            selected_uncle.uncle_type,
            tile_transform.translation.x,
            tile_transform.translation.y,
            tile.x,
            tile.y,
        );
        return;
    }
}
