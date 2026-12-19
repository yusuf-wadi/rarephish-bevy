//! Right-click tile menu: what you can do on the tile under the cursor.

use bevy::prelude::*;
use crate::art::{palette, UiAssets, WorldArt};
use crate::components::{
    haul_multiplier, AutoDispatch, BlocksPointer, MarketTile, SelectedUncleMarker, ShrimpPond, TileAction, TileMenuButton, TileMenuRoot, TileType,
    Uncle, UncleMood, UncleState, UncleType,
};
use crate::constants::*;
use crate::events::{FishDiscardedEvent, HaulDispatchedEvent, LandLeasedEvent, ShrimpPondBuiltEvent, TileActionEvent, UncleWokenEvent};
use crate::resources::{GameState, LandLease, Pointer, TileGrid, TileMenu};
use crate::systems::gameplay::{
    can_pave, spawn_road, try_build_stable, Site, Stable,
    crew_slots, market_fits, send_to_market, spawn_market, start_sprint, tile_taken, try_dig_pond, try_hire, uncle_at, wake_uncle,
};

/// Right-click opens the menu for that tile; Escape, or a left click off the
/// menu, closes it.
pub fn tile_menu_input(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    pointer: Res<Pointer>,
    mut menu: ResMut<TileMenu>,
    uncles_q: Query<(Entity, &Uncle)>,
    mut actions: EventWriter<TileActionEvent>,
) {
    // Right-click on an uncle whose basket is thrashing, or who's already on the
    // way to market: Emergency Sprint, no menu.
    if mouse.just_pressed(MouseButton::Right) && !pointer.over_ui {
        if let (Some(world), Some(tile)) = (pointer.world, pointer.tile) {
            let uncles: Vec<(Entity, &Uncle)> = uncles_q.iter().collect();
            if let Some(e) = uncle_at(&uncles, world, tile) {
                let u = uncles_q.get(e).unwrap().1;
                let urgent = u.has_thrashing_fish() || (u.state == UncleState::ToMarket && !u.sprinting);
                if urgent && can_sprint(u) {
                    actions.send(TileActionEvent { x: tile.x, y: tile.y, action: TileAction::Sprint(e) });
                    menu.tile = None;
                    menu.dirty = true;
                    return;
                }
            }
        }
    }
    if keys.just_pressed(KeyCode::Escape) && menu.tile.is_some() {
        menu.tile = None;
        menu.dirty = true;
        return;
    }
    if mouse.just_pressed(MouseButton::Right) && !pointer.over_ui {
        if let (Some(tile), Some(screen)) = (pointer.tile, pointer.screen) {
            menu.tile = Some(tile);
            menu.screen = screen;
            menu.dirty = true;
        }
        return;
    }
    if mouse.just_pressed(MouseButton::Left) && menu.tile.is_some() && !pointer.over_ui {
        menu.tile = None;
        menu.dirty = true;
    }
}

/// Whether an Emergency Sprint can start now.
pub fn can_sprint(u: &Uncle) -> bool {
    !u.sprinting
        && !u.basket.fish.is_empty()
        && !matches!(u.mood, UncleMood::Burnout(_))
        && u.state != UncleState::Returning
}

/// L asks to lease the next stretch; the confirm pad takes the yes.
pub fn lease_hotkey(
    keys: Res<ButtonInput<KeyCode>>,
    pointer: Res<Pointer>,
    lease: Res<LandLease>,
    mut confirm: ResMut<crate::systems::confirm::PendingConfirm>,
) {
    if keys.just_pressed(KeyCode::KeyL) && lease.next_cost().is_some() {
        confirm.ask(TileAction::LeaseRing, UVec2::ZERO, pointer.screen.unwrap_or(Vec2::new(700.0, 450.0)));
    }
}

/// One menu entry: label, the price or note on the right, and the action if it's
/// available (None draws it greyed out).
struct Entry(String, String, Option<TileAction>);

/// What the menu needs to know about the world.
struct MenuCtx<'a> {
    grid: &'a TileGrid,
    lease: &'a LandLease,
    gold: u32,
    /// Prices that rise with what you own.
    prices: &'a GameState,
    uncles: &'a [(Entity, &'a Uncle)],
    taken: bool,
    market: Option<MarketTile>,
    pond: Option<&'a ShrimpPond>,
    /// Nobody is walking to or from the market (it can't move under them).
    road_clear: bool,
    /// This tile could take a road.
    pavable: bool,
    /// This tile is already paved.
    roads_here: bool,
    /// A stable stands here.
    stable_here: bool,
    /// A drone pad stands here.
    pad_here: bool,
    /// The pad here has an interceptor.
    interceptor_here: bool,
    /// Kerimov's HQ or a rail-launcher stands here.
    site_here: Option<Site>,
    kerimov_hired: bool,
    docks: &'a crate::systems::gameplay::Docks,
    research: &'a crate::systems::gameplay::Research,
    /// The dock whose beach tile or pier this is.
    dock: Option<usize>,
}

/// The entries a tile offers right now.
fn entries_for(tile: UVec2, world: Vec2, ctx: &MenuCtx) -> (String, Vec<Entry>) {
    let (x, y) = (tile.x as usize, tile.y as usize);
    if !ctx.lease.contains(x, y) {
        let list = match ctx.lease.next_cost() {
            Some(cost) => vec![Entry(
                format!("Lease ring {}", ctx.lease.level + 1),
                format!("{cost}g"),
                (ctx.gold >= cost).then_some(TileAction::LeaseRing),
            )],
            None => vec![],
        };
        return ("LOCKED LAND".into(), list);
    }
    if let Some(e) = uncle_at(ctx.uncles, world, tile) {
        let uncle = ctx.uncles.iter().find(|(id, _)| *id == e).unwrap().1;
        let fishing = uncle.state == UncleState::Fishing;
        let has_fish = !uncle.basket.fish.is_empty();
        let (haul, _) = haul_multiplier(&uncle.basket.fish);
        let mut list = vec![Entry("Open basket".into(), String::new(), Some(TileAction::Select(e)))];
        list.push(Entry(
            "Send to market".into(),
            format!("x{haul:.2}"),
            (fishing && has_fish && !uncle.mood.is_asleep()).then_some(TileAction::SendToMarket(e)),
        ));
        list.push(Entry(
            "Emergency sprint".into(),
            "2x · burnout".into(),
            can_sprint(uncle).then_some(TileAction::Sprint(e)),
        ));
        list.push(Entry("Let cheapest fish go".into(), String::new(), has_fish.then_some(TileAction::LetGoCheapest(e))));
        use crate::systems::gameplay::Tech;
        match BOOTS_COSTS.get(uncle.boots as usize) {
            Some(_) if !ctx.research.has(Tech::Boots) => list.push(Entry("Fishing Boots".into(), "R&D".into(), None)),
            Some(&cost) => list.push(Entry(
                format!("Fishing Boots Lv {}", uncle.boots + 1),
                format!("{cost}g"),
                (ctx.gold >= cost).then_some(TileAction::Boots(e)),
            )),
            None => list.push(Entry("Fishing Boots maxed".into(), format!("+{:.0}%", BOOTS_COSTS.len() as f32 * BOOTS_SPEED_STEP * 100.0), None)),
        }
        if uncle.crt {
            list.push(Entry("CRT-Stasis Basket fitted".into(), "-50% ramp".into(), None));
        } else if !ctx.research.has(Tech::CrtBasket) {
            list.push(Entry("CRT-Stasis Basket".into(), "R&D".into(), None));
        } else {
            list.push(Entry(
                "CRT-Stasis Basket".into(),
                format!("{CRT_BASKET_COST}g"),
                (ctx.gold >= CRT_BASKET_COST).then_some(TileAction::CrtBasket(e)),
            ));
        }
        match uncle.mood {
            UncleMood::Dozing => list.push(Entry("Wake up".into(), "2x 10s".into(), Some(TileAction::Wake(e)))),
            UncleMood::Burnout(s) => list.push(Entry("Burnt out".into(), format!("{:.0}s", s.ceil()), None)),
            _ => {}
        }
        // Room for more crew on this dock?
        let crew = ctx.uncles.iter().filter(|(_, u)| u.x == uncle.x && u.y == uncle.y).count();
        if crew < CREW_MAX && fishing && ctx.research.has(crate::systems::gameplay::Tech::FootUncle) {
            for &u in UncleType::ALL.iter() {
                list.push(Entry(
                    format!("Add {} to crew", short(u)),
                    format!("{}g", ctx.prices.hire_cost(u)),
                    (ctx.gold >= ctx.prices.hire_cost(u)).then_some(TileAction::Hire(u)),
                ));
            }
        }
        return (format!("{} · CREW {crew}/{CREW_MAX}", uncle.uncle_type.name().to_uppercase()), list);
    }
    if let Some(i) = ctx.dock {
        return dock_entries(i, ctx);
    }
    if ctx.market.is_some_and(|m| m.covers(x, y)) {
        return ("RARE FISH MARKET".into(), vec![Entry("Drag uncles here to sell".into(), String::new(), None)]);
    }
    if ctx.pad_here {
        let mut list = vec![Entry("One Air-Fryer drone: flies straight".into(), String::new(), None)];
        list.push(if ctx.interceptor_here {
            Entry("Escape Interceptor fitted".into(), format!("{INTERCEPTOR_RANGE_TILES:.0} tiles"), None)
        } else if !ctx.research.has(crate::systems::gameplay::Tech::Interceptor) {
            Entry("Escape Interceptor".into(), "R&D".into(), None)
        } else {
            Entry(
                "Fit Escape Interceptor".into(),
                format!("{INTERCEPTOR_COST}g"),
                (ctx.gold >= INTERCEPTOR_COST).then_some(TileAction::Interceptor),
            )
        });
        return ("SKEBOB DRONE PAD".into(), list);
    }
    match ctx.site_here {
        Some(Site::KerimovHq) => {
            return (
                "SELIM KERIMOV · CEO".into(),
                vec![Entry(
                    format!("Aura {KERIMOV_RADIUS_TILES:.0} tiles: {KERIMOV_SPEED_MULT}x catch, -30% escape"),
                    String::new(),
                    None,
                )],
            )
        }
        Some(Site::GuardPost) => {
            return (
                "AZTECH GUARD POST".into(),
                vec![
                    Entry(format!("Guard fights Zara staff within {GUARD_RANGE_TILES} tiles"), String::new(), None),
                    Entry(format!("{GUARD_DAMAGE} hit every {GUARD_HIT_SECONDS}s"), String::new(), None),
                ],
            )
        }
        Some(Site::Launcher) => {
            return (
                "KHYRSOS MACH 2.6 RAIL-LAUNCHER".into(),
                vec![
                    Entry(format!("Hauls sent within {KHYRSOS_RANGE_TILES:.0} tiles sell instantly"), String::new(), None),
                    Entry("+25% freshness · fragile fish may vaporize".into(), String::new(), None),
                ],
            )
        }
        _ => {}
    }
    if ctx.stable_here {
        return ("5G HORSE STABLE".into(), vec![Entry("One horse: collects hauls 3x faster".into(), String::new(), None)]);
    }
    if let Some(pond) = ctx.pond {
        return (
            "SHRIMP POND".into(),
            vec![Entry(format!("{} euro shrimp unit(s)", pond.euro_shrimp_units), String::new(), None)],
        );
    }
    use crate::systems::gameplay::{is_village_plot, Tech};
    let has = |t: Tech| ctx.research.has(t);
    let road = |list: &mut Vec<Entry>| {
        if ctx.pavable {
            list.push(if has(Tech::Roads) {
                Entry("Pave Steppe Road".into(), format!("{ROAD_COST}g"), (ctx.gold >= ROAD_COST).then_some(TileAction::PaveRoad))
            } else {
                Entry("Pave Steppe Road".into(), "R&D".into(), None)
            });
        }
    };
    // A buildable item: R&D first, then gold.
    let item = |label: &str, cost: u32, tech: Tech, action: TileAction| {
        if !has(tech) {
            Entry(label.into(), "R&D".into(), None)
        } else {
            Entry(label.into(), format!("{cost}g"), (ctx.gold >= cost).then_some(action))
        }
    };
    match ctx.grid.at(x as i32, y as i32) {
        Some(TileType::CoastalLand) if !ctx.taken => {
            let mut list = vec![Entry("Crews work from the docks".into(), String::new(), None)];
            road(&mut list);
            ("BEACH".into(), list)
        }
        Some(TileType::InlandLand) if !ctx.taken && is_village_plot(x, y) => {
            let mut list = vec![
                item("Dig shrimp pond", ctx.prices.pond_cost(), Tech::Pond, TileAction::DigPond),
                item("Build 5G Horse stable", HORSE_STABLE_COST, Tech::Horse, TileAction::BuildStable),
                item("Build Skebob drone pad", DRONE_PAD_COST, Tech::Drone, TileAction::BuildDronePad),
            ];
            if ctx.kerimov_hired {
                list.push(Entry("Selim Kerimov is hired".into(), String::new(), None));
            } else {
                list.push(item("Hire Selim Kerimov (CEO)", KERIMOV_COST, Tech::Kerimov, TileAction::BuildKerimov));
            }
            list.push(item("Build Khyrsos rail-launcher", KHYRSOS_COST, Tech::Khyrsos, TileAction::BuildLauncher));
            ("VILLAGE PLOT".into(), list)
        }
        Some(TileType::InlandLand) if !ctx.taken => {
            let mut list = vec![];
            let fits = market_fits(&ctx.grid.0, ctx.lease, tile.as_ivec2(), TileType::InlandLand)
                && !ctx.market.is_some_and(|m| m.min() == tile.as_ivec2());
            if fits {
                list.push(Entry(
                    "Move market here".into(),
                    format!("{MARKET_MOVE_COST}g"),
                    (ctx.gold >= MARKET_MOVE_COST && ctx.road_clear).then_some(TileAction::MoveMarket),
                ));
            }
            road(&mut list);
            if list.is_empty() {
                list.push(Entry("Build on the marked plots".into(), String::new(), None));
            }
            ("STEPPE".into(), list)
        }
        Some(_) if ctx.roads_here => ("STEPPE ROAD".into(), vec![Entry("Paved: horses 1.5x, uncles 1.25x".into(), String::new(), None)]),
        Some(TileType::Water) => ("CASPIAN WATER".into(), vec![Entry("Nothing to build on water".into(), String::new(), None)]),
        _ => ("".into(), vec![]),
    }
}

/// A dock's beach tile or pier: hire into its crew, set its orders, or build it.
fn dock_entries(i: usize, ctx: &MenuCtx) -> (String, Vec<Entry>) {
    use crate::systems::gameplay::{dock_in_lease, Tech};
    if !ctx.docks.is_built(i) {
        let cost = ctx.docks.next_cost();
        let list = if dock_in_lease(ctx.lease, i) {
            vec![Entry("Build dock".into(), format!("{cost}g"), (ctx.gold >= cost).then_some(TileAction::BuildDock(i)))]
        } else {
            vec![Entry("Lease this stretch first".into(), String::new(), None)]
        };
        return ("NEW DOCK".into(), list);
    }
    let crew = ctx.uncles.iter().filter(|(_, u)| crate::systems::gameplay::dock_of(u) == Some(i)).count();
    let mut list: Vec<Entry> = if !ctx.research.has(Tech::FootUncle) {
        vec![Entry("Hired Hands".into(), "R&D".into(), None)]
    } else if crew < CREW_MAX {
        UncleType::ALL
            .iter()
            .map(|&u| Entry(format!("Hire {}", short(u)), format!("{}g", ctx.prices.hire_cost(u)), (ctx.gold >= ctx.prices.hire_cost(u)).then_some(TileAction::HireAtDock(i, u))))
            .collect()
    } else {
        vec![Entry("Crew is full".into(), format!("{CREW_MAX}/{CREW_MAX}"), None)]
    };
    let orders = ctx.docks.orders(i);
    if ctx.research.has(Tech::Foreman) {
        list.push(Entry(format!("Sell: {}", orders.sell.label()), format!("> {}", short_auto(orders.sell.next())), Some(TileAction::CycleDockSell(i))));
        list.push(Entry(
            "Hold for rares".into(),
            if orders.hold_rares { "ON".into() } else { "OFF".into() },
            Some(TileAction::ToggleHoldRares(i)),
        ));
    } else {
        list.push(Entry("Standing orders".into(), "R&D".into(), None));
    }
    (format!("DOCK {} · CREW {crew}/{CREW_MAX}", ctx.docks.number(i)), list)
}

fn short(u: UncleType) -> &'static str {
    match u {
        UncleType::Mongolian => "Mongolian",
        UncleType::Somali => "Somali",
        UncleType::Japanese => "Japanese",
        UncleType::Bulgarian => "Bulgarian",
    }
}

fn short_auto(a: AutoDispatch) -> &'static str {
    match a {
        AutoDispatch::Off => "off",
        AutoDispatch::Half => "half",
        AutoDispatch::Full => "full",
        AutoDispatch::Thrashing => "thrash",
    }
}

/// Rebuilds the menu node when it opens, closes, or the tile changes.
#[allow(clippy::too_many_arguments)]
pub fn rebuild_tile_menu(
    mut commands: Commands,
    mut menu: ResMut<TileMenu>,
    ui: Res<UiAssets>,
    pointer: Res<Pointer>,
    grid: Res<TileGrid>,
    game_state: Res<GameState>,
    lease: Res<LandLease>,
    (roads, stables_q, _progress, icpt_q): (
        Res<crate::resources::Roads>,
        Query<&Stable>,
        Res<crate::resources::Progress>,
        Query<&Stable, With<crate::systems::gameplay::Interceptor>>,
    ),
    old: Query<Entity, With<TileMenuRoot>>,
    uncles_q: Query<(Entity, &Uncle)>,
    ponds_q: Query<&ShrimpPond>,
    market_q: Query<&MarketTile>,
    (docks, research): (Res<crate::systems::gameplay::Docks>, Res<crate::systems::gameplay::Research>),
) {
    if !menu.dirty {
        return;
    }
    menu.dirty = false;
    for e in old.iter() {
        commands.entity(e).despawn_recursive();
    }
    let Some(tile) = menu.tile else { return };
    let (x, y) = (tile.x as usize, tile.y as usize);
    let world = pointer.world.unwrap_or_else(|| crate::systems::tilemap::tile_world_pos(x, y));
    let uncles: Vec<(Entity, &Uncle)> = uncles_q.iter().collect();
    let ctx = MenuCtx {
        grid: &grid,
        lease: &lease,
        gold: game_state.gold,
        prices: &game_state,
        uncles: &uncles,
        taken: tile_taken(uncles.iter().map(|(_, u)| (u.x, u.y)), &ponds_q, &market_q, (&stables_q, &roads), x, y),
        market: market_q.get_single().ok().copied(),
        pond: ponds_q.iter().find(|p| p.x == x && p.y == y),
        road_clear: uncles.iter().all(|(_, u)| u.state == UncleState::Fishing),
        pavable: can_pave(&grid, &lease, &roads, &(ponds_q.to_readonly(), market_q.to_readonly(), stables_q.to_readonly()), tile.as_ivec2()),
        roads_here: roads.0.contains(&tile.as_ivec2()),
        stable_here: stables_q.iter().any(|s| s.x == x && s.y == y && s.site == Site::Stable),
        pad_here: stables_q.iter().any(|s| s.x == x && s.y == y && s.site == Site::DronePad),
        interceptor_here: icpt_q.iter().any(|s| s.x == x && s.y == y),
        site_here: stables_q
            .iter()
            .find(|s| s.x == x && s.y == y && (s.site.late_game() || s.site == Site::GuardPost))
            .map(|s| s.site),
        kerimov_hired: stables_q.iter().any(|s| s.site == Site::KerimovHq),
        docks: &docks,
        research: &research,
        dock: crate::systems::gameplay::dock_at_tile(&grid.0, x, y),
    };
    let (title, entries) = entries_for(tile, world, &ctx);
    if entries.is_empty() {
        menu.tile = None;
        return;
    }

    let width = 230.0;
    let height = 34.0 + entries.len() as f32 * 30.0;
    let width = if entries.len() > 6 { 250.0 } else { width };
    let left = (menu.screen.x + 6.0).min(1400.0 - width - 8.0);
    let top = (menu.screen.y + 6.0).min(900.0 - height - 8.0);
    commands
        .spawn((
            NodeBundle {
                style: Style {
                    position_type: PositionType::Absolute,
                    left: Val::Px(left),
                    top: Val::Px(top),
                    width: Val::Px(width),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(Val::Px(6.0)),
                    row_gap: Val::Px(3.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                background_color: palette::PANEL.into(),
                border_color: palette::GOLD.into(),
                border_radius: BorderRadius::ZERO,
                z_index: ZIndex::Global(50),
                ..default()
            },
            TileMenuRoot,
            BlocksPointer,
            Interaction::default(),
        ))
        .with_children(|col| {
            col.spawn(TextBundle::from_section(
                title,
                TextStyle { font: ui.display.clone(), font_size: 13.0, color: palette::TEXT_MUTED },
            ).with_style(Style { margin: UiRect::new(Val::Px(6.0), Val::ZERO, Val::Px(2.0), Val::Px(4.0)), ..default() }));
            for Entry(label, note, action) in entries {
                let enabled = action.is_some();
                let fg = if enabled { palette::TEXT_MAIN } else { palette::BORDER };
                let mut row = col.spawn(NodeBundle {
                    style: Style {
                        height: Val::Px(27.0),
                        padding: UiRect::horizontal(Val::Px(8.0)),
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    },
                    background_color: palette::BG.into(),
                    border_radius: BorderRadius::ZERO,
                    ..default()
                });
                if let Some(action) = action {
                    row.insert((Button, Interaction::default(), TileMenuButton(action)));
                }
                row.with_children(|r| {
                    r.spawn(TextBundle::from_section(label, TextStyle { font: ui.body.clone(), font_size: 12.0, color: fg }));
                    r.spawn(TextBundle::from_section(
                        note,
                        TextStyle { font: ui.display.clone(), font_size: 12.0, color: if enabled { palette::GOLD } else { palette::BORDER } },
                    ));
                });
            }
        });
}

/// Hover colour on menu rows; a press fires a TileActionEvent and closes the menu.
pub fn tile_menu_buttons(
    mut buttons: Query<(&Interaction, &TileMenuButton, &mut BackgroundColor), Changed<Interaction>>,
    mut menu: ResMut<TileMenu>,
    mut actions: EventWriter<TileActionEvent>,
) {
    for (interaction, button, mut bg) in buttons.iter_mut() {
        *bg = match interaction {
            Interaction::Hovered => palette::RAISED.into(),
            Interaction::Pressed => palette::BORDER.into(),
            Interaction::None => palette::BG.into(),
        };
        if *interaction == Interaction::Pressed {
            if let Some(tile) = menu.tile {
                actions.send(TileActionEvent { x: tile.x, y: tile.y, action: button.0 });
            }
            menu.tile = None;
            menu.dirty = true;
        }
    }
}

/// Hires into dock `i`, filling the first free pier spot.
#[allow(clippy::too_many_arguments)]
fn hire_at(
    commands: &mut Commands,
    ui: &UiAssets,
    world_art: &WorldArt,
    game_state: &mut GameState,
    grid: &TileGrid,
    lease: &LandLease,
    docks: &crate::systems::gameplay::Docks,
    uncles_q: &Query<(Entity, &mut Uncle)>,
    uncle_type: UncleType,
    i: usize,
    rod_tier: usize,
) {
    let site = crate::systems::gameplay::dock_site(&grid.0, i);
    let crew = crew_slots(uncles_q.iter().map(|(_, u)| u), site.x as usize, site.y as usize);
    let _ = try_hire(commands, ui, world_art, game_state, grid, lease, docks, &crew, uncle_type, i, rod_tier);
}

/// Carries out tile-menu actions.
#[allow(clippy::too_many_arguments)]
pub fn apply_tile_actions(
    mut actions: EventReader<TileActionEvent>,
    mut commands: Commands,
    ui: Res<UiAssets>,
    world_art: Res<WorldArt>,
    grid: Res<TileGrid>,
    mut game_state: ResMut<GameState>,
    mut uncles_q: Query<(Entity, &mut Uncle)>,
    selected_q: Query<Entity, With<SelectedUncleMarker>>,
    ponds_q: Query<&ShrimpPond>,
    market_q: Query<&MarketTile>,
    market_entities: Query<(Entity, &MarketTile)>,
    mut lease: ResMut<LandLease>,
    (mut roads, stables_q, progress, pads_q): (
        ResMut<crate::resources::Roads>,
        Query<&Stable>,
        Res<crate::resources::Progress>,
        Query<(Entity, &Stable), Without<crate::systems::gameplay::Interceptor>>,
    ),
    (mut pond_built, mut dispatched, mut woken, mut discarded, mut leased): (
        EventWriter<ShrimpPondBuiltEvent>,
        EventWriter<HaulDispatchedEvent>,
        EventWriter<UncleWokenEvent>,
        EventWriter<FishDiscardedEvent>,
        EventWriter<LandLeasedEvent>,
    ),
    (mut docks, research, mut selected_dock): (
        ResMut<crate::systems::gameplay::Docks>,
        Res<crate::systems::gameplay::Research>,
        ResMut<crate::systems::gameplay::SelectedDock>,
    ),
) {
    for ev in actions.read() {
        let (x, y) = (ev.x as usize, ev.y as usize);
        match ev.action {
            TileAction::Select(e) => {
                for s in selected_q.iter() {
                    commands.entity(s).remove::<SelectedUncleMarker>();
                }
                commands.entity(e).insert(SelectedUncleMarker);
            }
            TileAction::SendToMarket(e) | TileAction::Sprint(e) => {
                let Ok(&market) = market_q.get_single() else { continue };
                let ponds: Vec<IVec2> = ponds_q.iter().map(|p| IVec2::new(p.x as i32, p.y as i32)).collect();
                if let Ok((_, mut uncle)) = uncles_q.get_mut(e) {
                    let fish_count = uncle.basket.fish.len();
                    let was_fishing = uncle.state == UncleState::Fishing;
                    let went = if matches!(ev.action, TileAction::Sprint(_)) {
                        start_sprint(&mut uncle, &grid, market, &ponds, &roads, &lease)
                    } else {
                        send_to_market(&mut uncle, &grid, market, &ponds, &roads, &lease)
                    };
                    if went && was_fishing {
                        dispatched.send(HaulDispatchedEvent { uncle: e, fish_count });
                    }
                }
            }
            TileAction::LeaseRing => {
                if let Some(cost) = lease.next_cost() {
                    if game_state.gold >= cost {
                        game_state.gold -= cost;
                        lease.level += 1;
                        leased.send(LandLeasedEvent { level: lease.level, cost });
                    }
                }
            }
            TileAction::MoveMarket => {
                let at = IVec2::new(x as i32, y as i32);
                let busy = uncles_q.iter().any(|(_, u)| u.state != UncleState::Fishing);
                let hall = MarketTile { x, y };
                let blocked = ponds_q.iter().any(|p| hall.covers(p.x, p.y))
                    || uncles_q.iter().any(|(_, u)| hall.covers(u.x, u.y));
                if busy || blocked || game_state.gold < MARKET_MOVE_COST || !market_fits(&grid.0, &lease, at, TileType::InlandLand) {
                    continue;
                }
                game_state.gold -= MARKET_MOVE_COST;
                for (e, _) in market_entities.iter() {
                    commands.entity(e).despawn_recursive();
                }
                spawn_market(&mut commands, &world_art, MarketTile { x, y });
            }
            TileAction::LetGoCheapest(e) => {
                if let Ok((_, mut uncle)) = uncles_q.get_mut(e) {
                    let cheapest = uncle.basket.fish.iter().enumerate().min_by_key(|(_, f)| f.value).map(|(i, _)| i);
                    if let Some(fish) = cheapest.and_then(|i| uncle.basket.remove_fish(i)) {
                        discarded.send(FishDiscardedEvent { uncle: e, fish });
                    }
                }
            }
            TileAction::Wake(e) => {
                if let Ok((_, mut uncle)) = uncles_q.get_mut(e) {
                    if wake_uncle(&mut uncle) {
                        woken.send(UncleWokenEvent { uncle: e });
                    }
                }
            }
            TileAction::Hire(_) | TileAction::HireAtDock(..) if !research.has(crate::systems::gameplay::Tech::FootUncle) => {}
            TileAction::Hire(uncle_type) => {
                // From an uncle's menu: into that uncle's dock.
                if let Some(i) = crate::systems::gameplay::dock_at_tile(&grid.0, x, y) {
                    hire_at(&mut commands, &ui, &world_art, &mut game_state, &grid, &lease, &docks, &uncles_q, uncle_type, i, research.rod_tier());
                }
            }
            TileAction::HireAtDock(i, uncle_type) => {
                hire_at(&mut commands, &ui, &world_art, &mut game_state, &grid, &lease, &docks, &uncles_q, uncle_type, i, research.rod_tier());
            }
            TileAction::BuildDock(i) => {
                if crate::systems::gameplay::try_build_dock(&mut game_state, &lease, &mut docks, i).is_ok() {
                    selected_dock.0 = Some(i);
                }
            }
            TileAction::CycleDockSell(i) => {
                if research.has(crate::systems::gameplay::Tech::Foreman) {
                    if let Some(Some(o)) = docks.built.get_mut(i) {
                        o.sell = o.sell.next();
                    }
                }
            }
            TileAction::ToggleHoldRares(i) => {
                if research.has(crate::systems::gameplay::Tech::Foreman) {
                    if let Some(Some(o)) = docks.built.get_mut(i) {
                        o.hold_rares = !o.hold_rares;
                    }
                }
            }
            TileAction::BuildStable | TileAction::BuildDronePad | TileAction::BuildKerimov | TileAction::BuildLauncher => {
                let site = match ev.action {
                    TileAction::BuildStable => Site::Stable,
                    TileAction::BuildDronePad => Site::DronePad,
                    TileAction::BuildKerimov => Site::KerimovHq,
                    _ => Site::Launcher,
                };
                let taken = tile_taken(uncles_q.iter().map(|(_, u)| (u.x, u.y)), &ponds_q, &market_q, (&stables_q, &roads), x, y);
                let hired = stables_q.iter().any(|s| s.site == Site::KerimovHq);
                let tech = match site {
                    Site::Stable => Some(crate::systems::gameplay::Tech::Horse),
                    Site::DronePad => Some(crate::systems::gameplay::Tech::Drone),
                    Site::KerimovHq => Some(crate::systems::gameplay::Tech::Kerimov),
                    Site::Launcher => Some(crate::systems::gameplay::Tech::Khyrsos),
                    Site::GuardPost => None, // placed from the build bar
                };
                let allowed = crate::systems::gameplay::site_allowed(site, &progress, hired) && tech.map_or(true, |t| research.has(t));
                let _ = try_build_stable(&mut commands, &ui, &world_art, &mut game_state, &grid, &lease, taken, x, y, site, allowed);
            }
            TileAction::Interceptor => {
                let pad = pads_q.iter().find(|(_, s)| s.x == x && s.y == y && s.site == Site::DronePad);
                if let Some((e, _)) = pad {
                    if research.has(crate::systems::gameplay::Tech::Interceptor) && game_state.gold >= INTERCEPTOR_COST {
                        game_state.gold -= INTERCEPTOR_COST;
                        commands.entity(e).insert(crate::systems::gameplay::Interceptor::default());
                    }
                }
            }
            TileAction::CrtBasket(e) => {
                if !research.has(crate::systems::gameplay::Tech::CrtBasket) {
                    continue;
                }
                if let Ok((_, mut uncle)) = uncles_q.get_mut(e) {
                    if !uncle.crt && game_state.gold >= CRT_BASKET_COST {
                        game_state.gold -= CRT_BASKET_COST;
                        uncle.crt = true;
                    }
                }
            }
            TileAction::PaveRoad => {
                if !research.has(crate::systems::gameplay::Tech::Roads) {
                    continue;
                }
                let at = IVec2::new(x as i32, y as i32);
                let ok = can_pave(&grid, &lease, &roads, &(ponds_q.to_readonly(), market_q.to_readonly(), stables_q.to_readonly()), at);
                if ok && game_state.gold >= ROAD_COST {
                    game_state.gold -= ROAD_COST;
                    spawn_road(&mut commands, &world_art, &mut roads, at);
                }
            }
            TileAction::Boots(e) => {
                if !research.has(crate::systems::gameplay::Tech::Boots) {
                    continue;
                }
                if let Ok((_, mut uncle)) = uncles_q.get_mut(e) {
                    if let Some(&cost) = BOOTS_COSTS.get(uncle.boots as usize) {
                        if game_state.gold >= cost {
                            game_state.gold -= cost;
                            uncle.boots += 1;
                        }
                    }
                }
            }
            TileAction::DigPond => {
                if !research.has(crate::systems::gameplay::Tech::Pond) {
                    continue;
                }
                let taken = tile_taken(uncles_q.iter().map(|(_, u)| (u.x, u.y)), &ponds_q, &market_q, (&stables_q, &roads), x, y);
                let _ = try_dig_pond(&mut commands, &world_art, &mut game_state, &grid, &lease, taken, x, y, &mut pond_built);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::{UncleBasket, MarketTile};

    fn uncle_at_tile(x: usize, y: usize, mood: UncleMood) -> Uncle {
        Uncle {
            uncle_type: UncleType::Mongolian,
            x,
            y,
            fishing_timer: Timer::from_seconds(1.0, TimerMode::Repeating),
            basket: UncleBasket::new(5),
            state: UncleState::Fishing,
            path: vec![],
            pos: crate::systems::tilemap::tile_world_pos(x, y),
            faces_left: false,
            mood,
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

    fn ctx<'a>(grid: &'a TileGrid, lease: &'a LandLease, gold: u32, uncles: &'a [(Entity, &'a Uncle)], taken: bool) -> MenuCtx<'a> {
        MenuCtx {
            grid,
            lease,
            gold,
            prices: Box::leak(Box::default()),
            uncles,
            taken,
            market: None::<MarketTile>,
            pond: None,
            road_clear: true,
            pavable: false,
            roads_here: false,
            stable_here: false,
            pad_here: false,
            interceptor_here: false,
            site_here: None,
            kerimov_hired: false,
            docks: Box::leak(Box::default()),
            research: Box::leak(Box::new({
                let mut r = crate::systems::gameplay::Research::default();
                r.owned.insert(crate::systems::gameplay::Tech::FootUncle);
                r
            })),
            dock: crate::systems::gameplay::dock_at_tile(&grid.0, 0, 0),
        }
    }

    /// Land up to row 10, sea above.
    fn coast_grid() -> TileGrid {
        TileGrid((0..TILE_HEIGHT).map(|y| vec![if y <= 10 { TileType::CoastalLand } else { TileType::Water }; TILE_WIDTH]).collect())
    }

    fn full_grid(t: TileType) -> TileGrid {
        TileGrid(vec![vec![t; TILE_WIDTH]; TILE_HEIGHT])
    }

    #[test]
    fn dock_offers_hires_greyed_out_when_poor() {
        let grid = coast_grid();
        let lease = LandLease::default();
        let i = START_DOCKS[0];
        let tile = UVec2::new(DOCK_XS[i] as u32, 12);
        let world = crate::systems::tilemap::tile_world_pos(tile.x as usize, 12);
        let c = MenuCtx { dock: Some(i), ..ctx(&grid, &lease, 100, &[], false) };
        let (title, list) = entries_for(tile, world, &c);
        assert!(title.starts_with("DOCK"));
        assert_eq!(list[0].2, Some(TileAction::HireAtDock(i, UncleType::Mongolian)));
        assert_eq!(list[1].2, None, "Somali costs 150");
        assert!(list.iter().any(|e| e.0 == "Standing orders" && e.2.is_none()), "orders need the Foreman");
    }

    #[test]
    fn empty_dock_slot_offers_a_dock_and_plots_wait_for_research() {
        let grid = coast_grid();
        let lease = LandLease::default();
        let i = (0..DOCK_XS.len()).find(|&i| crate::systems::gameplay::dock_in_lease(&lease, i) && !START_DOCKS.contains(&i)).unwrap();
        let tile = UVec2::new(DOCK_XS[i] as u32, 10);
        let c = MenuCtx { dock: Some(i), ..ctx(&grid, &lease, 1000, &[], false) };
        let (_, list) = entries_for(tile, Vec2::ZERO, &c);
        assert_eq!(list[0].2, Some(TileAction::BuildDock(i)));
        let steppe = full_grid(TileType::InlandLand);
        let plot = UVec2::new(30, VILLAGE_PLOT_ROWS[0] as u32);
        let (title, list) = entries_for(plot, Vec2::ZERO, &ctx(&steppe, &lease, 10_000, &[], false));
        assert_eq!(title, "VILLAGE PLOT");
        assert!(list.iter().all(|e| e.2.is_none()), "nothing researched yet");
    }

    #[test]
    fn dozing_uncle_offers_wake_and_crew_but_empty_basket_cant_go() {
        let grid = coast_grid();
        let lease = LandLease::default();
        let i = START_DOCKS[0];
        let u = uncle_at_tile(DOCK_XS[i], 10, UncleMood::Dozing);
        let e = Entity::from_raw(7);
        let uncles = [(e, &u)];
        let tile = UVec2::new(DOCK_XS[i] as u32, 10);
        let (_, list) = entries_for(tile, u.pos, &ctx(&grid, &lease, 0, &uncles, true));
        assert!(list.iter().any(|en| en.2 == Some(TileAction::Wake(e))));
        assert!(list.iter().any(|en| en.0 == "Send to market" && en.2.is_none()));
        assert!(list.iter().any(|en| en.0.starts_with("Add Mongolian")));
    }

    #[test]
    fn locked_land_offers_the_next_lease() {
        let grid = full_grid(TileType::InlandLand);
        let lease = LandLease::default();
        let world = crate::systems::tilemap::tile_world_pos(0, 0);
        let (title, list) = entries_for(UVec2::ZERO, world, &ctx(&grid, &lease, 1000, &[], false));
        assert_eq!(title, "LOCKED LAND");
        assert_eq!(list[0].2, Some(TileAction::LeaseRing));
    }
}
