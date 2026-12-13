use bevy::prelude::*;
use crate::events::{CashOutBlockedEvent, CashOutEvent, CashOutScope, FishDiscardedEvent, FishDiscoveredEvent};

/// Prints the same console messages the game always has, now driven by events.
/// Catch and escape events are not logged (they never were); they're there for
/// future UI toasts, sound and FishDex tracking.
pub fn log_gameplay_events(
    mut discarded: EventReader<FishDiscardedEvent>,
    mut cash_outs: EventReader<CashOutEvent>,
    mut blocked: EventReader<CashOutBlockedEvent>,
    mut discovered: EventReader<FishDiscoveredEvent>,
) {
    for ev in discovered.read() {
        let synergy = if ev.fish.synergy { " (synergy x2)" } else { "" };
        println!("📖 New FishDex entry: {} [{}] {}g{}", ev.fish.name, ev.fish.rarity.name(), ev.fish.value, synergy);
    }

    for ev in discarded.read() {
        println!("🗑️ Removed {} ({}g) to make space", ev.fish.name, ev.fish.value);
    }

    for ev in cash_outs.read() {
        let label = match ev.scope {
            CashOutScope::SelectedUncle => "",
            CashOutScope::AllUncles => "ALL: ",
        };
        println!(
            "💰 Cashed out {}{} fish for {}g! Remaining: {}/{}",
            label, ev.fish_count, ev.gold_earned, ev.cashouts_remaining, ev.max_cashouts_per_day
        );
    }

    for ev in blocked.read() {
        println!("❌ No cash-outs remaining! Wait for day {} ({})", ev.next_day, ev.time_string);
    }
}
