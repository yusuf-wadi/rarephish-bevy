//! Shrimp farms: pond harvest ticks, the Shrimp Index V3 price walk, selling
//! futures (V) and deploying chum (C).

use bevy::prelude::*;
use crate::art::WorldArt;
use crate::components::{ChumButton, SellShrimpButton, ShrimpPond};
use crate::constants::*;
use crate::events::{ChumBlockedEvent, ChumDeployedEvent, ShrimpSoldEvent};
use crate::resources::{ActiveLoreEvent, GameState, LoreEventDirector, ShrimpMarket, WorldSeed};

/// Each pond adds biomass on its harvest tick, and its shrimp shuffle about.
pub fn shrimp_production_system(
    mut ponds_q: Query<(&mut ShrimpPond, &mut Handle<Image>)>,
    mut market: ResMut<ShrimpMarket>,
    world_art: Res<WorldArt>,
    time: Res<Time>,
) {
    for (mut pond, mut texture) in ponds_q.iter_mut() {
        pond.harvest_timer.tick(time.delta());
        let harvests = pond.harvest_timer.times_finished_this_tick();
        if harvests == 0 {
            continue;
        }
        market.biomass_tons += harvests as f32 * pond.euro_shrimp_units as f32 * SHRIMP_TONS_PER_UNIT;
        if harvests % 2 == 1 {
            let [a, b] = &world_art.pond_frames;
            *texture = if *texture == *a { b.clone() } else { a.clone() };
        }
    }
}

/// The Index V3 price takes a seeded step every SHRIMP_PRICE_TICK_SECONDS,
/// except while Rotterdam Coding Shrimp pins it.
pub fn shrimp_price_system(
    mut market: ResMut<ShrimpMarket>,
    mut world_seed: ResMut<WorldSeed>,
    director: Res<LoreEventDirector>,
    time: Res<Time>,
) {
    market.price_tick_timer.tick(time.delta());
    // Rotterdam holds the price at its spike until the event ends.
    if director.is(ActiveLoreEvent::RotterdamCodingShrimp) {
        return;
    }
    for _ in 0..market.price_tick_timer.times_finished_this_tick() {
        market.step_price(&mut world_seed.rng);
    }
}

/// Counts the chum buff down.
pub fn chum_buff_system(mut market: ResMut<ShrimpMarket>, time: Res<Time>) {
    if market.chum_buff_remaining > 0.0 {
        market.chum_buff_remaining = (market.chum_buff_remaining - time.delta_seconds()).max(0.0);
    }
}

/// V or the Sell button sells all biomass; C or the Chum button burns 50 tons
/// for a luck boost. Neither touches the fish cash-out cooldown.
pub fn shrimp_market_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    sell_q: Query<&Interaction, (Changed<Interaction>, With<SellShrimpButton>)>,
    chum_q: Query<&Interaction, (Changed<Interaction>, With<ChumButton>)>,
    mut market: ResMut<ShrimpMarket>,
    mut game_state: ResMut<GameState>,
    mut sold: EventWriter<ShrimpSoldEvent>,
    mut chum_deployed: EventWriter<ChumDeployedEvent>,
    mut chum_blocked: EventWriter<ChumBlockedEvent>,
) {
    if keyboard.just_pressed(KeyCode::KeyV) || sell_q.iter().any(|i| *i == Interaction::Pressed) {
        let price = market.index_v3_price;
        if let Some((tons, gold)) = market.sell_futures() {
            game_state.gold += gold;
            sold.send(ShrimpSoldEvent { tons, price, gold_earned: gold });
        }
    }

    if keyboard.just_pressed(KeyCode::KeyC) || chum_q.iter().any(|i| *i == Interaction::Pressed) {
        let tons_have = market.biomass_tons;
        if market.deploy_chum() {
            chum_deployed.send(ChumDeployedEvent { seconds_remaining: market.chum_buff_remaining });
        } else {
            chum_blocked.send(ChumBlockedEvent { tons_have, tons_needed: CHUM_COST_TONS });
        }
    }
}
