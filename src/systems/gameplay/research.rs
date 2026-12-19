//! AzTech R&D: one tech tree drawn like a circuit board. Eras run left to
//! right (one per lore stage), lanes run top to bottom (gear, fleet, crew,
//! market, shrimp). Buying a chip either upgrades every uncle at once (rods)
//! or unlocks something to build (stables, drone pads, ponds...).

use std::collections::HashSet;
use bevy::prelude::*;
use crate::resources::{GameState, Progress};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
pub enum Tech {
    // Gear
    CaneRod,
    BaitTin,
    FiberglassRod,
    CrtBasket,
    FiberOpticRod,
    GearAgartha,
    // Fleet (upgrades the world-map ships)
    RowingSkiff,
    Outboard,
    Trawler,
    SonarBoat,
    FleetAgartha,
    // Crew
    FootUncle,
    Boots,
    Horse,
    Drone,
    Interceptor,
    CrewAgartha,
    // Market
    Stall,
    Foreman,
    Roads,
    Kerimov,
    Khyrsos,
    MarketAgartha,
    // Shrimp
    Pond,
    Chum,
    ShrimpWorks,
    ShrimpAgartha,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Gear,
    Fleet,
    Crew,
    Market,
    Shrimp,
}

impl Lane {
    pub const ALL: [Lane; 5] = [Lane::Gear, Lane::Fleet, Lane::Crew, Lane::Market, Lane::Shrimp];

    pub fn label(self) -> &'static str {
        match self {
            Lane::Gear => "GEAR",
            Lane::Fleet => "FLEET",
            Lane::Crew => "CREW",
            Lane::Market => "MARKET",
            Lane::Shrimp => "SHRIMP",
        }
    }
}

/// How a chip can be had.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Avail {
    /// Owned from the start: the low-tech base item.
    Base,
    /// Researchable for gold once its era opens and the chip before it is owned.
    Buy,
    /// Drawn but not buildable yet: arrives with a later update.
    Future,
    /// Agartha: unknown.
    Mystery,
}

pub struct TechDef {
    pub tech: Tech,
    pub lane: Lane,
    /// Column on the board: two per era, era = col / 2.
    pub col: u8,
    pub name: &'static str,
    pub cost: u32,
    pub avail: Avail,
    /// What it gives, one short line per gain.
    pub gains: &'static [&'static str],
    /// The trade-off, drawn in red. Empty when there is none.
    pub costs: &'static [&'static str],
}

impl TechDef {
    pub fn era(&self) -> usize {
        (self.col / 2) as usize
    }
}

pub const ERA_NAMES: [&str; 5] = ["OLD TIMER", "CO-OP", "AZTECH", "ZARA", "AGARTHA"];
pub const ERA_NUMERALS: [&str; 5] = ["I", "II", "III", "IV", "V"];

macro_rules! tech {
    ($t:ident, $lane:ident, $col:expr, $name:expr, $cost:expr, $avail:ident, [$($g:expr),*], [$($c:expr),*]) => {
        TechDef { tech: Tech::$t, lane: Lane::$lane, col: $col, name: $name, cost: $cost, avail: Avail::$avail, gains: &[$($g),*], costs: &[$($c),*] }
    };
}

/// The whole board, lane by lane, left to right within each lane.
pub const TECHS: &[TechDef] = &[
    tech!(CaneRod, Gear, 0, "CANE ROD", 0, Base, ["Plain old fishing"], []),
    tech!(BaitTin, Gear, 1, "BAIT TIN", 120, Buy, ["Catch +10%", "Auto-reel +15%"], []),
    tech!(FiberglassRod, Gear, 2, "FIBERGLASS ROD", 700, Buy, ["Rare parts +25% luck", "Auto-reel +15%"], []),
    tech!(CrtBasket, Gear, 4, "CRT BASKET", 1500, Buy, ["Unlocks CRT-Stasis Baskets", "Fish age at half speed", "Auto-reel +15%"], ["350g per uncle"]),
    tech!(FiberOpticRod, Gear, 6, "FIBER-OPTIC ROD", 6000, Buy, ["Catch +25%", "Rare parts +25% luck", "Auto-reel +15%"], []),
    tech!(GearAgartha, Gear, 8, "?", 0, Mystery, [], []),
    tech!(RowingSkiff, Fleet, 0, "ROWING SKIFF", 0, Base, ["Oars and a tarp"], []),
    tech!(Outboard, Fleet, 2, "OUTBOARD", 600, Buy, ["Ships sail +50%"], []),
    tech!(Trawler, Fleet, 4, "TRAWLER", 3000, Buy, ["Fishing hauls x2"], []),
    tech!(SonarBoat, Fleet, 6, "SONAR BOAT", 12000, Buy, ["Sonar range +3", "Fishing hauls x1.5"], []),
    tech!(FleetAgartha, Fleet, 8, "?", 0, Mystery, [], []),
    tech!(FootUncle, Crew, 0, "HIRED HANDS", 250, Buy, ["Hire uncles who fish on their own"], ["No perfect-reel bonus"]),
    tech!(Boots, Crew, 1, "FISHING BOOTS", 100, Buy, ["Unlocks boots: walk +25% a level"], []),
    tech!(Horse, Crew, 2, "5G HORSE", 500, Buy, ["Unlocks stables", "Horses fetch hauls"], ["Land only"]),
    tech!(Drone, Crew, 4, "SKEBOB DRONE", 1200, Buy, ["Unlocks drone pads", "Flies straight to market"], ["Half speed in storms"]),
    tech!(Interceptor, Crew, 5, "INTERCEPTOR", 2000, Buy, ["Pad upgrade: snatches escapees back"], []),
    tech!(CrewAgartha, Crew, 8, "?", 0, Mystery, [], []),
    tech!(Stall, Market, 0, "MARKET HALL", 0, Base, ["Sell where you stand"], []),
    tech!(Foreman, Market, 1, "FOREMAN", 250, Buy, ["Dock standing orders", "Crews sell on their own"], []),
    tech!(Roads, Market, 2, "STEPPE ROADS", 300, Buy, ["Unlocks roads: walk +25%"], ["15g a tile"]),
    tech!(Kerimov, Market, 6, "KERIMOV HQ", 3000, Buy, ["Unlocks the CEO's aura"], ["One per world"]),
    tech!(Khyrsos, Market, 7, "KHYRSOS", 4000, Buy, ["Unlocks rail-launchers", "Instant sales +25%"], ["Fragile fish vaporize"]),
    tech!(MarketAgartha, Market, 8, "?", 0, Mystery, [], []),
    tech!(Pond, Shrimp, 2, "SHRIMP POND", 400, Buy, ["Unlocks ponds on village plots"], ["Index price swings"]),
    tech!(Chum, Shrimp, 3, "CHUM", 800, Buy, ["Burn biomass for rare luck"], ["50t a throw"]),
    tech!(ShrimpWorks, Shrimp, 4, "SHRIMP WORKS", 5000, Future, ["Its own scene of tanks"], []),
    tech!(ShrimpAgartha, Shrimp, 8, "?", 0, Mystery, [], []),
];

pub fn def(tech: Tech) -> &'static TechDef {
    TECHS.iter().find(|d| d.tech == tech).expect("every tech is on the board")
}

/// The chip before this one in its lane, if any.
pub fn prerequisite(tech: Tech) -> Option<Tech> {
    let d = def(tech);
    TECHS.iter().filter(|o| o.lane == d.lane && o.col < d.col).max_by_key(|o| o.col).map(|o| o.tech)
}

/// The chips this one leads to (the next in its lane).
pub fn leads_to(tech: Tech) -> Vec<Tech> {
    let d = def(tech);
    TECHS.iter().filter(|o| o.lane == d.lane && o.col > d.col).min_by_key(|o| o.col).map(|o| o.tech).into_iter().collect()
}

/// What the player has researched.
#[derive(Resource, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Research {
    pub owned: HashSet<Tech>,
}

impl Default for Research {
    fn default() -> Self {
        Self { owned: TECHS.iter().filter(|d| d.avail == Avail::Base).map(|d| d.tech).collect() }
    }
}

/// Where a chip stands right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipState {
    Owned,
    /// Era open and the chip before it owned: buy it now (if there's gold).
    Next,
    /// Needs an earlier chip or a later stage.
    Locked,
    /// A later update.
    Future,
    Mystery,
}

impl Research {
    pub fn has(&self, tech: Tech) -> bool {
        self.owned.contains(&tech)
    }

    pub fn state(&self, tech: Tech, progress: &Progress) -> ChipState {
        let d = def(tech);
        if self.has(tech) {
            return ChipState::Owned;
        }
        match d.avail {
            Avail::Mystery => ChipState::Mystery,
            Avail::Future => ChipState::Future,
            _ => {
                let prereq_ok = prerequisite(tech).map_or(true, |p| self.has(p));
                if prereq_ok && progress.stage() >= d.era() { ChipState::Next } else { ChipState::Locked }
            }
        }
    }

    /// Buys `tech` if it's next and affordable.
    pub fn try_buy(&mut self, tech: Tech, progress: &Progress, game_state: &mut GameState) -> bool {
        let cost = def(tech).cost;
        if self.state(tech, progress) != ChipState::Next || game_state.gold < cost {
            return false;
        }
        game_state.gold -= cost;
        self.owned.insert(tech);
        true
    }

    /// Catch speed from the gear lane.
    pub fn catch_speed(&self) -> f32 {
        let mut m = 1.0;
        if self.has(Tech::BaitTin) {
            m *= 1.1;
        }
        if self.has(Tech::FiberOpticRod) {
            m *= 1.25;
        }
        m
    }

    /// Hired uncles' reel skill from the gear lane: each chip closes 15% of
    /// the gap to a sure landing on uncommon-and-rarer bites.
    pub fn auto_reel(&self) -> f32 {
        [Tech::BaitTin, Tech::FiberglassRod, Tech::CrtBasket, Tech::FiberOpticRod].iter().filter(|&&t| self.has(t)).count() as f32 * 0.15
    }

    /// Part luck from the gear lane.
    pub fn luck(&self) -> f32 {
        [Tech::FiberglassRod, Tech::FiberOpticRod].iter().filter(|&&t| self.has(t)).count() as f32 * 0.25
    }

    /// Which rod every uncle carries: 0 cane, 1 fiberglass, 2 fiber-optic.
    pub fn rod_tier(&self) -> usize {
        if self.has(Tech::FiberOpticRod) {
            2
        } else if self.has(Tech::FiberglassRod) {
            1
        } else {
            0
        }
    }
}

/// Swaps every uncle's rod when the gear lane changes.
pub fn sync_rods(
    research: Res<Research>,
    world_art: Res<crate::art::WorldArt>,
    uncles_q: Query<(&crate::components::Uncle, &Children)>,
    mut rods_q: Query<&mut Handle<Image>, With<crate::components::RodOverlay>>,
) {
    if !research.is_changed() {
        return;
    }
    let tier = research.rod_tier();
    for (uncle, children) in uncles_q.iter() {
        for &c in children.iter() {
            if let Ok(mut h) = rods_q.get_mut(c) {
                *h = world_art.rod(uncle.facing(), tier);
            }
        }
    }
}

/// Gold to research every buyable chip on the board.
#[cfg(test)]
pub fn board_cost() -> u32 {
    TECHS.iter().filter(|d| d.avail == Avail::Buy).map(|d| d.cost).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::*;

    fn at_stage(stage: usize) -> Progress {
        Progress { lifetime_gold: STAGE_THRESHOLDS[stage], ..default() }
    }

    #[test]
    fn base_chips_are_owned_and_the_next_one_is_buyable() {
        let r = Research::default();
        assert!(r.has(Tech::CaneRod) && !r.has(Tech::FootUncle), "hiring is researched");
        assert_eq!(r.state(Tech::BaitTin, &at_stage(0)), ChipState::Next);
        // Fiberglass needs the Bait Tin first, and the Co-op era.
        assert_eq!(r.state(Tech::FiberglassRod, &at_stage(1)), ChipState::Locked);
    }

    #[test]
    fn eras_gate_on_lore_stage() {
        let mut r = Research::default();
        r.owned.insert(Tech::BaitTin);
        assert_eq!(r.state(Tech::FiberglassRod, &at_stage(0)), ChipState::Locked);
        assert_eq!(r.state(Tech::FiberglassRod, &at_stage(1)), ChipState::Next);
    }

    #[test]
    fn buying_spends_gold_once() {
        let mut r = Research::default();
        let mut gs = GameState { gold: 150, ..default() };
        assert!(r.try_buy(Tech::BaitTin, &at_stage(0), &mut gs));
        assert_eq!(gs.gold, 30);
        assert!(!r.try_buy(Tech::BaitTin, &at_stage(0), &mut gs));
        assert!((r.catch_speed() - 1.1).abs() < 1e-6);
    }

    #[test]
    fn future_and_mystery_chips_cannot_be_bought() {
        let mut r = Research::default();
        let mut gs = GameState { gold: 1_000_000, ..default() };
        assert!(!r.try_buy(Tech::ShrimpWorks, &at_stage(4), &mut gs));
        assert!(!r.try_buy(Tech::GearAgartha, &at_stage(4), &mut gs));
    }

    #[test]
    fn every_lane_reads_left_to_right() {
        for lane in Lane::ALL {
            let cols: Vec<u8> = TECHS.iter().filter(|d| d.lane == lane).map(|d| d.col).collect();
            assert!(cols.windows(2).all(|w| w[0] < w[1]), "{lane:?}");
            assert!(cols.iter().all(|&c| c <= 8));
        }
        assert!(board_cost() > 0);
    }
}
