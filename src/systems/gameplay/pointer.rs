//! Mouse input on the board: where the pointer is, hover tooltips, and
//! dragging an uncle onto the market to send their haul.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use crate::art::{palette, UiAssets};
use crate::components::{
    haul_multiplier, BlocksPointer, HoverTooltip, HoverTooltipText, MarketTile, ShrimpPond, TileType, Uncle, UncleState,
};
use crate::constants::*;
use crate::events::{HaulDispatchedEvent, UncleWokenEvent};
use crate::resources::{BuildSelection, LoreEventDirector, Pointer, TileGrid, UncleDrag};
use crate::systems::tilemap::world_to_tile;
use super::market::send_to_market;
use super::placement::{point_in_square, uncle_at, wake_uncle};

/// Runs before Update: cursor in screen and world space, the tile under it, and
/// whether a UI panel is in the way.
pub fn update_pointer(
    windows: Query<&Window, With<PrimaryWindow>>,
    camera_q: Query<(&Camera, &GlobalTransform), With<crate::systems::camera::WorldCamera>>,
    blockers: Query<(&Node, &GlobalTransform, &ViewVisibility), With<BlocksPointer>>,
    grid: Res<TileGrid>,
    mut pointer: ResMut<Pointer>,
) {
    let (Ok(window), Ok((camera, cam_tf))) = (windows.get_single(), camera_q.get_single()) else { return };
    let screen = window.cursor_position();
    // Only points inside the board viewport map to the world.
    let view = crate::systems::camera::board_viewport_rect();
    let world = screen
        .filter(|s| view.contains(*s))
        .and_then(|s| camera.viewport_to_world_2d(cam_tf, s - view.min));
    let tile = world.and_then(|w| world_to_tile(w, &grid));
    let over_ui = screen.is_some_and(|s| {
        blockers
            .iter()
            .any(|(node, gt, vis)| vis.get() && node.logical_rect(gt).contains(s))
    });
    *pointer = Pointer { screen, world, tile, over_ui };
}

/// While the left button is held on an uncle: draw a line to the cursor and
/// light up the market when it's under the cursor. Letting go on the market
/// sends the haul. Holding the button and sweeping over dozing uncles wakes them.
#[allow(clippy::too_many_arguments)]
pub fn drag_dispatch_system(
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<Pointer>,
    mut drag: ResMut<UncleDrag>,
    mut uncles_q: Query<(Entity, &mut Uncle)>,
    market_q: Query<&MarketTile>,
    ponds_q: Query<&ShrimpPond>,
    grid: Res<TileGrid>,
    lease: Res<crate::resources::LandLease>,
    roads: Res<crate::resources::Roads>,
    mut gizmos: Gizmos,
    mut dispatched: EventWriter<HaulDispatchedEvent>,
    mut woken: EventWriter<UncleWokenEvent>,
) {
    let Some(world) = pointer.world else { return };

    // Sweep-to-wake.
    if mouse.pressed(MouseButton::Left) && !pointer.over_ui {
        if let Some(tile) = pointer.tile {
            let hit = uncle_at(&uncles_q.iter().collect::<Vec<_>>(), world, tile);
            if let Some((e, mut uncle)) = hit.and_then(|e| uncles_q.get_mut(e).ok()) {
                if wake_uncle(&mut uncle) {
                    woken.send(UncleWokenEvent { uncle: e });
                }
            }
        }
    }

    let Some(dragged) = drag.uncle else { return };
    let Ok((_, uncle)) = uncles_q.get(dragged) else {
        drag.uncle = None;
        return;
    };
    let dragging = world.distance(drag.start) > DRAG_THRESHOLD_PX;
    let over_market = market_q.iter().find(|m| point_in_square(world, m.center(), TILE_SIZE)).copied();

    if mouse.pressed(MouseButton::Left) {
        if dragging && uncle.state == UncleState::Fishing {
            let hot = over_market.is_some();
            let color = if hot { palette::GOOD } else { palette::GOLD };
            gizmos.line_2d(uncle.pos, world, color);
            gizmos.circle_2d(world, 6.0, color);
            for m in market_q.iter() {
                let size = if hot { TILE_SIZE * 2.0 + 8.0 } else { TILE_SIZE * 2.0 };
                gizmos.rect_2d(m.center(), 0.0, Vec2::splat(size), color);
            }
        }
        return;
    }

    // Released.
    drag.uncle = None;
    if !dragging {
        return;
    }
    let Some(market) = over_market else { return };
    let ponds: Vec<IVec2> = ponds_q.iter().map(|p| IVec2::new(p.x as i32, p.y as i32)).collect();
    if let Ok((e, mut uncle)) = uncles_q.get_mut(dragged) {
        let fish_count = uncle.basket.fish.len();
        if send_to_market(&mut uncle, &grid, market, &ponds, &roads, &lease) {
            dispatched.send(HaulDispatchedEvent { uncle: e, fish_count });
        }
    }
}

/// Thicker drag lines than the 2 px default.
pub fn configure_gizmos(mut store: ResMut<GizmoConfigStore>) {
    store.config_mut::<DefaultGizmoConfigGroup>().0.line_width = 4.0;
}

/// Spawns the hover tooltip once; `update_hover_tooltip` fills it in.
pub fn spawn_hover_tooltip(mut commands: Commands, ui: Res<UiAssets>) {
    commands
        .spawn((
            NodeBundle {
                style: Style {
                    position_type: PositionType::Absolute,
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(8.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    max_width: Val::Px(380.0),
                    ..default()
                },
                background_color: palette::BG.with_alpha(0.94).into(),
                border_color: palette::BORDER.into(),
                border_radius: BorderRadius::ZERO,
                visibility: Visibility::Hidden,
                z_index: ZIndex::Global(40),
                ..default()
            },
            HoverTooltip,
        ))
        .with_children(|tip| {
            tip.spawn((
                TextBundle::from_section("", TextStyle { font: ui.body.clone(), font_size: 12.0, color: palette::TEXT_MAIN }),
                HoverTooltipText,
            ));
        });
}

/// A line of tooltip text.
struct Line(String, Color, bool);

/// What the hover tooltip says about the tile under the cursor.
#[allow(clippy::too_many_arguments)]
pub fn update_hover_tooltip(
    pointer: Res<Pointer>,
    drag: Res<UncleDrag>,
    menu: Res<crate::resources::TileMenu>,
    ui: Res<UiAssets>,
    grid: Res<TileGrid>,
    director: Res<LoreEventDirector>,
    lease: Res<crate::resources::LandLease>,
    selected: Res<crate::resources::SelectedBuild>,
    uncles_q: Query<(Entity, &Uncle)>,
    ponds_q: Query<&ShrimpPond>,
    market_q: Query<&MarketTile>,
    mut tip_q: Query<(&mut Style, &mut Visibility), With<HoverTooltip>>,
    mut text_q: Query<&mut Text, With<HoverTooltipText>>,
    turbines_q: Query<&super::zara::ZaraTurbine>,
    (docks, confirm): (Res<super::docks::Docks>, Res<crate::systems::confirm::PendingConfirm>),
    staff_q: Query<&super::staff::ZaraStaff>,
) {
    let Ok((mut style, mut vis)) = tip_q.get_single_mut() else { return };
    let hidden = pointer.over_ui || drag.uncle.is_some() || menu.tile.is_some() || confirm.open();
    let (Some(screen), Some(world), Some(tile), false) = (pointer.screen, pointer.world, pointer.tile, hidden) else {
        *vis = Visibility::Hidden;
        return;
    };
    let (x, y) = (tile.x as usize, tile.y as usize);
    let mut lines: Vec<Line> = Vec::new();
    match selected.0 {
        BuildSelection::Road => lines.push(Line(format!("PAVING ROADS · {ROAD_COST}g a tile · hold and sweep"), palette::GOLD, false)),
        BuildSelection::Stable => lines.push(Line(format!("PLACING A 5G HORSE STABLE · {HORSE_STABLE_COST}g"), palette::GOLD, false)),
        BuildSelection::DronePad => lines.push(Line(format!("PLACING A SKEBOB DRONE PAD · {DRONE_PAD_COST}g"), palette::GOLD, false)),
        BuildSelection::KerimovHq => lines.push(Line(format!("HIRING SELIM KERIMOV · {KERIMOV_COST}g · Azerbaijan Tech"), palette::GOLD, false)),
        BuildSelection::Launcher => lines.push(Line(format!("PLACING A KHYRSOS RAIL-LAUNCHER · {KHYRSOS_COST}g · Azerbaijan Tech"), palette::GOLD, false)),
        BuildSelection::GuardPost => lines.push(Line(format!("PLACING AN AZTECH GUARD POST · {GUARD_POST_COST}g"), palette::GOLD, false)),
        _ => {}
    }

    let turbine = turbines_q
        .iter()
        .find(|t| (t.pos + Vec2::Y * TILE_SIZE * 0.6).distance(world) <= TURBINE_CLICK_RADIUS);
    let staff = staff_q
        .iter()
        .filter(|s| (s.pos + Vec2::Y * super::staff::STAFF_DRAW.y * 0.5).distance(world) <= STAFF_CLICK_RADIUS)
        .min_by(|a, b| a.pos.distance(world).total_cmp(&b.pos.distance(world)));
    if let Some(s) = staff {
        lines.push(Line(format!("ZARA · {}", s.role.name().to_uppercase()), palette::color(crate::art::palette::RARITY[2]), true));
        let doing = match s.state {
            super::staff::StaffState::Approaching => "Walking in to raid".to_string(),
            super::staff::StaffState::Stealing(_) => "Rummaging · stop them now".to_string(),
            super::staff::StaffState::Leaving if s.loot.is_some() => format!("Leaving with {}", s.loot.label()),
            super::staff::StaffState::Leaving => "Leaving empty-handed".to_string(),
        };
        lines.push(Line(doing, palette::TEXT_MAIN, false));
        lines.push(Line(format!("HP {}/{} · click to bonk · +{}g if fired", s.hp, s.max_hp, s.role.bounty()), palette::GOLD, false));
    } else if let Some(t) = turbine {
        lines.push(Line("ZARA WIND MAXING TURBINE".into(), palette::color(crate::art::palette::RARITY[2]), true));
        lines.push(Line(
            format!("Gale: uncles {:.0}% speed, escapes x{TURBINE_ESCAPE_MULT:.0}", TURBINE_SLOW * 100.0),
            palette::TEXT_MAIN,
            false,
        ));
        lines.push(Line(format!("Click to topple · {}/{} · +{TURBINE_BOUNTY}g", TURBINE_HP - t.hp, TURBINE_HP), palette::GOLD, false));
    } else if let Some(e) = uncle_at(&uncles_q.iter().collect::<Vec<_>>(), world, tile) {
        let (_, uncle) = uncles_q.get(e).unwrap();
        lines.push(Line(uncle.uncle_type.name().to_uppercase(), palette::GOLD, true));
        let doing = match uncle.state {
            UncleState::Fishing if uncle.awaiting_courier => "COURIER ON THE WAY".to_string(),
            UncleState::Fishing => uncle.mood.label(),
            UncleState::ToMarket if uncle.sprinting => format!("EMERGENCY SPRINT · {} tiles", uncle.path.len()),
            UncleState::ToMarket => format!("WALKING TO MARKET · {} tiles", uncle.path.len()),
            UncleState::Returning => format!("WALKING HOME · {} tiles", uncle.path.len()),
        };
        let mood_color = if uncle.mood.is_asleep() { palette::ALERT } else { palette::TEXT_MUTED };
        lines.push(Line(doing, mood_color, false));
        let mut kit = Vec::new();
        if uncle.crt {
            kit.push("CRT-Stasis".to_string());
        }
        if uncle.auto != crate::components::AutoDispatch::Off {
            kit.push(format!("Auto: {}", uncle.auto.label()));
        }
        if !kit.is_empty() {
            lines.push(Line(kit.join(" · "), palette::color(crate::art::palette::SHALLOW[2]), false));
        }
        let (haul, combo) = haul_multiplier(&uncle.basket.fish);
        lines.push(Line(
            format!("Basket {}/{} · {}g", uncle.basket.fish.len(), uncle.basket.capacity, uncle.basket.total_value()),
            palette::TEXT_MAIN,
            false,
        ));
        if !uncle.basket.fish.is_empty() {
            let combo_text = combo.map(|t| format!(" · {} COMBO +50%", t.label().to_uppercase())).unwrap_or_default();
            lines.push(Line(format!("Haul x{haul:.2}{combo_text}"), palette::GOLD, false));
        }
        for fish in uncle.basket.fish.iter().rev().take(6) {
            let line = match fish.thrash {
                Some(left) => format!("  {} THRASHING! {:.1}s · right-click to sprint", fish.name, left),
                None => format!("  {} {}g  {:.0}% /10s", fish.name, fish.value, fish.escape_odds(director.escape_mult()) * 100.0),
            };
            let color = if fish.thrash.is_some() { palette::ALERT } else { fish.rarity.color() };
            lines.push(Line(line, color, false));
        }
        if uncle.basket.fish.len() > 6 {
            lines.push(Line(format!("  …and {} more", uncle.basket.fish.len() - 6), palette::TEXT_MUTED, false));
        }
        let hint = if uncle.state == UncleState::Fishing && !uncle.basket.fish.is_empty() {
            "Drag onto the market to sell · right-click for options"
        } else {
            "Right-click for options"
        };
        lines.push(Line(hint.into(), palette::BORDER, false));
    } else if !lease.contains(x, y) {
        lines.push(Line("LOCKED LAND".into(), palette::TEXT_MUTED, true));
        let detail = match lease.next_cost() {
            Some(cost) => format!("Lease this stretch for {cost}g (L or right-click)."),
            None => "".into(),
        };
        lines.push(Line(detail, palette::TEXT_MAIN, false));
    } else if let Some(i) = super::docks::dock_at_tile(&grid.0, x, y) {
        if docks.is_built(i) {
            let crew = uncles_q.iter().filter(|(_, u)| super::docks::dock_of(u) == Some(i)).count();
            lines.push(Line(format!("DOCK {} · CREW {crew}/{CREW_MAX}", docks.number(i)), palette::GOLD, true));
            lines.push(Line("Click to see the crew · right-click to hire or set orders".into(), palette::TEXT_MAIN, false));
        } else {
            lines.push(Line(format!("EMPTY DOCK SLOT {}", i + 1), palette::TEXT_MUTED, true));
            lines.push(Line(format!("Build a dock here for {}g (right-click)", docks.next_cost()), palette::TEXT_MAIN, false));
        }
    } else if market_q.iter().any(|m| m.covers(x, y)) {
        lines.push(Line("RARE FISH MARKET".into(), palette::GOLD, true));
        lines.push(Line("Drag an uncle here to sell their basket.".into(), palette::TEXT_MAIN, false));
    } else if let Some(pond) = ponds_q.iter().find(|p| p.x == x && p.y == y) {
        lines.push(Line("SHRIMP POND".into(), palette::CORAL, true));
        let tps = pond.euro_shrimp_units as f32 * SHRIMP_TONS_PER_UNIT / SHRIMP_HARVEST_SECONDS;
        lines.push(Line(format!("{} euro shrimp unit(s) · {:.1} t/s", pond.euro_shrimp_units, tps), palette::TEXT_MAIN, false));
    } else {
        let (title, detail) = match grid.at(x as i32, y as i32) {
            Some(TileType::Water) => ("CASPIAN SEA", "Crews cast here from the docks."),
            Some(TileType::CoastalLand) => ("BEACH", "Crews work from the docks."),
            Some(TileType::InlandLand) if super::docks::is_village_plot(x, y) => ("VILLAGE PLOT", "Build here. Right-click for options."),
            Some(TileType::InlandLand) => ("STEPPE", "Buildings go on the marked plots."),
            None => ("", ""),
        };
        lines.push(Line(title.into(), palette::TEXT_MUTED, true));
        lines.push(Line(detail.into(), palette::TEXT_MAIN, false));
    }

    let Ok(mut text) = text_q.get_single_mut() else { return };
    text.sections = lines
        .iter()
        .enumerate()
        .map(|(i, Line(s, color, bold))| {
            let font = if *bold { ui.display.clone() } else { ui.body.clone() };
            let size = if *bold { 13.0 } else { 11.0 };
            let nl = if i + 1 < lines.len() { "\n" } else { "" };
            TextSection::new(format!("{s}{nl}"), TextStyle { font, font_size: size, color: *color })
        })
        .collect();
    // Sit below-right of the cursor; flip left near the right edge.
    let flip = screen.x > 1400.0 - 320.0;
    style.left = if flip { Val::Auto } else { Val::Px(screen.x + 18.0) };
    style.right = if flip { Val::Px(1400.0 - screen.x + 18.0) } else { Val::Auto };
    style.top = Val::Px((screen.y + 18.0).min(900.0 - 40.0 - 16.0 * lines.len() as f32));
    *vis = Visibility::Visible;
}
