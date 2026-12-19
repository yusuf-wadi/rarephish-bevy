//! Market demand, the Bulgarian Ghost Army, and Auto-Dispatch.
//!
//! Demand drifts between 0.7x and 1.8x and multiplies every sale. Bulgarian
//! uncles charge the Ghost Army meter with each catch; when it's full, G calls
//! the counterattack: raiders are bonked, turbines fall, the running event is
//! replaced by the Ghost Army (2x fishing), and demand rebounds. Called during a
//! Boot Market Crash, the rebound peaks at 5x.

use bevy::prelude::*;
use rand::Rng;
use crate::components::{MarketTile, Raider, ShrimpPond, Uncle, UncleState, UncleType};
use crate::constants::*;
use crate::events::{FishCaughtEvent, GhostArmyCalledEvent, HaulDispatchedEvent, LoreEventEnded, LoreEventStarted, RaiderBonkedEvent};
use crate::resources::{
    ActiveLoreEvent, GhostArmy, LandLease, LoreEventDirector, MarketDemand, Roads, ShrimpMarket, TileGrid, WorldSeed,
};
use super::market::{send_to_market, start_sprint};
use super::zara::ZaraTurbine;

/// Steps the demand walk and runs down any rebound.
pub fn market_demand_system(mut demand: ResMut<MarketDemand>, mut world_seed: ResMut<WorldSeed>, time: Res<Time>) {
    let dt = time.delta_seconds();
    demand.rebound_left = (demand.rebound_left - dt).max(0.0);
    demand.step_timer += dt;
    if demand.step_timer >= DEMAND_STEP_SECONDS {
        demand.step_timer = 0.0;
        let roll = world_seed.rng.gen::<f32>();
        demand.step(roll);
    }
}

/// Bulgarian catches fill the Ghost Army meter.
pub fn ghost_charge_system(
    mut caught: EventReader<FishCaughtEvent>,
    uncles_q: Query<&Uncle>,
    mut ghost: ResMut<GhostArmy>,
) {
    for ev in caught.read() {
        if uncles_q.get(ev.uncle).is_ok_and(|u| u.uncle_type == UncleType::Bulgarian) {
            ghost.charge = (ghost.charge + GHOST_CHARGE_PER_CATCH).min(1.0);
        }
    }
}

/// The demand peak a Ghost Army sets: 5x out of a Boot Market Crash.
pub fn ghost_rebound_peak(during_crash: bool) -> f32 {
    if during_crash { GHOST_REBOUND_PEAK } else { GHOST_SURGE_PEAK }
}

/// G with a full meter calls the Bulgarian Ghost Army.
#[allow(clippy::too_many_arguments)]
pub fn ghost_army_hotkey(
    keys: Res<ButtonInput<KeyCode>>,
    mut commands: Commands,
    mut ghost: ResMut<GhostArmy>,
    mut director: ResMut<LoreEventDirector>,
    mut demand: ResMut<MarketDemand>,
    mut shrimp: ResMut<ShrimpMarket>,
    raiders_q: Query<Entity, With<Raider>>,
    turbines_q: Query<Entity, With<ZaraTurbine>>,
    staff_q: Query<Entity, With<super::staff::ZaraStaff>>,
    mut staff_hits: EventWriter<crate::events::StaffHitEvent>,
    (mut bonks, mut started, mut ended, mut called): (
        EventWriter<RaiderBonkedEvent>,
        EventWriter<LoreEventStarted>,
        EventWriter<LoreEventEnded>,
        EventWriter<GhostArmyCalledEvent>,
    ),
) {
    if !keys.just_pressed(KeyCode::KeyG) || !ghost.ready() {
        return;
    }
    ghost.charge = 0.0;
    let previous = director.current_event;
    let broke_crash = previous == ActiveLoreEvent::BootMarketCrash;
    if previous == ActiveLoreEvent::RotterdamCodingShrimp {
        shrimp.pin_price(SHRIMP_PRICE_START);
    }
    if previous != ActiveLoreEvent::None {
        ended.send(LoreEventEnded { event: previous });
    }
    director.current_event = ActiveLoreEvent::GhostArmyCounterattack;
    director.event_timer = Timer::from_seconds(LORE_EVENT_SECONDS, TimerMode::Once);
    started.send(LoreEventStarted { event: ActiveLoreEvent::GhostArmyCounterattack });
    for raider in raiders_q.iter() {
        bonks.send(RaiderBonkedEvent { raider });
    }
    // The Ghost Army fires every Zara employee on the map.
    for staff in staff_q.iter() {
        staff_hits.send(crate::events::StaffHitEvent { staff, damage: u32::MAX });
    }
    for t in turbines_q.iter() {
        commands.entity(t).despawn_recursive();
    }
    let rebound = ghost_rebound_peak(broke_crash);
    demand.rebound(rebound);
    called.send(GhostArmyCalledEvent { rebound, broke_crash });
}

/// Console line for the counterattack.
pub fn log_ghost_army(mut called: EventReader<GhostArmyCalledEvent>) {
    for ev in called.read() {
        let how = if ev.broke_crash { "broke the Boot Market Crash" } else { "hold the shore" };
        println!("👻 Bulgarian Ghost Army called: they {how}. Demand rebounds to {:.1}x", ev.rebound);
    }
}

/// Uncles with Auto-Dispatch set send their own hauls (or sprint when a fish
/// starts thrashing).
#[allow(clippy::too_many_arguments)]
pub fn auto_dispatch_system(
    mut uncles_q: Query<(Entity, &mut Uncle)>,
    market_q: Query<&MarketTile>,
    ponds_q: Query<&ShrimpPond>,
    grid: Res<TileGrid>,
    roads: Res<Roads>,
    lease: Res<LandLease>,
    mut dispatched: EventWriter<HaulDispatchedEvent>,
    docks: Res<super::docks::Docks>,
) {
    let Ok(&market) = market_q.get_single() else { return };
    let ponds: Vec<IVec2> = ponds_q.iter().map(|p| IVec2::new(p.x as i32, p.y as i32)).collect();
    for (e, mut uncle) in uncles_q.iter_mut() {
        let Some(sprint) = uncle.auto.wants(&uncle) else { continue };
        // Hold-for-rares crews don't sell a basket of commons (a thrash sprint still goes).
        let holding = super::docks::dock_of(&uncle).is_some_and(|i| docks.orders(i).hold_rares);
        if holding && !sprint && !super::docks::has_rare(&uncle) {
            continue;
        }
        let fish_count = uncle.basket.fish.len();
        let was_fishing = uncle.state == UncleState::Fishing;
        let went = match (sprint, uncle.state) {
            (true, UncleState::Fishing | UncleState::ToMarket) if !uncle.awaiting_courier => {
                start_sprint(&mut uncle, &grid, market, &ponds, &roads, &lease)
            }
            (false, UncleState::Fishing) => send_to_market(&mut uncle, &grid, market, &ponds, &roads, &lease),
            _ => false,
        };
        if went && was_fishing {
            dispatched.send(HaulDispatchedEvent { uncle: e, fish_count });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{AutoDispatch, UncleBasket, UncleMood};

    #[test]
    fn demand_stays_in_its_band() {
        let mut d = MarketDemand::default();
        for i in 0..500 {
            d.step(if i % 7 < 5 { 1.0 } else { 0.0 });
            assert!((DEMAND_MIN..=DEMAND_MAX).contains(&d.walk));
        }
        for _ in 0..500 {
            d.step(0.0);
        }
        assert!((d.walk - DEMAND_MIN).abs() < 0.1, "a falling market bottoms out at {}", d.walk);
    }

    #[test]
    fn crash_rebound_peaks_at_five_and_eases_back() {
        let mut d = MarketDemand::default();
        d.rebound(ghost_rebound_peak(true));
        assert_eq!(d.value(), 5.0);
        d.rebound_left = REBOUND_SECONDS / 2.0;
        assert!((d.value() - 3.0).abs() < 1e-4);
        d.rebound_left = 0.0;
        assert_eq!(d.value(), d.walk);
        assert_eq!(ghost_rebound_peak(false), GHOST_SURGE_PEAK);
    }

    fn uncle(n: usize, cap: usize) -> Uncle {
        let mut basket = UncleBasket::new(cap);
        let fish = crate::systems::gameplay::roll_modular_fish(
            &mut <rand_chacha::ChaCha8Rng as rand::SeedableRng>::seed_from_u64(2),
            &crate::data_loader::PartCatalog::embedded(),
            0.0,
            UncleType::Mongolian,
        );
        basket.fish = vec![fish; n];
        Uncle {
            uncle_type: UncleType::Bulgarian,
            x: 0,
            y: 0,
            fishing_timer: Timer::from_seconds(1.0, TimerMode::Repeating),
            basket,
            state: UncleState::Fishing,
            path: vec![],
            pos: Vec2::ZERO,
            faces_left: false,
            mood: UncleMood::Awake,
            slot: 0,
            sprinting: false,
            boots: 0,
            awaiting_courier: false,
            crt: false,
            auto: AutoDispatch::Off,
            hand: false,
            hooked: None,
        }
    }

    #[test]
    fn auto_dispatch_thresholds() {
        let u = uncle(4, 8);
        assert_eq!(AutoDispatch::Off.wants(&u), None);
        assert_eq!(AutoDispatch::Half.wants(&u), Some(false));
        assert_eq!(AutoDispatch::Full.wants(&u), None);
        assert_eq!(AutoDispatch::Full.wants(&uncle(8, 8)), Some(false));
        assert_eq!(AutoDispatch::Half.wants(&uncle(0, 8)), None);
        let mut t = uncle(2, 8);
        assert_eq!(AutoDispatch::Thrashing.wants(&t), None);
        t.basket.fish[0].thrash = Some(1.0);
        assert_eq!(AutoDispatch::Thrashing.wants(&t), Some(true));
        // The menu cycles through all four and back.
        let mut a = AutoDispatch::Off;
        for _ in 0..4 {
            a = a.next();
        }
        assert_eq!(a, AutoDispatch::Off);
    }
}
