//! The WORLD tab: the real-Earth chart with fog, sites, canal gates and the
//! fleet strip. Pick a ship card, click the chart to plan a survey, read the
//! odds bar, press SAIL. Clicking a red canal lock offers to open it.

use bevy::prelude::*;
use bevy::ui::RelativeCursorPosition;

use crate::art::chart;
use crate::art::palette::{self, *};
use crate::art::UiAssets;
use crate::components::BlocksPointer;
use crate::resources::{GameState, WorldSeed};
use crate::systems::gameplay::world::{
    self, hq, site_cell, Gate, Plan, SiteKind, SiteView, WorldState, HULL, SHIP_RANGE, SITES, WH, WW,
};
use crate::systems::hud::*;

/// Chart pixels are drawn at this scale.
const SCALE: f32 = 2.0;
const MAP_W: f32 = WW as f32 * SCALE;
const MAP_H: f32 = WH as f32 * SCALE;
const SIDE_W: f32 = 128.0;
const CARD_W: f32 = 176.0;
/// The fleet strip is one slim row of cards under the chart.
const STRIP_H: f32 = 84.0;

/// What the player is doing on the chart.
#[derive(Resource, Default)]
pub struct WorldUi {
    /// Ship id picked in the fleet strip.
    pub selected: Option<u32>,
    pub target: Option<IVec2>,
    pub plan: Option<Plan>,
    pub gate: Option<Gate>,
    pub hover_site: Option<usize>,
    drawn: u64,
    drawn_plan: Option<(IVec2, usize)>,
    redraw_in: f32,
}

impl WorldUi {
    pub fn has_plan(&self) -> bool {
        self.plan.is_some() || self.gate.is_some()
    }
}

/// Textures for the chart and its icons.
#[derive(Resource)]
pub struct ChartArt {
    pub chart: Handle<Image>,
    site_lit: Vec<(SiteKind, Handle<Image>)>,
    site_dim: Vec<(SiteKind, Handle<Image>)>,
    ship: Handle<Image>,
    pub ship_card: Handle<Image>,
    gate_open: Handle<Image>,
    gate_shut: Handle<Image>,
}

impl ChartArt {
    fn site(&self, kind: SiteKind, lit: bool) -> Handle<Image> {
        let list = if lit { &self.site_lit } else { &self.site_dim };
        list.iter().find(|(k, _)| *k == kind).map(|(_, h)| h.clone()).unwrap()
    }
}

#[derive(Component)]
pub struct WorldRoot;
#[derive(Component)]
pub struct ChartImage;
#[derive(Component)]
pub struct SiteMarker(pub usize);
#[derive(Component)]
pub struct GateMarker(pub Gate);
#[derive(Component)]
pub struct ShipMarker(pub u32);
#[derive(Component)]
pub struct ChartLayer;
#[derive(Component)]
pub struct SidePanel;
#[derive(Component)]
pub struct FleetStrip;
#[derive(Component)]
pub struct ShipCard(pub u32);
#[derive(Component)]
pub struct BuyShipKey;
#[derive(Component)]
pub struct SailKey;
#[derive(Component)]
pub struct OpenGateKey(pub Gate);
#[derive(Component)]
pub struct VoyageBar(pub u32);
#[derive(Component)]
pub struct HullPip(pub u32, pub u8);
#[derive(Component)]
pub struct CardStatus(pub u32);
#[derive(Component)]
pub struct BuyShipLabel;
/// Row of site icons a ship has sighted (this voyage, or its last one).
#[derive(Component)]
pub struct CardFinds(pub u32);

/// Ship markers are drawn bigger than site icons so they read at a glance.
const SHIP_SCALE: f32 = 3.0;

fn abs(left: f32, top: f32, w: f32, h: f32) -> Style {
    Style {
        position_type: PositionType::Absolute,
        left: Val::Px(left),
        top: Val::Px(top),
        width: Val::Px(w),
        height: Val::Px(h),
        ..default()
    }
}

fn icon_size(images: &Assets<Image>, h: &Handle<Image>) -> Vec2 {
    images.get(h).map(|i| i.size_f32()).unwrap_or(Vec2::splat(7.0)) * SCALE
}

/// Places an icon centred on a chart cell.
fn at_cell(c: IVec2, size: Vec2) -> Style {
    abs(c.x as f32 * SCALE + SCALE / 2.0 - size.x / 2.0, c.y as f32 * SCALE + SCALE / 2.0 - size.y / 2.0, size.x, size.y)
}

pub fn spawn_world_map(mut commands: Commands, ui: Res<UiAssets>, mut images: ResMut<Assets<Image>>, world: Res<WorldState>) {
    use crate::systems::setup::{GAP, LEFT_W, OUTER_PAD};
    let kinds = [SiteKind::FishGround, SiteKind::Deposit, SiteKind::Wreck, SiteKind::Port, SiteKind::ShrimpWorks, SiteKind::ZaraRift, SiteKind::Agartha];
    let art = ChartArt {
        chart: images.add(chart::render_chart(&world, None)),
        site_lit: kinds.iter().map(|&k| (k, images.add(chart::site_icon(k, true)))).collect(),
        site_dim: kinds.iter().map(|&k| (k, images.add(chart::site_icon(k, false)))).collect(),
        ship: images.add(chart::ship_marker()),
        ship_card: images.add(chart::ship_card()),
        gate_open: images.add(chart::gate_icon(true)),
        gate_shut: images.add(chart::gate_icon(false)),
    };
    let hq_img = images.add(chart::hq_icon());
    let left = OUTER_PAD + LEFT_W + GAP;
    let top = TABS_TOP + TABS_H + 8.0;
    commands
        .spawn((
            NodeBundle {
                style: Style {
                    position_type: PositionType::Absolute,
                    left: Val::Px(left),
                    top: Val::Px(top),
                    width: Val::Px(1400.0 - OUTER_PAD - left),
                    // Ends where the board does, so the newswire below stays in view.
                    height: Val::Px(crate::systems::camera::board_viewport_rect().max.y - top),
                    padding: UiRect::all(Val::Px(10.0)),
                    row_gap: Val::Px(8.0),
                    flex_direction: FlexDirection::Column,
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                background_color: C_CASE.into(),
                border_color: C_DEEP.into(),
                visibility: Visibility::Hidden,
                z_index: ZIndex::Global(30),
                ..default()
            },
            WorldRoot,
            BlocksPointer,
            Interaction::default(),
        ))
        .with_children(|root| {
            bevel(root, 3.0, true);
            screws(root);
            root.spawn(NodeBundle { style: Style { column_gap: Val::Px(10.0), flex_grow: 1.0, ..default() }, ..default() }).with_children(|row| {
                // The chart, in a screen well (centred if the well is taller).
                row.spawn(NodeBundle {
                    style: Style { width: Val::Px(MAP_W + 4.0), border: UiRect::all(Val::Px(2.0)), overflow: Overflow::clip(), align_items: AlignItems::Center, ..default() },
                    background_color: C_SCREEN.into(),
                    border_color: C_LO.into(),
                    ..default()
                })
                .with_children(|well| {
                    well.spawn(NodeBundle { style: Style { width: Val::Px(MAP_W), height: Val::Px(MAP_H), ..default() }, ..default() }).with_children(|well| {
                    well.spawn((
                        ImageBundle { image: UiImage::new(art.chart.clone()), style: abs(0.0, 0.0, MAP_W, MAP_H), ..default() },
                        ChartImage,
                        RelativeCursorPosition::default(),
                    ));
                    well.spawn((NodeBundle { style: abs(0.0, 0.0, MAP_W, MAP_H), ..default() }, ChartLayer)).with_children(|layer| {
                        for (i, s) in SITES.iter().enumerate() {
                            let h = art.site(s.kind, false);
                            let size = icon_size(&images, &h);
                            layer.spawn((
                                ImageBundle { image: UiImage::new(h), style: at_cell(site_cell(i), size), visibility: Visibility::Hidden, ..default() },
                                SiteMarker(i),
                            ));
                        }
                        let size = icon_size(&images, &hq_img);
                        layer.spawn(ImageBundle { image: UiImage::new(hq_img.clone()), style: at_cell(hq() + IVec2::new(4, -2), size), ..default() });
                        for g in Gate::ALL {
                            let (lat, lon) = g.anchor();
                            let size = icon_size(&images, &art.gate_shut) + Vec2::splat(4.0);
                            layer
                                .spawn((
                                    ButtonBundle { style: at_cell(world::to_cell(lat, lon), size), background_color: Color::NONE.into(), ..default() },
                                    GateMarker(g),
                                ))
                                .with_children(|b| {
                                    b.spawn(ImageBundle { image: UiImage::new(art.gate_shut.clone()), style: Style { width: Val::Px(size.x - 4.0), height: Val::Px(size.y - 4.0), margin: UiRect::all(Val::Px(2.0)), ..default() }, ..default() });
                                });
                        }
                    });
                    });
                });
                // Side screen: plan odds, a site, or a gate.
                row.spawn((
                    screen(Style { width: Val::Px(SIDE_W), flex_direction: FlexDirection::Column, align_items: AlignItems::Center, padding: UiRect::all(Val::Px(6.0)), row_gap: Val::Px(8.0), ..default() }),
                    SidePanel,
                ));
            });
            // Fleet strip.
            root.spawn((
                NodeBundle { style: Style { height: Val::Px(STRIP_H), flex_shrink: 0.0, column_gap: Val::Px(8.0), align_items: AlignItems::Stretch, ..default() }, ..default() },
                FleetStrip,
            ));
            let _ = &ui;
        });
    commands.insert_resource(art);
}

/// Shows the world on its tab, hiding the coast side panel.
pub fn world_visibility(
    active: Res<ActiveTab>,
    mut root: Query<&mut Visibility, With<WorldRoot>>,
    mut side: Query<&mut Visibility, (With<crate::systems::setup::CoastSidePanel>, Without<WorldRoot>)>,
) {
    if !active.is_changed() {
        return;
    }
    let open = active.0 == Tab::World;
    for mut v in root.iter_mut() {
        *v = if open { Visibility::Visible } else { Visibility::Hidden };
    }
    if open {
        for mut v in side.iter_mut() {
            *v = Visibility::Hidden;
        }
    } else if active.0 == Tab::Coast {
        for mut v in side.iter_mut() {
            *v = Visibility::Inherited;
        }
    }
}

/// The cell under the cursor, if it's over the chart.
fn hovered_cell(chart_q: &Query<&RelativeCursorPosition, With<ChartImage>>) -> Option<IVec2> {
    let rel = chart_q.get_single().ok()?;
    if !rel.mouse_over() {
        return None;
    }
    let n = rel.normalized?;
    Some(IVec2::new((n.x * WW as f32).floor() as i32, (n.y * WH as f32).floor() as i32))
}

/// Ship cards, chart clicks, SAIL, gates and buying ships.
#[allow(clippy::too_many_arguments)]
pub fn world_map_input(
    active: Res<ActiveTab>,
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    chart_q: Query<&RelativeCursorPosition, With<ChartImage>>,
    cards: Query<(&Interaction, &ShipCard), Changed<Interaction>>,
    buy: Query<&Interaction, (Changed<Interaction>, With<BuyShipKey>)>,
    sail: Query<&Interaction, (Changed<Interaction>, With<SailKey>)>,
    gates: Query<(&Interaction, &GateMarker), Changed<Interaction>>,
    open_keys: Query<(&Interaction, &OpenGateKey), Changed<Interaction>>,
    mut ui: ResMut<WorldUi>,
    mut world: ResMut<WorldState>,
    mut game_state: ResMut<GameState>,
    mut world_seed: ResMut<WorldSeed>,
    mut news: EventWriter<crate::events::NewswireEvent>,
) {
    if active.0 != Tab::World {
        return;
    }
    let ui = ui.as_mut();
    // Hover: nearest site that shows on the chart.
    let cell = hovered_cell(&chart_q);
    ui.hover_site = cell.and_then(|c| {
        (0..SITES.len())
            .filter(|&i| world.site_view(i) != SiteView::Hidden)
            .map(|i| (i, world::wrap_dist(site_cell(i), c)))
            .filter(|&(_, d)| d <= 3.5)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(i, _)| i)
    });

    for (i, card) in cards.iter() {
        if *i == Interaction::Pressed {
            ui.selected = if ui.selected == Some(card.0) { None } else { Some(card.0) };
            ui.target = None;
            ui.plan = None;
            ui.gate = None;
        }
    }
    for i in buy.iter() {
        if *i == Interaction::Pressed {
            let before = world.ships.len();
            if world.buy_ship(&mut game_state.gold) {
                let s = &world.ships[before];
                ui.selected = Some(s.id);
                news.send(crate::events::NewswireEvent { text: format!("New survey schooner: the {}", s.name), color: palette::GOOD });
            }
        }
    }
    for (i, g) in gates.iter() {
        if *i == Interaction::Pressed {
            ui.gate = Some(g.0);
            ui.plan = None;
            ui.target = None;
        }
    }
    for (i, key) in open_keys.iter() {
        if *i == Interaction::Pressed && world.open_gate(key.0, &mut game_state.gold) {
            news.send(crate::events::NewswireEvent { text: format!("{} OPEN: the fleet can leave the Caspian", key.0.name()), color: palette::GOOD });
            ui.gate = None;
        }
    }
    let docked_selected = ui.selected.and_then(|id| world.ships.iter().position(|s| s.id == id && !s.at_sea()));
    // Left click on open chart (not a gate): plan a survey for the picked ship.
    if mouse.just_pressed(MouseButton::Left) && gates.iter().all(|(i, _)| *i != Interaction::Pressed) {
        if let (Some(c), Some(_)) = (cell, docked_selected) {
            ui.gate = None;
            ui.target = Some(c);
            ui.plan = world.plan(c);
        } else if let (Some(_), None) = (cell, docked_selected) {
            // No docked ship picked: pick the first one in port.
            if let Some(s) = world.ships.iter().find(|s| !s.at_sea()) {
                ui.selected = Some(s.id);
                ui.target = cell;
                ui.plan = cell.and_then(|c| world.plan(c));
            }
        }
    }
    if mouse.just_pressed(MouseButton::Right) || keys.just_pressed(KeyCode::Escape) {
        ui.target = None;
        ui.plan = None;
        ui.gate = None;
    }
    let pressed_sail = sail.iter().any(|i| *i == Interaction::Pressed) || keys.just_pressed(KeyCode::Enter);
    if pressed_sail {
        let ship = ui.selected.and_then(|id| world.ships.iter().position(|s| s.id == id && !s.at_sea()));
        if let (Some(ship), Some(plan)) = (ship, ui.plan.clone()) {
            let seed = world::voyage_seed(&mut world_seed);
            if world.launch(ship, &plan, seed) {
                let name = world.ships[ship].name.clone();
                news.send(crate::events::NewswireEvent { text: format!("The {name} sails to survey"), color: palette::color(AZ_AMBER) });
                ui.plan = None;
                ui.target = None;
                ui.selected = world.ships.iter().find(|s| !s.at_sea()).map(|s| s.id);
            }
        }
    }
}

/// Redraws the chart picture when the world or the planned route changes.
pub fn redraw_chart(
    time: Res<Time>,
    active: Res<ActiveTab>,
    world: Res<WorldState>,
    art: Option<Res<ChartArt>>,
    mut ui: ResMut<WorldUi>,
    mut images: ResMut<Assets<Image>>,
) {
    let Some(art) = art else { return };
    if active.0 != Tab::World {
        return;
    }
    ui.redraw_in -= time.delta_seconds();
    let plan_key = ui.plan.as_ref().map(|p| (*p.path.last().unwrap_or(&IVec2::ZERO), p.path.len()));
    let plan_changed = plan_key != ui.drawn_plan;
    if (world.dirty == ui.drawn || ui.redraw_in > 0.0) && !plan_changed {
        return;
    }
    let preview = ui.plan.as_ref().map(|p| (&p.path[..=p.turn], p.in_range));
    images.insert(&art.chart, chart::render_chart(&world, preview));
    ui.drawn = world.dirty;
    ui.drawn_plan = plan_key;
    ui.redraw_in = 0.25;
}

/// Site icons lit or dim, gate locks, and ship markers along their routes.
#[allow(clippy::too_many_arguments)]
pub fn sync_chart_markers(
    mut commands: Commands,
    active: Res<ActiveTab>,
    world: Res<WorldState>,
    art: Option<Res<ChartArt>>,
    images: Res<Assets<Image>>,
    mut sites: Query<(&SiteMarker, &mut UiImage, &mut Visibility), Without<GateMarker>>,
    gates: Query<(&GateMarker, &Children)>,
    mut gate_imgs: Query<&mut UiImage, (Without<SiteMarker>, Without<ShipMarker>)>,
    mut ships: Query<(Entity, &ShipMarker, &mut Style)>,
    layer: Query<Entity, With<ChartLayer>>,
) {
    let Some(art) = art else { return };
    if active.0 != Tab::World {
        return;
    }
    if world.is_changed() {
        for (m, mut img, mut vis) in sites.iter_mut() {
            let view = world.site_view(m.0);
            let want = art.site(SITES[m.0].kind, view == SiteView::Sighted);
            if img.texture != want {
                img.texture = want;
            }
            let v = if view == SiteView::Hidden { Visibility::Hidden } else { Visibility::Inherited };
            if *vis != v {
                *vis = v;
            }
        }
        for (g, children) in gates.iter() {
            let want = if world.gate_open(g.0) { art.gate_open.clone() } else { art.gate_shut.clone() };
            for &c in children.iter() {
                if let Ok(mut img) = gate_imgs.get_mut(c) {
                    if img.texture != want {
                        img.texture = want.clone();
                    }
                }
            }
        }
    }
    // Ship markers: one per ship at sea.
    let size = icon_size(&images, &art.ship) / SCALE * SHIP_SCALE;
    let mut seen = Vec::new();
    for (e, m, mut style) in ships.iter_mut() {
        let pos = world.ships.iter().find(|s| s.id == m.0).and_then(|s| s.voyage.as_ref()).map(|v| {
            let (x, y) = v.path[v.pos as usize];
            IVec2::new(x as i32, y as i32)
        });
        match pos {
            Some(p) => {
                *style = at_cell(p + IVec2::new(0, -2), size);
                seen.push(m.0);
            }
            None => commands.entity(e).despawn_recursive(),
        }
    }
    let Ok(layer) = layer.get_single() else { return };
    for s in world.ships.iter().filter(|s| s.at_sea() && !seen.contains(&s.id)) {
        let v = s.voyage.as_ref().unwrap();
        let (x, y) = v.path[v.pos as usize];
        let marker = commands
            .spawn((ImageBundle { image: UiImage::new(art.ship.clone()), style: at_cell(IVec2::new(x as i32, y as i32 - 2), size), z_index: ZIndex::Local(5), ..default() }, ShipMarker(s.id)))
            .id();
        commands.entity(layer).add_child(marker);
    }
}

fn mmss(secs: f32) -> String {
    let s = secs.max(0.0).round() as u32;
    format!("{:02}:{:02}", s / 60, s % 60)
}

/// Rebuilds the side screen when what it shows changes: a planned survey's
/// odds and SAIL key, a canal gate's price, or the hovered site.
#[allow(clippy::too_many_arguments)]
pub fn update_side_panel(
    mut commands: Commands,
    active: Res<ActiveTab>,
    ui_state: Res<WorldUi>,
    world: Res<WorldState>,
    game_state: Res<GameState>,
    ui: Res<UiAssets>,
    art: Option<Res<ChartArt>>,
    panel: Query<Entity, With<SidePanel>>,
    mut last: Local<String>,
) {
    let Some(art) = art else { return };
    if active.0 != Tab::World {
        return;
    }
    let Ok(panel) = panel.get_single() else { return };
    let afford = |c: u32| game_state.gold >= c;
    let key = format!(
        "{:?}|{:?}|{:?}|{:?}|{}|{}",
        ui_state.plan.as_ref().map(|p| (p.path.len(), p.in_range, p.turn, p.haul)),
        ui_state.gate.map(|g| (g, world.gate_open(g), g.cost().map(afford))),
        ui_state.hover_site,
        ui_state.selected,
        world.ships.iter().filter(|s| !s.at_sea()).count(),
        ui_state.gate.is_none() && ui_state.plan.is_none() && ui_state.hover_site.is_none(),
    );
    if *last == key {
        return;
    }
    *last = key;
    commands.entity(panel).despawn_descendants();
    commands.entity(panel).with_children(|p| {
        if let Some(g) = ui_state.gate {
            p.spawn(text(g.name(), &ui.display, 8.0, C_CREAM));
            p.spawn(ImageBundle { image: UiImage::new(if world.gate_open(g) { art.gate_open.clone() } else { art.gate_shut.clone() }), style: Style { width: Val::Px(40.0), height: Val::Px(56.0), ..default() }, ..default() });
            match (world.gate_open(g), g.cost()) {
                (true, _) => {
                    p.spawn(text("OPEN", &ui.lcd, 22.0, C_PHOS));
                }
                (false, None) => {
                    p.spawn(text("SOON", &ui.lcd, 22.0, Color::srgb(0.45, 0.5, 0.48)));
                }
                (false, Some(cost)) => {
                    p.spawn((keycap(Style { width: Val::Percent(100.0), height: Val::Px(44.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }), OpenGateKey(g)))
                        .with_children(|k| {
                            bevel(k, 2.0, true);
                            k.spawn(text(crate::systems::upgrades::short_gold(cost), &ui.lcd, 24.0, if afford(cost) { C_AMBER } else { C_RED }));
                        });
                }
            }
            return;
        }
        if let Some(plan) = &ui_state.plan {
            // Odds bar: home clean, home damaged, lost.
            let ship = ui_state.selected.and_then(|id| world.ships.iter().find(|s| s.id == id));
            let damage = ship.map(|s| s.damage).unwrap_or(0);
            let odds = world::Odds::of(&plan.path, damage);
            if let Some(s) = ship {
                p.spawn(text(s.name.clone(), &ui.display, 8.0, C_CREAM));
            }
            p.spawn(ImageBundle { image: UiImage::new(art.ship_card.clone()), style: Style { width: Val::Px(80.0), height: Val::Px(56.0), ..default() }, ..default() });
            p.spawn(NodeBundle { style: Style { width: Val::Percent(100.0), height: Val::Px(14.0), border: UiRect::all(Val::Px(1.0)), ..default() }, border_color: C_LO.into(), ..default() })
                .with_children(|bar| {
                    for (share, color) in [(odds.clean, C_PHOS), (odds.damaged, C_AMBER), (odds.lost, C_RED)] {
                        if share > 0.004 {
                            bar.spawn(NodeBundle { style: Style { width: Val::Percent(share * 100.0), height: Val::Percent(100.0), ..default() }, background_color: color.into(), ..default() });
                        }
                    }
                });
            if let Some(g) = plan.fishing {
                // A fishing trip: the ground and the haul it brings home.
                p.spawn(ImageBundle { image: UiImage::new(art.site(SITES[g].kind, true)), style: Style { width: Val::Px(28.0), height: Val::Px(24.0), ..default() }, ..default() });
                p.spawn(text(format!("+{}g", plan.haul), &ui.lcd, 22.0, C_PHOS));
            }
            p.spawn(text(format!("{:.0}% LOST", odds.lost * 100.0), &ui.lcd, 18.0, if odds.lost > 0.2 { C_RED } else { Color::srgb(0.62, 0.70, 0.67) }));
            p.spawn(text(mmss(plan.seconds(world.speed())), &ui.lcd, 26.0, C_AMBER));
            // Fuel: the loop against the ship's range.
            let fuel = plan.path.len() as f32 / SHIP_RANGE as f32;
            p.spawn(NodeBundle { style: Style { width: Val::Percent(100.0), height: Val::Px(8.0), ..default() }, background_color: palette::color(AZ_AMBER_GHOST).into(), ..default() })
                .with_children(|b| {
                    b.spawn(NodeBundle { style: Style { width: Val::Percent((fuel * 100.0).min(100.0)), height: Val::Percent(100.0), ..default() }, background_color: if plan.in_range { C_AMBER.into() } else { C_RED.into() }, ..default() });
                });
            if plan.in_range && damage < HULL {
                p.spawn((keycap(Style { width: Val::Percent(100.0), height: Val::Px(44.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }), SailKey))
                    .with_children(|k| {
                        bevel(k, 2.0, true);
                        k.spawn(text("SAIL", &ui.display, 12.0, C_CREAM));
                    });
            } else {
                p.spawn(text("OUT OF RANGE", &ui.display, 8.0, C_RED));
            }
            return;
        }
        if let Some(i) = ui_state.hover_site {
            let s = &SITES[i];
            let lit = world.site_view(i) == SiteView::Sighted;
            p.spawn(ImageBundle { image: UiImage::new(art.site(s.kind, lit)), style: Style { width: Val::Px(56.0), height: Val::Px(48.0), ..default() }, ..default() });
            p.spawn(text(if lit { s.name } else { "?" }, &ui.body, 12.0, C_CREAM));
            if lit && s.kind.bounty() > 0 {
                p.spawn(text(format!("+{}g", s.kind.bounty()), &ui.lcd, 20.0, C_AMBER));
            }
            return;
        }
        // Idle: what a click would do.
        let docked = world.ships.iter().filter(|s| !s.at_sea()).count();
        p.spawn(ImageBundle { image: UiImage::new(art.ship_card.clone()), style: Style { width: Val::Px(80.0), height: Val::Px(56.0), ..default() }, ..default() });
        p.spawn(text(format!("{docked} IN PORT"), &ui.lcd, 20.0, if docked > 0 { C_PHOS } else { Color::srgb(0.45, 0.5, 0.48) }));
        let charted = world.revealed.iter().filter(|&&b| b).count() as f32 / (WW * WH) as f32;
        p.spawn(text(format!("{:.1}%", charted * 100.0), &ui.lcd, 26.0, C_AMBER));
        p.spawn(text("CHARTED", &ui.display, 8.0, Color::srgb(0.62, 0.70, 0.67)));
    });
}

/// Rebuilds the fleet strip when ships are bought or lost; bars update live.
#[allow(clippy::too_many_arguments)]
pub fn update_fleet_strip(
    mut commands: Commands,
    active: Res<ActiveTab>,
    world: Res<WorldState>,
    ui_state: Res<WorldUi>,
    game_state: Res<GameState>,
    ui: Res<UiAssets>,
    art: Option<Res<ChartArt>>,
    strip: Query<Entity, With<FleetStrip>>,
    mut cards: Query<(&ShipCard, &mut BorderColor)>,
    mut bars: Query<(&VoyageBar, &mut Style, &mut BackgroundColor)>,
    mut pips: Query<(&HullPip, &mut BackgroundColor), Without<VoyageBar>>,
    mut status: Query<(&CardStatus, &mut Text), Without<BuyShipLabel>>,
    mut buy_label: Query<&mut Text, With<BuyShipLabel>>,
    finds: Query<(Entity, &CardFinds, Option<&Children>)>,
    images: Res<Assets<Image>>,
    mut last: Local<Vec<u32>>,
) {
    let Some(art) = art else { return };
    if active.0 != Tab::World {
        return;
    }
    let Ok(strip) = strip.get_single() else { return };
    let ids: Vec<u32> = world.ships.iter().map(|s| s.id).collect();
    let cost = world.next_ship_cost();
    if *last != ids || (cost.is_some() && buy_label.is_empty()) || (cost.is_none() && !buy_label.is_empty()) {
        *last = ids;
        commands.entity(strip).despawn_descendants();
        commands.entity(strip).with_children(|row| {
            for s in &world.ships {
                row.spawn((
                    ButtonBundle {
                        style: Style { width: Val::Px(CARD_W), border: UiRect::all(Val::Px(3.0)), ..default() },
                        background_color: C_CASE.into(),
                        border_color: C_DEEP.into(),
                        ..default()
                    },
                    ShipCard(s.id),
                ))
                .with_children(|card| {
                    // Cream cartridge with the ship.
                    card.spawn(NodeBundle {
                        style: Style { width: Val::Px(52.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() },
                        background_color: C_CREAM.into(),
                        ..default()
                    })
                    .with_children(|c| {
                        c.spawn(ImageBundle { image: UiImage::new(art.ship_card.clone()), style: Style { width: Val::Px(40.0), height: Val::Px(28.0), ..default() }, ..default() });
                    });
                    card.spawn(screen(Style { flex_grow: 1.0, flex_direction: FlexDirection::Column, justify_content: JustifyContent::SpaceBetween, padding: UiRect::all(Val::Px(4.0)), ..default() }))
                        .with_children(|sc| {
                            sc.spawn(NodeBundle { style: Style { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, ..default() }, ..default() })
                                .with_children(|top| {
                                    top.spawn(text(s.name.clone(), &ui.display, 8.0, C_CREAM));
                                    top.spawn(NodeBundle { style: Style { column_gap: Val::Px(2.0), ..default() }, ..default() }).with_children(|h| {
                                        for k in 0..HULL {
                                            h.spawn((NodeBundle { style: Style { width: Val::Px(7.0), height: Val::Px(7.0), ..default() }, background_color: C_PHOS.into(), ..default() }, HullPip(s.id, k)));
                                        }
                                    });
                                });
                            sc.spawn(NodeBundle { style: Style { height: Val::Px(6.0), ..default() }, background_color: palette::color(AZ_AMBER_GHOST).into(), ..default() })
                                .with_children(|b| {
                                    b.spawn((NodeBundle { style: Style { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, background_color: C_AMBER.into(), ..default() }, VoyageBar(s.id)));
                                });
                            sc.spawn(NodeBundle { style: Style { justify_content: JustifyContent::SpaceBetween, align_items: AlignItems::Center, column_gap: Val::Px(4.0), ..default() }, ..default() })
                                .with_children(|bottom| {
                                    bottom.spawn((text("", &ui.lcd, 18.0, C_PHOS), CardStatus(s.id)));
                                    bottom.spawn((NodeBundle { style: Style { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(2.0), justify_content: JustifyContent::FlexEnd, ..default() }, ..default() }, CardFinds(s.id)));
                                });
                        });
                });
            }
            if let Some(cost) = cost {
                row.spawn((
                    keycap(Style { width: Val::Px(96.0), flex_direction: FlexDirection::Column, justify_content: JustifyContent::Center, align_items: AlignItems::Center, row_gap: Val::Px(2.0), ..default() }),
                    BuyShipKey,
                ))
                .with_children(|k| {
                    bevel(k, 2.0, true);
                    k.spawn(ImageBundle { image: UiImage::new(art.ship_card.clone()).with_color(Color::srgba(1.0, 1.0, 1.0, 0.5)), style: Style { width: Val::Px(40.0), height: Val::Px(28.0), ..default() }, ..default() });
                    k.spawn((text(format!("+{}", crate::systems::upgrades::short_gold(cost)), &ui.lcd, 22.0, C_AMBER), BuyShipLabel));
                });
            }
        });
        return;
    }
    for (card, mut border) in cards.iter_mut() {
        let want: Color = if ui_state.selected == Some(card.0) { palette::color(AZ_BRASS) } else { C_DEEP };
        if border.0 != want {
            border.0 = want;
        }
    }
    for (bar, mut style, mut bg) in bars.iter_mut() {
        let Some(s) = world.ships.iter().find(|s| s.id == bar.0) else { continue };
        let (w, color) = match &s.voyage {
            Some(v) => (v.pos / (v.path.len() - 1).max(1) as f32, if s.damage > 0 { C_RED } else { C_AMBER }),
            None if s.damage > 0 => (s.repair / world::REPAIR_SECS, C_RED),
            None => (1.0, C_PHOS),
        };
        style.width = Val::Percent(w * 100.0);
        bg.0 = color;
    }
    for (pip, mut bg) in pips.iter_mut() {
        let Some(s) = world.ships.iter().find(|s| s.id == pip.0) else { continue };
        bg.0 = if pip.1 < HULL - s.damage.min(HULL) { C_PHOS } else { C_RED };
    }
    for (st, mut t) in status.iter_mut() {
        let Some(s) = world.ships.iter().find(|s| s.id == st.0) else { continue };
        let (value, color) = match &s.voyage {
            Some(v) => (mmss((v.path.len() as f32 - 1.0 - v.pos) / world.speed()), C_AMBER),
            None if s.damage > 0 => ("REPAIR".to_string(), C_RED),
            None => ("PORT".to_string(), C_PHOS),
        };
        if t.sections[0].value != value {
            t.sections[0].value = value;
        }
        t.sections[0].style.color = color;
    }
    for (e, f, children) in finds.iter() {
        let Some(s) = world.ships.iter().find(|s| s.id == f.0) else { continue };
        let list = s.voyage.as_ref().map(|v| &v.found).unwrap_or(&s.last_found);
        if children.map_or(0, |c| c.len()) == list.len().min(6) {
            continue;
        }
        commands.entity(e).despawn_descendants();
        commands.entity(e).with_children(|row| {
            for &i in list.iter().take(6) {
                let h = art.site(SITES[i].kind, true);
                let size = icon_size(&images, &h);
                row.spawn(ImageBundle { image: UiImage::new(h), style: Style { width: Val::Px(size.x), height: Val::Px(size.y), ..default() }, ..default() });
            }
        });
    }
    if let (Some(cost), Ok(mut t)) = (cost, buy_label.get_single_mut()) {
        t.sections[0].style.color = if game_state.gold >= cost { C_AMBER } else { C_RED };
    }
}
