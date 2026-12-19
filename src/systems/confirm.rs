//! A small AzTech confirm pad for spends you can't take back: hiring into a
//! dock, building a dock, leasing the next stretch of coast. It shows the
//! thing, its price and two keys. Enter or OK confirms; Escape, X or a click
//! off the pad cancels.

use bevy::prelude::*;
use crate::art::UiAssets;
use crate::components::{BlocksPointer, TileAction};
use crate::events::TileActionEvent;
use crate::resources::{GameState, LandLease, Pointer};
use crate::systems::gameplay::Docks;
use crate::systems::hud::{bevel, keycap, screen, screws, text, C_AMBER, C_CASE, C_CREAM, C_LO, C_PHOS, C_RED};

/// The spend waiting on a yes.
#[derive(Resource, Default, Debug)]
pub struct PendingConfirm {
    pub action: Option<TileAction>,
    pub tile: UVec2,
    /// Window pixels the pad hangs from.
    pub screen: Vec2,
    pub dirty: bool,
}

impl PendingConfirm {
    pub fn ask(&mut self, action: TileAction, tile: UVec2, screen: Vec2) {
        self.action = Some(action);
        self.tile = tile;
        self.screen = screen;
        self.dirty = true;
    }

    pub fn clear(&mut self) {
        if self.action.is_some() {
            self.action = None;
            self.dirty = true;
        }
    }

    pub fn open(&self) -> bool {
        self.action.is_some()
    }
}

#[derive(Component)]
pub struct ConfirmRoot;

#[derive(Component)]
pub struct ConfirmYes;

#[derive(Component)]
pub struct ConfirmNo;

/// What the pad shows for an action: icon, price.
fn face(action: TileAction, ui: &UiAssets, docks: &Docks, lease: &LandLease, gs: &GameState) -> Option<(Handle<Image>, u32)> {
    Some(match action {
        TileAction::HireAtDock(_, u) => (ui.uncle(u), gs.hire_cost(u)),
        TileAction::BuildDock(_) => (ui.pier_icon.clone(), docks.next_cost()),
        TileAction::LeaseRing => (ui.lease_icon.clone(), lease.next_cost()?),
        _ => return None,
    })
}

/// Keys and clicks on the pad.
#[allow(clippy::too_many_arguments)]
pub fn confirm_input(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    mut mouse: ResMut<ButtonInput<MouseButton>>,
    pointer: Res<Pointer>,
    mut pending: ResMut<PendingConfirm>,
    yes_q: Query<&Interaction, (Changed<Interaction>, With<ConfirmYes>)>,
    no_q: Query<&Interaction, (Changed<Interaction>, With<ConfirmNo>)>,
    mut actions: EventWriter<TileActionEvent>,
) {
    let Some(action) = pending.action else { return };
    let yes = keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]) || yes_q.iter().any(|i| *i == Interaction::Pressed);
    let key_no = keys.any_just_pressed([KeyCode::Escape, KeyCode::KeyX, KeyCode::Backspace]);
    let click_off = mouse.any_just_pressed([MouseButton::Left, MouseButton::Right]) && !pointer.over_ui;
    let no = key_no || click_off || no_q.iter().any(|i| *i == Interaction::Pressed);
    // The pad eats the keys and the click that answer it, so nothing behind
    // it (disarming, closing menus, selecting) fires on the same press.
    for k in [KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Escape, KeyCode::KeyX, KeyCode::Backspace] {
        keys.clear_just_pressed(k);
    }
    if click_off {
        mouse.clear_just_pressed(MouseButton::Left);
        mouse.clear_just_pressed(MouseButton::Right);
    }
    if yes {
        actions.send(TileActionEvent { x: pending.tile.x, y: pending.tile.y, action });
        pending.clear();
    } else if no {
        pending.clear();
    }
}

/// Builds or tears down the pad; greys the OK key when gold runs short.
#[allow(clippy::too_many_arguments)]
pub fn sync_confirm(
    mut commands: Commands,
    mut pending: ResMut<PendingConfirm>,
    ui: Res<UiAssets>,
    docks: Res<Docks>,
    lease: Res<LandLease>,
    game_state: Res<GameState>,
    old: Query<Entity, With<ConfirmRoot>>,
    mut yes_q: Query<&mut BorderColor, With<ConfirmYes>>,
) {
    if let Some(action) = pending.action {
        if let Some((_, cost)) = face(action, &ui, &docks, &lease, &game_state) {
            let short = game_state.gold < cost;
            for mut b in yes_q.iter_mut() {
                let c = if short { C_RED } else { C_PHOS };
                if b.0 != c {
                    b.0 = c;
                }
            }
        }
    }
    if !pending.dirty {
        return;
    }
    pending.dirty = false;
    for e in old.iter() {
        commands.entity(e).despawn_recursive();
    }
    let Some(action) = pending.action else { return };
    let Some((icon, cost)) = face(action, &ui, &docks, &lease, &game_state) else {
        pending.action = None;
        return;
    };
    let (w, h) = (176.0, 128.0);
    let left = (pending.screen.x - w * 0.5).clamp(8.0, 1400.0 - w - 8.0);
    let top = (pending.screen.y - h - 18.0).clamp(8.0, 900.0 - h - 8.0);
    let short = game_state.gold < cost;
    commands
        .spawn((
            NodeBundle {
                style: Style {
                    position_type: PositionType::Absolute,
                    left: Val::Px(left),
                    top: Val::Px(top),
                    width: Val::Px(w),
                    height: Val::Px(h),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    padding: UiRect::all(Val::Px(10.0)),
                    row_gap: Val::Px(6.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                background_color: C_CASE.into(),
                border_color: C_LO.into(),
                z_index: ZIndex::Global(60),
                ..default()
            },
            ConfirmRoot,
            BlocksPointer,
            Interaction::default(),
        ))
        .with_children(|pad| {
            bevel(pad, 3.0, true);
            screws(pad);
            pad.spawn(screen(Style {
                width: Val::Percent(100.0),
                height: Val::Px(52.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                column_gap: Val::Px(10.0),
                ..default()
            }))
            .with_children(|s| {
                s.spawn(ImageBundle { image: UiImage::new(icon), style: Style { width: Val::Px(40.0), height: Val::Px(40.0), ..default() }, ..default() });
                s.spawn(text(format!("{cost}g"), &ui.lcd, 24.0, if short { C_RED } else { C_AMBER }));
            });
            pad.spawn(NodeBundle { style: Style { column_gap: Val::Px(10.0), ..default() }, ..default() }).with_children(|row| {
                let key = |w: f32| keycap(Style { width: Val::Px(w), height: Val::Px(36.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() });
                row.spawn((key(84.0), ConfirmYes)).with_children(|k| {
                    bevel(k, 2.0, true);
                    k.spawn(text("OK", &ui.display, 14.0, C_CREAM));
                });
                row.spawn((key(46.0), ConfirmNo)).with_children(|k| {
                    bevel(k, 2.0, true);
                    k.spawn(text("X", &ui.display, 14.0, C_RED));
                });
            });
        });
    for mut b in yes_q.iter_mut() {
        b.0 = if short { C_RED } else { C_PHOS };
    }
}

/// While the R&D board (or another scene) covers the coast, or the confirm pad
/// is up, the coast's hotkeys go quiet so nothing fires behind them.
pub fn gate_board_keys(
    mut keys: ResMut<ButtonInput<KeyCode>>,
    active: Res<crate::systems::hud::ActiveTab>,
    pending: Res<PendingConfirm>,
) {
    if active.0 == crate::systems::hud::Tab::Coast && !pending.open() {
        return;
    }
    const BOARD_KEYS: [KeyCode; 18] = [
        KeyCode::Space,
        KeyCode::KeyA,
        KeyCode::KeyR,
        KeyCode::KeyL,
        KeyCode::KeyG,
        KeyCode::KeyV,
        KeyCode::KeyC,
        KeyCode::KeyP,
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
        KeyCode::Digit0,
    ];
    for k in BOARD_KEYS {
        keys.clear_just_pressed(k);
    }
    // The pad owns Escape while it's up; U still swaps scenes otherwise.
    if pending.open() {
        keys.clear_just_pressed(KeyCode::KeyU);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ask_and_clear() {
        let mut p = PendingConfirm::default();
        assert!(!p.open());
        p.ask(TileAction::LeaseRing, UVec2::ZERO, Vec2::ZERO);
        assert!(p.open() && p.dirty);
        p.dirty = false;
        p.clear();
        assert!(!p.open() && p.dirty);
    }
}
