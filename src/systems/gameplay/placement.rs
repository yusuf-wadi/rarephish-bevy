use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use crate::components::{
    Fish, MarketTile, Raider, RodOverlay, SelectedUncleMarker, SelectionBracket, ShrimpPond, Tile, TileType, Uncle, UncleBadge,
    UncleBasket, UncleTrip, UncleType,
};
use crate::art::{fishing, palette, shrimp, UiAssets, WorldArt};
use crate::constants::*;
use crate::events::{RaiderBonkedEvent, ShrimpPondBuiltEvent};
use crate::resources::{BuildSelection, GameState, SelectedBuild};

/// Uncle sprite size on the board: 20 x 24 px art at PIXEL_SCALE.
const UNCLE_DRAW_SIZE: Vec2 = Vec2::new(20.0 * PIXEL_SCALE, 24.0 * PIXEL_SCALE);
/// The sprite's top-left sits at fishing::SPRITE_OFFSET from its tile's top-left,
/// which puts its center this far above the tile center.
pub(crate) const UNCLE_DRAW_LIFT: f32 = 5.0 * PIXEL_SCALE;
const BADGE_SIZE: Vec2 = Vec2::new(46.0, 20.0);

/// Picks the water tile an uncle on (x, y) casts into, using FACING_ORDER.
pub fn choose_facing(x: usize, y: usize, is_water: impl Fn(i32, i32) -> bool) -> IVec2 {
    fishing::FACING_ORDER
        .into_iter()
        .find(|d| is_water(x as i32 + d.x, y as i32 + d.y))
        .unwrap_or(IVec2::X)
}

/// Spawns an uncle on a tile: sprite, rod/line overlay and basket badge.
/// `basket` restores fish from a save; new hires pass an empty Vec.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_uncle(
    commands: &mut Commands,
    ui: &UiAssets,
    world_art: &WorldArt,
    uncle_type: UncleType,
    tile_pos: Vec2,
    tile_x: usize,
    tile_y: usize,
    facing: IVec2,
    basket: Vec<Fish>,
) {
    let mut uncle = Uncle {
        uncle_type,
        x: tile_x,
        y: tile_y,
        fishing_timer: Timer::from_seconds(
            uncle_type.speed_ms() as f32 / 1000.0,
            TimerMode::Repeating,
        ),
        basket: UncleBasket::new(uncle_type.basket_capacity()),
        trip: UncleTrip::Fishing,
        path: Vec::new(),
        pos: tile_pos,
        faces_left: fishing::faces_left(facing),
    };
    uncle.basket.fish = basket;
    let badge_text = format!("{}/{}", uncle.basket.fish.len(), uncle.basket.capacity);

    commands
        .spawn((
            uncle,
            SpriteBundle {
                texture: ui.uncle(uncle_type),
                transform: Transform::from_xyz(tile_pos.x, tile_pos.y + UNCLE_DRAW_LIFT, 2.0),
                sprite: Sprite {
                    custom_size: Some(UNCLE_DRAW_SIZE),
                    flip_x: fishing::faces_left(facing),
                    ..default()
                },
                ..default()
            },
        ))
        .with_children(|parent| {
            // Rod, line and bobber, centered on the tile (undo the sprite lift).
            parent.spawn((SpriteBundle {
                texture: world_art.rod(facing),
                transform: Transform::from_xyz(0.0, -UNCLE_DRAW_LIFT, 0.1),
                sprite: Sprite {
                    custom_size: Some(Vec2::splat(fishing::OVERLAY_PX as f32 * PIXEL_SCALE)),
                    ..default()
                },
                ..default()
            }, RodOverlay));
            // Basket badge over the hat.
            parent
                .spawn(SpriteBundle {
                    sprite: Sprite {
                        color: palette::BG.with_alpha(0.9),
                        custom_size: Some(BADGE_SIZE),
                        ..default()
                    },
                    transform: Transform::from_xyz(0.0, UNCLE_DRAW_SIZE.y / 2.0 + 8.0, 3.0),
                    ..default()
                })
                .with_children(|badge| {
                    badge.spawn((
                        Text2dBundle {
                            text: Text::from_section(
                                badge_text,
                                TextStyle { font: ui.display.clone(), font_size: 16.0, color: palette::GOLD },
                            ),
                            transform: Transform::from_xyz(0.0, 1.0, 0.1),
                            ..default()
                        },
                        UncleBadge,
                    ));
                });
        });
}

/// Digs a shrimp pond on a steppe tile.
pub(crate) fn spawn_shrimp_pond(
    commands: &mut Commands,
    world_art: &WorldArt,
    tile_pos: Vec2,
    x: usize,
    y: usize,
    euro_shrimp_units: u32,
) {
    commands.spawn((
        ShrimpPond {
            x,
            y,
            euro_shrimp_units,
            harvest_timer: Timer::from_seconds(SHRIMP_HARVEST_SECONDS, TimerMode::Repeating),
        },
        SpriteBundle {
            texture: world_art.pond_frames[0].clone(),
            transform: Transform::from_xyz(tile_pos.x, tile_pos.y, 1.0),
            sprite: Sprite {
                custom_size: Some(Vec2::splat(shrimp::POND_PX as f32 * PIXEL_SCALE)),
                ..default()
            },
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

/// Left click: bonk a raider, select the uncle on that tile, hire the chosen uncle onto an
/// empty coast tile, or dig a shrimp pond on an empty steppe tile.
pub fn handle_board_click(
    mouse_button: Res<ButtonInput<MouseButton>>,
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform)>,
    tiles_q: Query<(&Tile, &Transform)>,
    uncles_q: Query<(Entity, &Uncle)>,
    ponds_q: Query<&ShrimpPond>,
    mut commands: Commands,
    ui: Res<UiAssets>,
    world_art: Res<WorldArt>,
    mut game_state: ResMut<GameState>,
    selected_build: Res<SelectedBuild>,
    selected_marker_q: Query<Entity, With<SelectedUncleMarker>>,
    mut pond_built: EventWriter<ShrimpPondBuiltEvent>,
    raiders_q: Query<(Entity, &Transform), With<Raider>>,
    mut bonked: EventWriter<RaiderBonkedEvent>,
    market_q: Query<&MarketTile>,
) {
    if !mouse_button.just_pressed(MouseButton::Left) {
        return;
    }

    let window = windows.single();
    let (camera, camera_transform) = camera_q.single();
    let Some(cursor_position) = window.cursor_position() else { return };
    let Some(world_pos) = camera.viewport_to_world_2d(camera_transform, cursor_position) else { return };

    // Raiders float above everything: a click on one is a bonk, nothing else.
    if let Some((raider, _)) = raiders_q
        .iter()
        .filter(|(_, t)| t.translation.truncate().distance(world_pos) <= RAIDER_CLICK_RADIUS)
        .min_by(|(_, a), (_, b)| {
            a.translation.truncate().distance(world_pos).total_cmp(&b.translation.truncate().distance(world_pos))
        })
    {
        bonked.send(RaiderBonkedEvent { raider });
        return;
    }

    let Some((tile, tile_transform)) = tiles_q
        .iter()
        .find(|(_, t)| point_in_square(world_pos, t.translation.truncate(), TILE_SIZE / 2.0))
    else {
        return;
    };

    // An uncle here, or walking past right here: select them.
    let walker_here = uncles_q
        .iter()
        .find(|(_, u)| u.trip != UncleTrip::Fishing && point_in_square(world_pos, u.pos, TILE_SIZE / 2.0));
    if let Some((uncle_entity, _)) = walker_here.or_else(|| uncles_q.iter().find(|(_, u)| u.x == tile.x && u.y == tile.y)) {
        for entity in selected_marker_q.iter() {
            commands.entity(entity).remove::<SelectedUncleMarker>();
        }
        commands.entity(uncle_entity).insert(SelectedUncleMarker);
        return;
    }

    // Nothing gets built on the market stall.
    if market_q.iter().any(|m| m.x == tile.x && m.y == tile.y) {
        return;
    }

    let uncle_type = match selected_build.0 {
        BuildSelection::Uncle(uncle_type) => uncle_type,
        BuildSelection::ShrimpPond => {
            // Ponds go on steppe, away from the water.
            let taken = ponds_q.iter().any(|p| p.x == tile.x && p.y == tile.y);
            if tile.tile_type != TileType::InlandLand || taken || game_state.gold < SHRIMP_POND_COST {
                return;
            }
            game_state.gold -= SHRIMP_POND_COST;
            spawn_shrimp_pond(
                &mut commands,
                &world_art,
                tile_transform.translation.truncate(),
                tile.x,
                tile.y,
                SHRIMP_POND_UNITS,
            );
            pond_built.send(ShrimpPondBuiltEvent { x: tile.x, y: tile.y, cost: SHRIMP_POND_COST });
            return;
        }
    };

    // Uncles can only fish from land that touches water.
    if tile.tile_type != TileType::CoastalLand {
        return;
    }

    let cost = uncle_type.cost();
    if game_state.gold < cost {
        return;
    }

    let is_water = |x: i32, y: i32| {
        tiles_q.iter().any(|(t, _)| {
            t.x as i32 == x && t.y as i32 == y && t.tile_type == TileType::Water
        })
    };
    let facing = choose_facing(tile.x, tile.y, is_water);

    game_state.gold -= cost;
    spawn_uncle(
        &mut commands,
        &ui,
        &world_art,
        uncle_type,
        tile_transform.translation.truncate(),
        tile.x,
        tile.y,
        facing,
        Vec::new(),
    );
}

/// Keeps each uncle's "n/cap" badge current; ember when the basket is full.
pub fn update_uncle_badges(
    uncles_q: Query<(&Uncle, &Children), Changed<Uncle>>,
    children_q: Query<&Children>,
    mut badge_q: Query<&mut Text, With<UncleBadge>>,
) {
    for (uncle, children) in uncles_q.iter() {
        for &child in children.iter() {
            let Ok(grandchildren) = children_q.get(child) else { continue };
            for &gc in grandchildren.iter() {
                if let Ok(mut text) = badge_q.get_mut(gc) {
                    text.sections[0].value = format!("{}/{}", uncle.basket.fish.len(), uncle.basket.capacity);
                    text.sections[0].style.color = if uncle.basket.is_full() { palette::ALERT } else { palette::GOLD };
                }
            }
        }
    }
}

/// Moves the saffron corner brackets onto the selected uncle's tile.
pub fn update_selection_bracket(
    mut commands: Commands,
    world_art: Res<WorldArt>,
    selected_q: Query<&Uncle, With<SelectedUncleMarker>>,
    mut bracket_q: Query<(&mut Transform, &mut Visibility), With<SelectionBracket>>,
) {
    let Ok((mut transform, mut visibility)) = bracket_q.get_single_mut() else {
        commands.spawn((
            SpriteBundle {
                texture: world_art.selection_bracket.clone(),
                sprite: Sprite { custom_size: Some(Vec2::splat(TILE_SIZE)), ..default() },
                visibility: Visibility::Hidden,
                ..default()
            },
            SelectionBracket,
        ));
        return;
    };
    match selected_q.get_single() {
        Ok(uncle) => {
            // Follows the uncle on their walk to market and back.
            transform.translation = uncle.pos.extend(if uncle.trip == UncleTrip::Fishing { 1.5 } else { 2.55 });
            *visibility = Visibility::Visible;
        }
        Err(_) => *visibility = Visibility::Hidden,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_sideways_water_then_diagonal_then_vertical() {
        assert_eq!(choose_facing(5, 5, |x, y| (x, y) == (4, 5) || (x, y) == (5, 6)), IVec2::NEG_X);
        assert_eq!(choose_facing(5, 5, |x, y| (x, y) == (6, 4)), IVec2::new(1, -1));
        assert_eq!(choose_facing(5, 5, |x, y| (x, y) == (5, 6)), IVec2::Y);
    }
}
