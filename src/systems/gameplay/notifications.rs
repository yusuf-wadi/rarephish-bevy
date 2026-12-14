use bevy::prelude::*;
use crate::events::{
    CashOutBlockedEvent, CashOutEvent, CashOutScope, ChumBlockedEvent, ChumDeployedEvent, FishDiscardedEvent,
    FishDiscoveredEvent, LoreEventEnded, LoreEventStarted, RaidStartedEvent, RaiderEscapedEvent, ShrimpPondBuiltEvent, ShrimpSoldEvent,
};

/// Prints the same console messages the game always has, now driven by events.
/// Catch and escape events are not logged (they never were); they're there for
/// future UI toasts, sound and FishDex tracking.
pub fn log_gameplay_events(
    mut discarded: EventReader<FishDiscardedEvent>,
    mut cash_outs: EventReader<CashOutEvent>,
    mut blocked: EventReader<CashOutBlockedEvent>,
    mut discovered: EventReader<FishDiscoveredEvent>,
    mut ponds: EventReader<ShrimpPondBuiltEvent>,
    mut shrimp_sales: EventReader<ShrimpSoldEvent>,
    mut chum: EventReader<ChumDeployedEvent>,
    mut chum_blocked: EventReader<ChumBlockedEvent>,
    mut lore_started: EventReader<LoreEventStarted>,
    mut lore_ended: EventReader<LoreEventEnded>,
    mut raids: EventReader<RaidStartedEvent>,
    mut raider_escapes: EventReader<RaiderEscapedEvent>,
) {
    for ev in raids.read() {
        println!("🌀 A rift opens: {} Wind Maxer(s) from Dimension Z incoming!", ev.raiders);
    }
    for ev in raider_escapes.read() {
        println!("🌀 A Wind Maxer got away with {}", ev.loot);
    }
    for ev in lore_started.read() {
        println!("⚡ {}: {}", ev.event.title(), ev.event.detail());
    }
    for ev in lore_ended.read() {
        println!("🌤️ {} is over", ev.event.title());
    }
    for ev in ponds.read() {
        println!("🦐 Shrimp pond dug at ({}, {}) for {}g", ev.x, ev.y, ev.cost);
    }
    for ev in shrimp_sales.read() {
        println!("📈 Sold {:.1}t of shrimp futures at {:.2}g/t for {}g", ev.tons, ev.price, ev.gold_earned);
    }
    for ev in chum.read() {
        println!("🪣 Chum deployed: rare parts boosted for {:.0}s", ev.seconds_remaining);
    }
    for ev in chum_blocked.read() {
        println!("🪣 Not enough biomass for chum ({:.1}/{:.0}t)", ev.tons_have, ev.tons_needed);
    }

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
