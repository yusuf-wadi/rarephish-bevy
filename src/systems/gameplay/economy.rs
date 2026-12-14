use bevy::prelude::*;
use crate::components::{CashOutAllButton, CashOutButton, SelectedUncleMarker, Uncle};
use crate::constants::*;
use crate::events::{CashOutBlockedEvent, CashOutEvent, CashOutScope, FishDiscardedEvent};
use crate::resources::{GameState, LoreEventDirector};

/// Remove lowest value fish from selected uncle's basket (R key)
/// Strategic use: free up space for potentially better fish
pub fn remove_fish_from_basket(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut uncles_q: Query<(Entity, &mut Uncle), With<SelectedUncleMarker>>,
    mut discarded_events: EventWriter<FishDiscardedEvent>,
) {
    if !keyboard.just_pressed(KeyCode::KeyR) {
        return;
    }

    for (entity, mut uncle) in uncles_q.iter_mut() {
        let lowest_idx = uncle.basket.fish
            .iter()
            .enumerate()
            .min_by_key(|(_, fish)| fish.value)
            .map(|(idx, _)| idx);

        if let Some(idx) = lowest_idx {
            let fish = uncle.basket.fish.remove(idx);
            discarded_events.send(FishDiscardedEvent { uncle: entity, fish });
        }
    }
}

/// Shared gate for cash-outs: the cooldown must be up.
fn cash_out_allowed(game_state: &GameState, blocked_events: &mut EventWriter<CashOutBlockedEvent>) -> bool {
    if game_state.cash_out_cooldown > 0.0 {
        blocked_events.send(CashOutBlockedEvent { seconds_left: game_state.cash_out_cooldown });
        return false;
    }
    true
}

/// Pays out gold, raises the multiplier and starts the cooldown.
/// `event_mult` is the lore event's cut (0.5 during a Boot Market Crash).
fn apply_cash_out(
    scope: CashOutScope,
    base_value: u32,
    fish_count: u32,
    event_mult: f32,
    game_state: &mut GameState,
    cash_out_events: &mut EventWriter<CashOutEvent>,
) {
    let gold_earned = (base_value as f32 * game_state.multiplier * event_mult) as u32;
    game_state.gold += gold_earned;
    game_state.fish_count += fish_count;
    game_state.multiplier = (game_state.multiplier + MULTIPLIER_INCREMENT).min(MAX_MULTIPLIER);
    game_state.cash_out_cooldown = CASH_OUT_COOLDOWN;

    cash_out_events.send(CashOutEvent {
        scope,
        fish_count,
        gold_earned,
    });
}

/// Cash out selected uncle's basket (Space or the Cash Out button)
pub fn cash_out_selected_uncle(
    keyboard: Res<ButtonInput<KeyCode>>,
    button_q: Query<&Interaction, (Changed<Interaction>, With<CashOutButton>)>,
    director: Res<LoreEventDirector>,
    mut uncles_q: Query<&mut Uncle, With<SelectedUncleMarker>>,
    mut game_state: ResMut<GameState>,
    mut cash_out_events: EventWriter<CashOutEvent>,
    mut blocked_events: EventWriter<CashOutBlockedEvent>,
) {
    let clicked = button_q.iter().any(|i| *i == Interaction::Pressed);
    if !keyboard.just_pressed(KeyCode::Space) && !clicked {
        return;
    }
    if !cash_out_allowed(&game_state, &mut blocked_events) {
        return;
    }

    for mut uncle in uncles_q.iter_mut() {
        if uncle.basket.fish.is_empty() {
            continue;
        }

        let total_value = uncle.basket.total_value();
        let fish_count = uncle.basket.fish.len() as u32;
        uncle.basket.cash_out();

        apply_cash_out(
            CashOutScope::SelectedUncle,
            total_value,
            fish_count,
            director.cash_out_mult(),
            &mut game_state,
            &mut cash_out_events,
        );
        break;
    }
}

/// Cash out ALL uncles at once (A or the Cash Out All button)
pub fn cash_out_all_uncles(
    keyboard: Res<ButtonInput<KeyCode>>,
    button_q: Query<&Interaction, (Changed<Interaction>, With<CashOutAllButton>)>,
    director: Res<LoreEventDirector>,
    mut uncles_q: Query<&mut Uncle>,
    mut game_state: ResMut<GameState>,
    mut cash_out_events: EventWriter<CashOutEvent>,
    mut blocked_events: EventWriter<CashOutBlockedEvent>,
) {
    let clicked = button_q.iter().any(|i| *i == Interaction::Pressed);
    if !keyboard.just_pressed(KeyCode::KeyA) && !clicked {
        return;
    }
    if !cash_out_allowed(&game_state, &mut blocked_events) {
        return;
    }

    let mut total_value = 0;
    let mut total_fish = 0;

    for mut uncle in uncles_q.iter_mut() {
        if !uncle.basket.fish.is_empty() {
            total_value += uncle.basket.total_value();
            total_fish += uncle.basket.fish.len() as u32;
            uncle.basket.cash_out();
        }
    }

    if total_fish > 0 {
        apply_cash_out(
            CashOutScope::AllUncles,
            total_value,
            total_fish,
            director.cash_out_mult(),
            &mut game_state,
            &mut cash_out_events,
        );
    }
}

/// Updates the cash out cooldown timer
pub fn cooldown_update_system(
    mut game_state: ResMut<GameState>,
    time: Res<Time>,
) {
    if game_state.cash_out_cooldown > 0.0 {
        game_state.cash_out_cooldown -= time.delta_seconds();
        game_state.cash_out_cooldown = game_state.cash_out_cooldown.max(0.0);
    }
}
