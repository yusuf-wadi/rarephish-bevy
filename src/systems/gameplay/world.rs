//! The world map: a real-Earth chart (0.75 degree cells) that AzTech ships
//! reveal by sailing. Baku is HQ. The Caspian is landlocked, so the Volga-Don
//! canal is the first gate out; Suez and Panama are later shortcuts.
//!
//! Step 1 of the world plan: survey expeditions with one ship type. A survey
//! sails out to a chosen point and back, sweeping its sonar over the chart.
//! Each leg can meet a storm; three hits sink the ship. Sites sighted on the
//! way pay a chart bounty when the ship gets home.

use std::collections::BinaryHeap;
use std::cmp::Reverse;

use bevy::prelude::*;
use rand::{Rng, SeedableRng};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

use crate::art::palette;
use crate::events::NewswireEvent;
use crate::resources::{GameState, WorldSeed};

/// Chart size in cells: 480 x 224 at 0.75 degrees, lon -180..180, lat 80..-88.
pub const WW: usize = 480;
pub const WH: usize = 224;
pub const CELL_DEG: f32 = 0.75;
const LON0: f32 = -180.0;
const LAT0: f32 = 80.0;

/// Baked by tools/world_mask.py: 0 sea, 1 land, 2 Volga-Don, 3 Suez, 4 Panama.
static MASK: &[u8] = include_bytes!("../../../assets/data/world_mask.bin");

/// Survey ship: cells per second, cells of fuel for the round trip, sonar radius.
pub const SHIP_SPEED: f32 = 0.9;
pub const SHIP_RANGE: usize = 300;
pub const SONAR: i32 = 5;
pub const HULL: u8 = 3;
/// A storm can strike once per leg of this many cells.
pub const LEG_CELLS: usize = 24;
/// Hull mends at home, one point per this many seconds.
pub const REPAIR_SECS: f32 = 30.0;
/// Escalating ship prices; the fleet tops out at five.
pub const SHIP_COSTS: [u32; 5] = [250, 600, 1500, 4000, 9000];
pub const SHIP_NAMES: [&str; 5] = ["NEFTCHI", "SHIRVAN", "KHAZAR", "GOBUSTAN", "ABSHERON"];
/// A fishing trip's haul: a base plus a share that grows faster than the
/// distance, so far grounds pay for their storms.
pub const HAUL_BASE: f32 = 20.0;
pub const HAUL_DIST_POW: f32 = 1.3;
/// A fished-out ground takes this long to fill back up; hauls scale with how full it is.
pub const GROUND_REGROW_SECS: f32 = 180.0;
/// A plan ends on a fishing trip when its target is this close to a sighted ground.
pub const GROUND_REACH: f32 = 3.0;
/// Offline voyages are simulated for at most this long.
pub const OFFLINE_CAP_SECS: f32 = 8.0 * 3600.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Gate {
    VolgaDon,
    Suez,
    Panama,
}

impl Gate {
    pub const ALL: [Gate; 3] = [Gate::VolgaDon, Gate::Suez, Gate::Panama];

    /// Gold to open, or None while it isn't on offer yet.
    pub fn cost(self) -> Option<u32> {
        match self {
            Gate::VolgaDon => Some(1500),
            Gate::Suez => Some(6000),
            Gate::Panama => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Gate::VolgaDon => "VOLGA-DON CANAL",
            Gate::Suez => "SUEZ CANAL",
            Gate::Panama => "PANAMA CANAL",
        }
    }

    /// Where the lock icon sits.
    pub fn anchor(self) -> (f32, f32) {
        match self {
            Gate::VolgaDon => (48.6, 44.5),
            Gate::Suez => (30.4, 32.4),
            Gate::Panama => (9.2, -79.7),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    Sea,
    Land,
    Gate(Gate),
}

pub fn cell(x: i32, y: i32) -> Cell {
    if y < 0 || y >= WH as i32 {
        return Cell::Land;
    }
    let x = x.rem_euclid(WW as i32) as usize;
    match MASK[y as usize * WW + x] {
        0 => Cell::Sea,
        2 => Cell::Gate(Gate::VolgaDon),
        3 => Cell::Gate(Gate::Suez),
        4 => Cell::Gate(Gate::Panama),
        _ => Cell::Land,
    }
}

pub fn is_land(x: i32, y: i32) -> bool {
    cell(x, y) == Cell::Land
}

/// The cell a latitude/longitude falls in.
pub fn to_cell(lat: f32, lon: f32) -> IVec2 {
    IVec2::new(((lon - LON0) / CELL_DEG).floor() as i32, ((LAT0 - lat) / CELL_DEG).floor() as i32)
}

/// Nearest sea cell to a point (for ports and sites drawn on a coast).
pub fn nearest_sea(p: IVec2) -> IVec2 {
    for r in 0..12i32 {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) == r && cell(p.x + dx, p.y + dy) == Cell::Sea {
                    return IVec2::new((p.x + dx).rem_euclid(WW as i32), p.y + dy);
                }
            }
        }
    }
    p
}

/// Baku harbour.
pub fn hq() -> IVec2 {
    nearest_sea(to_cell(40.37, 49.95))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SiteKind {
    FishGround,
    Deposit,
    Wreck,
    Port,
    ShrimpWorks,
    ZaraRift,
    Agartha,
}

impl SiteKind {
    /// Chart bounty for the first sighting.
    pub fn bounty(self) -> u32 {
        match self {
            SiteKind::FishGround => 120,
            SiteKind::Deposit => 250,
            SiteKind::Wreck => 200,
            SiteKind::Port => 80,
            SiteKind::ShrimpWorks => 0,
            SiteKind::ZaraRift => 500,
            SiteKind::Agartha => 0,
        }
    }
}

pub struct SiteDef {
    pub name: &'static str,
    pub kind: SiteKind,
    pub lat: f32,
    pub lon: f32,
}

const fn site(name: &'static str, kind: SiteKind, lat: f32, lon: f32) -> SiteDef {
    SiteDef { name, kind, lat, lon }
}

/// Real places, from the Caspian out. Later steps give each kind its own
/// expedition (deep-sea fishing, plunder, salvage, trade).
pub const SITES: &[SiteDef] = &[
    site("Shrimp Works, Neftchala", SiteKind::ShrimpWorks, 39.4, 49.25),
    site("Caspian Sturgeon Banks", SiteKind::FishGround, 45.0, 49.8),
    site("Black Sea Anchovy Run", SiteKind::FishGround, 43.5, 33.0),
    site("Aegean Swordfish Lane", SiteKind::FishGround, 38.0, 25.0),
    site("Dogger Bank", SiteKind::FishGround, 54.8, 2.5),
    site("Lofoten Cod Grounds", SiteKind::FishGround, 68.0, 13.0),
    site("Grand Banks", SiteKind::FishGround, 45.0, -51.0),
    site("Canary Current", SiteKind::FishGround, 28.0, -16.0),
    site("Benguela Upwelling", SiteKind::FishGround, -25.0, 12.0),
    site("Arabian Sea Tuna", SiteKind::FishGround, 15.0, 62.0),
    site("Humboldt Current", SiteKind::FishGround, -15.0, -78.0),
    site("Kuroshio Current", SiteKind::FishGround, 33.0, 140.0),
    site("Bering Sea Pollock", SiteKind::FishGround, 58.0, -175.0),
    site("Mariana Trench", SiteKind::FishGround, 11.3, 142.2),
    site("Atlantis II Deep brines", SiteKind::Deposit, 21.4, 38.1),
    site("Kvanefjeld rare earths", SiteKind::Deposit, 60.9, -46.0),
    site("Minamitorishima REE mud", SiteKind::Deposit, 24.3, 154.0),
    site("Clarion-Clipperton nodules", SiteKind::Deposit, 12.0, -125.0),
    site("Kola loparite coast", SiteKind::Deposit, 69.5, 36.0),
    site("Steenkampskraal monazite", SiteKind::Deposit, -31.5, 17.5),
    site("TAG vent field", SiteKind::Deposit, 26.1, -44.8),
    site("Antikythera wreck", SiteKind::Wreck, 35.87, 23.31),
    site("Black Sea deep wrecks", SiteKind::Wreck, 42.5, 31.5),
    site("Titanic", SiteKind::Wreck, 41.73, -49.95),
    site("Bismarck", SiteKind::Wreck, 48.17, -16.2),
    site("San Jose galleon", SiteKind::Wreck, 10.2, -76.0),
    site("Istanbul", SiteKind::Port, 41.0, 28.9),
    site("Rotterdam", SiteKind::Port, 51.95, 4.1),
    site("Lagos", SiteKind::Port, 6.4, 3.4),
    site("Mumbai", SiteKind::Port, 18.9, 72.8),
    site("Singapore", SiteKind::Port, 1.3, 103.8),
    site("Tokyo", SiteKind::Port, 35.6, 139.8),
    site("New York", SiteKind::Port, 40.6, -74.0),
    site("Zara rift", SiteKind::ZaraRift, 55.0, -25.0),
    site("Agartha", SiteKind::Agartha, 77.6, 0.0),
];

pub fn site_cell(i: usize) -> IVec2 {
    to_cell(SITES[i].lat, SITES[i].lon)
}

/// How a site shows on the chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteView {
    Hidden,
    /// Near charted water: a dim outline.
    Rumour,
    Sighted,
}

/// Fleet-lane R&D, mirrored from Research so voyages can read it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FleetTech {
    pub outboard: bool,
    pub trawler: bool,
    pub sonar: bool,
}

impl FleetTech {
    pub fn speed(self) -> f32 {
        SHIP_SPEED * if self.outboard { 1.5 } else { 1.0 }
    }

    pub fn sonar(self) -> i32 {
        SONAR + if self.sonar { 3 } else { 0 }
    }

    pub fn haul_mult(self) -> f32 {
        (if self.trawler { 2.0 } else { 1.0 }) * (if self.sonar { 1.5 } else { 1.0 })
    }

    /// Gold a fishing trip brings home from a ground `turn` cells out.
    pub fn haul(self, turn: usize) -> u32 {
        ((HAUL_BASE + (turn as f32).powf(HAUL_DIST_POW)) * self.haul_mult()).round() as u32
    }
}

/// A ship at sea: the full loop out and back, and where along it the ship is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Voyage {
    pub path: Vec<(i16, i16)>,
    /// Index of the turn-around cell.
    pub turn: usize,
    /// Progress along `path`, in cells.
    pub pos: f32,
    pub legs_rolled: usize,
    /// Storm rolls are seeded per voyage so a load replays the same seas.
    pub seed: u64,
    /// Sites first sighted on this voyage: paid on the way home.
    pub found: Vec<usize>,
    pub charted: u32,
    /// The fishing ground this trip works, and the haul it brings home.
    #[serde(default)]
    pub fishing: Option<usize>,
    #[serde(default)]
    pub haul: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ship {
    pub id: u32,
    pub name: String,
    pub damage: u8,
    #[serde(default)]
    pub repair: f32,
    pub voyage: Option<Voyage>,
    /// What the last finished survey sighted, shown on the ship's card.
    #[serde(default)]
    pub last_found: Vec<usize>,
}

impl Ship {
    pub fn at_sea(&self) -> bool {
        self.voyage.is_some()
    }
}

#[derive(Resource, Clone, Debug, Serialize, Deserialize)]
pub struct WorldState {
    #[serde(with = "rle")]
    pub revealed: Vec<bool>,
    pub gates_open: Vec<Gate>,
    pub sighted: Vec<usize>,
    pub ships: Vec<Ship>,
    pub ships_bought: u32,
    pub ships_lost: u32,
    /// Fishing grounds still refilling: (site, seconds left).
    #[serde(default)]
    pub ground_rest: Vec<(usize, f32)>,
    /// Bumped whenever the chart picture must be redrawn.
    #[serde(skip)]
    pub dirty: u64,
    /// Fleet R&D (synced from Research every change).
    #[serde(skip)]
    pub fleet: FleetTech,
}

impl Default for WorldState {
    fn default() -> Self {
        let mut w = Self {
            revealed: vec![false; WW * WH],
            gates_open: Vec::new(),
            sighted: Vec::new(),
            ships: Vec::new(),
            ships_bought: 0,
            ships_lost: 0,
            ground_rest: Vec::new(),
            dirty: 1,
            fleet: FleetTech::default(),
        };
        // The home sea is charted from the start: every Caspian cell and its shores.
        let start = hq();
        let mut stack = vec![start];
        let mut seen = vec![false; WW * WH];
        seen[idx(start)] = true;
        while let Some(p) = stack.pop() {
            w.reveal(p, 2);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let n = IVec2::new((p.x + dx).rem_euclid(WW as i32), p.y + dy);
                if cell(n.x, n.y) == Cell::Sea && !seen[idx(n)] {
                    seen[idx(n)] = true;
                    stack.push(n);
                }
            }
        }
        w.sight_near(start, 12, None);
        w
    }
}

/// Equal when the chart, gates and fleet match (the redraw counter doesn't count).
impl PartialEq for WorldState {
    fn eq(&self, o: &Self) -> bool {
        self.revealed == o.revealed
            && self.gates_open == o.gates_open
            && self.sighted == o.sighted
            && self.ships == o.ships
            && self.ships_bought == o.ships_bought
            && self.ships_lost == o.ships_lost
            && self.ground_rest == o.ground_rest
    }
}

fn idx(p: IVec2) -> usize {
    p.y as usize * WW + p.x.rem_euclid(WW as i32) as usize
}

impl WorldState {
    pub fn is_revealed(&self, x: i32, y: i32) -> bool {
        y >= 0 && y < WH as i32 && self.revealed[y as usize * WW + x.rem_euclid(WW as i32) as usize]
    }

    /// Reveals a disc; returns how many cells were new.
    pub fn reveal(&mut self, c: IVec2, r: i32) -> u32 {
        let mut new = 0;
        for dy in -r..=r {
            for dx in -r..=r {
                if dx * dx + dy * dy > r * r + r {
                    continue;
                }
                let (x, y) = (c.x + dx, c.y + dy);
                if y < 0 || y >= WH as i32 {
                    continue;
                }
                let i = y as usize * WW + x.rem_euclid(WW as i32) as usize;
                if !self.revealed[i] {
                    self.revealed[i] = true;
                    new += 1;
                }
            }
        }
        if new > 0 {
            self.dirty += 1;
        }
        new
    }

    /// Marks sites within `r` cells as sighted; new ones go on `found`.
    fn sight_near(&mut self, c: IVec2, r: i32, mut found: Option<&mut Vec<usize>>) {
        for (i, site) in SITES.iter().enumerate() {
            if self.sighted.contains(&i) || site.kind == SiteKind::Agartha {
                continue;
            }
            if wrap_dist(site_cell(i), c) <= r as f32 {
                self.sighted.push(i);
                self.dirty += 1;
                if let Some(f) = found.as_deref_mut() {
                    f.push(i);
                }
            }
        }
    }

    pub fn site_view(&self, i: usize) -> SiteView {
        if self.sighted.contains(&i) {
            return SiteView::Sighted;
        }
        // Agartha always shows as a rumour at the top of the world.
        if SITES[i].kind == SiteKind::Agartha {
            return SiteView::Rumour;
        }
        let c = site_cell(i);
        let r = 22;
        for dy in (-r..=r).step_by(3) {
            for dx in (-r..=r).step_by(3) {
                if self.is_revealed(c.x + dx, c.y + dy) {
                    return SiteView::Rumour;
                }
            }
        }
        SiteView::Hidden
    }

    pub fn gate_open(&self, g: Gate) -> bool {
        self.gates_open.contains(&g)
    }

    pub fn passable(&self, x: i32, y: i32) -> bool {
        match cell(x, y) {
            Cell::Sea => true,
            Cell::Land => false,
            Cell::Gate(g) => self.gate_open(g),
        }
    }

    pub fn next_ship_cost(&self) -> Option<u32> {
        SHIP_COSTS.get(self.ships_bought as usize).copied().filter(|_| self.ships.len() < SHIP_COSTS.len())
    }

    pub fn buy_ship(&mut self, gold: &mut u32) -> bool {
        let Some(cost) = self.next_ship_cost() else { return false };
        if *gold < cost {
            return false;
        }
        *gold -= cost;
        let n = self.ships_bought as usize;
        let id = self.ships_bought + 1;
        let name = format!("{}{}", SHIP_NAMES[n % SHIP_NAMES.len()], if n >= SHIP_NAMES.len() { format!(" {}", n / SHIP_NAMES.len() + 1) } else { String::new() });
        self.ships.push(Ship { id, name, damage: 0, repair: 0.0, voyage: None, last_found: Vec::new() });
        self.ships_bought += 1;
        self.dirty += 1;
        true
    }

    pub fn open_gate(&mut self, g: Gate, gold: &mut u32) -> bool {
        let Some(cost) = g.cost() else { return false };
        if self.gate_open(g) || *gold < cost {
            return false;
        }
        *gold -= cost;
        self.gates_open.push(g);
        self.dirty += 1;
        true
    }

    /// Shortest sea route from HQ to `to` (8-way, wraps east-west).
    pub fn route(&self, to: IVec2) -> Option<Vec<IVec2>> {
        let from = hq();
        let to = IVec2::new(to.x.rem_euclid(WW as i32), to.y);
        if !self.passable(to.x, to.y) {
            return None;
        }
        let n = WW * WH;
        let mut cost = vec![u32::MAX; n];
        let mut prev = vec![u32::MAX; n];
        let mut heap = BinaryHeap::new();
        let h = |p: IVec2| (wrap_dist(p, to) * 10.0) as u32;
        cost[idx(from)] = 0;
        heap.push(Reverse((h(from), 0u32, from.x, from.y)));
        while let Some(Reverse((_, g, x, y))) = heap.pop() {
            let p = IVec2::new(x, y);
            if p == to {
                break;
            }
            if g > cost[idx(p)] {
                continue;
            }
            for (dx, dy, step) in [(1, 0, 10), (-1, 0, 10), (0, 1, 10), (0, -1, 10), (1, 1, 14), (1, -1, 14), (-1, 1, 14), (-1, -1, 14)] {
                let q = IVec2::new((x + dx).rem_euclid(WW as i32), y + dy);
                if q.y < 0 || q.y >= WH as i32 || !self.passable(q.x, q.y) {
                    continue;
                }
                let ng = g + step;
                if ng < cost[idx(q)] {
                    cost[idx(q)] = ng;
                    prev[idx(q)] = idx(p) as u32;
                    heap.push(Reverse((ng + h(q), ng, q.x, q.y)));
                }
            }
        }
        if cost[idx(to)] == u32::MAX {
            return None;
        }
        let mut path = vec![to];
        let mut i = idx(to);
        while i != idx(from) {
            i = prev[i] as usize;
            path.push(IVec2::new((i % WW) as i32, (i / WW) as i32));
        }
        path.reverse();
        Some(path)
    }

    /// A sighted fishing ground within reach of `to`, if any.
    pub fn ground_near(&self, to: IVec2) -> Option<usize> {
        self.sighted
            .iter()
            .copied()
            .filter(|&i| SITES[i].kind == SiteKind::FishGround)
            .map(|i| (i, wrap_dist(nearest_sea(site_cell(i)), to)))
            .filter(|&(_, d)| d <= GROUND_REACH)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    }

    /// Plans a voyage to `to`: the loop out and back, if it's in range. Ending
    /// on a sighted fishing ground makes it a fishing trip that brings a haul.
    pub fn plan(&self, to: IVec2) -> Option<Plan> {
        let fishing = self.ground_near(to);
        let to = fishing.map_or(to, |i| nearest_sea(site_cell(i)));
        let out = self.route(to)?;
        let mut path = out.clone();
        path.extend(out.iter().rev().skip(1));
        let odds = Odds::of(&path, 0);
        let turn = out.len() - 1;
        let haul = fishing.map_or(0, |g| (self.fleet.haul(turn) as f32 * self.ground_stock(g)).round() as u32);
        Some(Plan { in_range: path.len() <= SHIP_RANGE, turn, path, odds, fishing, haul })
    }

    /// How full a ground is, 0 (just fished) to 1.
    pub fn ground_stock(&self, site: usize) -> f32 {
        self.ground_rest.iter().find(|(i, _)| *i == site).map_or(1.0, |(_, left)| 1.0 - left / GROUND_REGROW_SECS)
    }

    /// Cells per second for every ship.
    pub fn speed(&self) -> f32 {
        self.fleet.speed()
    }

    /// Sends a docked ship on a planned survey.
    pub fn launch(&mut self, ship: usize, plan: &Plan, seed: u64) -> bool {
        let Some(s) = self.ships.get_mut(ship) else { return false };
        if s.at_sea() || !plan.in_range || s.damage >= HULL {
            return false;
        }
        s.voyage = Some(Voyage {
            path: plan.path.iter().map(|p| (p.x as i16, p.y as i16)).collect(),
            turn: plan.turn,
            pos: 0.0,
            legs_rolled: 0,
            seed,
            found: Vec::new(),
            charted: 0,
            fishing: plan.fishing,
            haul: plan.haul,
        });
        self.dirty += 1;
        true
    }

    /// Moves every ship on by `dt` seconds; returns what happened.
    pub fn advance(&mut self, dt: f32) -> Vec<VoyageReport> {
        let mut reports = Vec::new();
        for (_, left) in self.ground_rest.iter_mut() {
            *left -= dt;
        }
        self.ground_rest.retain(|(_, left)| *left > 0.0);
        let mut i = 0;
        while i < self.ships.len() {
            let Some(mut v) = self.ships[i].voyage.take() else {
                // Docked: mend the hull.
                let s = &mut self.ships[i];
                if s.damage > 0 {
                    s.repair += dt;
                    while s.repair >= REPAIR_SECS && s.damage > 0 {
                        s.repair -= REPAIR_SECS;
                        s.damage -= 1;
                    }
                } else {
                    s.repair = 0.0;
                }
                i += 1;
                continue;
            };
            let last = (v.path.len() - 1) as f32;
            let from = v.pos.floor() as usize;
            v.pos = (v.pos + self.fleet.speed() * dt).min(last);
            let sonar = self.fleet.sonar();
            let to = v.pos.floor() as usize;
            let mut sunk = false;
            for step in from..=to {
                let (x, y) = v.path[step];
                let p = IVec2::new(x as i32, y as i32);
                v.charted += self.reveal(p, sonar);
                self.sight_near(p, sonar + 1, Some(&mut v.found));
                // A storm roll at the end of each leg.
                while (v.legs_rolled + 1) * LEG_CELLS <= step {
                    let p_storm = storm_chance(p);
                    let mut rng = ChaCha8Rng::seed_from_u64(v.seed ^ (v.legs_rolled as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15));
                    v.legs_rolled += 1;
                    if rng.gen::<f32>() < p_storm {
                        self.ships[i].damage += 1;
                        reports.push(VoyageReport::Storm { ship: self.ships[i].name.clone(), damage: self.ships[i].damage });
                        if self.ships[i].damage >= HULL {
                            sunk = true;
                            break;
                        }
                    }
                }
                if sunk {
                    break;
                }
            }
            self.dirty += 1;
            if sunk {
                let s = self.ships.remove(i);
                self.ships_lost += 1;
                reports.push(VoyageReport::Lost { ship: s.name, found: v.found.len() });
                continue;
            }
            if v.pos >= last {
                let bounty = v.found.iter().map(|&s| SITES[s].kind.bounty()).sum::<u32>() + v.charted / 4;
                // The hold fills with what the ground has left, then the ground rests.
                let haul = match v.fishing {
                    Some(g) => {
                        let h = (self.fleet.haul(v.turn) as f32 * self.ground_stock(g)).round() as u32;
                        self.ground_rest.retain(|(i, _)| *i != g);
                        self.ground_rest.push((g, GROUND_REGROW_SECS));
                        h
                    }
                    None => 0,
                };
                reports.push(VoyageReport::Home { ship: self.ships[i].name.clone(), found: v.found.clone(), bounty, ground: v.fishing, haul });
                self.ships[i].last_found = v.found;
            } else {
                self.ships[i].voyage = Some(v);
            }
            i += 1;
        }
        reports
    }
}

/// What a survey would cost and risk, before it sails.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub path: Vec<IVec2>,
    pub turn: usize,
    pub in_range: bool,
    pub odds: Odds,
    /// The ground a fishing trip works, and its haul in gold.
    pub fishing: Option<usize>,
    pub haul: u32,
}

impl Plan {
    pub fn seconds(&self, speed: f32) -> f32 {
        self.path.len() as f32 / speed
    }
}

/// Chance of coming home clean, damaged, or not at all.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Odds {
    pub clean: f32,
    pub damaged: f32,
    pub lost: f32,
}

impl Odds {
    /// Exact odds over the storm legs of a path, for a ship with `damage` hits.
    pub fn of(path: &[IVec2], damage: u8) -> Self {
        // dist[k] = chance of k more hits so far (capped at the sinking point).
        let cap = (HULL - damage.min(HULL)) as usize;
        let mut dist = vec![0.0f32; cap + 1];
        dist[0] = 1.0;
        let legs = path.len().saturating_sub(1) / LEG_CELLS;
        for leg in 1..=legs {
            let p = storm_chance(path[leg * LEG_CELLS]);
            let mut next = vec![0.0f32; cap + 1];
            for k in 0..=cap {
                if k == cap {
                    next[k] += dist[k];
                    continue;
                }
                next[k] += dist[k] * (1.0 - p);
                next[k + 1] += dist[k] * p;
            }
            dist = next;
        }
        let lost = dist[cap];
        let clean = if damage == 0 { dist[0] } else { 0.0 };
        Self { clean, damaged: 1.0 - lost - clean, lost }
    }
}

/// Storm odds for one leg: calm in the Caspian, rough in open ocean and the
/// far south, worst near the Zara rift.
pub fn storm_chance(p: IVec2) -> f32 {
    let lat = LAT0 - (p.y as f32 + 0.5) * CELL_DEG;
    let rift = SITES.iter().position(|s| s.kind == SiteKind::ZaraRift).map(site_cell).unwrap();
    if wrap_dist(p, rift) < 26.0 {
        return 0.4;
    }
    if (36.0..48.0).contains(&lat) && (46.0..56.0).contains(&(LON0 + (p.x as f32 + 0.5) * CELL_DEG)) {
        return 0.03;
    }
    if lat.abs() > 50.0 {
        0.16
    } else {
        0.09
    }
}

/// Distance in cells, wrapping east-west.
pub fn wrap_dist(a: IVec2, b: IVec2) -> f32 {
    let dx = (a.x - b.x).rem_euclid(WW as i32);
    let dx = dx.min(WW as i32 - dx);
    Vec2::new(dx as f32, (a.y - b.y) as f32).length()
}

#[derive(Clone, Debug, PartialEq)]
pub enum VoyageReport {
    Storm { ship: String, damage: u8 },
    Lost { ship: String, found: usize },
    Home { ship: String, found: Vec<usize>, bounty: u32, ground: Option<usize>, haul: u32 },
}

/// Ships sail in real time; storms and homecomings go to the newswire.
pub fn voyage_system(
    time: Res<Time>,
    mut world: ResMut<WorldState>,
    mut game_state: ResMut<GameState>,
    mut progress: ResMut<crate::resources::Progress>,
    mut news: EventWriter<NewswireEvent>,
) {
    if !world.ships.iter().any(|s| s.at_sea() || s.damage > 0) {
        return;
    }
    let reports = world.advance(time.delta_seconds());
    apply_reports(reports, &mut game_state, &mut progress, &mut |text, color| {
        news.send(NewswireEvent { text, color });
    });
}

/// Pays bounties and writes the news for a batch of voyage events.
pub fn apply_reports(
    reports: Vec<VoyageReport>,
    game_state: &mut GameState,
    progress: &mut crate::resources::Progress,
    say: &mut dyn FnMut(String, Color),
) {
    for r in reports {
        match r {
            VoyageReport::Storm { ship, damage } => say(format!("STORM hits the {ship}: hull {}/{}", HULL - damage.min(HULL), HULL), palette::ALERT),
            VoyageReport::Lost { ship, found } => {
                let note = if found > 0 { format!(", {found} sightings lost with her") } else { String::new() };
                say(format!("LOST AT SEA: the {ship}{note}"), palette::ALERT)
            }
            VoyageReport::Home { ship, found, bounty, ground, haul } => {
                let total = bounty + haul;
                game_state.gold += total;
                progress.lifetime_gold += total as u64;
                let names: Vec<&str> = found.iter().map(|&i| SITES[i].name).collect();
                let what = match ground {
                    Some(g) => format!("a full hold from {}", SITES[g].name),
                    None if names.is_empty() => "open water".to_string(),
                    None => names.join(", "),
                };
                say(format!("The {ship} is home: {what} (+{total}g)"), palette::GOOD);
            }
        }
    }
}

/// Mirrors the Fleet lane of R&D onto the world.
pub fn sync_fleet_tech(research: Res<super::Research>, mut world: ResMut<WorldState>) {
    if !research.is_changed() {
        return;
    }
    let fleet = FleetTech {
        outboard: research.has(super::Tech::Outboard),
        trawler: research.has(super::Tech::Trawler),
        sonar: research.has(super::Tech::SonarBoat),
    };
    if world.fleet != fleet {
        world.fleet = fleet;
    }
}

/// Voyages while the game was closed: simulated in one-second steps, capped.
pub fn offline_voyages(world: &mut WorldState, secs: f32) -> Vec<VoyageReport> {
    let mut left = secs.min(OFFLINE_CAP_SECS);
    let mut out = Vec::new();
    while left > 0.0 && world.ships.iter().any(|s| s.at_sea() || s.damage > 0) {
        let dt = left.min(1.0);
        out.extend(world.advance(dt));
        left -= dt;
    }
    out
}

/// Seed for a new voyage, drawn from the world stream.
pub fn voyage_seed(world_seed: &mut WorldSeed) -> u64 {
    world_seed.rng.gen()
}

/// Run-length encoding for the revealed mask, so saves stay small.
mod rle {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S: Serializer>(bits: &[bool], s: S) -> Result<S::Ok, S::Error> {
        let mut runs: Vec<u32> = Vec::new();
        let mut cur = false;
        let mut n = 0u32;
        for &b in bits {
            if b == cur {
                n += 1;
            } else {
                runs.push(n);
                cur = b;
                n = 1;
            }
        }
        runs.push(n);
        runs.serialize(s)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<bool>, D::Error> {
        let runs = Vec::<u32>::deserialize(d)?;
        let mut bits = Vec::with_capacity(super::WW * super::WH);
        let mut cur = false;
        for n in runs {
            bits.extend(std::iter::repeat_n(cur, n as usize));
            cur = !cur;
        }
        bits.resize(super::WW * super::WH, false);
        Ok(bits)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to(lat: f32, lon: f32) -> IVec2 {
        nearest_sea(to_cell(lat, lon))
    }

    #[test]
    fn baku_is_on_the_caspian_and_charted() {
        let w = WorldState::default();
        let h = hq();
        assert_eq!(cell(h.x, h.y), Cell::Sea);
        assert!(w.is_revealed(h.x, h.y));
        assert!(w.sighted.iter().any(|&i| SITES[i].kind == SiteKind::ShrimpWorks));
        // The Black Sea is still uncharted.
        let b = to(43.0, 34.0);
        assert!(!w.is_revealed(b.x, b.y));
    }

    #[test]
    fn volga_don_is_the_way_out() {
        let mut w = WorldState::default();
        let black_sea = to(43.0, 34.0);
        assert!(w.route(black_sea).is_none(), "the Caspian is landlocked");
        let mut gold = 2000;
        assert!(w.open_gate(Gate::VolgaDon, &mut gold));
        assert_eq!(gold, 500);
        let path = w.route(black_sea).expect("canal open");
        assert_eq!(*path.first().unwrap(), hq());
        assert_eq!(*path.last().unwrap(), black_sea);
        // The open sea beyond Gibraltar is reachable too, the long way.
        assert!(w.route(to(40.0, -30.0)).is_some());
    }

    #[test]
    fn suez_is_a_shortcut() {
        let mut w = WorldState::default();
        let mut gold = 100_000;
        w.open_gate(Gate::VolgaDon, &mut gold);
        let red_sea = to(20.0, 38.5);
        let around_africa = w.route(red_sea).unwrap().len();
        w.open_gate(Gate::Suez, &mut gold);
        let through_suez = w.route(red_sea).unwrap().len();
        assert!(through_suez * 3 < around_africa, "{through_suez} vs {around_africa}");
    }

    #[test]
    fn panama_is_not_for_sale_yet() {
        let mut w = WorldState::default();
        let mut gold = 1_000_000;
        assert!(!w.open_gate(Gate::Panama, &mut gold));
    }

    #[test]
    fn ships_cost_more_each_time_and_cap_at_five() {
        let mut w = WorldState::default();
        let mut gold = 1_000_000;
        for &c in SHIP_COSTS.iter() {
            assert_eq!(w.next_ship_cost(), Some(c));
            assert!(w.buy_ship(&mut gold));
        }
        assert_eq!(w.next_ship_cost(), None);
        assert!(!w.buy_ship(&mut gold));
        assert_eq!(w.ships.len(), 5);
    }

    #[test]
    fn a_survey_charts_water_and_comes_home() {
        let mut w = WorldState::default();
        let mut gold = 100_000;
        w.buy_ship(&mut gold);
        w.open_gate(Gate::VolgaDon, &mut gold);
        let plan = w.plan(to(43.0, 34.0)).unwrap();
        assert!(plan.in_range);
        assert!(plan.odds.clean > 0.5 && (plan.odds.clean + plan.odds.damaged + plan.odds.lost - 1.0).abs() < 1e-4);
        assert!(w.launch(0, &plan, 7));
        assert!(!w.launch(0, &plan, 7), "already at sea");
        let before = w.revealed.iter().filter(|&&b| b).count();
        let mut home = None;
        for _ in 0..2000 {
            for r in w.advance(1.0) {
                if let VoyageReport::Home { bounty, found, .. } = r {
                    home = Some((bounty, found));
                }
            }
            if home.is_some() || w.ships.is_empty() {
                break;
            }
        }
        let after = w.revealed.iter().filter(|&&b| b).count();
        assert!(after > before + 200, "{before} -> {after}");
        if let Some((bounty, found)) = home {
            assert!(bounty > 0);
            assert!(found.iter().any(|&i| SITES[i].name == "Black Sea Anchovy Run"));
            assert!(!w.ships[0].at_sea());
        }
    }

    #[test]
    fn a_sighted_ground_can_be_fished_again_and_again() {
        let mut w = WorldState::default();
        let mut gold = 100_000;
        w.buy_ship(&mut gold);
        let banks = SITES.iter().position(|s| s.name == "Caspian Sturgeon Banks").unwrap();
        assert!(w.sighted.contains(&banks), "the home sea's ground is known from the start");
        // A click near the ground snaps the trip onto it.
        let near = nearest_sea(site_cell(banks)) + IVec2::new(1, 1);
        let plan = w.plan(near).unwrap();
        assert_eq!(plan.fishing, Some(banks));
        assert!(plan.haul > 0);
        for trip in 0..2 {
            assert!(w.launch(0, &plan, trip));
            let mut haul = None;
            for _ in 0..2000 {
                for r in w.advance(1.0) {
                    if let VoyageReport::Home { ground, haul: h, .. } = r {
                        haul = Some((ground, h));
                    }
                }
                if haul.is_some() || w.ships.is_empty() {
                    break;
                }
            }
            if w.ships.is_empty() {
                return; // a storm took her; the Caspian is calm but not safe
            }
            let (ground, h) = haul.unwrap();
            assert_eq!(ground, Some(banks));
            if trip == 0 {
                assert_eq!(h, plan.haul);
            } else {
                // Straight back out: the ground hasn't refilled yet.
                assert!(h < plan.haul, "{h} vs {}", plan.haul);
            }
        }
        // Left alone, it fills back up.
        w.advance(GROUND_REGROW_SECS);
        assert_eq!(w.ground_stock(banks), 1.0);
    }

    #[test]
    fn fleet_research_speeds_ships_and_fills_holds() {
        let base = FleetTech::default();
        let full = FleetTech { outboard: true, trawler: true, sonar: true };
        assert!(full.speed() > base.speed());
        assert!(full.sonar() > base.sonar());
        assert_eq!(full.haul(40), (base.haul(40) as f32 * 3.0).round() as u32);
        // Farther grounds pay more than proportionally.
        assert!(base.haul(100) as f32 / 100.0 > base.haul(10) as f32 / 10.0 * 0.5);
        assert!(base.haul(100) > base.haul(10) * 5);
    }

    #[test]
    fn far_targets_are_out_of_range() {
        let mut w = WorldState::default();
        let mut gold = 100_000;
        w.open_gate(Gate::VolgaDon, &mut gold);
        let plan = w.plan(to(-30.0, -40.0)).unwrap();
        assert!(!plan.in_range);
    }

    #[test]
    fn storms_can_sink_a_ship() {
        // Forty surveys into the Zara rift: some ships go down.
        let mut sunk = 0;
        for seed in 0..40u64 {
            let mut w = WorldState::default();
            let mut gold = 100_000;
            w.buy_ship(&mut gold);
            w.open_gate(Gate::VolgaDon, &mut gold);
            // Plan ignores range here: force a long loop toward the rift.
            let mut plan = w.plan(to(55.0, -25.0)).unwrap();
            assert!(plan.odds.lost > 0.05, "{:?}", plan.odds);
            plan.in_range = true;
            w.launch(0, &plan, seed);
            for _ in 0..3000 {
                if w.advance(1.0).iter().any(|r| matches!(r, VoyageReport::Lost { .. })) {
                    sunk += 1;
                    break;
                }
                if !w.ships.first().is_some_and(|s| s.at_sea()) {
                    break;
                }
            }
        }
        assert!(sunk > 0);
    }

    #[test]
    fn odds_add_up_and_worsen_with_damage() {
        let w = {
            let mut w = WorldState::default();
            let mut gold = 100_000;
            w.open_gate(Gate::VolgaDon, &mut gold);
            w
        };
        let plan = w.plan(to(36.0, 15.0)).unwrap();
        let fresh = Odds::of(&plan.path, 0);
        let hurt = Odds::of(&plan.path, 2);
        assert!((fresh.clean + fresh.damaged + fresh.lost - 1.0).abs() < 1e-4);
        assert!(hurt.lost > fresh.lost);
    }

    #[test]
    fn save_round_trips_the_chart() {
        let mut w = WorldState::default();
        w.reveal(IVec2::new(10, 10), 4);
        let s = ron::to_string(&w).unwrap();
        assert!(s.len() < 4000, "{}", s.len());
        let back: WorldState = ron::from_str(&s).unwrap();
        assert_eq!(back.revealed, w.revealed);
        assert_eq!(back.sighted, w.sighted);
    }

    #[test]
    fn hulls_mend_at_home() {
        let mut w = WorldState::default();
        let mut gold = 1000;
        w.buy_ship(&mut gold);
        w.ships[0].damage = 2;
        w.advance(REPAIR_SECS * 2.0 + 0.1);
        assert_eq!(w.ships[0].damage, 0);
    }

    #[test]
    fn offline_voyages_finish() {
        let mut w = WorldState::default();
        let mut gold = 100_000;
        w.buy_ship(&mut gold);
        let plan = w.plan(to(45.0, 50.5)).unwrap();
        w.launch(0, &plan, 1);
        let reports = offline_voyages(&mut w, 3600.0);
        assert!(reports.iter().any(|r| matches!(r, VoyageReport::Home { .. })));
    }
}
