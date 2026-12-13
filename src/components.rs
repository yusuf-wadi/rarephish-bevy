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
    pub x: usize,
    pub y: usize,
    pub fishing_timer: Timer,
    pub basket: UncleBasket,
}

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

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum UncleType {
    Mongolian,  // Basic: 2s, 50g, best retention, small basket
    Somali,     // Fast: 1.5s, 150g, good retention, medium basket
    Japanese,   // RareFinder: 2.5s, 300g, bonus rare, large basket
}

impl UncleType {
    pub fn speed_ms(&self) -> u64 {
        match self {
            UncleType::Mongolian => 2000,
            UncleType::Somali => 1500,
            UncleType::Japanese => 2500,
        }
    }

    pub fn cost(&self) -> u32 {
        match self {
            UncleType::Mongolian => constants::MONGOLIAN_COST,
            UncleType::Somali => constants::SOMALI_COST,
            UncleType::Japanese => constants::JAPANESE_COST,
        }
    }

    /// Basket capacity - trade-off with other stats
    pub fn basket_capacity(&self) -> usize {
        match self {
            UncleType::Mongolian => 5,   // Small basket, best retention
            UncleType::Somali => 8,      // Medium basket, fast speed
            UncleType::Japanese => 12,   // Large basket, rare finder
        }
    }

    /// Asset path for uncle sprite
    pub fn asset_path(&self) -> Option<&'static str> {
        match self {
            UncleType::Mongolian => None,
            UncleType::Somali => None,
            UncleType::Japanese => None,
        }
    }

    pub fn letter(&self) -> &'static str {
        match self {
            UncleType::Mongolian => "M",
            UncleType::Somali => "S",
            UncleType::Japanese => "J",
        }
    }

    pub fn color(&self) -> Color {
        match self {
            UncleType::Mongolian => Color::srgb(0.824, 0.706, 0.549),
            UncleType::Somali => Color::srgb(0.247, 0.596, 0.757),
            UncleType::Japanese => Color::srgb(0.969, 0.706, 0.788),
        }
    }

    pub fn emoji(&self) -> &'static str {
        match self {
            UncleType::Mongolian => "🏜️",
            UncleType::Somali => "🌊",
            UncleType::Japanese => "🗾",
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            UncleType::Mongolian => "Mongolian Uncle",
            UncleType::Somali => "Somali Uncle",
            UncleType::Japanese => "Japanese Uncle",
        }
    }

    pub fn ability(&self) -> &'static str {
        match self {
            UncleType::Mongolian => "Strong Grip",
            UncleType::Somali => "Quick Reflexes",
            UncleType::Japanese => "Rare Finder",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            UncleType::Mongolian => "Best retention, small basket",
            UncleType::Somali => "Fast + good retention, medium basket",
            UncleType::Japanese => "Rare fish, large basket, weak grip",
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
        }
    }
}

/// A fish sitting in an uncle's basket. Built from four rolled parts
/// (see `assets/data/fish_parts.ron` and `gameplay::fishing::roll_modular_fish`).
#[derive(Clone, Debug)]
pub struct Fish {
    pub name: String,
    /// Part ids joined as `aura:tech_mod:species:tail`. Unique per combination; FishDex key.
    pub signature: String,
    pub parts: FishParts,
    pub rarity: FishRarity,
    pub value: u32,
    /// True when 3+ parts share a non-Standard lore tag (2x value).
    pub synergy: bool,
    pub time_alive: f32,
    pub failed_escape_attempts: u32,
    pub caught_by_uncle: UncleType,
}

/// The four rolled parts of a fish.
#[derive(Clone, Debug)]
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
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
pub struct FishPart {
    pub id: String,
    /// Shown in the fish's name. Empty means "leave this part out of the name".
    pub name: String,
    pub weight: u32,
    pub rarity_points: u32,
    pub value_mult: f32,
    pub escape_delta: f32,
    pub tag: LoreTag,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Deserialize)]
pub enum LoreTag {
    Standard,
    Caspian,
    FiveG,
    UncleBlessed,
    HollowEarth,
}

impl Fish {
    pub fn get_phase(&self) -> MetabolicPhase {
        if self.time_alive < crate::constants::BURST_PHASE_DURATION {
            MetabolicPhase::Burst
        } else if self.time_alive < crate::constants::BURST_PHASE_DURATION + crate::constants::STOCHASTIC_PHASE_DURATION {
            MetabolicPhase::Stochastic
        } else {
            MetabolicPhase::Fatigue
        }
    }

    pub fn calculate_escape_chance(&self) -> f32 {
        use crate::constants::*;

        let phase_base = match self.get_phase() {
            MetabolicPhase::Burst => BURST_ESCAPE_BASE,
            MetabolicPhase::Stochastic => STOCHASTIC_ESCAPE_BASE,
            MetabolicPhase::Fatigue => FATIGUE_ESCAPE_BASE,
        };

        let rarity_mult = self.rarity.escape_multiplier();
        let parts_mult = self.parts.escape_multiplier();
        let uncle_mult = self.caught_by_uncle.retention_multiplier();
        let failed_reduction = self.failed_escape_attempts as f32 * ESCAPE_REDUCTION_PER_FAIL;

        (phase_base * rarity_mult * parts_mult * uncle_mult - failed_reduction)
            .max(MIN_ESCAPE_CHANCE)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum MetabolicPhase {
    Burst,
    Stochastic,
    Fatigue,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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
        match self {
            FishRarity::Common => Color::srgb(0.58, 0.64, 0.72),
            FishRarity::Uncommon => Color::srgb(0.13, 0.77, 0.37),
            FishRarity::Rare => Color::srgb(0.66, 0.33, 0.97),
            FishRarity::CaspianElite => Color::srgb(1.0, 0.55, 0.24),
            FishRarity::AzerbaijanSovereign => Color::srgb(1.0, 0.84, 0.35),
        }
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
pub struct CooldownText;

#[derive(Component)]
pub struct CatchValueText;

#[derive(Component)]
pub struct FishDexText;

#[derive(Component)]
pub struct CashOutButton;

#[derive(Component)]
pub struct CashOutAllButton;

#[derive(Component)]
pub struct NewWorldButton;

#[derive(Component)]
pub struct UncleSelectButton {
    pub uncle_type: UncleType,
}

#[derive(Component)]
pub struct FishFeedContainer;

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
pub struct CashoutsRemainingText;

// Fish removal button (stores index of fish to remove)
#[derive(Component)]
pub struct RemoveFishButton {
    pub fish_index: usize,
}
