// Tilemap dimensions
pub const TILE_WIDTH: usize = 16;
pub const TILE_HEIGHT: usize = 12;
/// Board art is 16 px per tile, drawn at 3x.
pub const PIXEL_SCALE: f32 = 3.0;
pub const TILE_SIZE: f32 = 16.0 * PIXEL_SCALE;


// Game balance
pub const STARTING_GOLD: u32 = 100;
pub const MULTIPLIER_INCREMENT: f32 = 0.1;
pub const MAX_MULTIPLIER: f32 = 5.0;

// Day/Night Cycle
pub const DAY_LENGTH_SECONDS: f32 = 120.0;  // 2 minutes per full day cycle
pub const DAY_START_TIME: f32 = 0.25;       // Day starts at 25% (6 AM equivalent)
pub const NIGHT_START_TIME: f32 = 0.75;     // Night starts at 75% (6 PM equivalent)

// Cash-out economy
pub const STARTING_CASHOUTS_PER_DAY: u32 = 1;      // Begin with only 1 cash-out per day
pub const CASH_OUT_COOLDOWN: f32 = 5.0;            // 5 second cooldown between cashouts (prevents spam)

// === Modular fish ===
// Part tables live in assets/data/fish_parts.ron.
/// Gold value of a fish whose part multipliers are all 1.0.
pub const FISH_BASE_VALUE: f32 = 3.0;
/// Value multiplier when 3+ parts share a non-Standard lore tag.
pub const SYNERGY_VALUE_MULT: f32 = 2.0;
/// Each point of luck scales a part's weight by (1 + luck * rarity_points / LUCK_POINT_SCALE).
pub const LUCK_POINT_SCALE: f32 = 5.0;
pub const JAPANESE_PART_LUCK: f32 = 0.5;

// Rarity tier thresholds (summed rarity points of the 4 parts)
pub const UNCOMMON_MIN_POINTS: u32 = 15;
pub const RARE_MIN_POINTS: u32 = 29;
pub const ELITE_MIN_POINTS: u32 = 45;
pub const SOVEREIGN_MIN_POINTS: u32 = 60;

// === Fish Escape Physics Model ===
// Based on biased random walk research for fish flopping mechanics

// Metabolic Phases (time-based)
pub const BURST_PHASE_DURATION: f32 = 10.0;      // 0-10 seconds: high intensity
pub const STOCHASTIC_PHASE_DURATION: f32 = 20.0; // 10-30 seconds: lactic buildup
pub const FATIGUE_PHASE_START: f32 = 30.0;       // 30+ seconds: exhaustion

// Base escape probabilities per phase (per second, not per frame)
// These represent "flop frequency" × "success chance per flop"
pub const BURST_ESCAPE_BASE: f32 = 0.15;       // 15% per second (3-5 Hz flops)
pub const STOCHASTIC_ESCAPE_BASE: f32 = 0.08;  // 8% per second (1-2 Hz flops)
pub const FATIGUE_ESCAPE_BASE: f32 = 0.02;     // 2% per second (<0.5 Hz flops)

// Escape reduction per failed attempt (represents building "distance to safety")
// Each failed flop moves fish slightly away or at wrong angle
pub const ESCAPE_REDUCTION_PER_FAIL: f32 = 0.02; // -2% per failed attempt
pub const MIN_ESCAPE_CHANCE: f32 = 0.001;        // Never goes below 0.1%

// Rarity modifiers (rarer fish are stronger/more desperate)
pub const COMMON_ESCAPE_MULTIPLIER: f32 = 0.6;    // 60% of base
pub const UNCOMMON_ESCAPE_MULTIPLIER: f32 = 1.0;  // 100% of base  
pub const RARE_ESCAPE_MULTIPLIER: f32 = 1.4;      // 140% of base (more vigorous)
pub const ELITE_ESCAPE_MULTIPLIER: f32 = 1.7;
pub const SOVEREIGN_ESCAPE_MULTIPLIER: f32 = 2.0;

// Uncle retention abilities (reduce escape chance)
pub const MONGOLIAN_RETENTION: f32 = 1.0;  // No bonus (base)
pub const SOMALI_RETENTION: f32 = 0.9;     // 10% better retention (faster response)
pub const JAPANESE_RETENTION: f32 = 1.1;   // 10% worse (focused on rarity, not retention)

// Uncle costs
pub const MONGOLIAN_COST: u32 = 50;
pub const SOMALI_COST: u32 = 150;
pub const JAPANESE_COST: u32 = 300;

// World generation
pub const WATER_THRESHOLD: f32 = 0.3;
pub const CENTER_WATER_RADIUS: f32 = 3.0;
