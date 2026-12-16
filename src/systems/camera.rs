//! Two cameras: the world camera draws the board into the gap between the UI
//! panels (pan with arrows / middle-drag, zoom with the wheel), and a UI camera
//! draws the panels over the whole window.

use bevy::input::mouse::{MouseMotion, MouseWheel};
use bevy::prelude::*;
use bevy::render::camera::Viewport;
use bevy::render::view::RenderLayers;
use bevy::window::PrimaryWindow;
use crate::constants::*;
use crate::resources::LandLease;
use crate::systems::setup::{GAP, HEADER_H, LEFT_W, OUTER_PAD, RIGHT_W};
use crate::systems::tilemap::tile_world_pos;

/// The camera that sees the board.
#[derive(Component)]
pub struct WorldCamera {
    pub zoom_step: usize,
}

/// Board viewport in logical window pixels: between the side panels, under the
/// header, above the lore banner.
pub fn board_viewport_rect() -> Rect {
    let left = OUTER_PAD + LEFT_W + GAP;
    let right = 1400.0 - OUTER_PAD - RIGHT_W - GAP;
    let top = crate::systems::hud::TABS_TOP + crate::systems::hud::TABS_H + 8.0;
    let _ = (HEADER_H, OUTER_PAD);
    let bottom = 900.0 - OUTER_PAD - 68.0 - GAP;
    Rect::new(left, top, right, bottom)
}

pub fn setup_cameras(mut commands: Commands) {
    let center = lease_center(&LandLease::default());
    let mut world = Camera2dBundle::default();
    world.transform = Transform::from_xyz(center.x, center.y, 999.9);
    world.projection.scale = ZOOM_STEPS[DEFAULT_ZOOM_STEP];
    commands.spawn((world, WorldCamera { zoom_step: DEFAULT_ZOOM_STEP }));
    // UI on top; draws no sprites (render layer 1 is empty).
    commands.spawn((
        Camera2dBundle {
            camera: Camera { order: 1, clear_color: ClearColorConfig::None, ..default() },
            ..default()
        },
        IsDefaultUiCamera,
        RenderLayers::layer(1),
    ));
}

/// Keeps the world camera's viewport on the board rect (in physical pixels).
pub fn sync_world_viewport(
    windows: Query<&Window, With<PrimaryWindow>>,
    mut cams: Query<&mut Camera, With<WorldCamera>>,
) {
    let (Ok(window), Ok(mut cam)) = (windows.get_single(), cams.get_single_mut()) else { return };
    let s = window.scale_factor();
    let r = board_viewport_rect();
    let vp = Viewport {
        physical_position: UVec2::new((r.min.x * s) as u32, (r.min.y * s) as u32),
        physical_size: UVec2::new((r.width() * s) as u32, (r.height() * s) as u32),
        ..default()
    };
    if cam.viewport.as_ref().map(|v| (v.physical_position, v.physical_size)) != Some((vp.physical_position, vp.physical_size)) {
        cam.viewport = Some(vp);
    }
}

/// World-space middle of the leased area.
pub fn lease_center(lease: &LandLease) -> Vec2 {
    let (min, max) = lease.bounds();
    (tile_world_pos(min.x as usize, min.y as usize) + tile_world_pos(max.x as usize, max.y as usize)) / 2.0
}

/// Wheel zooms in steps; arrow keys and middle-drag pan. The view stays over
/// the leased land.
pub fn camera_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut wheel: EventReader<MouseWheel>,
    mut motion: EventReader<MouseMotion>,
    pointer: Res<crate::resources::Pointer>,
    lease: Res<LandLease>,
    time: Res<Time>,
    mut cams: Query<(&mut Transform, &mut OrthographicProjection, &mut WorldCamera)>,
) {
    let Ok((mut tf, mut proj, mut cam)) = cams.get_single_mut() else { return };
    let scroll: f32 = wheel.read().map(|e| e.y).sum();
    if !pointer.over_ui {
        if scroll > 0.0 && cam.zoom_step > 0 {
            cam.zoom_step -= 1;
        } else if scroll < 0.0 && cam.zoom_step + 1 < ZOOM_STEPS.len() {
            cam.zoom_step += 1;
        }
    }
    proj.scale = ZOOM_STEPS[cam.zoom_step];

    let mut pan = Vec2::ZERO;
    for (key, dir) in [
        (KeyCode::ArrowLeft, Vec2::NEG_X),
        (KeyCode::ArrowRight, Vec2::X),
        (KeyCode::ArrowUp, Vec2::Y),
        (KeyCode::ArrowDown, Vec2::NEG_Y),
    ] {
        if keys.pressed(key) {
            pan += dir;
        }
    }
    let mut delta = pan * CAMERA_PAN_SPEED * proj.scale * time.delta_seconds();
    let dragged: Vec2 = motion.read().map(|m| m.delta).sum();
    if mouse.pressed(MouseButton::Middle) {
        delta += Vec2::new(-dragged.x, dragged.y) * proj.scale;
    }
    let pos = tf.translation.truncate() + delta;
    let clamped = clamp_to_lease(pos, proj.scale, &lease);
    tf.translation.x = clamped.x;
    tf.translation.y = clamped.y;
}

/// Keeps the camera center where the view still overlaps the leased land; when
/// the land fits in the view, centers on it.
pub fn clamp_to_lease(pos: Vec2, scale: f32, lease: &LandLease) -> Vec2 {
    let (min, max) = lease.bounds();
    let lo = tile_world_pos(min.x as usize, min.y as usize) - Vec2::splat(TILE_SIZE / 2.0);
    let hi = tile_world_pos(max.x as usize, max.y as usize) + Vec2::splat(TILE_SIZE / 2.0);
    let half_view = board_viewport_rect().size() * scale / 2.0;
    let axis = |p: f32, lo: f32, hi: f32, half: f32| {
        if hi - lo <= half * 2.0 {
            (lo + hi) / 2.0
        } else {
            p.clamp(lo + half, hi - half)
        }
    };
    Vec2::new(axis(pos.x, lo.x, hi.x, half_view.x), axis(pos.y, lo.y, hi.y, half_view.y))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_basin_fits_at_default_zoom_and_view_stays_on_land() {
        let lease = LandLease::default();
        let c = lease_center(&lease);
        // 24x16 tiles at 1.5 is 768x512 screen px: inside the viewport, so pinned to center.
        assert_eq!(clamp_to_lease(c + Vec2::new(500.0, 0.0), 1.5, &lease), c);
        // Zoomed in, the camera can pan but not past the edge.
        let far = clamp_to_lease(c + Vec2::new(5000.0, 0.0), 0.75, &lease);
        assert!(far.x > c.x && far.x < c.x + 12.0 * TILE_SIZE);
    }
}
