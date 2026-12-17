//! Docks: fixed piers along the shore. Uncles are hired into a dock's crew (up
//! to CREW_MAX), fish off the pier, and follow the dock's standing orders.
//! Village buildings go on fixed plots below the beach.

use bevy::prelude::*;
use crate::art::WorldArt;
use crate::components::{AutoDispatch, FishRarity, TileType, Uncle, UncleState};
use crate::constants::*;
use crate::events::FishDiscardedEvent;
use crate::resources::{LandLease, TileGrid};
use crate::systems::tilemap::tile_world_pos;

/// What a dock's crew does without being told.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DockOrders {
    /// When the crew walks their haul to market on their own.
    pub sell: AutoDispatch,
    /// Keep fishing until a rare is in the basket: commons are thrown back to
    /// make room, and nobody sells without a rare.
    pub hold_rares: bool,
}

/// Which dock slots are built, and each built dock's orders.
#[derive(Resource, Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Docks {
    pub built: Vec<Option<DockOrders>>,
}

impl Default for Docks {
    fn default() -> Self {
        let mut built = vec![None; DOCK_XS.len()];
        for i in START_DOCKS {
            built[i] = Some(DockOrders::default());
        }
        Self { built }
    }
}

impl Docks {
    pub fn count(&self) -> usize {
        self.built.iter().filter(|d| d.is_some()).count()
    }

    pub fn is_built(&self, i: usize) -> bool {
        self.built.get(i).is_some_and(|d| d.is_some())
    }

    /// The name a player sees: built docks count 1, 2, 3... west to east,
    /// so the first two are DOCK 1 and DOCK 2 whatever slots they sit on.
    pub fn number(&self, i: usize) -> usize {
        self.built.iter().take(i + 1).filter(|d| d.is_some()).count().max(1)
    }

    pub fn orders(&self, i: usize) -> DockOrders {
        self.built.get(i).copied().flatten().unwrap_or_default()
    }

    /// Price of the next dock.
    pub fn next_cost(&self) -> u32 {
        DOCK_COSTS.get(self.count()).copied().unwrap_or(u32::MAX)
    }
}

/// The dock the player is looking at (right panel).
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SelectedDock(pub Option<usize>);

/// The pier sprite of a built dock.
#[derive(Component)]
pub struct DockPier(pub usize);

/// Stakes in the water where a dock could go.
#[derive(Component)]
pub struct DockPlot(pub usize);

/// Corner marks on a free village plot.
#[derive(Component)]
pub struct VillagePlot;

/// The beach tile at the foot of dock `i`'s pier: the top land tile of its column.
pub fn dock_site(tiles: &[Vec<TileType>], i: usize) -> UVec2 {
    let x = DOCK_XS[i];
    let land = tiles.iter().take_while(|row| row[x] != TileType::Water).count();
    UVec2::new(x as u32, land.saturating_sub(1) as u32)
}

/// The dock whose beach tile or pier covers (x, y).
pub fn dock_at_tile(tiles: &[Vec<TileType>], x: usize, y: usize) -> Option<usize> {
    let i = DOCK_XS.iter().position(|&dx| dx == x)?;
    let site = dock_site(tiles, i);
    (site.y as usize..=site.y as usize + PIER_TILES).contains(&y).then_some(i)
}

/// The dock an uncle works from.
pub fn dock_of(uncle: &Uncle) -> Option<usize> {
    DOCK_XS.iter().position(|&dx| dx == uncle.x)
}

pub fn dock_in_lease(lease: &LandLease, i: usize) -> bool {
    lease.contains(DOCK_XS[i], 0)
}

/// Fixed village plots inside the lease.
pub fn village_plots(lease: &LandLease) -> Vec<UVec2> {
    VILLAGE_PLOT_ROWS
        .iter()
        .flat_map(|&y| (0..TILE_WIDTH).step_by(VILLAGE_PLOT_STEP).map(move |x| UVec2::new(x as u32, y as u32)))
        .filter(|p| lease.contains(p.x as usize, p.y as usize))
        .collect()
}

pub fn is_village_plot(x: usize, y: usize) -> bool {
    VILLAGE_PLOT_ROWS.contains(&y) && x % VILLAGE_PLOT_STEP == 0
}

/// World position of a dock's pier sprite (it runs from the beach tile out).
pub fn pier_center(site: UVec2) -> Vec2 {
    tile_world_pos(site.x as usize, site.y as usize) + Vec2::new(0.0, TILE_SIZE * (PIER_TILES as f32 + 0.5) / 2.0)
}

/// Respawns piers, dock stakes and plot marks when the map, the docks or the
/// lease change. `taken` plots (with a building) are skipped.
#[allow(clippy::too_many_arguments)]
pub fn sync_docks(
    mut commands: Commands,
    grid: Res<TileGrid>,
    docks: Res<Docks>,
    lease: Res<LandLease>,
    world_art: Res<WorldArt>,
    old: Query<Entity, Or<(With<DockPier>, With<DockPlot>, With<VillagePlot>)>>,
) {
    if grid.0.is_empty() || !(grid.is_changed() || docks.is_changed() || lease.is_changed()) {
        return;
    }
    for e in old.iter() {
        commands.entity(e).despawn_recursive();
    }
    let pier_size = Vec2::new(crate::art::docks::PIER_W as f32, crate::art::docks::PIER_H as f32) * PIXEL_SCALE;
    for i in 0..DOCK_XS.len() {
        let site = dock_site(&grid.0, i);
        let c = pier_center(site);
        if docks.is_built(i) {
            commands.spawn((
                SpriteBundle {
                    texture: world_art.pier.clone(),
                    sprite: Sprite { custom_size: Some(pier_size), ..default() },
                    transform: Transform::from_xyz(c.x, c.y, 0.8),
                    ..default()
                },
                DockPier(i),
            ));
        } else if dock_in_lease(&lease, i) {
            commands.spawn((
                SpriteBundle {
                    texture: world_art.dock_plot.clone(),
                    sprite: Sprite { custom_size: Some(pier_size), ..default() },
                    transform: Transform::from_xyz(c.x, c.y, 0.8),
                    ..default()
                },
                DockPlot(i),
            ));
        }
    }
    for p in village_plots(&lease) {
        let at = tile_world_pos(p.x as usize, p.y as usize);
        commands.spawn((
            SpriteBundle {
                texture: world_art.plot.clone(),
                sprite: Sprite { custom_size: Some(Vec2::splat(TILE_SIZE)), ..default() },
                transform: Transform::from_xyz(at.x, at.y, 0.3),
                ..default()
            },
            VillagePlot,
        ));
    }
}

/// Keeps every crew member's Auto-Dispatch in step with their dock's orders.
pub fn apply_dock_orders(docks: Res<Docks>, mut uncles_q: Query<&mut Uncle>) {
    if !docks.is_changed() {
        return;
    }
    for mut uncle in uncles_q.iter_mut() {
        if let Some(i) = dock_of(&uncle) {
            let sell = docks.orders(i).sell;
            if uncle.auto != sell {
                uncle.auto = sell;
            }
        }
    }
}

/// True if this basket has a rare or better.
pub fn has_rare(uncle: &Uncle) -> bool {
    uncle.basket.fish.iter().any(|f| f.rarity >= FishRarity::Rare)
}

/// Hold-for-rares crews throw back their cheapest common when the basket is
/// full and holds no rare yet, so they keep fishing.
pub fn hold_rares_system(
    docks: Res<Docks>,
    mut uncles_q: Query<(Entity, &mut Uncle)>,
    mut discarded: EventWriter<FishDiscardedEvent>,
) {
    for (e, mut uncle) in uncles_q.iter_mut() {
        let Some(i) = dock_of(&uncle) else { continue };
        if !docks.orders(i).hold_rares || uncle.state != UncleState::Fishing || !uncle.basket.is_full() || has_rare(&uncle) {
            continue;
        }
        let cheapest = uncle
            .basket
            .fish
            .iter()
            .enumerate()
            .filter(|(_, f)| f.rarity < FishRarity::Rare)
            .min_by_key(|(_, f)| f.value)
            .map(|(i, _)| i);
        if let Some(fish) = cheapest.and_then(|i| uncle.basket.remove_fish(i)) {
            discarded.send(FishDiscardedEvent { uncle: e, fish });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_starts_with_the_two_middle_docks() {
        let d = Docks::default();
        assert_eq!(d.count(), 2);
        assert!(START_DOCKS.iter().all(|&i| d.is_built(i)));
        assert_eq!(d.next_cost(), DOCK_COSTS[2]);
    }

    #[test]
    fn starter_lease_holds_four_dock_slots_and_leasing_opens_more() {
        let n = |level| (0..DOCK_XS.len()).filter(|&i| dock_in_lease(&LandLease { level }, i)).count();
        assert_eq!(n(0), 4);
        assert!(n(1) > n(0) && n(3) == DOCK_XS.len());
    }

    #[test]
    fn plots_and_the_market_never_overlap() {
        let all = LandLease { level: LEASE_RINGS.len() - 1 };
        let hall = crate::components::MarketTile { x: MARKET_AT.0, y: MARKET_AT.1 };
        let plots = village_plots(&all);
        assert!(plots.len() >= 30);
        assert!(plots.iter().all(|p| !hall.covers(p.x as usize, p.y as usize)));
        assert!(village_plots(&LandLease::default()).len() >= 12);
    }

    #[test]
    fn pier_tiles_belong_to_their_dock() {
        // Land rows 0..=10, water above.
        let tiles: Vec<Vec<TileType>> = (0..TILE_HEIGHT)
            .map(|y| vec![if y <= 10 { TileType::InlandLand } else { TileType::Water }; TILE_WIDTH])
            .collect();
        let x = DOCK_XS[3];
        assert_eq!(dock_site(&tiles, 3), UVec2::new(x as u32, 10));
        assert_eq!(dock_at_tile(&tiles, x, 12), Some(3));
        assert_eq!(dock_at_tile(&tiles, x, 9), None);
        assert_eq!(dock_at_tile(&tiles, x + 1, 12), None);
    }
}

#[cfg(test)]
mod number_tests {
    use super::*;

    #[test]
    fn built_docks_count_from_one() {
        let mut d = Docks::default();
        d.built = vec![None; DOCK_XS.len()];
        d.built[4] = Some(Default::default());
        d.built[5] = Some(Default::default());
        assert_eq!((d.number(4), d.number(5)), (1, 2));
    }
}
