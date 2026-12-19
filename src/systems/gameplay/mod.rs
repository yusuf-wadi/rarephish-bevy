//! Core gameplay systems, split by concern.
//!
//! - `placement`: hiring uncles into dock crews, building on plots, selecting
//! - `docks`: fixed piers, crews of four, standing orders, village plots
//! - `research`: the AzTech R&D circuit-board tech tree
//! - `fishing`: uncle timers and the 4-part modular fish roller
//! - `fishdex`: records catches and first-time discoveries
//! - `escape`: per-frame escape rolls for basket fish
//! - `shrimp`: pond harvests, Shrimp Index V3 price, futures and chum
//! - `events_director`: lore events (Boot Crash, Wind Maxing, Ghost Army, Rotterdam Shrimp)
//! - `raiders`: Wind Maxer raids from Dimension Z, bonked by clicking
//! - `market`: the Rare Fish Market stall, pathfinding and the walk to sell
//! - `mood`: dozing at night, burnout, and the Hustle Surge a click buys
//! - `pointer`: cursor tracking, hover tooltips, drag-to-market
//! - `couriers`: 5G Horse stables and couriers, Steppe Roads
//! - `staff`: Zara employees who walk in to raid; guards, launchers and interceptors fight them
//! - `zara`: Zara Wind Maxing turbines that rise in the storm
//! - `ghost_army`: market demand, the Bulgarian Ghost Army (G), Auto-Dispatch
//! - `azertech`: lore stages, Selim Kerimov, Khyrsos launchers, interceptors, Agartha
//! - `economy`: sending uncles to market, discarding fish
//! - `notifications`: reacts to gameplay events (console log for now)
//! - `world`: the real-Earth world map, sea routes, canal gates and survey voyages

pub mod azertech;
pub mod couriers;
pub mod docks;
pub mod economy;
pub mod events_director;
pub mod escape;
pub mod fishdex;
pub mod fishing;
pub mod handline;
pub mod ghost_army;
pub mod market;
pub mod mood;
pub mod notifications;
pub mod placement;
pub mod pointer;
pub mod raiders;
pub mod research;
pub mod shrimp;
pub mod staff;
pub mod world;
pub mod zara;

pub use azertech::*;
pub use couriers::*;
pub use docks::*;
pub use economy::*;
pub use events_director::*;
pub use escape::*;
pub use fishdex::*;
pub use fishing::*;
pub use handline::{ensure_hand_uncle, hand_line_system, hook_click, hook_markers, hook_system, reel_panel_visuals, spawn_reel_panel, HandLine};
pub use ghost_army::*;
pub use market::*;
pub use mood::*;
pub use notifications::*;
pub use placement::*;
pub use pointer::*;
pub use raiders::*;
pub use research::*;
pub use shrimp::*;
pub use staff::*;
pub use world::{sync_fleet_tech, voyage_system, WorldState};
pub use zara::*;
