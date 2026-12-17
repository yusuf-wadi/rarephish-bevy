//! Gameplay events.
//!
//! Core systems emit these instead of reaching into presentation code, so UI
//! notifications, sound, logging or a future FishDex can react without touching
//! the fishing and economy math.

use bevy::prelude::*;
use crate::components::Fish;

/// An uncle pulled a fish into their basket.
#[allow(dead_code)] // `uncle` is unused until per-uncle catch toasts land
#[derive(Event, Clone)]
pub struct FishCaughtEvent {
    pub uncle: Entity,
    pub fish: Fish,
}

/// A fish slipped out of an uncle's basket before cash-out.
#[allow(dead_code)] // no reader yet; escape toasts will consume it
#[derive(Event, Clone)]
pub struct FishEscapedEvent {
    pub uncle: Entity,
    pub fish: Fish,
}

/// The player threw a fish back (R key) to free basket space.
#[allow(dead_code)] // `uncle` is unused until per-uncle UI feedback lands
#[derive(Event, Clone)]
pub struct FishDiscardedEvent {
    pub uncle: Entity,
    pub fish: Fish,
}

/// A fish combination was caught for the first time this run.
#[derive(Event, Clone)]
pub struct FishDiscoveredEvent {
    pub fish: Fish,
}

/// An uncle reached the Rare Fish Market and sold their basket.
#[derive(Event, Clone, Debug)]
pub struct CashOutEvent {
    pub fish_count: u32,
    pub gold_earned: u32,
}

/// Why the selected uncle couldn't be sent to market.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CashOutBlockedReason {
    /// Already walking to market or back.
    OnTheRoad,
    EmptyBasket,
}

/// Space or Cash Out was pressed but the selected uncle can't go.
#[derive(Event, Clone, Debug)]
pub struct CashOutBlockedEvent {
    pub reason: CashOutBlockedReason,
}

/// A shrimp pond was dug on a steppe tile.
#[derive(Event, Clone, Debug)]
pub struct ShrimpPondBuiltEvent {
    pub x: usize,
    pub y: usize,
    pub cost: u32,
}

/// Biomass was sold on the Shrimp Index (V). Doesn't touch the fish cooldown.
#[derive(Event, Clone, Debug)]
pub struct ShrimpSoldEvent {
    pub tons: f32,
    pub price: f32,
    pub gold_earned: u32,
}

/// Chum went in the water (C): rarer parts for a while.
#[derive(Event, Clone, Debug)]
pub struct ChumDeployedEvent {
    pub seconds_remaining: f32,
}

/// C was pressed without enough biomass.
#[derive(Event, Clone, Debug)]
pub struct ChumBlockedEvent {
    pub tons_have: f32,
    pub tons_needed: f32,
}

/// A lore event began.
#[derive(Event, Clone, Debug)]
pub struct LoreEventStarted {
    pub event: crate::resources::ActiveLoreEvent,
}

/// A lore event ran its course.
#[derive(Event, Clone, Debug)]
pub struct LoreEventEnded {
    pub event: crate::resources::ActiveLoreEvent,
}

/// Wind Maxers came through a rift.
#[derive(Event, Clone, Debug)]
pub struct RaidStartedEvent {
    pub raiders: usize,
}

/// The player clicked a Zara Wind Maxing turbine.
#[derive(Event, Clone, Debug)]
pub struct TurbineHitEvent {
    pub turbine: Entity,
}

/// G: the Bulgarian Ghost Army was called. `rebound` is the demand peak it set.
#[derive(Event, Clone, Debug)]
pub struct GhostArmyCalledEvent {
    pub rebound: f32,
    pub broke_crash: bool,
}

/// The player clicked a raider.
#[derive(Event, Clone, Debug)]
pub struct RaiderBonkedEvent {
    pub raider: Entity,
}

/// Damage to a Zara employee, from a click, a guard, a launcher or the Ghost Army.
#[derive(Event, Clone, Debug)]
pub struct StaffHitEvent {
    pub staff: Entity,
    pub damage: u32,
}

/// One line for the AzTech Newswire (the feed in the board's corner).
#[derive(Event, Clone, Debug)]
pub struct NewswireEvent {
    pub text: String,
    pub color: Color,
}

/// A raider got its loot home.
#[derive(Event, Clone, Debug)]
pub struct RaiderEscapedEvent {
    pub loot: String,
}

/// A dozing uncle was woken into a Hustle Surge.
#[derive(Event, Clone, Debug)]
pub struct UncleWokenEvent {
    pub uncle: Entity,
}

/// An uncle nodded off at night.
#[derive(Event, Clone, Debug)]
pub struct UncleDozedEvent {
    pub uncle: Entity,
}

/// An uncle set off for the market with their basket.
#[derive(Event, Clone, Debug)]
pub struct HaulDispatchedEvent {
    pub uncle: Entity,
    pub fish_count: usize,
}

/// A tile-menu entry was picked for tile (x, y).
#[derive(Event, Clone, Debug)]
pub struct TileActionEvent {
    pub x: u32,
    pub y: u32,
    pub action: crate::components::TileAction,
}

/// A new ring of land was leased.
#[derive(Event, Clone, Debug)]
pub struct LandLeasedEvent {
    pub level: usize,
    pub cost: u32,
}

pub struct GameEventsPlugin;

impl Plugin for GameEventsPlugin {
    fn build(&self, app: &mut App) {
        app.add_event::<FishCaughtEvent>()
            .add_event::<FishEscapedEvent>()
            .add_event::<FishDiscardedEvent>()
            .add_event::<FishDiscoveredEvent>()
            .add_event::<CashOutEvent>()
            .add_event::<CashOutBlockedEvent>()
            .add_event::<ShrimpPondBuiltEvent>()
            .add_event::<ShrimpSoldEvent>()
            .add_event::<ChumDeployedEvent>()
            .add_event::<ChumBlockedEvent>()
            .add_event::<LoreEventStarted>()
            .add_event::<LoreEventEnded>()
            .add_event::<RaidStartedEvent>()
            .add_event::<RaiderBonkedEvent>()
            .add_event::<RaiderEscapedEvent>()
            .add_event::<StaffHitEvent>()
            .add_event::<NewswireEvent>()
            .add_event::<UncleWokenEvent>()
            .add_event::<UncleDozedEvent>()
            .add_event::<HaulDispatchedEvent>()
            .add_event::<TileActionEvent>()
            .add_event::<LandLeasedEvent>()
            .add_event::<TurbineHitEvent>()
            .add_event::<GhostArmyCalledEvent>();
    }
}
