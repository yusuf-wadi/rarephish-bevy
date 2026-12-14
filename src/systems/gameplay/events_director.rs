//! Lore event director: after a calm spell, rolls one of the guide's world
//! events from the world seed and runs it for LORE_EVENT_SECONDS.

use bevy::prelude::*;
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use crate::constants::*;
use crate::events::{LoreEventEnded, LoreEventStarted};
use crate::resources::{ActiveLoreEvent, LoreEventDirector, ShrimpMarket, WorldSeed};

/// Picks the next event, never the same one twice in a row.
pub fn roll_lore_event(rng: &mut ChaCha8Rng, previous: ActiveLoreEvent) -> ActiveLoreEvent {
    let choices: Vec<_> = ActiveLoreEvent::ALL.into_iter().filter(|e| *e != previous).collect();
    choices[rng.gen_range(0..choices.len())]
}

pub fn lore_event_director_system(
    mut director: ResMut<LoreEventDirector>,
    mut world_seed: ResMut<WorldSeed>,
    mut market: ResMut<ShrimpMarket>,
    time: Res<Time>,
    mut last_event: Local<Option<ActiveLoreEvent>>,
    mut started: EventWriter<LoreEventStarted>,
    mut ended: EventWriter<LoreEventEnded>,
) {
    if director.current_event == ActiveLoreEvent::None {
        director.next_event_cooldown.tick(time.delta());
        if !director.next_event_cooldown.finished() {
            return;
        }
        let event = roll_lore_event(&mut world_seed.rng, last_event.unwrap_or(ActiveLoreEvent::None));
        director.current_event = event;
        director.event_timer = Timer::from_seconds(LORE_EVENT_SECONDS, TimerMode::Once);
        if event == ActiveLoreEvent::RotterdamCodingShrimp {
            market.pin_price(ROTTERDAM_SHRIMP_PRICE);
        }
        started.send(LoreEventStarted { event });
        return;
    }

    director.event_timer.tick(time.delta());
    if !director.event_timer.finished() {
        return;
    }
    let event = director.current_event;
    if event == ActiveLoreEvent::RotterdamCodingShrimp {
        market.pin_price(SHRIMP_PRICE_START);
    }
    *last_event = Some(event);
    director.current_event = ActiveLoreEvent::None;
    let calm = world_seed.rng.gen_range(LORE_COOLDOWN_MIN..=LORE_COOLDOWN_MAX);
    director.next_event_cooldown = Timer::from_seconds(calm, TimerMode::Once);
    ended.send(LoreEventEnded { event });
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn never_repeats_the_last_event() {
        let mut rng = ChaCha8Rng::seed_from_u64(3);
        let mut prev = ActiveLoreEvent::None;
        let mut seen = std::collections::HashSet::new();
        for _ in 0..200 {
            let next = roll_lore_event(&mut rng, prev);
            assert_ne!(next, prev);
            assert_ne!(next, ActiveLoreEvent::None);
            seen.insert(format!("{next:?}"));
            prev = next;
        }
        assert_eq!(seen.len(), 4);
    }

    #[test]
    fn modifiers_follow_the_event() {
        let mut d = LoreEventDirector::default();
        assert_eq!((d.catch_speed_mult(), d.escape_mult(), d.cash_out_mult()), (1.0, 1.0, 1.0));
        d.current_event = ActiveLoreEvent::ZaraWindMaxingStorm;
        assert_eq!((d.catch_speed_mult(), d.escape_mult()), (STORM_CATCH_SPEED_MULT, STORM_ESCAPE_MULT));
        d.current_event = ActiveLoreEvent::GhostArmyCounterattack;
        assert_eq!((d.catch_speed_mult(), d.escape_mult()), (GHOST_ARMY_CATCH_SPEED_MULT, 1.0));
        d.current_event = ActiveLoreEvent::BootMarketCrash;
        assert_eq!(d.cash_out_mult(), BOOT_CRASH_VALUE_MULT);
    }
}
