use bevy::prelude::*;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use rand::Rng;
use std::collections::{HashSet, VecDeque};
use crate::components::{Fish, UncleType};
use crate::constants::*;

/// Global game state resource
#[derive(Resource)]
pub struct GameState {
    pub fish_count: u32,
    pub gold: u32,
    pub multiplier: f32,
    /// Seconds since the last sale; the streak cools once this passes STREAK_GRACE_SECONDS.
    pub since_sale: f32,
    /// Uncles on the payroll and ponds dug, refreshed every frame (prices rise with both).
    pub crew: u32,
    pub ponds: u32,
}

impl Default for GameState {
    fn default() -> Self {
        Self {
            fish_count: 0,
            gold: STARTING_GOLD,
            multiplier: 1.0,
            since_sale: 0.0,
            crew: 0,
            ponds: 0,
        }
    }
}

impl GameState {
    /// What the next uncle of this kind costs: each hire is dearer than the last.
    pub fn hire_cost(&self, u: UncleType) -> u32 {
        rising_price(u.cost(), self.crew)
    }

    /// What the next shrimp pond costs.
    pub fn pond_cost(&self) -> u32 {
        rising_price(SHRIMP_POND_COST, self.ponds)
    }

    /// A sale feeds the streak.
    pub fn record_sale(&mut self) {
        self.multiplier = (self.multiplier + MULTIPLIER_INCREMENT).min(MAX_MULTIPLIER);
        self.since_sale = 0.0;
    }
}

/// `base` grown by PRICE_GROWTH for each one already owned, rounded to 5g.
pub fn rising_price(base: u32, owned: u32) -> u32 {
    let p = base as f32 * PRICE_GROWTH.powi(owned.min(60) as i32);
    ((p / 5.0).round() * 5.0) as u32
}

/// Day/Night cycle tracker
#[derive(Resource)]
pub struct DayNightCycle {
    pub time_elapsed: f32,         // Seconds elapsed in current cycle
    pub day_progress: f32,         // 0.0 to 1.0 (0 = midnight, 0.5 = noon)
    pub day_number: u32,           // Current day count
    pub is_day: bool,              // true = day, false = night
}

impl Default for DayNightCycle {
    fn default() -> Self {
        Self {
            // Runs open at 6 AM: the clock reads its time from time_elapsed.
            time_elapsed: DAY_START_TIME * DAY_LENGTH_SECONDS,
            day_progress: DAY_START_TIME,  // Start at morning
            day_number: 1,
            is_day: true,
        }
    }
}

impl DayNightCycle {
    /// Returns true if currently daytime
    pub fn is_daytime(&self) -> bool {
        self.day_progress >= DAY_START_TIME && self.day_progress < NIGHT_START_TIME
    }

    /// Returns readable time string (e.g., "6:00 AM", "3:30 PM")
    pub fn time_string(&self) -> String {
        let hours = (self.day_progress * 24.0) as u32;
        let minutes = ((self.day_progress * 24.0 * 60.0) % 60.0) as u32;
        let period = if hours < 12 { "AM" } else { "PM" };
        let display_hour = if hours == 0 { 12 } else if hours > 12 { hours - 12 } else { hours };
        format!("{:02}:{:02} {}", display_hour, minutes, period)
    }

    /// Returns text description of current time of day (no emojis)
    pub fn time_of_day_text(&self) -> &'static str {
        if self.day_progress < 0.25 {       // Midnight to 6 AM
            "Night"
        } else if self.day_progress < 0.5 {  // 6 AM to Noon
            "Morning"
        } else if self.day_progress < 0.75 { // Noon to 6 PM
            "Afternoon"
        } else {                             // 6 PM to Midnight
            "Evening"
        }
    }

    /// Returns color for current time of day
    pub fn time_of_day_color(&self) -> Color {
        use crate::art::palette::*;
        if self.day_progress < 0.25 {
            color(SHALLOW[2])          // Night
        } else if self.day_progress < 0.5 {
            color(SAFFRON)             // Morning
        } else if self.day_progress < 0.75 {
            color(SAND[3])             // Afternoon
        } else {
            color(EMBER)               // Evening
        }
    }

    /// Rolls over to the next day.
    pub fn new_day(&mut self) {
        self.day_number += 1;
    }
}

/// World seed resource for procedural generation
#[derive(Resource)]
pub struct WorldSeed {
    pub seed: u64,
    pub rng: ChaCha8Rng,
}

impl Default for WorldSeed {
    fn default() -> Self {
        let seed = bevy::utils::SystemTime::now()
            .duration_since(bevy::utils::SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        Self {
            seed,
            rng: ChaCha8Rng::seed_from_u64(seed),
        }
    }
}

impl WorldSeed {
    pub fn new_seed(&mut self) {
        self.seed = bevy::utils::SystemTime::now()
            .duration_since(bevy::utils::SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        self.rng = ChaCha8Rng::seed_from_u64(self.seed);
    }
}

/// What a click on an empty tile builds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildSelection {
    /// Nothing armed: clicks select.
    None,
    /// Hire this uncle into a dock's crew.
    Uncle(UncleType),
    /// Build a new dock on an empty slot.
    Dock,
    /// Dig a shrimp pond on a steppe tile.
    ShrimpPond,
    /// Paint Steppe Road tiles (hold and sweep).
    Road,
    /// Build a 5G Horse stable on a steppe tile.
    Stable,
    /// Build a Skebob drone pad on a steppe tile.
    DronePad,
    /// Hire Selim Kerimov: his HQ on a steppe tile.
    KerimovHq,
    /// Build a Khyrsos Mach 2.6 rail-launcher on a steppe tile.
    Launcher,
    /// Build an AzTech Guard Post on a village plot.
    GuardPost,
}

#[derive(Resource)]
pub struct SelectedBuild(pub BuildSelection);

impl Default for SelectedBuild {
    fn default() -> Self {
        Self(BuildSelection::None)
    }
}

/// Shrimp Index V3: pooled biomass from every pond, its gold-per-ton price, and
/// the chum buff that burning biomass buys.
#[derive(Resource)]
pub struct ShrimpMarket {
    pub biomass_tons: f32,
    pub index_v3_price: f32,
    pub price_tick_timer: Timer,
    /// Seconds of chum luck left; above zero, uncles roll rarer parts.
    pub chum_buff_remaining: f32,
    /// Recent prices, oldest first, for the sparkline.
    pub price_history: VecDeque<f32>,
}

impl Default for ShrimpMarket {
    fn default() -> Self {
        Self {
            biomass_tons: 0.0,
            index_v3_price: SHRIMP_PRICE_START,
            price_tick_timer: Timer::from_seconds(SHRIMP_PRICE_TICK_SECONDS, TimerMode::Repeating),
            chum_buff_remaining: 0.0,
            price_history: VecDeque::from(vec![SHRIMP_PRICE_START; SHRIMP_PRICE_HISTORY]),
        }
    }
}

impl ShrimpMarket {
    /// Gold the current biomass would fetch right now.
    pub fn futures_value(&self) -> u32 {
        (self.biomass_tons * self.index_v3_price).floor() as u32
    }

    /// Extra part luck while chum is in the water.
    pub fn chum_luck(&self) -> f32 {
        if self.chum_buff_remaining > 0.0 { CHUM_LUCK_BONUS } else { 0.0 }
    }

    /// Moves the price by up to SHRIMP_PRICE_STEP, with a gentle pull back to
    /// the middle of the band so it doesn't sit pinned at either end.
    pub fn step_price(&mut self, rng: &mut ChaCha8Rng) {
        let mid = (SHRIMP_PRICE_MIN + SHRIMP_PRICE_MAX) / 2.0;
        let step = rng.gen_range(-SHRIMP_PRICE_STEP..=SHRIMP_PRICE_STEP)
            + (mid - self.index_v3_price) * SHRIMP_PRICE_REVERSION;
        self.index_v3_price = (self.index_v3_price + step).clamp(SHRIMP_PRICE_MIN, SHRIMP_PRICE_MAX);
        self.price_history.push_back(self.index_v3_price);
        while self.price_history.len() > SHRIMP_PRICE_HISTORY {
            self.price_history.pop_front();
        }
    }

    /// Sets the price outright (Rotterdam spike and its end), logged in the history.
    pub fn pin_price(&mut self, price: f32) {
        self.index_v3_price = price;
        self.price_history.push_back(price);
        while self.price_history.len() > SHRIMP_PRICE_HISTORY {
            self.price_history.pop_front();
        }
    }

    /// Sells all biomass at the current price. Returns (tons, gold), or None if
    /// there's nothing worth a coin yet.
    pub fn sell_futures(&mut self) -> Option<(f32, u32)> {
        let gold = self.futures_value();
        if gold == 0 {
            return None;
        }
        let tons = self.biomass_tons;
        self.biomass_tons = 0.0;
        // Dumping stock drags the index down; it walks back up over time.
        let dip = (tons * SHRIMP_DUMP_PER_TON).min(SHRIMP_DUMP_MAX);
        self.pin_price((self.index_v3_price - dip).max(SHRIMP_PRICE_MIN));
        Some((tons, gold))
    }

    /// Burns CHUM_COST_TONS for CHUM_DURATION_SECONDS of luck. A second batch
    /// stacks onto the time left. False if there isn't enough biomass.
    pub fn deploy_chum(&mut self) -> bool {
        if self.biomass_tons < CHUM_COST_TONS {
            return false;
        }
        self.biomass_tons -= CHUM_COST_TONS;
        self.chum_buff_remaining += CHUM_DURATION_SECONDS;
        true
    }
}

/// Every fish combination seen this run, plus the best single catch.
#[derive(Resource, Default)]
pub struct FishDex {
    pub discovered_signatures: HashSet<String>,
    pub best_catch: Option<(String, u32)>,
    /// Parts seen so far, as "slot:id" (slot 0 aura .. 3 tail).
    pub discovered_parts: HashSet<String>,
    /// The overlay listing every part (X).
    pub open: bool,
}

impl FishDex {
    /// Logs a catch. Returns true the first time this combination is seen.
    pub fn record(&mut self, fish: &Fish) -> bool {
        if self.best_catch.as_ref().map_or(true, |(_, v)| fish.value > *v) {
            self.best_catch = Some((fish.name.clone(), fish.value));
        }
        self.add_signature(&fish.signature)
    }

    /// Adds a combination (and its four parts) by signature `aura:tech_mod:species:tail`.
    pub fn add_signature(&mut self, signature: &str) -> bool {
        for (slot, id) in signature.split(':').enumerate() {
            self.discovered_parts.insert(Self::part_key(slot, id));
        }
        self.discovered_signatures.insert(signature.to_string())
    }

    pub fn part_key(slot: usize, id: &str) -> String {
        format!("{slot}:{id}")
    }

    pub fn has_part(&self, slot: usize, id: &str) -> bool {
        self.discovered_parts.contains(&Self::part_key(slot, id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn price_stays_in_band() {
        let mut market = ShrimpMarket::default();
        let mut rng = ChaCha8Rng::seed_from_u64(7);
        for _ in 0..2000 {
            market.step_price(&mut rng);
            assert!((SHRIMP_PRICE_MIN..=SHRIMP_PRICE_MAX).contains(&market.index_v3_price));
        }
        assert_eq!(market.price_history.len(), SHRIMP_PRICE_HISTORY);
    }

    #[test]
    fn selling_and_chum_spend_biomass() {
        let mut market = ShrimpMarket { biomass_tons: 60.0, index_v3_price: 5.0, ..default() };
        assert!(market.deploy_chum());
        assert_eq!(market.biomass_tons, 10.0);
        assert_eq!(market.chum_luck(), CHUM_LUCK_BONUS);
        assert!(!market.deploy_chum(), "only 10 tons left");
        assert_eq!(market.sell_futures(), Some((10.0, 50)));
        assert_eq!(market.biomass_tons, 0.0);
        assert_eq!(market.sell_futures(), None);
    }
}

/// World events from the guide's lore. One runs at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ActiveLoreEvent {
    None,
    /// Fish cash-outs pay half.
    BootMarketCrash,
    /// Uncles fish 40% slower; fish escape 15% more.
    ZaraWindMaxingStorm,
    /// Uncles fish twice as fast, storms or not.
    GhostArmyCounterattack,
    /// The Shrimp Index V3 price spikes to 80 g/t.
    RotterdamCodingShrimp,
}

impl ActiveLoreEvent {
    pub const ALL: [ActiveLoreEvent; 4] = [
        ActiveLoreEvent::BootMarketCrash,
        ActiveLoreEvent::ZaraWindMaxingStorm,
        ActiveLoreEvent::GhostArmyCounterattack,
        ActiveLoreEvent::RotterdamCodingShrimp,
    ];

    pub fn title(&self) -> &'static str {
        match self {
            ActiveLoreEvent::None => "CALM WATERS",
            ActiveLoreEvent::BootMarketCrash => "BOOT MARKET CRASH",
            ActiveLoreEvent::ZaraWindMaxingStorm => "ZARA WIND MAXING STORM",
            ActiveLoreEvent::GhostArmyCounterattack => "GHOST ARMY COUNTERATTACK",
            ActiveLoreEvent::RotterdamCodingShrimp => "ROTTERDAM CODING SHRIMP",
        }
    }

    pub fn detail(&self) -> &'static str {
        match self {
            ActiveLoreEvent::None => "The Caspian is quiet. Something is always brewing.",
            ActiveLoreEvent::BootMarketCrash => "Everyone sold their boots at once. Fish cash-outs pay 50%.",
            ActiveLoreEvent::ZaraWindMaxingStorm => "Gale-force winds. Uncles 40% slower, escapes +15%, Wind Maxers raid 2x as often.",
            ActiveLoreEvent::GhostArmyCounterattack => "Spectral reinforcements hold the shore. Uncles fish 2x faster.",
            ActiveLoreEvent::RotterdamCodingShrimp => "Shrimp learned to code. Index V3 pinned at 80 g/t, sell now!",
        }
    }
}

/// Rolls lore events: a calm cooldown, then one event for LORE_EVENT_SECONDS.
#[derive(Resource)]
pub struct LoreEventDirector {
    pub current_event: ActiveLoreEvent,
    pub event_timer: Timer,
    pub next_event_cooldown: Timer,
}

impl Default for LoreEventDirector {
    fn default() -> Self {
        Self {
            current_event: ActiveLoreEvent::None,
            event_timer: Timer::from_seconds(LORE_EVENT_SECONDS, TimerMode::Once),
            next_event_cooldown: Timer::from_seconds(LORE_FIRST_EVENT_SECONDS, TimerMode::Once),
        }
    }
}

impl LoreEventDirector {
    pub fn is(&self, event: ActiveLoreEvent) -> bool {
        self.current_event == event
    }

    /// Scales how fast uncle fishing timers tick. The Ghost Army overrides storms.
    pub fn catch_speed_mult(&self) -> f32 {
        match self.current_event {
            ActiveLoreEvent::ZaraWindMaxingStorm => STORM_CATCH_SPEED_MULT,
            ActiveLoreEvent::GhostArmyCounterattack => GHOST_ARMY_CATCH_SPEED_MULT,
            _ => 1.0,
        }
    }

    pub fn escape_mult(&self) -> f32 {
        if self.is(ActiveLoreEvent::ZaraWindMaxingStorm) { STORM_ESCAPE_MULT } else { 1.0 }
    }

    pub fn cash_out_mult(&self) -> f32 {
        if self.is(ActiveLoreEvent::BootMarketCrash) { BOOT_CRASH_VALUE_MULT } else { 1.0 }
    }

    /// Seconds left in the running event, or until the next one.
    pub fn seconds_left(&self) -> f32 {
        if self.current_event == ActiveLoreEvent::None {
            self.next_event_cooldown.remaining_secs()
        } else {
            self.event_timer.remaining_secs()
        }
    }
}

/// Times the Wind Maxer raids.
#[derive(Resource)]
pub struct RaidDirector {
    pub next_raid: Timer,
}

impl Default for RaidDirector {
    fn default() -> Self {
        Self { next_raid: Timer::from_seconds(RAID_FIRST_SECONDS, TimerMode::Once) }
    }
}

/// The map's tile types, kept for pathfinding.
#[derive(Resource, Default, Clone)]
pub struct TileGrid(pub Vec<Vec<crate::components::TileType>>);

impl TileGrid {
    /// Tile type at (x, y), or None off the map.
    pub fn at(&self, x: i32, y: i32) -> Option<crate::components::TileType> {
        if x < 0 || y < 0 {
            return None;
        }
        self.0.get(y as usize).and_then(|r| r.get(x as usize)).copied()
    }
}

/// Where the cursor is: in the world, which tile, and whether a UI panel is under it.
#[derive(Resource, Default, Debug)]
pub struct Pointer {
    pub screen: Option<Vec2>,
    pub world: Option<Vec2>,
    pub tile: Option<UVec2>,
    pub over_ui: bool,
}

/// An uncle being dragged toward the market with the left button.
#[derive(Resource, Default, Debug)]
pub struct UncleDrag {
    pub uncle: Option<Entity>,
    pub start: Vec2,
}

/// The right-click tile menu: which tile it's for and where it sits on screen.
#[derive(Resource, Default, Debug)]
pub struct TileMenu {
    pub tile: Option<UVec2>,
    pub screen: Vec2,
    /// Set when the menu needs rebuilding.
    pub dirty: bool,
}

/// How much of the canvas is leased: 0 = starter basin, 2 = everything.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LandLease {
    pub level: usize,
}

impl LandLease {
    /// Inclusive tile bounds (min, max) of the playable area.
    pub fn bounds(&self) -> (UVec2, UVec2) {
        lease_bounds(self.level)
    }

    pub fn contains(&self, x: usize, y: usize) -> bool {
        let (min, max) = self.bounds();
        (min.x as usize..=max.x as usize).contains(&x) && (min.y as usize..=max.y as usize).contains(&y)
    }

    /// Gold for the next ring, or None when everything is leased.
    pub fn next_cost(&self) -> Option<u32> {
        LEASE_COSTS.get(self.level + 1).copied()
    }
}

/// Centered rectangle for a lease level.
pub fn lease_bounds(level: usize) -> (UVec2, UVec2) {
    let (w, h) = LEASE_RINGS[level.min(LEASE_RINGS.len() - 1)];
    let min = UVec2::new(((TILE_WIDTH - w) / 2) as u32, ((TILE_HEIGHT - h) / 2) as u32);
    (min, min + UVec2::new(w as u32 - 1, h as u32 - 1))
}

/// Where the market hall should go next time it's placed (a load or a move);
/// None lets it pick the most central steppe.
#[derive(Resource, Default, Debug)]
pub struct MarketSite(pub Option<IVec2>);

/// Paved Steppe Road tiles: cheaper to path over, faster to travel.
#[derive(Resource, Default, Debug, Clone)]
pub struct Roads(pub HashSet<IVec2>);

/// What the Rare Fish Market pays on top of fish value. It drifts between
/// DEMAND_MIN and DEMAND_MAX; a Ghost Army rebound lifts it above the band and
/// eases back down over REBOUND_SECONDS.
#[derive(Resource, Clone, Debug)]
pub struct MarketDemand {
    /// The drifting base value.
    pub walk: f32,
    /// Rebound peak, and seconds left of it.
    pub rebound_peak: f32,
    pub rebound_left: f32,
    pub step_timer: f32,
}

impl Default for MarketDemand {
    fn default() -> Self {
        Self { walk: 1.0, rebound_peak: 0.0, rebound_left: 0.0, step_timer: 0.0 }
    }
}

impl MarketDemand {
    /// The multiplier sales use right now.
    pub fn value(&self) -> f32 {
        if self.rebound_left > 0.0 && self.rebound_peak > self.walk {
            let t = (self.rebound_left / REBOUND_SECONDS).clamp(0.0, 1.0);
            self.walk + (self.rebound_peak - self.walk) * t
        } else {
            self.walk
        }
    }

    /// One random-walk step, pulled gently back toward 1.0.
    pub fn step(&mut self, roll: f32) {
        let pull = (1.0 - self.walk) * 0.1;
        self.walk = (self.walk + (roll * 2.0 - 1.0) * DEMAND_STEP + pull).clamp(DEMAND_MIN, DEMAND_MAX);
    }

    pub fn rebound(&mut self, peak: f32) {
        self.rebound_peak = peak;
        self.rebound_left = REBOUND_SECONDS;
    }
}

/// The Bulgarian Ghost Army meter (0..1). Full: G calls the counterattack.
#[derive(Resource, Default, Clone, Debug)]
pub struct GhostArmy {
    pub charge: f32,
}

impl GhostArmy {
    pub fn ready(&self) -> bool {
        self.charge >= 1.0 - 1e-4
    }
}

/// Where Zara Wind Maxing turbines stand this frame.
#[derive(Resource, Default, Clone, Debug)]
pub struct WindField(pub Vec<Vec2>);

impl WindField {
    /// True if `pos` is inside a turbine's gale.
    pub fn gusts(&self, pos: Vec2) -> bool {
        let r = TURBINE_RADIUS_TILES * TILE_SIZE;
        self.0.iter().any(|t| t.distance_squared(pos) <= r * r)
    }

    /// Speed factor at `pos`.
    pub fn slow(&self, pos: Vec2) -> f32 {
        if self.gusts(pos) { TURBINE_SLOW } else { 1.0 }
    }
}

/// The five-stage lore curve.
pub const STAGE_NAMES: [&str; 5] =
    ["COASTAL HUSTLE", "INLAND AQUACULTURE", "CORPORATE WARFARE", "AZERBAIJAN TECH", "AGARTHA ASCENSION"];

/// Lifetime progress and what survives an Agartha Ascension.
#[derive(Resource, Default, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Progress {
    /// Gold earned this run (sales and bounties from the market and shrimp).
    pub lifetime_gold: u64,
    /// God-Frequency CRT Relics, kept forever.
    pub relics: u32,
    pub ascensions: u32,
}

impl Progress {
    pub fn stage(&self) -> usize {
        STAGE_THRESHOLDS.iter().rposition(|&t| self.lifetime_gold >= t).unwrap_or(0)
    }

    pub fn manats(&self) -> u64 {
        self.lifetime_gold * MANATS_PER_GOLD
    }

    pub fn can_ascend(&self) -> bool {
        self.manats() >= AGARTHA_MANATS
    }

    /// Relics an ascension right now would add: one per 1B Manats.
    pub fn relics_on_ascend(&self) -> u32 {
        (self.manats() / AGARTHA_MANATS) as u32
    }

    /// Sale multiplier from relics.
    pub fn relic_mult(&self) -> f32 {
        1.0 + self.relics as f32 * RELIC_SALE_BONUS
    }

    pub fn azertech(&self) -> bool {
        self.stage() >= AZERTECH_STAGE
    }
}

/// Where Selim Kerimov stands, if he's been hired.
#[derive(Resource, Default, Clone, Debug)]
pub struct KerimovAura(pub Option<Vec2>);

impl KerimovAura {
    pub fn covers(&self, pos: Vec2) -> bool {
        let r = KERIMOV_RADIUS_TILES * TILE_SIZE;
        self.0.is_some_and(|k| k.distance_squared(pos) <= r * r)
    }

    pub fn speed(&self, pos: Vec2) -> f32 {
        if self.covers(pos) { KERIMOV_SPEED_MULT } else { 1.0 }
    }

    pub fn calm(&self, pos: Vec2) -> f32 {
        if self.covers(pos) { KERIMOV_ESCAPE_MULT } else { 1.0 }
    }
}

/// Short-lived light streaks: rail shots and interceptor snatches.
#[derive(Resource, Default)]
pub struct Streaks(pub Vec<Streak>);

pub struct Streak {
    pub from: Vec2,
    pub to: Vec2,
    pub color: Color,
    pub left: f32,
}

#[cfg(test)]
mod economy_tests {
    use super::*;

    #[test]
    fn each_hire_costs_more_than_the_last() {
        let mut gs = GameState::default();
        let first = gs.hire_cost(UncleType::Mongolian);
        assert_eq!(first, MONGOLIAN_COST);
        gs.crew = 5;
        assert!(gs.hire_cost(UncleType::Mongolian) > first * 2);
        gs.ponds = 3;
        assert!(gs.pond_cost() > SHRIMP_POND_COST);
    }

    #[test]
    fn the_streak_caps() {
        let mut gs = GameState::default();
        for _ in 0..100 {
            gs.record_sale();
        }
        assert!((gs.multiplier - MAX_MULTIPLIER).abs() < 1e-6);
        assert_eq!(gs.since_sale, 0.0);
    }

    #[test]
    fn dumping_shrimp_drags_the_index_down() {
        let mut m = ShrimpMarket::default();
        m.biomass_tons = 60.0;
        let before = m.index_v3_price;
        m.sell_futures().unwrap();
        assert!(m.index_v3_price < before);
    }
}
