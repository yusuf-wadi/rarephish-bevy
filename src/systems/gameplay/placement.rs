use bevy::prelude::*;
use crate::components::{
    Fish, MarketTile, MoodMarker, UncleKit, Raider, RodOverlay, SelectedUncleMarker, SelectionBracket, ShrimpPond, TileType, Uncle,
    TileAction, UncleBadge, UncleBasket, UncleMood, UncleState, UncleType,
};
use crate::systems::tilemap::tile_world_pos;
use crate::art::{fishing, palette, shrimp, UiAssets, WorldArt};
use crate::constants::*;
use crate::events::{RaiderBonkedEvent, ShrimpPondBuiltEvent, TurbineHitEvent, UncleWokenEvent};
use crate::resources::{BuildSelection, GameState, LandLease, Pointer, SelectedBuild, TileGrid, TileMenu, UncleDrag};

/// Uncle sprite size on the board: 20 x 24 px art at PIXEL_SCALE.
const UNCLE_DRAW_SIZE: Vec2 = Vec2::new(20.0 * PIXEL_SCALE, 24.0 * PIXEL_SCALE);
/// The sprite's top-left sits at fishing::SPRITE_OFFSET from its tile's top-left,
/// which puts its center this far above the tile center.
pub(crate) const UNCLE_DRAW_LIFT: f32 = 5.0 * PIXEL_SCALE;
const BADGE_SIZE: Vec2 = Vec2::new(46.0, 20.0);

/// Spawns an uncle on a tile: sprite, rod/line overlay and basket badge.
/// `basket` restores fish from a save; new hires pass an empty Vec.
#[allow(clippy::too_many_arguments)]
pub(crate) fn spawn_uncle(
    commands: &mut Commands,
    ui: &UiAssets,
    world_art: &WorldArt,
    uncle_type: UncleType,
    tile_pos: Vec2,
    tile_x: usize,
    tile_y: usize,
    basket: Vec<Fish>,
    slot: u8,
    kit: UncleKit,
    rod_tier: usize,
) {
    let facing = crate::components::dock_facing(slot);
    let mut uncle = Uncle {
        uncle_type,
        x: tile_x,
        y: tile_y,
        fishing_timer: Timer::from_seconds(
            uncle_type.speed_ms() as f32 / 1000.0,
            TimerMode::Repeating,
        ),
        basket: UncleBasket::new(uncle_type.basket_capacity()),
        state: UncleState::Fishing,
        path: Vec::new(),
        pos: tile_pos + crate::components::crew_offset(slot),
        faces_left: fishing::faces_left(facing),
        mood: Default::default(),
        slot,
        sprinting: false,
        boots: kit.boots,
        awaiting_courier: false,
        crt: kit.crt,
        auto: kit.auto,
        hand: kit.hand,
        hooked: None,
    };
    uncle.basket.fish = basket;
    let start = uncle.pos;
    let badge_text = format!("{}/{}", uncle.basket.fish.len(), uncle.basket.capacity);

    commands
        .spawn((
            uncle,
            SpriteBundle {
                texture: ui.uncle(uncle_type),
                transform: Transform::from_xyz(start.x, start.y + UNCLE_DRAW_LIFT, 2.0 - slot as f32 * 0.01),
                sprite: Sprite {
                    custom_size: Some(UNCLE_DRAW_SIZE),
                    flip_x: fishing::faces_left(facing),
                    ..default()
                },
                ..default()
            },
        ))
        .with_children(|parent| {
            // Rod, line and bobber, centered on the tile (undo the sprite lift).
            parent.spawn((SpriteBundle {
                texture: world_art.rod(facing, rod_tier),
                transform: Transform::from_xyz(0.0, -UNCLE_DRAW_LIFT, 0.1),
                sprite: Sprite {
                    custom_size: Some(Vec2::splat(fishing::OVERLAY_PX as f32 * PIXEL_SCALE)),
                    ..default()
                },
                ..default()
            }, RodOverlay));
            // "Zz" while dozing, a spark while hustling.
            parent.spawn((
                Text2dBundle {
                    text: Text::from_section(
                        "",
                        TextStyle { font: ui.display.clone(), font_size: 18.0, color: palette::TEXT_MAIN },
                    ),
                    transform: Transform::from_xyz(UNCLE_DRAW_SIZE.x / 2.0 - 4.0, UNCLE_DRAW_SIZE.y / 2.0 - 10.0, 3.1),
                    ..default()
                },
                MoodMarker,
            ));
            // Basket badge over the hat.
            parent
                .spawn(SpriteBundle {
                    sprite: Sprite {
                        color: palette::BG.with_alpha(0.9),
                        custom_size: Some(BADGE_SIZE),
                        ..default()
                    },
                    // Badges sit on the open-water side so a crew's don't stack.
                    transform: Transform::from_xyz(facing.x as f32 * 30.0, UNCLE_DRAW_SIZE.y / 2.0 - 6.0, 3.0),
                    ..default()
                })
                .with_children(|badge| {
                    badge.spawn((
                        Text2dBundle {
                            text: Text::from_section(
                                badge_text,
                                TextStyle { font: ui.display.clone(), font_size: 16.0, color: palette::GOLD },
                            ),
                            transform: Transform::from_xyz(0.0, 1.0, 0.1),
                            ..default()
                        },
                        UncleBadge,
                    ));
                });
        });
}

/// Digs a shrimp pond on a steppe tile.
pub(crate) fn spawn_shrimp_pond(
    commands: &mut Commands,
    world_art: &WorldArt,
    tile_pos: Vec2,
    x: usize,
    y: usize,
    euro_shrimp_units: u32,
) {
    commands.spawn((
        ShrimpPond {
            x,
            y,
            euro_shrimp_units,
            harvest_timer: Timer::from_seconds(SHRIMP_HARVEST_SECONDS, TimerMode::Repeating),
        },
        SpriteBundle {
            texture: world_art.pond_frames[0].clone(),
            transform: Transform::from_xyz(tile_pos.x, tile_pos.y, 1.0),
            sprite: Sprite {
                custom_size: Some(Vec2::splat(shrimp::POND_PX as f32 * PIXEL_SCALE)),
                ..default()
            },
            ..default()
        },
    ));
}

pub(crate) fn point_in_square(point: Vec2, center: Vec2, half_size: f32) -> bool {
    point.x >= center.x - half_size
        && point.x <= center.x + half_size
        && point.y >= center.y - half_size
        && point.y <= center.y + half_size
}

/// The uncle under a world point: whoever's sprite is nearest the cursor.
pub(crate) fn uncle_at(uncles: &[(Entity, &Uncle)], world: Vec2, _tile: UVec2) -> Option<Entity> {
    let body = |u: &Uncle| u.pos + Vec2::new(0.0, UNCLE_DRAW_LIFT * 0.6);
    uncles
        .iter()
        .filter(|(_, u)| (world - body(u)).abs().cmple(Vec2::new(22.0, 30.0)).all())
        .min_by(|a, b| body(a.1).distance(world).total_cmp(&body(b.1).distance(world)))
        .map(|(e, _)| *e)
}

/// Why a hire or a dig didn't happen.
#[derive(Debug, PartialEq, Eq)]
pub enum BuildRefused {
    WrongTerrain,
    Occupied,
    TooPoor,
    Locked,
}

/// Hires `uncle_type` into dock `dock`'s crew, paying for them. They take the
/// first free spot on the pier and follow the dock's standing orders.
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_hire(
    commands: &mut Commands,
    ui: &UiAssets,
    world_art: &WorldArt,
    game_state: &mut GameState,
    grid: &TileGrid,
    lease: &LandLease,
    docks: &super::docks::Docks,
    crew: &[u8],
    uncle_type: UncleType,
    dock: usize,
    rod_tier: usize,
) -> Result<(), BuildRefused> {
    if !docks.is_built(dock) {
        return Err(BuildRefused::WrongTerrain);
    }
    if !super::docks::dock_in_lease(lease, dock) {
        return Err(BuildRefused::Locked);
    }
    let Some(slot) = (0..CREW_MAX as u8).find(|s| !crew.contains(s)) else {
        return Err(BuildRefused::Occupied);
    };
    let cost = game_state.hire_cost(uncle_type);
    if game_state.gold < cost {
        return Err(BuildRefused::TooPoor);
    }
    game_state.gold -= cost;
    game_state.crew += 1;
    let site = super::docks::dock_site(&grid.0, dock);
    let (x, y) = (site.x as usize, site.y as usize);
    let kit = UncleKit { auto: docks.orders(dock).sell, ..default() };
    spawn_uncle(commands, ui, world_art, uncle_type, tile_world_pos(x, y), x, y, Vec::new(), slot, kit, rod_tier);
    Ok(())
}

/// Builds dock `dock` if its slot is leased and there's gold for it.
pub(crate) fn try_build_dock(
    game_state: &mut GameState,
    lease: &LandLease,
    docks: &mut super::docks::Docks,
    dock: usize,
) -> Result<(), BuildRefused> {
    if docks.is_built(dock) {
        return Err(BuildRefused::Occupied);
    }
    if !super::docks::dock_in_lease(lease, dock) {
        return Err(BuildRefused::Locked);
    }
    let cost = docks.next_cost();
    if game_state.gold < cost {
        return Err(BuildRefused::TooPoor);
    }
    game_state.gold -= cost;
    docks.built[dock] = Some(Default::default());
    Ok(())
}

/// Digs a shrimp pond on steppe tile (x, y), paying for it.
pub(crate) fn try_dig_pond(
    commands: &mut Commands,
    world_art: &WorldArt,
    game_state: &mut GameState,
    grid: &TileGrid,
    lease: &LandLease,
    occupied: bool,
    x: usize,
    y: usize,
    pond_built: &mut EventWriter<ShrimpPondBuiltEvent>,
) -> Result<(), BuildRefused> {
    if grid.at(x as i32, y as i32) != Some(TileType::InlandLand) || !super::docks::is_village_plot(x, y) {
        return Err(BuildRefused::WrongTerrain);
    }
    if !lease.contains(x, y) {
        return Err(BuildRefused::Locked);
    }
    if occupied {
        return Err(BuildRefused::Occupied);
    }
    let pond_cost = game_state.pond_cost();
    if game_state.gold < pond_cost {
        return Err(BuildRefused::TooPoor);
    }
    game_state.gold -= pond_cost;
    game_state.ponds += 1;
    spawn_shrimp_pond(commands, world_art, tile_world_pos(x, y), x, y, SHRIMP_POND_UNITS);
    pond_built.send(ShrimpPondBuiltEvent { x, y, cost: pond_cost });
    Ok(())
}

/// Builds a steppe site on (x, y): a 5G Horse stable or Skebob drone pad (with
/// its courier), Kerimov's HQ, or a Khyrsos rail-launcher. `allowed` is false
/// when the stage isn't reached yet (or Kerimov is already hired).
#[allow(clippy::too_many_arguments)]
pub(crate) fn try_build_stable(
    commands: &mut Commands,
    ui: &UiAssets,
    world_art: &WorldArt,
    game_state: &mut GameState,
    grid: &TileGrid,
    lease: &LandLease,
    occupied: bool,
    x: usize,
    y: usize,
    site: super::couriers::Site,
    allowed: bool,
) -> Result<(), BuildRefused> {
    use super::couriers::{CourierKind, Site};
    if !allowed {
        return Err(BuildRefused::Locked);
    }
    if grid.at(x as i32, y as i32) != Some(TileType::InlandLand) || !super::docks::is_village_plot(x, y) {
        return Err(BuildRefused::WrongTerrain);
    }
    if !lease.contains(x, y) {
        return Err(BuildRefused::Locked);
    }
    if occupied {
        return Err(BuildRefused::Occupied);
    }
    let cost = site.cost();
    if game_state.gold < cost {
        return Err(BuildRefused::TooPoor);
    }
    game_state.gold -= cost;
    match site {
        Site::Stable => {
            super::couriers::spawn_stable(commands, world_art, ui, x, y, CourierKind::Horse);
        }
        Site::DronePad => {
            super::couriers::spawn_stable(commands, world_art, ui, x, y, CourierKind::Drone);
        }
        Site::KerimovHq | Site::Launcher | Site::GuardPost => super::azertech::spawn_site(commands, world_art, x, y, site),
    }
    Ok(())
}

/// True if an uncle fishes from, a pond sits on, or the market stands on (x, y).
pub(crate) fn tile_taken(
    uncles: impl Iterator<Item = (usize, usize)>,
    ponds: &Query<&ShrimpPond>,
    market: &Query<&MarketTile>,
    (stables, roads): (&Query<&super::couriers::Stable>, &crate::resources::Roads),
    x: usize,
    y: usize,
) -> bool {
    uncles.into_iter().any(|p| p == (x, y))
        || ponds.iter().any(|p| p.x == x && p.y == y)
        || market.iter().any(|m| m.covers(x, y))
        || stables.iter().any(|s| s.x == x && s.y == y)
        || roads.0.contains(&IVec2::new(x as i32, y as i32))
}

/// Crew slots taken on coast tile (x, y).
pub(crate) fn crew_slots<'a>(uncles: impl Iterator<Item = &'a Uncle>, x: usize, y: usize) -> Vec<u8> {
    uncles.filter(|u| u.x == x && u.y == y).map(|u| u.slot).collect()
}

/// Whether the R&D board has unlocked a build.
pub fn build_unlocked(sel: BuildSelection, research: &super::research::Research) -> bool {
    use super::research::Tech;
    match sel {
        BuildSelection::None | BuildSelection::Uncle(_) | BuildSelection::Dock => true,
        BuildSelection::ShrimpPond => research.has(Tech::Pond),
        BuildSelection::Road => research.has(Tech::Roads),
        BuildSelection::Stable => research.has(Tech::Horse),
        BuildSelection::DronePad => research.has(Tech::Drone),
        BuildSelection::KerimovHq => research.has(Tech::Kerimov),
        BuildSelection::Launcher => research.has(Tech::Khyrsos),
        BuildSelection::GuardPost => true,
    }
}

/// Left press on the board: bonk a raider; press an uncle to select them (waking
/// them if they doze) and start a drag toward the market; click a dock to look
/// at its crew (or hire into it with a crew chip armed); or build on a plot
/// with the chip chosen in the build bar.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::type_complexity)]
pub fn handle_board_click(
    mouse_button: Res<ButtonInput<MouseButton>>,
    pointer: Res<Pointer>,
    menu: Res<TileMenu>,
    mut uncles_q: Query<(Entity, &mut Uncle)>,
    ponds_q: Query<&ShrimpPond>,
    mut commands: Commands,
    (ui, world_art): (Res<UiAssets>, Res<WorldArt>),
    grid: Res<TileGrid>,
    mut game_state: ResMut<GameState>,
    (mut selected_build, mut confirm): (ResMut<SelectedBuild>, ResMut<crate::systems::confirm::PendingConfirm>),
    selected_marker_q: Query<Entity, With<SelectedUncleMarker>>,
    (raiders_q, turbines_q, staff_q): (
        Query<(Entity, &Transform), With<Raider>>,
        Query<(Entity, &super::zara::ZaraTurbine)>,
        Query<(Entity, &super::staff::ZaraStaff)>,
    ),
    (mut pond_built, mut bonked, mut woken, mut turbine_hits, mut staff_hits): (
        EventWriter<ShrimpPondBuiltEvent>,
        EventWriter<RaiderBonkedEvent>,
        EventWriter<UncleWokenEvent>,
        EventWriter<TurbineHitEvent>,
        EventWriter<crate::events::StaffHitEvent>,
    ),
    mut drag: ResMut<UncleDrag>,
    (market_q, lease, stables_q, roads, progress): (
        Query<&MarketTile>,
        Res<LandLease>,
        Query<&super::couriers::Stable>,
        Res<crate::resources::Roads>,
        Res<crate::resources::Progress>,
    ),
    (docks, mut selected_dock, research): (
        Res<super::docks::Docks>,
        ResMut<super::docks::SelectedDock>,
        Res<super::research::Research>,
    ),
) {
    if !mouse_button.just_pressed(MouseButton::Left) || pointer.over_ui || menu.tile.is_some() {
        return;
    }
    let (Some(world_pos), Some(tile)) = (pointer.world, pointer.tile) else { return };

    // Raiders float above everything: a click on one is a bonk, nothing else.
    if let Some((raider, _)) = raiders_q
        .iter()
        .filter(|(_, t)| t.translation.truncate().distance(world_pos) <= RAIDER_CLICK_RADIUS)
        .min_by(|(_, a), (_, b)| {
            a.translation.truncate().distance(world_pos).total_cmp(&b.translation.truncate().distance(world_pos))
        })
    {
        bonked.send(RaiderBonkedEvent { raider });
        return;
    }

    // Zara staff stand on their tile: hit-test their middle. One click, one bonk.
    if let Some((staff, _)) = staff_q
        .iter()
        .map(|(e, s)| (e, (s.pos + Vec2::Y * super::staff::STAFF_DRAW.y * 0.5).distance(world_pos)))
        .filter(|(_, d)| *d <= STAFF_CLICK_RADIUS)
        .min_by(|a, b| a.1.total_cmp(&b.1))
    {
        staff_hits.send(crate::events::StaffHitEvent { staff, damage: 1 });
        return;
    }

    // Then Zara turbines: the mast rises from its tile, so hit-test up it.
    if let Some((turbine, _)) = turbines_q
        .iter()
        .map(|(e, t)| (e, (t.pos + Vec2::Y * TILE_SIZE * 0.6).distance(world_pos)))
        .filter(|(_, d)| *d <= TURBINE_CLICK_RADIUS)
        .min_by(|a, b| a.1.total_cmp(&b.1))
    {
        turbine_hits.send(TurbineHitEvent { turbine });
        return;
    }

    let (x, y) = (tile.x as usize, tile.y as usize);
    let dock = super::docks::dock_at_tile(&grid.0, x, y);
    let armed_hire = matches!(selected_build.0, BuildSelection::Uncle(_));

    if !armed_hire {
        if let Some(uncle_entity) = uncle_at(&uncles_q.iter().collect::<Vec<_>>(), world_pos, tile) {
            for entity in selected_marker_q.iter() {
                commands.entity(entity).remove::<SelectedUncleMarker>();
            }
            commands.entity(uncle_entity).insert(SelectedUncleMarker);
            if let Ok((_, mut uncle)) = uncles_q.get_mut(uncle_entity) {
                if let Some(i) = super::docks::dock_of(&uncle) {
                    selected_dock.0 = Some(i);
                }
                if wake_uncle(&mut uncle) {
                    woken.send(UncleWokenEvent { uncle: uncle_entity });
                }
            }
            drag.uncle = Some(uncle_entity);
            drag.start = world_pos;
            return;
        }
    }

    if let Some(i) = dock {
        if docks.is_built(i) {
            selected_dock.0 = Some(i);
        }
        // Spends on a dock wait on the confirm pad; the chip disarms either
        // way, so a second click on the dock just looks at it.
        let screen = pointer.screen.unwrap_or_default();
        match selected_build.0 {
            BuildSelection::Uncle(uncle_type) => {
                let site = super::docks::dock_site(&grid.0, i);
                let crew = crew_slots(uncles_q.iter().map(|(_, u)| u), site.x as usize, site.y as usize);
                if docks.is_built(i) && crew.len() < CREW_MAX {
                    confirm.ask(TileAction::HireAtDock(i, uncle_type), tile, screen);
                }
                selected_build.0 = BuildSelection::None;
            }
            BuildSelection::Dock => {
                if !docks.is_built(i) && super::docks::dock_in_lease(&lease, i) {
                    confirm.ask(TileAction::BuildDock(i), tile, screen);
                }
                selected_build.0 = BuildSelection::None;
            }
            _ => {}
        }
        return;
    }

    if !build_unlocked(selected_build.0, &research) {
        return;
    }
    let taken = tile_taken(uncles_q.iter().map(|(_, u)| (u.x, u.y)), &ponds_q, &market_q, (&stables_q, &roads), x, y);
    // Wrong terrain, locked land or not enough gold: the click just does nothing.
    let placed = match selected_build.0 {
        BuildSelection::ShrimpPond => {
            try_dig_pond(&mut commands, &world_art, &mut game_state, &grid, &lease, taken, x, y, &mut pond_built)
        }
        BuildSelection::Stable | BuildSelection::DronePad | BuildSelection::KerimovHq | BuildSelection::Launcher | BuildSelection::GuardPost => {
            use super::couriers::Site;
            let site = match selected_build.0 {
                BuildSelection::Stable => Site::Stable,
                BuildSelection::DronePad => Site::DronePad,
                BuildSelection::KerimovHq => Site::KerimovHq,
                BuildSelection::GuardPost => Site::GuardPost,
                _ => Site::Launcher,
            };
            let hired = stables_q.iter().any(|s| s.site == Site::KerimovHq);
            let allowed = super::azertech::site_allowed(site, &progress, hired);
            try_build_stable(&mut commands, &ui, &world_art, &mut game_state, &grid, &lease, taken, x, y, site, allowed)
        }
        // Roads are painted by `paint_roads` while the button is held.
        _ => Err(BuildRefused::Locked),
    };
    // One build per arming: press the chip again for another.
    if placed.is_ok() {
        selected_build.0 = BuildSelection::None;
    }
}

/// Wakes a dozing uncle into a Hustle Surge. False if they weren't dozing.
pub fn wake_uncle(uncle: &mut Uncle) -> bool {
    if uncle.mood == UncleMood::Dozing {
        uncle.mood = UncleMood::Hustle(HUSTLE_SECONDS);
        true
    } else {
        false
    }
}

/// Keeps each uncle's "n/cap" badge current; ember when the basket is full.
pub fn update_uncle_badges(
    uncles_q: Query<(&Uncle, &Children), Changed<Uncle>>,
    children_q: Query<&Children>,
    mut badge_q: Query<&mut Text, With<UncleBadge>>,
) {
    for (uncle, children) in uncles_q.iter() {
        for &child in children.iter() {
            let Ok(grandchildren) = children_q.get(child) else { continue };
            for &gc in grandchildren.iter() {
                if let Ok(mut text) = badge_q.get_mut(gc) {
                    text.sections[0].value = format!("{}/{}", uncle.basket.fish.len(), uncle.basket.capacity);
                    text.sections[0].style.color = if uncle.basket.is_full() { palette::ALERT } else { palette::GOLD };
                }
            }
        }
    }
}

/// Moves the saffron corner brackets onto the selected uncle's tile.
pub fn update_selection_bracket(
    mut commands: Commands,
    world_art: Res<WorldArt>,
    selected_q: Query<&Uncle, With<SelectedUncleMarker>>,
    mut bracket_q: Query<(&mut Transform, &mut Visibility), With<SelectionBracket>>,
) {
    let Ok((mut transform, mut visibility)) = bracket_q.get_single_mut() else {
        commands.spawn((
            SpriteBundle {
                texture: world_art.selection_bracket.clone(),
                sprite: Sprite { custom_size: Some(Vec2::splat(TILE_SIZE)), ..default() },
                visibility: Visibility::Hidden,
                ..default()
            },
            SelectionBracket,
        ));
        return;
    };
    match selected_q.get_single() {
        Ok(uncle) => {
            // Follows the uncle on their walk to market and back.
            transform.translation = uncle.pos.extend(if uncle.state == UncleState::Fishing { 1.5 } else { 2.55 });
            *visibility = Visibility::Visible;
        }
        Err(_) => *visibility = Visibility::Hidden,
    }
}
