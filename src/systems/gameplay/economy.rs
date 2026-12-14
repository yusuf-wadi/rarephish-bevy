use bevy::prelude::*;
use crate::components::{CashOutAllButton, CashOutButton, MarketTile, SelectedUncleMarker, ShrimpPond, Uncle, UncleState};
use crate::events::{CashOutBlockedEvent, CashOutBlockedReason, FishDiscardedEvent, HaulDispatchedEvent};
use crate::resources::{LandLease, Roads, TileGrid};
use super::market::send_to_market;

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

fn pond_tiles(ponds_q: &Query<&ShrimpPond>) -> Vec<IVec2> {
    ponds_q.iter().map(|p| IVec2::new(p.x as i32, p.y as i32)).collect()
}

/// Sends the selected uncle to the Rare Fish Market (Space or the button).
/// They sell when they get there; fish keep getting restless on the walk.
#[allow(clippy::too_many_arguments)]
pub fn cash_out_selected_uncle(
    keyboard: Res<ButtonInput<KeyCode>>,
    button_q: Query<&Interaction, (Changed<Interaction>, With<CashOutButton>)>,
    mut uncles_q: Query<(Entity, &mut Uncle), With<SelectedUncleMarker>>,
    market_q: Query<&MarketTile>,
    ponds_q: Query<&ShrimpPond>,
    grid: Res<TileGrid>,
    lease: Res<LandLease>,
    roads: Res<Roads>,
    mut blocked_events: EventWriter<CashOutBlockedEvent>,
    mut dispatched: EventWriter<HaulDispatchedEvent>,
) {
    let clicked = button_q.iter().any(|i| *i == Interaction::Pressed);
    if !keyboard.just_pressed(KeyCode::Space) && !clicked {
        return;
    }
    let Ok(&market) = market_q.get_single() else { return };
    let ponds = pond_tiles(&ponds_q);
    for (entity, mut uncle) in uncles_q.iter_mut() {
        let reason = match uncle.state {
            UncleState::ToMarket | UncleState::Returning => Some(CashOutBlockedReason::OnTheRoad),
            UncleState::Fishing if uncle.basket.fish.is_empty() => Some(CashOutBlockedReason::EmptyBasket),
            UncleState::Fishing => None,
        };
        match reason {
            Some(reason) => {
                blocked_events.send(CashOutBlockedEvent { reason });
            }
            None => {
                let fish_count = uncle.basket.fish.len();
                if send_to_market(&mut uncle, &grid, market, &ponds, &roads, &lease) {
                    dispatched.send(HaulDispatchedEvent { uncle: entity, fish_count });
                }
            }
        }
    }
}

/// Sends every uncle who is fishing and has fish (A or the button).
pub fn cash_out_all_uncles(
    keyboard: Res<ButtonInput<KeyCode>>,
    button_q: Query<&Interaction, (Changed<Interaction>, With<CashOutAllButton>)>,
    mut uncles_q: Query<(Entity, &mut Uncle)>,
    market_q: Query<&MarketTile>,
    ponds_q: Query<&ShrimpPond>,
    grid: Res<TileGrid>,
    lease: Res<LandLease>,
    roads: Res<Roads>,
    mut dispatched: EventWriter<HaulDispatchedEvent>,
) {
    let clicked = button_q.iter().any(|i| *i == Interaction::Pressed);
    if !keyboard.just_pressed(KeyCode::KeyA) && !clicked {
        return;
    }
    let Ok(&market) = market_q.get_single() else { return };
    let ponds = pond_tiles(&ponds_q);
    for (entity, mut uncle) in uncles_q.iter_mut() {
        let fish_count = uncle.basket.fish.len();
        if send_to_market(&mut uncle, &grid, market, &ponds, &roads, &lease) {
            dispatched.send(HaulDispatchedEvent { uncle: entity, fish_count });
        }
    }
}
