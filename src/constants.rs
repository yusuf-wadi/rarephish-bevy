// Tilemap dimensions: one long stretch of Caspian coast, sea at the top and the
// village at the bottom. Only the leased span is playable.
pub const TILE_WIDTH: usize = 64;
pub const TILE_HEIGHT: usize = 20;
/// Playable span for each lease level, centered: the starter stretch of coast,
/// then wider spans east and west. Always the full height.
pub const LEASE_RINGS: [(usize, usize); 4] = [(24, 20), (40, 20), (52, 20), (64, 20)];
/// Gold to lease each wider span.
pub const LEASE_COSTS: [u32; 4] = [0, 600, 3000, 12000];
/// Board art is 16 px per tile, drawn at 3x.
pub const PIXEL_SCALE: f32 = 3.0;
pub const TILE_SIZE: f32 = 16.0 * PIXEL_SCALE;


// Game balance
pub const STARTING_GOLD: u32 = 100;
pub const MULTIPLIER_INCREMENT: f32 = 0.1;
pub const MAX_MULTIPLIER: f32 = 2.5;
/// The sale streak holds this long after a sale, then cools back toward 1.0x.
pub const STREAK_GRACE_SECONDS: f32 = 20.0;
pub const STREAK_COOL_PER_SECOND: f32 = 0.05;
/// Every uncle and pond you own makes the next one this much dearer.
pub const PRICE_GROWTH: f32 = 1.2;

// Day/Night Cycle
pub const DAY_LENGTH_SECONDS: f32 = 120.0;  // 2 minutes per full day cycle
pub const DAY_START_TIME: f32 = 0.25;       // Day starts at 25% (6 AM equivalent)
pub const NIGHT_START_TIME: f32 = 0.75;     // Night starts at 75% (6 PM equivalent)

// Cash-out economy
// === Rare Fish Market walk ===
/// Cash-outs happen at the market: uncles walk there and back.
/// Walking through water (wading) is this much slower than land.
pub const WADE_SPEED_MULT: f32 = 0.35;
/// A* step costs. Roads are cheapest so paths bend onto them.
pub const ROAD_PATH_COST: u32 = 2;
pub const LAND_PATH_COST: u32 = 4;
pub const WADE_PATH_COST: u32 = 16;
pub const POND_PATH_COST: u32 = 24;

// === Shrimp farms (Shrimp Index V3) ===
pub const SHRIMP_POND_COST: u32 = 200;
/// Each pond starts with this many euro shrimp units.
pub const SHRIMP_POND_UNITS: u32 = 1;
/// Ponds harvest on this tick...
pub const SHRIMP_HARVEST_SECONDS: f32 = 0.5;
/// ...adding this many tons per unit.
pub const SHRIMP_TONS_PER_UNIT: f32 = 0.25;
/// The Index V3 price moves every few seconds, staying inside this band (gold per ton).
pub const SHRIMP_PRICE_TICK_SECONDS: f32 = 3.0;
pub const SHRIMP_PRICE_MIN: f32 = 2.5;
pub const SHRIMP_PRICE_MAX: f32 = 12.0;
pub const SHRIMP_PRICE_START: f32 = 6.0;
/// Largest move in one price tick.
pub const SHRIMP_PRICE_STEP: f32 = 1.6;
/// Fraction of the gap to mid-band the price closes each tick.
pub const SHRIMP_PRICE_REVERSION: f32 = 0.12;
/// How many past prices the sparkline shows.
/// Selling shrimp pushes the Index V3 price down by this much per ton (up to the cap).
pub const SHRIMP_DUMP_PER_TON: f32 = 0.05;
pub const SHRIMP_DUMP_MAX: f32 = 5.0;
pub const SHRIMP_PRICE_HISTORY: usize = 24;
/// Chum: burn this much biomass for a rare-part luck boost.
pub const CHUM_COST_TONS: f32 = 50.0;
pub const CHUM_LUCK_BONUS: f32 = 0.85;
pub const CHUM_DURATION_SECONDS: f32 = 15.0;

// === Lore events ===
/// Calm time before the first event of a run.
pub const LORE_FIRST_EVENT_SECONDS: f32 = 60.0;
/// Calm time between events, rolled from this range.
pub const LORE_COOLDOWN_MIN: f32 = 50.0;
pub const LORE_COOLDOWN_MAX: f32 = 100.0;
pub const LORE_EVENT_SECONDS: f32 = 20.0;
/// Boot Market Crash: fish cash-outs pay this fraction.
pub const BOOT_CRASH_VALUE_MULT: f32 = 0.5;
/// Zara Wind Maxing Storm: uncles fish slower and fish slip away more.
pub const STORM_CATCH_SPEED_MULT: f32 = 0.6;
pub const STORM_ESCAPE_MULT: f32 = 1.15;
/// Ghost Army Counterattack: uncles fish twice as fast.
pub const GHOST_ARMY_CATCH_SPEED_MULT: f32 = 2.0;
/// Rotterdam Coding Shrimp: the Index V3 price is pinned here.
pub const ROTTERDAM_SHRIMP_PRICE: f32 = 80.0;

// === Raiders (Wind Maxers from Dimension Z) ===
pub const RAID_FIRST_SECONDS: f32 = 90.0;
pub const RAID_COOLDOWN_MIN: f32 = 40.0;
pub const RAID_COOLDOWN_MAX: f32 = 80.0;
/// During a Zara Wind Maxing Storm the next raid comes this many times sooner,
/// and each raid brings one extra raider.
pub const RAID_STORM_SPEEDUP: f32 = 2.0;
pub const RAIDER_SPEED: f32 = 70.0;
/// Time a raider spends grabbing loot at its target: the window to bonk it.
pub const RAIDER_STEAL_SECONDS: f32 = 1.5;
pub const RAIDER_POND_TONS: f32 = 8.0;
pub const RAIDER_BOUNTY: u32 = 15;
pub const RAIDER_CLICK_RADIUS: f32 = 32.0;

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

// === Fish escape: the longer a fish sits in a basket or travels, the more restless it gets ===
// Escape chance per second = ESCAPE_BASE x (1 + seconds held x 0.08)
// x rarity x parts x uncle grip. Fresh fish show ~3-12% odds per 10s; over
// 30s that loses about 10% of commons, 18% of uncommons, 33% of rares and
// 56% of sovereigns.
pub const ESCAPE_BASE: f32 = 0.003;
pub const ESCAPE_RAMP_PER_SECOND: f32 = 0.08;
/// Odds shown in tooltips are "chance to get loose in the next N seconds".
pub const ESCAPE_ODDS_WINDOW: f32 = 10.0;
/// A fish that wins its escape roll thrashes this long first: the window to act.
pub const THRASH_SECONDS: f32 = 2.5;

/// Anchor fish (Fiber-Optic parts) can calm a basket's escape chance by at most this much.
pub const MAX_ANCHOR_CALM: f32 = 0.5;

// === Haul combos ===
pub const HAUL_PER_FISH: f32 = 0.15;
pub const HAUL_TAG_BONUS: f32 = 0.5;
pub const HAUL_TAG_MIN: usize = 3;

// === Couriers ===
/// Emergency Sprint: walk speed and the burnout after selling.
pub const SPRINT_SPEED_MULT: f32 = 2.0;
pub const BURNOUT_SECONDS: f32 = 15.0;
/// Uncles per dock crew.
pub const CREW_MAX: usize = 4;
/// Moving the market hall to another 2x2 of steppe.
pub const MARKET_MOVE_COST: u32 = 300;

// Rarity modifiers (rarer fish are stronger and more desperate)
pub const COMMON_ESCAPE_MULTIPLIER: f32 = 0.5;
pub const UNCOMMON_ESCAPE_MULTIPLIER: f32 = 1.0;
pub const RARE_ESCAPE_MULTIPLIER: f32 = 2.0;
pub const ELITE_ESCAPE_MULTIPLIER: f32 = 3.2;
pub const SOVEREIGN_ESCAPE_MULTIPLIER: f32 = 4.2;

// Uncle retention abilities (reduce escape chance)
pub const MONGOLIAN_RETENTION: f32 = 1.0;  // No bonus (base)
pub const SOMALI_RETENTION: f32 = 0.9;     // 10% better retention (faster response)
pub const BULGARIAN_RETENTION: f32 = 0.95;
pub const JAPANESE_RETENTION: f32 = 1.1;   // 10% worse (focused on rarity, not retention)

// Uncle costs
pub const MONGOLIAN_COST: u32 = 50;
pub const SOMALI_COST: u32 = 150;
pub const JAPANESE_COST: u32 = 300;
pub const BULGARIAN_COST: u32 = 500;

// World generation: the coastline
/// Average first water row; the shore wanders SHORE_WOBBLE rows either side.
pub const SHORE_ROW: f32 = 9.5;
pub const SHORE_WOBBLE: f32 = 1.6;
pub const SHORE_MIN: usize = 8;
pub const SHORE_MAX: usize = 12;
/// Columns between shoreline noise points: bigger means broader bays.
pub const SHORE_CELL: usize = 7;
/// Per-column wobble, for a ragged beach.
pub const SHORE_JITTER: f32 = 0.7;

// === Docks (R1) ===
/// Fixed dock slots along the shore (tile columns), west to east.
pub const DOCK_XS: [usize; 10] = [5, 11, 17, 23, 29, 35, 41, 47, 53, 59];
/// Docks a new run starts with (indices into DOCK_XS): the middle stretch.
pub const START_DOCKS: [usize; 2] = [4, 5];
/// Price of the next dock, by how many are already built.
pub const DOCK_COSTS: [u32; 10] = [0, 0, 250, 600, 1200, 2000, 3200, 5000, 8000, 12000];
/// Piers run this many tiles out into the water.
pub const PIER_TILES: usize = 3;
/// Village building plots: these rows, every VILLAGE_PLOT_STEP columns.
pub const VILLAGE_PLOT_ROWS: [usize; 2] = [1, 4];
pub const VILLAGE_PLOT_STEP: usize = 3;
/// Lower-left tile of the market hall, in the middle of the village.
pub const MARKET_AT: (usize, usize) = (31, 2);

// === Camera ===
/// Zoom steps (orthographic scale). Each keeps art pixels whole: 1.5 shows the
/// starter basin, 3.0 the whole canvas.
pub const ZOOM_STEPS: [f32; 4] = [0.75, 1.0, 1.5, 3.0];
pub const DEFAULT_ZOOM_STEP: usize = 2;
pub const CAMERA_PAN_SPEED: f32 = 700.0;

// === Uncle moods (Sprint 1) ===
/// At night each fishing uncle nods off with this chance per second.
pub const DOZE_CHANCE_PER_SECOND: f32 = 1.0 / 45.0;
/// Waking a dozing uncle gives a Hustle Surge: 2x fishing and walking.
pub const HUSTLE_SECONDS: f32 = 10.0;
pub const HUSTLE_SPEED_MULT: f32 = 2.0;
/// Pointer travel (px) before a left press on an uncle counts as a drag.
pub const DRAG_THRESHOLD_PX: f32 = 12.0;

// === Catch feed and halos (Sprint 3) ===
/// Lines in the bottom-right catch feed, and how long each stays.
pub const FEED_LINES: usize = 4;
pub const FEED_SECONDS: f32 = 6.0;

// === Couriers, roads and boots (Sprint 4) ===
/// A 5G Horse runs this many times an uncle's base walking speed, on land only.
pub const HORSE_SPEED_TILES: f32 = 6.0;
pub const HORSE_STABLE_COST: u32 = 400;
/// Paved Steppe Roads: price per tile and the speed they give.
pub const ROAD_COST: u32 = 15;
pub const ROAD_HORSE_SPEED_MULT: f32 = 1.5;
pub const ROAD_WALK_SPEED_MULT: f32 = 1.25;
/// Mongolian Fishing Boots: price of each level and the walking speed each adds.
pub const BOOTS_COSTS: [u32; 3] = [80, 200, 450];
pub const BOOTS_SPEED_STEP: f32 = 0.25;

// --- Sprint 5: Zara turbines, market demand, Ghost Army, CRT baskets, drones ---

/// Market demand drifts in this band, a step every DEMAND_STEP_SECONDS.
pub const DEMAND_MIN: f32 = 0.7;
pub const DEMAND_MAX: f32 = 1.8;
pub const DEMAND_STEP_SECONDS: f32 = 4.0;
pub const DEMAND_STEP: f32 = 0.08;
/// Each Bulgarian catch fills this much of the Ghost Army meter.
pub const GHOST_CHARGE_PER_CATCH: f32 = 0.1;
/// Demand right after a Ghost Army called during a Boot Market Crash...
pub const GHOST_REBOUND_PEAK: f32 = 5.0;
/// ...or at any other time. It eases back over REBOUND_SECONDS.
pub const GHOST_SURGE_PEAK: f32 = 1.8;
pub const REBOUND_SECONDS: f32 = 25.0;
/// Zara Wind Maxing turbines rise during the storm, up to this many at once.
pub const TURBINE_MAX: usize = 3;
pub const TURBINE_SPAWN_SECONDS: f32 = 7.0;
/// Inside this many tiles of a turbine: uncles move and fish at TURBINE_SLOW...
pub const TURBINE_RADIUS_TILES: f32 = 3.5;
pub const TURBINE_SLOW: f32 = 0.3;
/// ...and their fish get restless TURBINE_ESCAPE_MULT times as fast.
pub const TURBINE_ESCAPE_MULT: f32 = 2.0;
/// Clicks to topple one, and the gold it pays.
pub const TURBINE_HP: u8 = 3;
pub const TURBINE_BOUNTY: u32 = 25;
pub const TURBINE_CLICK_RADIUS: f32 = 40.0;
/// CRT-Stasis Basket: fish age at this rate, halving escape escalation.
pub const CRT_BASKET_COST: u32 = 350;
pub const CRT_AGE_RATE: f32 = 0.5;
/// Tier 3 courier: Skebob / Air-Fryer drone. Flies straight over anything.
pub const DRONE_PAD_COST: u32 = 1200;
pub const DRONE_SPEED_TILES: f32 = 7.0;
/// Drones fly at this fraction of their speed in a Zara storm.
pub const DRONE_STORM_MULT: f32 = 0.5;

// --- Sprint 6: Azerbaijan Tech and Agartha Ascension ---

/// Lifetime gold that opens each lore stage (Coastal Hustle is stage 0).
pub const STAGE_THRESHOLDS: [u64; 5] = [0, 1_500, 8_000, 30_000, AGARTHA_LIFETIME_GOLD];
/// Agartha opens at 1B Manats of lifetime sales; one gold trades at this many Manats.
pub const MANATS_PER_GOLD: u64 = 1_000;
pub const AGARTHA_MANATS: u64 = 1_000_000_000;
pub const AGARTHA_LIFETIME_GOLD: u64 = AGARTHA_MANATS / MANATS_PER_GOLD;
/// Stage the Azerbaijan Tech buildings need.
pub const AZERTECH_STAGE: usize = 3;
/// Selim Kerimov's HQ: one per world. Uncles in his aura fish faster and hold tighter.
pub const KERIMOV_COST: u32 = 6_000;
pub const KERIMOV_RADIUS_TILES: f32 = 5.0;
pub const KERIMOV_SPEED_MULT: f32 = 1.5;
pub const KERIMOV_ESCAPE_MULT: f32 = 0.7;
/// Khyrsos Mach 2.6 rail-launcher: instant sale for hauls sent in range.
pub const KHYRSOS_COST: u32 = 9_000;
pub const KHYRSOS_RANGE_TILES: f32 = 6.0;
pub const KHYRSOS_COOLDOWN: f32 = 6.0;
pub const KHYRSOS_FRESHNESS_BONUS: f32 = 1.25;
pub const KHYRSOS_VAPORIZE_CHANCE: f32 = 0.15;
/// A fish this fidgety (part escape multiplier) is too fragile for Mach 2.6.
pub const FRAGILE_ESCAPE_MULT: f32 = 1.15;
/// Skebob Escape Interceptor: a drone pad upgrade that snatches escaping fish back.
pub const INTERCEPTOR_COST: u32 = 2_500;
pub const INTERCEPTOR_RANGE_TILES: f32 = 6.0;
pub const INTERCEPTOR_COOLDOWN: f32 = 5.0;
/// Each God-Frequency CRT Relic: +10% on every sale and extra part luck
/// (which favours Hollow-Earth parts, the rarest).
pub const RELIC_SALE_BONUS: f32 = 0.10;
pub const RELIC_LUCK: f32 = 0.25;
/// Seconds to press P again to confirm the ascension.
pub const ASCEND_CONFIRM_SECONDS: f32 = 3.0;

// === Zara employees (walk in from Dimension Z to raid) ===
/// Quiet time before the first Zara staff raid of a run.
pub const STAFF_FIRST_SECONDS: f32 = 150.0;
/// Seconds between raids at each lore stage (halved in a Wind Maxing Storm).
pub const STAFF_WAVE_GAP: [f32; 5] = [95.0, 75.0, 60.0, 50.0, 42.0];
/// Staff per raid at each lore stage.
pub const STAFF_WAVE_SIZE: [usize; 5] = [1, 2, 3, 4, 5];
/// Extra hit points per lore stage (+35% each).
pub const STAFF_HP_PER_STAGE: f32 = 0.35;
/// Time staff spend rummaging at a basket or pond: the window to stop them.
pub const STAFF_STEAL_SECONDS: f32 = 2.2;
pub const STAFF_CLICK_RADIUS: f32 = 26.0;
/// Floor Managers hurry staff within this many tiles.
pub const MANAGER_AURA_TILES: f32 = 3.0;
pub const MANAGER_HURRY: f32 = 1.3;
/// Shrimp a Visual Merchandiser carts off, before stage scaling (+25% a stage).
pub const MERCH_POND_TONS: f32 = 10.0;
/// AzTech Guard Post: one guard who walks out to fight staff near the post.
pub const GUARD_POST_COST: u32 = 450;
pub const GUARD_RANGE_TILES: f32 = 7.0; // village plots sit 4+ rows from the docks
pub const GUARD_SPEED: f32 = 95.0;
pub const GUARD_HIT_SECONDS: f32 = 0.7;
pub const GUARD_DAMAGE: u32 = 1;
/// Khyrsos rail-launchers fire a slug at staff in range on their own recharge.
pub const LAUNCHER_ZAP_DAMAGE: u32 = 5;
pub const LAUNCHER_ZAP_COOLDOWN: f32 = 3.0;
/// Raids resolved for time away are capped at this much absence.
pub const OFFLINE_CAP_SECONDS: f32 = 8.0 * 3600.0;
