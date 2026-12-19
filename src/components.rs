use bevy::prelude::*;

use crate::constants;

/// Marker component for tile entities
#[derive(Component)]
pub struct Tile {
    pub x: usize,
    pub y: usize,
    pub tile_type: TileType,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TileType {
    Water,
    /// Land touching at least one Water tile (8-neighbour). Uncles fish from here.
    CoastalLand,
    /// Land with no Water neighbours. Reserved for future buildings (shrimp ponds, towers).
    InlandLand,
}


/// Component for uncle entities placed on tiles
#[derive(Component)]
pub struct Uncle {
    pub uncle_type: UncleType,
    /// Home tile: the coast spot this uncle fishes from.
    pub x: usize,
    pub y: usize,
    pub fishing_timer: Timer,
    pub basket: UncleBasket,
    /// Fishing at home, or walking to / back from the Rare Fish Market.
    pub state: UncleState,
    /// Tiles still to walk, next first.
    pub path: Vec<IVec2>,
    /// Where the uncle stands right now (tile-center coordinates).
    pub pos: Vec2,
    /// Which way they face while fishing (to restore after a trip).
    pub faces_left: bool,
    /// Awake, dozing, burnt out or hustling.
    pub mood: UncleMood,
    /// Place in the crew on this tile (0..CREW_MAX): drawn stacked up the tile.
    pub slot: u8,
    /// Emergency Sprint: 2x to market, basket held tight, burnout after.
    pub sprinting: bool,
    /// Mongolian Fishing Boots level (0 = barefoot).
    pub boots: u8,
    /// A 5G Horse is on its way to collect this basket.
    pub awaiting_courier: bool,
    /// CRT-Stasis Basket: fish age at half speed, so escape odds climb half as fast.
    pub crt: bool,
    /// When this uncle heads to market on their own.
    pub auto: AutoDispatch,
    /// Your own uncle: fishes only when you cast and reel by hand.
    pub hand: bool,
    /// An uncommon-or-better fish on the line, and the seconds left before
    /// this uncle tries to land it alone (you can take over the reel first).
    pub hooked: Option<(Fish, f32)>,
}

/// Auto-Dispatch: when an uncle sends their own haul, set from the tile menu.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum AutoDispatch {
    #[default]
    Off,
    /// Half a basket or more.
    Half,
    /// A full basket.
    Full,
    /// A fish starts thrashing: Emergency Sprint.
    Thrashing,
}

impl AutoDispatch {
    pub fn next(self) -> Self {
        match self {
            AutoDispatch::Off => AutoDispatch::Half,
            AutoDispatch::Half => AutoDispatch::Full,
            AutoDispatch::Full => AutoDispatch::Thrashing,
            AutoDispatch::Thrashing => AutoDispatch::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            AutoDispatch::Off => "off",
            AutoDispatch::Half => "half basket",
            AutoDispatch::Full => "full basket",
            AutoDispatch::Thrashing => "sprint on thrash",
        }
    }

    /// Whether `uncle` should go now, and whether as a sprint.
    pub fn wants(self, uncle: &Uncle) -> Option<bool> {
        let n = uncle.basket.fish.len();
        let go = match self {
            AutoDispatch::Off => false,
            AutoDispatch::Half => n * 2 >= uncle.basket.capacity,
            AutoDispatch::Full => uncle.basket.is_full(),
            AutoDispatch::Thrashing => uncle.has_thrashing_fish(),
        };
        (go && n > 0).then_some(self == AutoDispatch::Thrashing)
    }
}

/// Per-uncle upgrades carried through hires and saves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct UncleKit {
    pub boots: u8,
    pub crt: bool,
    pub auto: AutoDispatch,
    pub hand: bool,
}

impl Uncle {
    /// Where this uncle stands while fishing.
    pub fn home_pos(&self) -> Vec2 {
        crate::systems::tilemap::tile_world_pos(self.x, self.y) + crew_offset(self.slot)
    }

    /// The way this uncle casts from the pier.
    pub fn facing(&self) -> IVec2 {
        dock_facing(self.slot)
    }

    /// Walking speed in tiles per second, boots included.
    pub fn walk_speed(&self) -> f32 {
        self.uncle_type.walk_speed() * (1.0 + self.boots as f32 * crate::constants::BOOTS_SPEED_STEP)
    }

    /// True if any fish in the basket is about to break free.
    pub fn has_thrashing_fish(&self) -> bool {
        self.basket.fish.iter().any(|f| f.thrash.is_some())
    }
}

/// Crew members stand out along their dock's pier, from the beach tile up,
/// alternating sides so each casts into open water. They sit on the pier's
/// edges and step a sprite-height apart per side, so a crew of four (and
/// their basket badges) never stack on each other.
pub fn crew_offset(slot: u8) -> Vec2 {
    let side = if slot % 2 == 0 { -1.0 } else { 1.0 };
    Vec2::new(side * CREW_EDGE_X, crate::constants::TILE_SIZE * 0.6 + slot as f32 * CREW_STEP_Y)
}

/// How far off the pier's middle a crew member sits.
pub const CREW_EDGE_X: f32 = 28.0;
/// Rise per slot along the pier; same-side neighbours are two steps apart.
pub const CREW_STEP_Y: f32 = 34.0;

/// Which way a crew member casts: even slots off the west side, odd off the east.
pub fn dock_facing(slot: u8) -> IVec2 {
    if slot % 2 == 0 { IVec2::NEG_X } else { IVec2::X }
}

/// How an uncle feels. Dozing and burnt-out uncles don't fish; a click wakes a
/// dozer into a Hustle Surge.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum UncleMood {
    #[default]
    Awake,
    /// Nodded off at night. Click (or drag over) to wake them into a Hustle Surge.
    Dozing,
    /// Too tired to fish for this many more seconds. Can't be woken.
    Burnout(f32),
    /// Fishing and walking twice as fast for this many more seconds.
    Hustle(f32),
}

impl UncleMood {
    pub fn is_asleep(&self) -> bool {
        matches!(self, UncleMood::Dozing | UncleMood::Burnout(_))
    }

    /// Fishing and walking speed scale.
    pub fn speed_mult(&self) -> f32 {
        match self {
            UncleMood::Hustle(_) => crate::constants::HUSTLE_SPEED_MULT,
            _ => 1.0,
        }
    }

    pub fn label(&self) -> String {
        match self {
            UncleMood::Awake => "AWAKE".into(),
            UncleMood::Dozing => "DOZING · CLICK TO WAKE".into(),
            UncleMood::Burnout(s) => format!("BURNT OUT · {:.0}s", s.ceil()),
            UncleMood::Hustle(s) => format!("HUSTLE SURGE 2x · {:.0}s", s.ceil()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum UncleState {
    #[default]
    Fishing,
    ToMarket,
    Returning,
}

/// The 2x2 Rare Fish Market hall. (x, y) is its lower-left tile. Uncles sell
/// from any of the 12 tiles around it.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarketTile {
    pub x: usize,
    pub y: usize,
}

impl MarketTile {
    pub fn covers(&self, x: usize, y: usize) -> bool {
        (self.x..=self.x + 1).contains(&x) && (self.y..=self.y + 1).contains(&y)
    }

    pub fn min(&self) -> IVec2 {
        IVec2::new(self.x as i32, self.y as i32)
    }

    /// World-space center of the hall.
    pub fn center(&self) -> Vec2 {
        crate::systems::tilemap::tile_world_pos(self.x, self.y) + Vec2::splat(crate::constants::TILE_SIZE / 2.0)
    }

    /// The 12 tiles ringing the hall (4x4 minus the 2x2), on or off the map.
    pub fn drop_offs(&self) -> Vec<IVec2> {
        let m = self.min();
        (-1..=2)
            .flat_map(|dy| (-1..=2).map(move |dx| IVec2::new(dx, dy)))
            .filter(|d| !(0..=1).contains(&d.x) || !(0..=1).contains(&d.y))
            .map(|d| m + d)
            .collect()
    }
}

/// An uncle's rod, line and bobber; hidden while they walk.
#[derive(Component)]
pub struct RodOverlay;

/// Individual uncle's fishing basket
#[derive(Clone)]
pub struct UncleBasket {
    pub fish: Vec<Fish>,
    pub capacity: usize,
}

impl UncleBasket {
    pub fn new(capacity: usize) -> Self {
        Self {
            fish: Vec::new(),
            capacity,
        }
    }

    pub fn is_full(&self) -> bool {
        self.fish.len() >= self.capacity
    }

    pub fn space_remaining(&self) -> usize {
        self.capacity.saturating_sub(self.fish.len())
    }

    pub fn add_fish(&mut self, fish: Fish) -> bool {
        if !self.is_full() {
            self.fish.push(fish);
            true
        } else {
            false
        }
    }

    pub fn total_value(&self) -> u32 {
        self.fish.iter().map(|f| f.value).sum()
    }

    /// Escape multiplier from anchor fish in the basket: each anchor point cuts
    /// everyone's escape chance, down to MAX_ANCHOR_CALM.
    pub fn anchor_calm(&self) -> f32 {
        let anchors: f32 = self.fish.iter().map(|f| f.anchor()).sum();
        (1.0 - anchors).max(1.0 - crate::constants::MAX_ANCHOR_CALM)
    }

    pub fn remove_fish(&mut self, index: usize) -> Option<Fish> {
        if index < self.fish.len() {
            Some(self.fish.remove(index))
        } else {
            None
        }
    }

    pub fn cash_out(&mut self) -> Vec<Fish> {
        std::mem::take(&mut self.fish)
    }
}

/// Marker for selected uncle (shows their basket in UI)
#[derive(Component)]
pub struct SelectedUncleMarker;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum UncleType {
    Mongolian,  // Basic: 2s, 50g, best retention, small basket
    Somali,     // Fast: 1.5s, 150g, good retention, medium basket
    Japanese,   // RareFinder: 2.5s, 300g, bonus rare, large basket
    Bulgarian,  // Ghost Army: 2.2s, 500g, charges the G counterattack
}

impl UncleType {
    pub const ALL: [UncleType; 4] = [UncleType::Mongolian, UncleType::Somali, UncleType::Japanese, UncleType::Bulgarian];

    pub fn hotkey(&self) -> KeyCode {
        match self {
            UncleType::Mongolian => KeyCode::Digit1,
            UncleType::Somali => KeyCode::Digit2,
            UncleType::Japanese => KeyCode::Digit3,
            UncleType::Bulgarian => KeyCode::Digit4,
        }
    }

    pub fn hotkey_label(&self) -> &'static str {
        match self {
            UncleType::Mongolian => "1",
            UncleType::Somali => "2",
            UncleType::Japanese => "3",
            UncleType::Bulgarian => "4",
        }
    }

    /// Walking speed on land, in tiles per second.
    pub fn walk_speed(&self) -> f32 {
        match self {
            UncleType::Mongolian => 2.0,
            UncleType::Somali => 2.6,
            UncleType::Japanese => 1.7,
            UncleType::Bulgarian => 2.2,
        }
    }

    pub fn speed_ms(&self) -> u64 {
        match self {
            UncleType::Mongolian => 2000,
            UncleType::Somali => 1500,
            UncleType::Japanese => 2500,
            UncleType::Bulgarian => 2200,
        }
    }

    pub fn cost(&self) -> u32 {
        match self {
            UncleType::Mongolian => constants::MONGOLIAN_COST,
            UncleType::Somali => constants::SOMALI_COST,
            UncleType::Japanese => constants::JAPANESE_COST,
            UncleType::Bulgarian => constants::BULGARIAN_COST,
        }
    }

    /// Basket capacity - trade-off with other stats
    pub fn basket_capacity(&self) -> usize {
        match self {
            UncleType::Mongolian => 5,   // Small basket, best retention
            UncleType::Somali => 8,      // Medium basket, fast speed
            UncleType::Japanese => 12,   // Large basket, rare finder
            UncleType::Bulgarian => 8,   // Medium basket, Ghost Army charge
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            UncleType::Mongolian => "Mongolian Uncle",
            UncleType::Somali => "Somali Uncle",
            UncleType::Japanese => "Japanese Uncle",
            UncleType::Bulgarian => "Bulgarian Uncle",
        }
    }

    pub fn ability(&self) -> &'static str {
        match self {
            UncleType::Mongolian => "Strong Grip",
            UncleType::Somali => "Quick Reflexes",
            UncleType::Japanese => "Rare Finder",
            UncleType::Bulgarian => "Ghost Army",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            UncleType::Mongolian => "Best retention, small basket",
            UncleType::Somali => "Fast + good retention, medium basket",
            UncleType::Japanese => "Rare fish, large basket, weak grip",
            UncleType::Bulgarian => "Catches charge the Ghost Army (G)",
        }
    }

    /// Luck added to part rolls: favours parts with more rarity points.
    pub fn part_luck(&self) -> f32 {
        match self {
            UncleType::Japanese => constants::JAPANESE_PART_LUCK,
            _ => 0.0,
        }
    }

    pub fn retention_multiplier(&self) -> f32 {
        match self {
            UncleType::Mongolian => constants::MONGOLIAN_RETENTION,
            UncleType::Somali => constants::SOMALI_RETENTION,
            UncleType::Japanese => constants::JAPANESE_RETENTION,
            UncleType::Bulgarian => constants::BULGARIAN_RETENTION,
        }
    }
}

/// A fish sitting in an uncle's basket. Built from four rolled parts
/// (see `assets/data/fish_parts.ron` and `gameplay::fishing::roll_modular_fish`).
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Fish {
    pub name: String,
    /// Part ids joined as `aura:tech_mod:species:tail`. Unique per combination; FishDex key.
    pub signature: String,
    pub parts: FishParts,
    pub rarity: FishRarity,
    pub value: u32,
    /// True when 3+ parts share a non-Standard lore tag (2x value).
    pub synergy: bool,
    /// Seconds since the catch; escape risk climbs with it.
    pub time_alive: f32,
    /// Seconds left before a thrashing fish breaks free. None while calm.
    #[serde(default)]
    pub thrash: Option<f32>,
    pub caught_by_uncle: UncleType,
}

/// The four rolled parts of a fish.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FishParts {
    pub aura: FishPart,
    pub tech_mod: FishPart,
    pub species: FishPart,
    pub tail: FishPart,
}

impl FishParts {
    pub fn iter(&self) -> impl Iterator<Item = &FishPart> {
        [&self.aura, &self.tech_mod, &self.species, &self.tail].into_iter()
    }

    /// Summed part escape deltas, turned into a multiplier on escape chance.
    pub fn escape_multiplier(&self) -> f32 {
        (1.0 + self.iter().map(|p| p.escape_delta).sum::<f32>()).clamp(0.5, 2.0)
    }
}

/// One option for one slot of a fish, loaded from data.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FishPart {
    pub id: String,
    /// Shown in the fish's name. Empty means "leave this part out of the name".
    pub name: String,
    pub weight: u32,
    pub rarity_points: u32,
    pub value_mult: f32,
    pub escape_delta: f32,
    pub tag: LoreTag,
    /// Anchor strength: calms every fish in the same basket (Fiber-Optic parts).
    #[serde(default)]
    pub stabilizer: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum LoreTag {
    Standard,
    Caspian,
    FiveG,
    UncleBlessed,
    HollowEarth,
}

impl Fish {
    /// Escape chance per second: BaseEscape x (1 + seconds held x 0.08), scaled
    /// by rarity, parts and the uncle's grip. Keeps climbing on the walk to
    /// market, so holding for one more rare pull is a gamble.
    pub fn calculate_escape_chance(&self) -> f32 {
        use crate::constants::*;
        ESCAPE_BASE
            * (1.0 + self.time_alive * ESCAPE_RAMP_PER_SECOND)
            * self.rarity.escape_multiplier()
            * self.parts.escape_multiplier()
            * self.caught_by_uncle.retention_multiplier()
    }

    /// Chance this fish gets loose in the next ESCAPE_ODDS_WINDOW seconds at its
    /// current rate (the % the tooltips show).
    pub fn escape_odds(&self, lore_mult: f32) -> f32 {
        1.0 - (-self.calculate_escape_chance() * lore_mult * crate::constants::ESCAPE_ODDS_WINDOW).exp()
    }

    /// How much this fish steadies its basket mates.
    pub fn anchor(&self) -> f32 {
        self.parts.iter().map(|p| p.stabilizer).sum()
    }

    /// The non-Standard tag most of its parts share, if any.
    pub fn primary_tag(&self) -> Option<LoreTag> {
        let tags: Vec<LoreTag> = self.parts.iter().map(|p| p.tag).filter(|t| *t != LoreTag::Standard).collect();
        tags.iter().copied().max_by_key(|t| tags.iter().filter(|u| *u == t).count())
    }
}

impl LoreTag {
    pub fn label(&self) -> &'static str {
        match self {
            LoreTag::Standard => "Standard",
            LoreTag::Caspian => "Caspian",
            LoreTag::FiveG => "5G",
            LoreTag::UncleBlessed => "Uncle-Blessed",
            LoreTag::HollowEarth => "Hollow Earth",
        }
    }
}

/// Haul Multiplier for selling these fish together: +15% for each fish after
/// the first (one fish sells at 1.0x), and +50% when 3+ of them share a lore
/// tag (returned so the UI can name it).
pub fn haul_multiplier(fish: &[Fish]) -> (f32, Option<LoreTag>) {
    use crate::constants::*;
    let mut best: Option<(LoreTag, usize)> = None;
    for tag in fish.iter().filter_map(|f| f.primary_tag()) {
        let n = fish.iter().filter(|f| f.primary_tag() == Some(tag)).count();
        if best.map_or(true, |(_, m)| n > m) {
            best = Some((tag, n));
        }
    }
    let combo = best.filter(|(_, n)| *n >= HAUL_TAG_MIN).map(|(t, _)| t);
    let extra = fish.len().saturating_sub(1) as f32;
    let mult = 1.0 + HAUL_PER_FISH * extra + if combo.is_some() { HAUL_TAG_BONUS } else { 0.0 };
    (mult, combo)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub enum FishRarity {
    Common,
    Uncommon,
    Rare,
    CaspianElite,
    AzerbaijanSovereign,
}

impl FishRarity {
    /// Tier from the summed rarity points of a fish's four parts.
    pub fn from_points(points: u32) -> Self {
        use crate::constants::*;
        match points {
            p if p >= SOVEREIGN_MIN_POINTS => FishRarity::AzerbaijanSovereign,
            p if p >= ELITE_MIN_POINTS => FishRarity::CaspianElite,
            p if p >= RARE_MIN_POINTS => FishRarity::Rare,
            p if p >= UNCOMMON_MIN_POINTS => FishRarity::Uncommon,
            _ => FishRarity::Common,
        }
    }

    pub fn color(&self) -> Color {
        crate::art::palette::color(crate::art::palette::RARITY[*self as usize])
    }

    pub fn name(&self) -> &'static str {
        match self {
            FishRarity::Common => "Common",
            FishRarity::Uncommon => "Uncommon",
            FishRarity::Rare => "Rare",
            FishRarity::CaspianElite => "Caspian Elite",
            FishRarity::AzerbaijanSovereign => "Azerbaijan Sovereign",
        }
    }

    /// Rarer fish are stronger and more desperate.
    pub fn escape_multiplier(&self) -> f32 {
        use crate::constants::*;
        match self {
            FishRarity::Common => COMMON_ESCAPE_MULTIPLIER,
            FishRarity::Uncommon => UNCOMMON_ESCAPE_MULTIPLIER,
            FishRarity::Rare => RARE_ESCAPE_MULTIPLIER,
            FishRarity::CaspianElite => ELITE_ESCAPE_MULTIPLIER,
            FishRarity::AzerbaijanSovereign => SOVEREIGN_ESCAPE_MULTIPLIER,
        }
    }
}

// UI marker components
#[derive(Component)]
pub struct FishCountText;

#[derive(Component)]
pub struct GoldCountText;

#[derive(Component)]
pub struct MultiplierText;

#[derive(Component)]
pub struct SeedText;

#[derive(Component)]
pub struct UncleStatusText;

#[derive(Component)]
pub struct CatchValueText;

#[derive(Component)]
pub struct FishDexText;

/// The "3/5" basket chip floating over an uncle.
#[derive(Component)]
pub struct UncleBadge;

/// Corner brackets that follow the selected uncle.
#[derive(Component)]
pub struct SelectionBracket;

/// Everything that belongs to the current map (board art, frame), despawned on New World.
#[derive(Component)]
pub struct WorldBoard;

/// Time-of-day color wash over the board.
#[derive(Component)]
pub struct DayTint;

/// Header line above the basket list ("SOMALI UNCLE · 5/8").
#[derive(Component)]
pub struct BasketTitleText;

/// Sun or moon icon next to the clock.
#[derive(Component)]
pub struct TimeOfDayIcon;

#[derive(Component)]
pub struct CashOutButton;

#[derive(Component)]
pub struct CashOutAllButton;

#[derive(Component)]
pub struct NewWorldButton;

/// A shrimp pond on a steppe tile. Every harvest tick it adds
/// `euro_shrimp_units * SHRIMP_TONS_PER_UNIT` tons to the Shrimp Market.
#[derive(Component)]
pub struct ShrimpPond {
    pub x: usize,
    pub y: usize,
    pub euro_shrimp_units: u32,
    pub harvest_timer: Timer,
}

// Shrimp market panel
#[derive(Component)]
pub struct BiomassText;
#[derive(Component)]
pub struct ShrimpPriceText;
#[derive(Component)]
pub struct ShrimpTrendText;
/// One bar of the price sparkline; the index counts from the oldest price.
#[derive(Component)]
pub struct PriceSparkBar(pub usize);
#[derive(Component)]
pub struct SellShrimpButton;
#[derive(Component)]
pub struct SellShrimpValueText;
#[derive(Component)]
pub struct ChumButton;
#[derive(Component)]
pub struct ChumStatusText;
#[derive(Component)]
pub struct ChumBarFill;

#[derive(Component)]
pub struct FishFeedEntry;

#[derive(Component)]
pub struct UncleBasketDisplay;

// Day/Night cycle UI markers
#[derive(Component)]
pub struct DayNumberText;

#[derive(Component)]
pub struct TimeOfDayText;

#[derive(Component)]
pub struct CashOutStatusText;

/// "LET GO" button on a basket card: releases the fish at this index.
#[derive(Component)]
pub struct RemoveFishButton {
    pub fish_index: usize,
}

/// The red fill of a basket card's escape-risk bar.
#[derive(Component)]
pub struct RiskBarFill(pub usize);

// Lore event banner under the board
#[derive(Component)]
pub struct LoreBanner;
#[derive(Component)]
pub struct LoreIcon;
#[derive(Component)]
pub struct LoreTitleText;
#[derive(Component)]
pub struct LoreDetailText;
#[derive(Component)]
pub struct LoreBarFill;
/// "Saved" / "Loaded" line in the hire panel.
#[derive(Component)]
pub struct SaveStatusText;

/// Market demand readout on the lore banner.
#[derive(Component)]
pub struct DemandText;

/// Ghost Army meter readout on the lore banner.
#[derive(Component)]
pub struct GhostMeterText;


/// What a raider is carrying home.
#[derive(Clone, Debug)]
pub enum RaiderLoot {
    Nothing,
    /// A fish lifted from an uncle's basket.
    Fish { fish: Fish, from: Entity },
    /// Biomass skimmed off the Shrimp Market.
    Tons(f32),
}

#[derive(Clone, Debug, PartialEq)]
pub enum RaiderState {
    Approaching,
    Stealing(Timer),
    Fleeing,
}

/// A Wind Maxer drifting in from Dimension Z to rob an uncle or a pond.
/// Floats over water and land alike; click it to bonk it.
#[derive(Component, Debug)]
pub struct Raider {
    pub target: Entity,
    pub pos: Vec2,
    pub home: Vec2,
    pub state: RaiderState,
    pub loot: RaiderLoot,
    pub bob_phase: f32,
}

/// The rift a raider came through; it closes when that raider is gone.
#[derive(Component)]
pub struct RaidPortal(pub Entity);

/// "+15g" style text that drifts up and fades.
#[derive(Component)]
pub struct FloatText(pub Timer);

/// Warning line over the board while raiders are out.
#[derive(Component)]
pub struct RaidAlertText;

/// A UI panel the board shouldn't see clicks through.
#[derive(Component)]
pub struct BlocksPointer;

/// The floating tooltip that follows the cursor over the board.
#[derive(Component)]
pub struct HoverTooltip;
#[derive(Component)]
pub struct HoverTooltipText;

/// "Zz" or a spark over an uncle, showing their mood.
#[derive(Component)]
pub struct MoodMarker;

/// The right-click tile menu.
#[derive(Component)]
pub struct TileMenuRoot;

/// What a tile-menu entry does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TileAction {
    SendToMarket(Entity),
    LetGoCheapest(Entity),
    Wake(Entity),
    Select(Entity),
    Hire(UncleType),
    DigPond,
    /// Emergency Sprint to market.
    Sprint(Entity),
    /// Lease the next ring of land.
    LeaseRing,
    /// Move the market hall so its lower-left tile is here.
    MoveMarket,
    BuildStable,
    PaveRoad,
    /// Buy the next level of Mongolian Fishing Boots for this uncle.
    Boots(Entity),
    /// Fit this uncle with a CRT-Stasis Basket.
    CrtBasket(Entity),
    /// Build a Skebob drone pad here.
    BuildDronePad,
    /// Hire Selim Kerimov: his HQ goes here.
    BuildKerimov,
    /// Build a Khyrsos Mach 2.6 rail-launcher here.
    BuildLauncher,
    /// Fit the drone pad here with a Skebob Escape Interceptor.
    Interceptor,
    /// Hire into dock i's crew.
    HireAtDock(usize, UncleType),
    /// Build dock i.
    BuildDock(usize),
    /// Step dock i's sell order.
    CycleDockSell(usize),
    /// Flip dock i's hold-for-rares order.
    ToggleHoldRares(usize),
}

#[derive(Component)]
pub struct TileMenuButton(pub TileAction);

#[cfg(test)]
mod crew_layout_tests {
    use super::*;

    #[test]
    fn crew_sprites_on_one_side_do_not_overlap() {
        // Uncles draw 72 px tall; same-side neighbours must clear most of that.
        for s in 0..2u8 {
            let gap = crew_offset(s + 2).y - crew_offset(s).y;
            assert!(gap >= 64.0, "slot {s}: {gap}");
            assert_eq!(crew_offset(s).x, crew_offset(s + 2).x);
        }
    }
}
