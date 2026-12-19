//! Save and load (F5 / F9) to `saves/rarephish.ron`.
//!
//! The map isn't stored: it's rebuilt from the world seed, then the RNG is
//! moved to the saved stream position so catches carry on deterministically.

use std::path::{Path, PathBuf};
use bevy::prelude::*;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use crate::art::{palette, UiAssets, WorldArt};
use crate::components::{Fish, RaidPortal, Raider, SaveStatusText, ShrimpPond, Tile, Uncle, UncleType, WorldBoard};
use crate::constants::*;
use crate::resources::{
    ActiveLoreEvent, DayNightCycle, FishDex, GameState, LoreEventDirector, ShrimpMarket, WorldSeed,
};
use crate::systems::gameplay::{spawn_shrimp_pond, spawn_uncle};
use crate::systems::tilemap::{spawn_world, tile_world_pos};

/// 2: 48x32 canvas, lease rings, 2x2 market, uncle crews.
/// 3: 64x20 coastline, docks with crews of four and orders, R&D research.
///    (v3 saves gain the world chart and fleet; older v3 files load with a fresh one.)
pub const SAVE_VERSION: u32 = 3;

pub fn save_path() -> PathBuf {
    PathBuf::from("saves").join("rarephish.ron")
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct SaveGame {
    pub version: u32,
    pub seed: u64,
    /// ChaCha stream position, as a decimal string (it's a u128).
    pub rng_word_pos: String,
    pub gold: u32,
    pub fish_sold: u32,
    pub multiplier: f32,
    pub day: DaySave,
    pub fishdex: Vec<String>,
    pub best_catch: Option<(String, u32)>,
    pub market: MarketSave,
    pub lore: LoreSave,
    pub uncles: Vec<UncleSave>,
    pub ponds: Vec<PondSave>,
    #[serde(default)]
    pub lease_level: usize,
    /// Lower-left tile of the market hall.
    #[serde(default)]
    pub market_at: Option<(usize, usize)>,
    #[serde(default)]
    pub roads: Vec<(i32, i32)>,
    #[serde(default)]
    pub stables: Vec<(usize, usize)>,
    #[serde(default)]
    pub drone_pads: Vec<(usize, usize)>,
    /// Market demand walk and the Ghost Army meter.
    #[serde(default)]
    pub demand: Option<f32>,
    #[serde(default)]
    pub ghost_charge: f32,
    /// Azerbaijan Tech sites.
    #[serde(default)]
    pub kerimov_at: Option<(usize, usize)>,
    #[serde(default)]
    pub launchers: Vec<(usize, usize)>,
    /// Drone pads fitted with a Skebob Escape Interceptor.
    #[serde(default)]
    pub interceptors: Vec<(usize, usize)>,
    /// AzTech Guard Posts (each with its guard).
    #[serde(default)]
    pub guard_posts: Vec<(usize, usize)>,
    /// Unix seconds when this was saved, so raids while away can be resolved.
    #[serde(default)]
    pub saved_at: Option<u64>,
    /// Lifetime gold, God-Frequency CRT Relics and ascensions.
    #[serde(default)]
    pub progress: crate::resources::Progress,
    /// Built docks and their standing orders.
    #[serde(default)]
    pub docks: crate::systems::gameplay::Docks,
    /// Researched chips on the AzTech R&D board.
    #[serde(default)]
    pub research: crate::systems::gameplay::Research,
    /// The world chart, gates and fleet.
    #[serde(default)]
    pub world: crate::systems::gameplay::WorldState,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct DaySave {
    pub time_elapsed: f32,
    pub day_progress: f32,
    pub day_number: u32,
    pub is_day: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct MarketSave {
    pub biomass_tons: f32,
    pub index_v3_price: f32,
    pub chum_buff_remaining: f32,
    pub price_history: Vec<f32>,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct LoreSave {
    pub current_event: ActiveLoreEvent,
    pub event_elapsed: f32,
    pub cooldown_total: f32,
    pub cooldown_elapsed: f32,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct UncleSave {
    pub uncle_type: UncleType,
    pub x: usize,
    pub y: usize,
    pub basket: Vec<Fish>,
    #[serde(default)]
    pub slot: u8,
    #[serde(default)]
    pub boots: u8,
    #[serde(default)]
    pub crt: bool,
    #[serde(default)]
    pub auto: crate::components::AutoDispatch,
    #[serde(default)]
    pub hand: bool,
}

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct PondSave {
    pub x: usize,
    pub y: usize,
    pub euro_shrimp_units: u32,
}

pub fn write_save(save: &SaveGame, path: &Path) -> Result<(), String> {
    let text = ron::ser::to_string_pretty(save, ron::ser::PrettyConfig::default()).map_err(|e| e.to_string())?;
    #[cfg(target_arch = "wasm32")]
    {
        // In the browser the save lives in localStorage under its path.
        return web_storage()?
            .set_item(&path.to_string_lossy(), &text)
            .map_err(|_| "browser storage is full or blocked".to_string());
    }
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    #[cfg(not(target_arch = "wasm32"))]
    std::fs::write(path, text).map_err(|e| e.to_string())
}

#[cfg(target_arch = "wasm32")]
fn web_storage() -> Result<web_sys::Storage, String> {
    web_sys::window()
        .and_then(|w| w.local_storage().ok().flatten())
        .ok_or_else(|| "browser storage isn't available".to_string())
}

pub fn read_save(path: &Path) -> Result<SaveGame, String> {
    #[cfg(target_arch = "wasm32")]
    let text = web_storage()?
        .get_item(&path.to_string_lossy())
        .ok()
        .flatten()
        .ok_or_else(|| "no save yet".to_string())?;
    #[cfg(not(target_arch = "wasm32"))]
    let text = std::fs::read_to_string(path).map_err(|_| "no save file yet".to_string())?;
    let save: SaveGame = ron::from_str(&text).map_err(|e| format!("save file is damaged: {e}"))?;
    if save.version != SAVE_VERSION {
        return Err(format!("save version {} isn't supported", save.version));
    }
    Ok(save)
}

/// The save an Agartha Ascension loads: a fresh world on a new seed, with the
/// FishDex and the relics carried over.
pub fn ascension_save(seed: u64, dex: &FishDex, progress: &crate::resources::Progress) -> SaveGame {
    let day = DayNightCycle::default();
    let mut fishdex: Vec<String> = dex.discovered_signatures.iter().cloned().collect();
    fishdex.sort();
    let fresh = ShrimpMarket::default();
    SaveGame {
        version: SAVE_VERSION,
        seed,
        rng_word_pos: "0".into(),
        gold: STARTING_GOLD,
        fish_sold: 0,
        multiplier: 1.0,
        day: DaySave { time_elapsed: day.time_elapsed, day_progress: day.day_progress, day_number: day.day_number, is_day: day.is_day },
        fishdex,
        best_catch: dex.best_catch.clone(),
        market: MarketSave {
            biomass_tons: 0.0,
            index_v3_price: fresh.index_v3_price,
            chum_buff_remaining: 0.0,
            price_history: fresh.price_history.iter().copied().collect(),
        },
        lore: LoreSave {
            current_event: ActiveLoreEvent::None,
            event_elapsed: 0.0,
            cooldown_total: LORE_FIRST_EVENT_SECONDS,
            cooldown_elapsed: 0.0,
        },
        uncles: vec![],
        ponds: vec![],
        lease_level: 0,
        market_at: None,
        roads: vec![],
        stables: vec![],
        drone_pads: vec![],
        demand: None,
        ghost_charge: 0.0,
        kerimov_at: None,
        launchers: vec![],
        interceptors: vec![],
        guard_posts: vec![],
        saved_at: None,
        progress: crate::resources::Progress {
            lifetime_gold: 0,
            relics: progress.relics + progress.relics_on_ascend(),
            ascensions: progress.ascensions + 1,
        },
        docks: Default::default(),
        research: Default::default(),
        world: Default::default(),
    }
}

/// P, then P again within ASCEND_CONFIRM_SECONDS, ascends to Agartha once
/// lifetime sales pass 1B Manats.
pub fn ascend_hotkey(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut world_seed: ResMut<WorldSeed>,
    fishdex: Res<FishDex>,
    progress: Res<crate::resources::Progress>,
    mut status_q: Query<&mut Text, With<SaveStatusText>>,
    time: Res<Time>,
    mut armed: Local<f32>,
) {
    *armed = (*armed - time.delta_seconds()).max(0.0);
    if !keys.just_pressed(KeyCode::KeyP) || !progress.can_ascend() {
        return;
    }
    if *armed <= 0.0 {
        *armed = ASCEND_CONFIRM_SECONDS;
        set_status(&mut status_q, "Press P again to ascend to Agartha".into(), true);
        return;
    }
    *armed = 0.0;
    use rand::Rng;
    let seed = world_seed.rng.gen::<u32>() as u64;
    let save = ascension_save(seed, &fishdex, &progress);
    println!(
        "🌋 Ascending to Agartha: +{} God-Frequency CRT Relic(s), {} in all",
        progress.relics_on_ascend(),
        save.progress.relics
    );
    commands.insert_resource(PendingLoad(save));
    commands.insert_resource(Ascending);
}

/// Marks the queued load as an ascension, for the status line.
#[derive(Resource)]
pub struct Ascending;

/// A save read from disk, waiting to be applied this frame.
#[derive(Resource)]
pub struct PendingLoad(pub SaveGame);

pub fn unix_now() -> u64 {
    bevy::utils::SystemTime::now().duration_since(bevy::utils::SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn set_status(status_q: &mut Query<&mut Text, With<SaveStatusText>>, message: String, ok: bool) {
    if let Ok(mut t) = status_q.get_single_mut() {
        t.sections[0].value = message;
        t.sections[0].style.color = if ok { palette::GOOD } else { palette::ALERT };
    }
}

/// F5 writes a save; F9 reads one and queues it for `apply_pending_load`.
#[allow(clippy::too_many_arguments)]
pub fn save_load_hotkeys(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    world_seed: Res<WorldSeed>,
    game_state: Res<GameState>,
    day_night: Res<DayNightCycle>,
    fishdex: Res<FishDex>,
    market: Res<ShrimpMarket>,
    director: Res<LoreEventDirector>,
    uncles_q: Query<&Uncle>,
    ponds_q: Query<&ShrimpPond>,
    mut status_q: Query<&mut Text, With<SaveStatusText>>,
    extra: (
        Res<crate::resources::LandLease>,
        Query<&crate::components::MarketTile>,
        Res<crate::resources::Roads>,
        Query<&crate::systems::gameplay::Stable>,
        Res<crate::resources::MarketDemand>,
        Res<crate::resources::GhostArmy>,
        Res<crate::resources::Progress>,
        Query<&crate::systems::gameplay::Stable, With<crate::systems::gameplay::Interceptor>>,
    ),
    (docks, research, world): (Res<crate::systems::gameplay::Docks>, Res<crate::systems::gameplay::Research>, Res<crate::systems::gameplay::WorldState>),
) {
    if keyboard.just_pressed(KeyCode::F5) {
        let mut signatures: Vec<String> = fishdex.discovered_signatures.iter().cloned().collect();
        signatures.sort();
        let save = SaveGame {
            version: SAVE_VERSION,
            seed: world_seed.seed,
            rng_word_pos: world_seed.rng.get_word_pos().to_string(),
            gold: game_state.gold,
            fish_sold: game_state.fish_count,
            multiplier: game_state.multiplier,
            day: DaySave {
                time_elapsed: day_night.time_elapsed,
                day_progress: day_night.day_progress,
                day_number: day_night.day_number,
                is_day: day_night.is_day,
            },
            fishdex: signatures,
            best_catch: fishdex.best_catch.clone(),
            market: MarketSave {
                biomass_tons: market.biomass_tons,
                index_v3_price: market.index_v3_price,
                chum_buff_remaining: market.chum_buff_remaining,
                price_history: market.price_history.iter().copied().collect(),
            },
            lore: LoreSave {
                current_event: director.current_event,
                event_elapsed: director.event_timer.elapsed_secs(),
                cooldown_total: director.next_event_cooldown.duration().as_secs_f32(),
                cooldown_elapsed: director.next_event_cooldown.elapsed_secs(),
            },
            uncles: uncles_q
                .iter()
                .map(|u| UncleSave {
                    uncle_type: u.uncle_type,
                    x: u.x,
                    y: u.y,
                    basket: u.basket.fish.clone(),
                    slot: u.slot,
                    boots: u.boots,
                    crt: u.crt,
                    auto: u.auto,
                    hand: u.hand,
                })
                .collect(),
            ponds: ponds_q
                .iter()
                .map(|p| PondSave { x: p.x, y: p.y, euro_shrimp_units: p.euro_shrimp_units })
                .collect(),
            lease_level: extra.0.level,
            market_at: extra.1.get_single().ok().map(|m| (m.x, m.y)),
            roads: {
                let mut r: Vec<(i32, i32)> = extra.2 .0.iter().map(|p| (p.x, p.y)).collect();
                r.sort();
                r
            },
            stables: extra.3.iter().filter(|s| s.site == crate::systems::gameplay::Site::Stable).map(|s| (s.x, s.y)).collect(),
            drone_pads: extra.3.iter().filter(|s| s.site == crate::systems::gameplay::Site::DronePad).map(|s| (s.x, s.y)).collect(),
            demand: Some(extra.4.walk),
            ghost_charge: extra.5.charge,
            kerimov_at: extra.3.iter().find(|s| s.site == crate::systems::gameplay::Site::KerimovHq).map(|s| (s.x, s.y)),
            launchers: extra.3.iter().filter(|s| s.site == crate::systems::gameplay::Site::Launcher).map(|s| (s.x, s.y)).collect(),
            interceptors: extra.7.iter().map(|s| (s.x, s.y)).collect(),
            saved_at: Some(unix_now()),
            guard_posts: extra.3.iter().filter(|s| s.site == crate::systems::gameplay::Site::GuardPost).map(|s| (s.x, s.y)).collect(),
            progress: extra.6.clone(),
            docks: docks.clone(),
            research: research.clone(),
            world: world.clone(),
        };
        match write_save(&save, &save_path()) {
            Ok(()) => {
                println!("💾 Saved to {}", save_path().display());
                set_status(&mut status_q, format!("Saved · day {} {}", day_night.day_number, day_night.time_string()), true);
            }
            Err(e) => set_status(&mut status_q, format!("Save failed: {e}"), false),
        }
    }

    if keyboard.just_pressed(KeyCode::F9) {
        match read_save(&save_path()) {
            Ok(save) => commands.insert_resource(PendingLoad(save)),
            Err(e) => set_status(&mut status_q, format!("Load failed: {e}"), false),
        }
    }
}

/// Swaps the running game for a queued save: map from the seed, then uncles,
/// ponds and every resource.
#[allow(clippy::too_many_arguments)]
pub fn apply_pending_load(
    pending: Option<Res<PendingLoad>>,
    mut commands: Commands,
    mut world_seed: ResMut<WorldSeed>,
    mut images: ResMut<Assets<Image>>,
    ui: Res<UiAssets>,
    world_art: Res<WorldArt>,
    mut state: ParamSet<(ResMut<GameState>, ResMut<DayNightCycle>, ResMut<FishDex>, ResMut<ShrimpMarket>, ResMut<LoreEventDirector>)>,
    old_q: Query<
        Entity,
        Or<(With<Tile>, With<WorldBoard>, With<Uncle>, With<ShrimpPond>, With<Raider>, With<RaidPortal>)>,
    >,
    mut status_q: Query<&mut Text, With<SaveStatusText>>,
    (mut lease, mut site, mut roads): (
        ResMut<crate::resources::LandLease>,
        ResMut<crate::resources::MarketSite>,
        ResMut<crate::resources::Roads>,
    ),
    extras_q: Query<
        Entity,
        Or<(
            With<crate::systems::gameplay::Stable>,
            With<crate::systems::gameplay::Courier>,
            With<crate::systems::gameplay::RoadTile>,
            With<crate::systems::gameplay::ZaraStaff>,
            With<crate::systems::gameplay::Guard>,
        )>,
    >,
    (mut demand, mut ghost, mut progress, ascending, mut news): (
        ResMut<crate::resources::MarketDemand>,
        ResMut<crate::resources::GhostArmy>,
        ResMut<crate::resources::Progress>,
        Option<Res<Ascending>>,
        EventWriter<crate::events::NewswireEvent>,
    ),
    (mut docks, mut research, mut selected_dock, mut world): (
        ResMut<crate::systems::gameplay::Docks>,
        ResMut<crate::systems::gameplay::Research>,
        ResMut<crate::systems::gameplay::SelectedDock>,
        ResMut<crate::systems::gameplay::WorldState>,
    ),
) {
    let Some(pending) = pending else { return };
    let mut save = pending.0.clone();
    // Zara raids that happened while the game was closed, fought by the
    // defenses that were standing (not on an ascension: that's a new world).
    let away = if ascending.is_some() { None } else { save.saved_at.map(|t| unix_now().saturating_sub(t) as f32) };
    let offline = away.map(|secs| {
        let defenses = crate::systems::gameplay::Defenses {
            guards: save.guard_posts.len(),
            launchers: save.launchers.len(),
            interceptors: save.interceptors.len(),
        };
        let mut baskets: Vec<Vec<Fish>> = save.uncles.iter().map(|u| u.basket.clone()).collect();
        let mut rng = ChaCha8Rng::seed_from_u64(save.seed ^ save.saved_at.unwrap_or(0));
        let report = crate::systems::gameplay::offline_raids(
            secs,
            save.progress.stage(),
            defenses,
            &mut baskets,
            &mut save.market.biomass_tons,
            &mut rng,
        );
        for (u, b) in save.uncles.iter_mut().zip(baskets) {
            u.basket = b;
        }
        save.gold += report.bounty;
        report
    });
    commands.remove_resource::<PendingLoad>();

    for e in old_q.iter() {
        commands.entity(e).despawn_recursive();
    }

    for e in extras_q.iter() {
        commands.entity(e).despawn_recursive();
    }
    roads.0.clear();
    for &(x, y) in &save.roads {
        crate::systems::gameplay::spawn_road(&mut commands, &world_art, &mut roads, IVec2::new(x, y));
    }
    for &(x, y) in &save.stables {
        crate::systems::gameplay::spawn_stable(&mut commands, &world_art, &ui, x, y, crate::systems::gameplay::CourierKind::Horse);
    }
    for &(x, y) in &save.drone_pads {
        let pad = crate::systems::gameplay::spawn_stable(&mut commands, &world_art, &ui, x, y, crate::systems::gameplay::CourierKind::Drone);
        if save.interceptors.contains(&(x, y)) {
            commands.entity(pad).insert(crate::systems::gameplay::Interceptor::default());
        }
    }
    if let Some((x, y)) = save.kerimov_at {
        crate::systems::gameplay::spawn_site(&mut commands, &world_art, x, y, crate::systems::gameplay::Site::KerimovHq);
    }
    for &(x, y) in &save.launchers {
        crate::systems::gameplay::spawn_site(&mut commands, &world_art, x, y, crate::systems::gameplay::Site::Launcher);
    }
    for &(x, y) in &save.guard_posts {
        crate::systems::gameplay::spawn_site(&mut commands, &world_art, x, y, crate::systems::gameplay::Site::GuardPost);
    }
    *progress = save.progress.clone();
    *docks = save.docks.clone();
    docks.built.resize(DOCK_XS.len(), None);
    *research = save.research.clone();
    selected_dock.0 = None;
    // The fleet sailed on while the game was closed.
    *world = save.world.clone();
    world.dirty += 1;
    if let Some(secs) = away {
        let reports = crate::systems::gameplay::world::offline_voyages(&mut world, secs);
        let (mut gs, mut prog) = (state.p0(), progress.clone());
        crate::systems::gameplay::world::apply_reports(reports, &mut gs, &mut prog, &mut |text, color| {
            news.send(crate::events::NewswireEvent { text, color });
        });
        progress.lifetime_gold = prog.lifetime_gold;
    }
    // Staff raids start over with the usual grace period.
    commands.insert_resource(crate::systems::gameplay::StaffDirector::default());
    *demand = crate::resources::MarketDemand::default();
    if let Some(walk) = save.demand {
        demand.walk = walk.clamp(DEMAND_MIN, DEMAND_MAX);
    }
    ghost.charge = save.ghost_charge.clamp(0.0, 1.0);
    lease.level = save.lease_level.min(crate::constants::LEASE_RINGS.len() - 1);
    site.0 = save.market_at.map(|(x, y)| IVec2::new(x as i32, y as i32));

    // Same seed, same map. Then jump the RNG to where the save left it.
    world_seed.seed = save.seed;
    world_seed.rng = ChaCha8Rng::seed_from_u64(save.seed);
    let tiles = spawn_world(&mut commands, &mut world_seed, &mut images);
    if let Ok(pos) = save.rng_word_pos.parse::<u128>() {
        world_seed.rng.set_word_pos(pos);
    }

    let in_bounds = |x: usize, y: usize| y < tiles.len() && x < tiles[y].len();
    for u in &save.uncles {
        if !in_bounds(u.x, u.y) {
            continue;
        }
        let kit = crate::components::UncleKit { boots: u.boots, crt: u.crt, auto: u.auto, hand: u.hand };
        spawn_uncle(&mut commands, &ui, &world_art, u.uncle_type, tile_world_pos(u.x, u.y), u.x, u.y, u.basket.clone(), u.slot, kit, research.rod_tier());
    }
    for p in &save.ponds {
        if !in_bounds(p.x, p.y) {
            continue;
        }
        spawn_shrimp_pond(&mut commands, &world_art, tile_world_pos(p.x, p.y), p.x, p.y, p.euro_shrimp_units);
    }

    {
        let mut gs = state.p0();
        gs.gold = save.gold;
        gs.fish_count = save.fish_sold;
        gs.multiplier = save.multiplier;
    }
    {
        let mut day = state.p1();
        day.time_elapsed = save.day.time_elapsed;
        day.day_progress = save.day.day_progress;
        day.day_number = save.day.day_number;
        day.is_day = save.day.is_day;
    }
    {
        let mut dex = state.p2();
        dex.discovered_signatures.clear();
        dex.discovered_parts.clear();
        for sig in &save.fishdex {
            dex.add_signature(sig);
        }
        dex.best_catch = save.best_catch.clone();
    }
    {
        let mut market = state.p3();
        *market = ShrimpMarket::default();
        market.biomass_tons = save.market.biomass_tons;
        market.index_v3_price = save.market.index_v3_price;
        market.chum_buff_remaining = save.market.chum_buff_remaining;
        if !save.market.price_history.is_empty() {
            market.price_history = save.market.price_history.iter().copied().collect();
        }
    }
    {
        let mut director = state.p4();
        *director = LoreEventDirector::default();
        director.current_event = save.lore.current_event;
        director.event_timer = Timer::from_seconds(LORE_EVENT_SECONDS, TimerMode::Once);
        director.event_timer.set_elapsed(std::time::Duration::from_secs_f32(save.lore.event_elapsed.max(0.0)));
        director.next_event_cooldown = Timer::from_seconds(save.lore.cooldown_total.max(0.1), TimerMode::Once);
        director.next_event_cooldown.set_elapsed(std::time::Duration::from_secs_f32(save.lore.cooldown_elapsed.max(0.0)));
    }

    if ascending.is_some() {
        commands.remove_resource::<Ascending>();
        println!("🌋 Arrived in a new world (seed {}) with {} relic(s)", save.seed, save.progress.relics);
        set_status(&mut status_q, format!("Ascended · {} God-Frequency relic(s)", save.progress.relics), true);
    } else {
        println!("📂 Loaded {} (seed {})", save_path().display(), save.seed);
        match offline.filter(|r| r.raids > 0) {
            Some(report) => {
                println!("🛍 {}", report.summary());
                let clean = report.tally.fish_lost == 0 && report.tally.tons_lost < 0.05;
                news.send(crate::events::NewswireEvent {
                    text: report.summary(),
                    color: if clean { palette::GOOD } else { palette::ALERT },
                });
                set_status(&mut status_q, format!("Loaded · day {} · {} Zara raids while away", save.day.day_number, report.raids), true);
            }
            None => set_status(&mut status_q, format!("Loaded · day {}", save.day.day_number), true),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SaveGame {
        SaveGame {
            version: SAVE_VERSION,
            seed: 42,
            rng_word_pos: u128::MAX.to_string(),
            gold: 321,
            fish_sold: 9,
            multiplier: 1.3,
            day: DaySave {
                time_elapsed: 10.0,
                day_progress: 0.4,
                day_number: 3,
                is_day: true,
            },
            fishdex: vec!["a:b:c:d".into()],
            best_catch: Some(("Fish".into(), 30)),
            market: MarketSave { biomass_tons: 12.5, index_v3_price: 80.0, chum_buff_remaining: 4.0, price_history: vec![6.0, 80.0] },
            lore: LoreSave {
                current_event: ActiveLoreEvent::RotterdamCodingShrimp,
                event_elapsed: 5.0,
                cooldown_total: 60.0,
                cooldown_elapsed: 60.0,
            },
            uncles: vec![UncleSave {
                uncle_type: UncleType::Bulgarian,
                x: 3,
                y: 4,
                basket: vec![],
                slot: 1,
                boots: 2,
                crt: true,
                auto: crate::components::AutoDispatch::Full,
                hand: false,
            }],
            drone_pads: vec![(9, 9)],
            kerimov_at: Some((10, 10)),
            launchers: vec![(11, 11)],
            interceptors: vec![(9, 9)],
            guard_posts: vec![(12, 9)],
            saved_at: Some(1_700_000_000),
            progress: crate::resources::Progress { lifetime_gold: 40_000, relics: 2, ascensions: 1 },
            demand: Some(1.4),
            ghost_charge: 0.6,
            roads: vec![(4, 4), (5, 4)],
            stables: vec![(6, 6)],
            lease_level: 1,
            market_at: Some((20, 14)),
            ponds: vec![PondSave { x: 7, y: 8, euro_shrimp_units: 1 }],
            docks: {
                let mut d = crate::systems::gameplay::Docks::default();
                d.built[2] = Some(crate::systems::gameplay::DockOrders { sell: crate::components::AutoDispatch::Half, hold_rares: true });
                d
            },
            research: {
                let mut r = crate::systems::gameplay::Research::default();
                r.owned.insert(crate::systems::gameplay::Tech::BaitTin);
                r
            },
            world: {
                let mut w = crate::systems::gameplay::WorldState::default();
                let mut gold = 10_000;
                w.buy_ship(&mut gold);
                w.open_gate(crate::systems::gameplay::world::Gate::VolgaDon, &mut gold);
                w
            },
        }
    }

    #[test]
    fn save_round_trips_through_ron_on_disk() {
        let dir = std::env::temp_dir().join(format!("rarephish-test-{}", std::process::id()));
        let path = dir.join("save.ron");
        let save = sample();
        write_save(&save, &path).unwrap();
        assert_eq!(read_save(&path).unwrap(), save);
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn ascension_resets_the_world_and_keeps_relics() {
        let mut dex = FishDex::default();
        dex.add_signature("a:b:c:d");
        let p = crate::resources::Progress { lifetime_gold: AGARTHA_LIFETIME_GOLD * 2, relics: 1, ascensions: 1 };
        let save = ascension_save(7, &dex, &p);
        assert_eq!((save.gold, save.uncles.len(), save.lease_level), (STARTING_GOLD, 0, 0));
        assert_eq!(save.progress, crate::resources::Progress { lifetime_gold: 0, relics: 3, ascensions: 2 });
        assert_eq!(save.fishdex, vec!["a:b:c:d".to_string()]);
        assert_eq!(save.docks, crate::systems::gameplay::Docks::default());
        assert_eq!(save.research, crate::systems::gameplay::Research::default());
    }

    #[test]
    fn rng_resumes_from_saved_position() {
        use rand::Rng;
        let mut a = ChaCha8Rng::seed_from_u64(9);
        for _ in 0..1000 {
            a.gen::<u32>();
        }
        let pos = a.get_word_pos().to_string();
        let mut b = ChaCha8Rng::seed_from_u64(9);
        b.set_word_pos(pos.parse().unwrap());
        assert_eq!(a.gen::<u64>(), b.gen::<u64>());
    }

    #[test]
    fn rejects_missing_and_foreign_saves() {
        assert!(read_save(Path::new("definitely/not/here.ron")).is_err());
        let dir = std::env::temp_dir().join(format!("rarephish-test-v-{}", std::process::id()));
        let path = dir.join("save.ron");
        write_save(&SaveGame { version: 99, ..sample() }, &path).unwrap();
        assert!(read_save(&path).unwrap_err().contains("version"));
        std::fs::remove_dir_all(dir).ok();
    }
}
