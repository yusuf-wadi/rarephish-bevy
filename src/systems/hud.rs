//! The AzTech console frame: hardware kit pieces (bevels, screws, LCDs,
//! keycaps), the scene tabs, the categorised build bar and the dock crew panel.

use bevy::prelude::*;
use crate::art::palette::{self, *};
use crate::art::UiAssets;
use crate::components::{BlocksPointer, SelectedUncleMarker, TileAction, Uncle, UncleType};
use crate::constants::*;
use crate::events::TileActionEvent;
use crate::resources::{BuildSelection, FishDex, GameState, LandLease, Progress, SelectedBuild, TileMenu};
use crate::systems::gameplay::{dock_of, Docks, Research, SelectedDock, Tech};

pub const C_CASE: Color = palette::color(AZ_CASE);
pub const C_HI: Color = palette::color(AZ_HI);
pub const C_LO: Color = palette::color(AZ_LO);
pub const C_DEEP: Color = palette::color(AZ_DEEP);
pub const C_SCREEN: Color = palette::color(AZ_SCREEN);
pub const C_AMBER: Color = palette::color(AZ_AMBER);
pub const C_PHOS: Color = palette::color(AZ_PHOSPHOR);
pub const C_RED: Color = palette::color(AZ_RED);
pub const C_CREAM: Color = palette::color(AZ_CREAM);
pub const C_INK: Color = palette::color(AZ_INK);
pub const C_MYST: Color = palette::color(AZ_MYST);

// ---------- hardware kit ----------

pub fn text(value: impl Into<String>, font: &Handle<Font>, size: f32, color: Color) -> TextBundle {
    TextBundle::from_section(value, TextStyle { font: font.clone(), font_size: size, color })
}

fn strip(left: Val, top: Val, right: Val, bottom: Val, w: Val, h: Val, color: Color) -> NodeBundle {
    NodeBundle {
        style: Style { position_type: PositionType::Absolute, left, top, right, bottom, width: w, height: h, ..default() },
        background_color: color.into(),
        ..default()
    }
}

/// A 3 px pixel bevel inside a node: light top-left, dark bottom-right. Spawn
/// it first so content draws over it.
pub fn bevel(p: &mut ChildBuilder, px: f32, raised: bool) {
    let (a, b) = if raised { (C_HI, C_LO) } else { (C_LO, C_HI) };
    let t = Val::Px(px);
    let full = Val::Percent(100.0);
    p.spawn(strip(Val::ZERO, Val::ZERO, Val::Auto, Val::Auto, full, t, a));
    p.spawn(strip(Val::ZERO, Val::ZERO, Val::Auto, Val::Auto, t, full, a));
    p.spawn(strip(Val::Auto, Val::Auto, Val::ZERO, Val::ZERO, full, t, b));
    p.spawn(strip(Val::Auto, Val::Auto, Val::ZERO, Val::ZERO, t, full, b));
}

/// Four screw heads in the corners.
pub fn screws(p: &mut ChildBuilder) {
    let s = Val::Px(4.0);
    let i = Val::Px(6.0);
    let screw = palette::color(AZ_SCREW);
    p.spawn(strip(i, i, Val::Auto, Val::Auto, s, s, screw));
    p.spawn(strip(Val::Auto, i, i, Val::Auto, s, s, screw));
    p.spawn(strip(i, Val::Auto, Val::Auto, i, s, s, screw));
    p.spawn(strip(Val::Auto, Val::Auto, i, i, s, s, screw));
}

/// A dark glass screen well.
pub fn screen(style: Style) -> NodeBundle {
    NodeBundle {
        style: Style { border: UiRect::all(Val::Px(2.0)), ..style },
        background_color: C_SCREEN.into(),
        border_color: C_LO.into(),
        ..default()
    }
}

/// A keycap button.
pub fn keycap(style: Style) -> ButtonBundle {
    ButtonBundle {
        style: Style { border: UiRect::all(Val::Px(2.0)), ..style },
        background_color: C_CASE.into(),
        border_color: C_DEEP.into(),
        ..default()
    }
}

// ---------- scene tabs ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Tab {
    #[default]
    Coast,
    World,
    ShrimpWorks,
    Upgrades,
    FishDex,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Coast, Tab::World, Tab::ShrimpWorks, Tab::Upgrades, Tab::FishDex];

    fn label(self) -> &'static str {
        match self {
            Tab::Coast => "COAST",
            Tab::World => "WORLD",
            Tab::ShrimpWorks => "SHRIMP WORKS",
            Tab::Upgrades => "R&D",
            Tab::FishDex => "FISHDEX",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Tab::Coast => "",
            Tab::World => "M",
            Tab::ShrimpWorks => "",
            Tab::Upgrades => "U",
            Tab::FishDex => "X",
        }
    }

    /// Scenes that arrive in a later update say so.
    fn locked(self) -> Option<&'static str> {
        match self {
            Tab::ShrimpWorks => Some("SOON"),
            _ => None,
        }
    }
}

/// Which full scene is up: the coast, or the R&D board over it.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveTab(pub Tab);

#[derive(Component)]
pub struct TabButton(pub Tab);

/// Board region in window pixels (matches camera::board_viewport_rect).
pub const TABS_TOP: f32 = 102.0;
pub const TABS_H: f32 = 32.0;

pub fn spawn_tabs(commands: &mut Commands, ui: &UiAssets) {
    use crate::systems::setup::{GAP, LEFT_W, OUTER_PAD, RIGHT_W};
    let left = OUTER_PAD + LEFT_W + GAP;
    let width = 1400.0 - OUTER_PAD - RIGHT_W - GAP - left;
    commands
        .spawn((
            NodeBundle {
                style: Style {
                    position_type: PositionType::Absolute,
                    left: Val::Px(left),
                    top: Val::Px(TABS_TOP),
                    width: Val::Px(width),
                    height: Val::Px(TABS_H),
                    column_gap: Val::Px(6.0),
                    ..default()
                },
                ..default()
            },
            BlocksPointer,
        ))
        .with_children(|row| {
            for tab in Tab::ALL {
                row.spawn((keycap(Style { flex_grow: 1.0, height: Val::Percent(100.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, column_gap: Val::Px(6.0), ..default() }), TabButton(tab)))
                    .with_children(|k| {
                        bevel(k, 2.0, true);
                        k.spawn(text(tab.label(), &ui.display, 12.0, C_CREAM));
                        let note = tab.locked().map(str::to_string).unwrap_or_else(|| tab.key().to_string());
                        if !note.is_empty() {
                            k.spawn(text(note, &ui.lcd, 16.0, if tab.locked().is_some() { C_RED } else { C_AMBER }));
                        }
                    });
            }
        });
}

/// Tab presses and the U key; the lit keycap follows the scene.
pub fn tab_buttons(
    buttons: Query<(&Interaction, &TabButton), Changed<Interaction>>,
    keys: Res<ButtonInput<KeyCode>>,
    mut active: ResMut<ActiveTab>,
    mut dex: ResMut<FishDex>,
    menu: Res<TileMenu>,
    world_ui: Res<crate::systems::world_map::WorldUi>,
) {
    for (interaction, tab) in buttons.iter() {
        if *interaction != Interaction::Pressed {
            continue;
        }
        match tab.0 {
            Tab::Coast => active.0 = Tab::Coast,
            Tab::Upgrades => active.0 = if active.0 == Tab::Upgrades { Tab::Coast } else { Tab::Upgrades },
            Tab::World => active.0 = if active.0 == Tab::World { Tab::Coast } else { Tab::World },
            Tab::FishDex => dex.open = !dex.open,
            Tab::ShrimpWorks => {}
        }
    }
    if keys.just_pressed(KeyCode::KeyU) {
        active.0 = if active.0 == Tab::Upgrades { Tab::Coast } else { Tab::Upgrades };
    }
    if keys.just_pressed(KeyCode::KeyM) {
        active.0 = if active.0 == Tab::World { Tab::Coast } else { Tab::World };
    }
    // Esc leaves a full scene; on the world map it first drops a planned route.
    if keys.just_pressed(KeyCode::Escape) && matches!(active.0, Tab::Upgrades | Tab::World) && menu.tile.is_none() && !world_ui.has_plan() {
        active.0 = Tab::Coast;
    }
}

pub fn tab_visuals(
    active: Res<ActiveTab>,
    dex: Res<FishDex>,
    mut tabs: Query<(&TabButton, &Interaction, &mut BackgroundColor)>,
) {
    for (tab, interaction, mut bg) in tabs.iter_mut() {
        let lit = tab.0 == active.0 || (tab.0 == Tab::FishDex && dex.open);
        *bg = if tab.0.locked().is_some() {
            C_LO.into()
        } else if lit {
            palette::color(AZ_BRASS).into()
        } else if *interaction == Interaction::Hovered {
            C_HI.into()
        } else {
            C_CASE.into()
        };
    }
}

// ---------- categorised build bar ----------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Category {
    #[default]
    Crew,
    Docks,
    Village,
    Defense,
    AzTech,
}

impl Category {
    pub const ALL: [Category; 5] = [Category::Crew, Category::Docks, Category::Village, Category::Defense, Category::AzTech];

    fn label(self) -> &'static str {
        match self {
            Category::Crew => "CREW",
            Category::Docks => "DOCKS",
            Category::Village => "VILLAGE",
            Category::Defense => "DEFENSE",
            Category::AzTech => "AZTECH",
        }
    }

    fn items(self) -> Vec<BuildItem> {
        match self {
            Category::Crew => UncleType::ALL.iter().map(|&u| BuildItem::Hire(u)).collect(),
            Category::Docks => vec![BuildItem::Dock, BuildItem::Lease],
            Category::Village => vec![BuildItem::Pond, BuildItem::Road, BuildItem::Stable, BuildItem::DronePad],
            Category::Defense => vec![BuildItem::GuardPost],
            Category::AzTech => vec![BuildItem::Kerimov, BuildItem::Launcher],
        }
    }
}

#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct BuildCategory(pub Category);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildItem {
    Hire(UncleType),
    Dock,
    Lease,
    Pond,
    Road,
    Stable,
    DronePad,
    Kerimov,
    Launcher,
    GuardPost,
}

impl BuildItem {
    fn selection(self) -> Option<BuildSelection> {
        Some(match self {
            BuildItem::Hire(u) => BuildSelection::Uncle(u),
            BuildItem::Dock => BuildSelection::Dock,
            BuildItem::Lease => return None,
            BuildItem::Pond => BuildSelection::ShrimpPond,
            BuildItem::Road => BuildSelection::Road,
            BuildItem::Stable => BuildSelection::Stable,
            BuildItem::DronePad => BuildSelection::DronePad,
            BuildItem::Kerimov => BuildSelection::KerimovHq,
            BuildItem::Launcher => BuildSelection::Launcher,
            BuildItem::GuardPost => BuildSelection::GuardPost,
        })
    }

    /// The R&D chip that unlocks it.
    pub fn tech(self) -> Option<Tech> {
        match self {
            BuildItem::Hire(_) => Some(Tech::FootUncle),
            BuildItem::Pond => Some(Tech::Pond),
            BuildItem::Road => Some(Tech::Roads),
            BuildItem::Stable => Some(Tech::Horse),
            BuildItem::DronePad => Some(Tech::Drone),
            BuildItem::Kerimov => Some(Tech::Kerimov),
            BuildItem::Launcher => Some(Tech::Khyrsos),
            _ => None,
        }
    }

    fn name(self) -> &'static str {
        match self {
            BuildItem::Hire(u) => match u {
                UncleType::Mongolian => "MONGOLIAN",
                UncleType::Somali => "SOMALI",
                UncleType::Japanese => "JAPANESE",
                UncleType::Bulgarian => "BULGARIAN",
            },
            BuildItem::Dock => "NEW DOCK",
            BuildItem::Lease => "LEASE COAST",
            BuildItem::Pond => "SHRIMP POND",
            BuildItem::Road => "ROAD",
            BuildItem::Stable => "5G STABLE",
            BuildItem::DronePad => "DRONE PAD",
            BuildItem::Kerimov => "KERIMOV HQ",
            BuildItem::Launcher => "KHYRSOS",
            BuildItem::GuardPost => "GUARD POST",
        }
    }

    fn cost(self, docks: &Docks, lease: &LandLease, gs: &GameState) -> Option<u32> {
        Some(match self {
            BuildItem::Hire(u) => gs.hire_cost(u),
            BuildItem::Dock => docks.next_cost(),
            BuildItem::Lease => return lease.next_cost(),
            BuildItem::Pond => gs.pond_cost(),
            BuildItem::Road => ROAD_COST,
            BuildItem::Stable => HORSE_STABLE_COST,
            BuildItem::DronePad => DRONE_PAD_COST,
            BuildItem::Kerimov => KERIMOV_COST,
            BuildItem::Launcher => KHYRSOS_COST,
            BuildItem::GuardPost => GUARD_POST_COST,
        })
    }

    fn icon(self, ui: &UiAssets) -> Handle<Image> {
        match self {
            BuildItem::Hire(u) => ui.uncle(u),
            BuildItem::Dock => ui.pier_icon.clone(),
            BuildItem::Lease => ui.lease_icon.clone(),
            BuildItem::GuardPost => ui.guard_icon.clone(),
            other => ui.tech[&other.tech().unwrap()].clone(),
        }
    }
}

#[derive(Component)]
pub struct CategoryButton(pub Category);

#[derive(Component)]
pub struct BuildChip(pub BuildItem);

#[derive(Component)]
pub struct ChipPrice;

#[derive(Component)]
pub struct BuildChipGrid;

pub fn spawn_build_bar(side: &mut ChildBuilder, ui: &UiAssets) {
    side.spawn(text("BUILD", &ui.display, 14.0, C_CREAM));
    side.spawn(NodeBundle { style: Style { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(4.0), row_gap: Val::Px(4.0), ..default() }, ..default() })
        .with_children(|row| {
            for cat in Category::ALL {
                row.spawn((keycap(Style { padding: UiRect::axes(Val::Px(7.0), Val::Px(5.0)), ..default() }), CategoryButton(cat)))
                    .with_children(|k| {
                        bevel(k, 2.0, true);
                        k.spawn(text(cat.label(), &ui.display, 10.0, C_CREAM));
                    });
            }
        });
    side.spawn((
        screen(Style { flex_wrap: FlexWrap::Wrap, column_gap: Val::Px(6.0), row_gap: Val::Px(6.0), padding: UiRect::all(Val::Px(6.0)), min_height: Val::Px(176.0), align_content: AlignContent::FlexStart, ..default() }),
        BuildChipGrid,
    ));
}

/// Category presses; a new category refills the chip grid.
#[allow(clippy::too_many_arguments)]
pub fn build_bar_system(
    mut commands: Commands,
    ui: Res<UiAssets>,
    cat_buttons: Query<(&Interaction, &CategoryButton), Changed<Interaction>>,
    mut category: ResMut<BuildCategory>,
    grid_q: Query<Entity, With<BuildChipGrid>>,
    progress: Res<Progress>,
    mut built: Local<bool>,
) {
    for (interaction, b) in cat_buttons.iter() {
        if *interaction == Interaction::Pressed {
            category.0 = b.0;
        }
    }
    if *built && !category.is_changed() {
        return;
    }
    let Ok(grid) = grid_q.get_single() else { return };
    *built = true;
    commands.entity(grid).despawn_descendants();
    let items = category.0.items();
    commands.entity(grid).with_children(|g| {
        if category.0 == Category::AzTech && !progress.azertech() {
            g.spawn(text("Opens at stage 4", &ui.lcd, 18.0, C_RED));
        }
        for item in items {
            g.spawn((
                ButtonBundle {
                    style: Style {
                        width: Val::Px(86.0),
                        height: Val::Px(78.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::Center,
                        row_gap: Val::Px(2.0),
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    background_color: C_DEEP.into(),
                    border_color: C_LO.into(),
                    ..default()
                },
                BuildChip(item),
            ))
            .with_children(|chip| {
                chip.spawn(ImageBundle {
                    image: UiImage::new(item.icon(&ui)),
                    style: Style { width: Val::Px(36.0), height: Val::Px(36.0), ..default() },
                    ..default()
                });
                chip.spawn(text(item.name(), &ui.display, 8.0, C_CREAM));
                chip.spawn((text("", &ui.lcd, 18.0, C_AMBER), ChipPrice));
            });
        }
    });
}

/// Chip presses: arm a build (press again to disarm), lease the next stretch,
/// or open the R&D board when the item isn't researched yet.
#[allow(clippy::too_many_arguments)]
pub fn build_chip_press(
    chips: Query<(&Interaction, &BuildChip), Changed<Interaction>>,
    mut selected: ResMut<SelectedBuild>,
    research: Res<Research>,
    mut active: ResMut<ActiveTab>,
    mut upgrade_focus: ResMut<crate::systems::upgrades::UpgradeFocus>,
    keys: Res<ButtonInput<KeyCode>>,
    menu: Res<TileMenu>,
    (pointer, lease, mut confirm): (Res<crate::resources::Pointer>, Res<LandLease>, ResMut<crate::systems::confirm::PendingConfirm>),
) {
    for (interaction, chip) in chips.iter() {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if let Some(tech) = chip.0.tech().filter(|&t| !research.has(t)) {
            active.0 = Tab::Upgrades;
            upgrade_focus.0 = Some(tech);
            continue;
        }
        match chip.0.selection() {
            Some(sel) if selected.0 == sel => selected.0 = BuildSelection::None,
            Some(sel) => selected.0 = sel,
            None => {
                if lease.next_cost().is_some() {
                    confirm.ask(TileAction::LeaseRing, UVec2::ZERO, pointer.screen.unwrap_or(Vec2::new(700.0, 450.0)));
                }
            }
        }
    }
    if keys.just_pressed(KeyCode::Escape) && menu.tile.is_none() {
        selected.0 = BuildSelection::None;
    }
}

/// Prices in amber (red when short), a lock when R&D is missing, brass when armed.
#[allow(clippy::too_many_arguments)]
pub fn build_chip_visuals(
    mut chips: Query<(&BuildChip, &Interaction, &Children, &mut BorderColor, &mut BackgroundColor)>,
    mut prices: Query<&mut Text, With<ChipPrice>>,
    selected: Res<SelectedBuild>,
    research: Res<Research>,
    game_state: Res<GameState>,
    docks: Res<Docks>,
    lease: Res<LandLease>,
    progress: Res<Progress>,
    mut cats: Query<(&CategoryButton, &mut BackgroundColor), Without<BuildChip>>,
    category: Res<BuildCategory>,
) {
    for (cat, mut bg) in cats.iter_mut() {
        *bg = if cat.0 == category.0 { palette::color(AZ_BRASS).into() } else { C_CASE.into() };
    }
    for (chip, interaction, children, mut border, mut bg) in chips.iter_mut() {
        let locked = chip.0.tech().is_some_and(|t| !research.has(t))
            || (matches!(chip.0, BuildItem::Kerimov | BuildItem::Launcher) && !progress.azertech());
        let armed = chip.0.selection() == Some(selected.0);
        *border = if armed { C_AMBER.into() } else if *interaction == Interaction::Hovered { C_HI.into() } else { C_LO.into() };
        *bg = if armed { palette::color(AZ_AMBER_GHOST).into() } else { C_DEEP.into() };
        for &c in children.iter() {
            if let Ok(mut t) = prices.get_mut(c) {
                let (value, color) = if locked {
                    ("LOCK R&D".to_string(), C_RED)
                } else {
                    match chip.0.cost(&docks, &lease, &game_state) {
                        Some(cost) if cost < u32::MAX => (format!("{cost}g"), if game_state.gold >= cost { C_AMBER } else { C_RED }),
                        _ => ("MAX".to_string(), C_PHOS),
                    }
                };
                if t.sections[0].value != value {
                    t.sections[0].value = value;
                }
                t.sections[0].style.color = color;
            }
        }
    }
}

// ---------- dock crew panel ----------

#[derive(Component)]
pub struct DockTitleText;

#[derive(Component)]
pub struct CrewSlotButton(pub u8);

#[derive(Component)]
pub struct CrewPortrait;

#[derive(Component)]
pub struct CrewLcd;

#[derive(Component)]
pub struct OrderSellButton;

#[derive(Component)]
pub struct OrderHoldButton;

#[derive(Component)]
pub struct OrderText;

pub fn spawn_dock_panel(side: &mut ChildBuilder, ui: &UiAssets) {
    // Cream nameplate.
    side.spawn(NodeBundle {
        style: Style { padding: UiRect::axes(Val::Px(8.0), Val::Px(3.0)), border: UiRect::all(Val::Px(2.0)), align_self: AlignSelf::FlexStart, ..default() },
        background_color: C_CREAM.into(),
        border_color: C_INK.into(),
        ..default()
    })
    .with_children(|plate| {
        plate.spawn((text("NO DOCK", &ui.display, 13.0, C_INK), DockTitleText));
    });
    // Four personnel cartridges.
    side.spawn(NodeBundle { style: Style { column_gap: Val::Px(6.0), ..default() }, ..default() }).with_children(|row| {
        for slot in 0..CREW_MAX as u8 {
            row.spawn((
                ButtonBundle {
                    style: Style {
                        width: Val::Px(64.0),
                        height: Val::Px(92.0),
                        flex_direction: FlexDirection::Column,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        padding: UiRect::all(Val::Px(4.0)),
                        border: UiRect::all(Val::Px(2.0)),
                        ..default()
                    },
                    background_color: C_CREAM.into(),
                    border_color: C_INK.into(),
                    ..default()
                },
                CrewSlotButton(slot),
            ))
            .with_children(|cart| {
                cart.spawn((
                    ImageBundle {
                        image: UiImage::new(ui.uncle(UncleType::Mongolian)),
                        style: Style { width: Val::Px(40.0), height: Val::Px(48.0), ..default() },
                        ..default()
                    },
                    CrewPortrait,
                ));
                cart.spawn(screen(Style { width: Val::Percent(100.0), justify_content: JustifyContent::Center, ..default() }))
                    .with_children(|lcd| {
                        lcd.spawn((text("+", &ui.lcd, 18.0, C_AMBER), CrewLcd));
                    });
            });
        }
    });
    // Standing orders: flip toggles.
    side.spawn(NodeBundle { style: Style { column_gap: Val::Px(6.0), ..default() }, ..default() }).with_children(|row| {
        for (marker_sell, label) in [(true, "SELL"), (false, "RARES")] {
            let mut b = row.spawn(keycap(Style { flex_grow: 1.0, flex_direction: FlexDirection::Column, padding: UiRect::axes(Val::Px(6.0), Val::Px(4.0)), ..default() }));
            if marker_sell {
                b.insert(OrderSellButton);
            } else {
                b.insert(OrderHoldButton);
            }
            b.with_children(|k| {
                bevel(k, 2.0, true);
                k.spawn(text(label, &ui.display, 9.0, C_CREAM));
                k.spawn((text("-", &ui.lcd, 18.0, C_AMBER), OrderText));
            });
        }
    });
}

/// Keeps the dock panel on the selected dock (or the first built one).
#[allow(clippy::too_many_arguments)]
pub fn update_dock_panel(
    ui: Res<UiAssets>,
    mut selected_dock: ResMut<SelectedDock>,
    docks: Res<Docks>,
    research: Res<Research>,
    uncles_q: Query<(&Uncle, Has<SelectedUncleMarker>)>,
    mut title_q: Query<&mut Text, (With<DockTitleText>, Without<CrewLcd>, Without<OrderText>)>,
    mut slots: Query<(&CrewSlotButton, &Children, &mut BorderColor, &mut BackgroundColor)>,
    mut portraits: Query<(&mut UiImage, &mut Visibility), With<CrewPortrait>>,
    children_q: Query<&Children>,
    mut lcds: Query<&mut Text, (With<CrewLcd>, Without<DockTitleText>, Without<OrderText>)>,
    sell_q: Query<&Children, With<OrderSellButton>>,
    hold_q: Query<&Children, With<OrderHoldButton>>,
    mut order_texts: Query<&mut Text, (With<OrderText>, Without<DockTitleText>, Without<CrewLcd>)>,
) {
    if selected_dock.0.map_or(true, |i| !docks.is_built(i)) {
        selected_dock.0 = docks.built.iter().position(|d| d.is_some());
    }
    let Some(i) = selected_dock.0 else { return };
    if let Ok(mut t) = title_q.get_single_mut() {
        t.sections[0].value = format!("DOCK {}", docks.number(i));
    }
    let crew: Vec<(&Uncle, bool)> = uncles_q.iter().filter(|(u, _)| dock_of(u) == Some(i)).collect();
    for (slot, children, mut border, mut bg) in slots.iter_mut() {
        let member = crew.iter().find(|(u, _)| u.slot == slot.0);
        *border = if member.is_some_and(|m| m.1) { C_AMBER.into() } else { C_INK.into() };
        *bg = if member.is_some() { C_CREAM.into() } else { C_LO.into() };
        for &c in children.iter() {
            if let Ok((mut img, mut vis)) = portraits.get_mut(c) {
                match member {
                    Some((u, _)) => {
                        img.texture = ui.uncle(u.uncle_type);
                        *vis = Visibility::Inherited;
                    }
                    None => *vis = Visibility::Hidden,
                }
            }
            if let Ok(gc) = children_q.get(c) {
                for &g in gc.iter() {
                    if let Ok(mut t) = lcds.get_mut(g) {
                        let v = match member {
                            Some((u, _)) => format!("{}/{}", u.basket.fish.len(), u.basket.capacity),
                            None => "+".into(),
                        };
                        if t.sections[0].value != v {
                            t.sections[0].value = v;
                        }
                    }
                }
            }
        }
    }
    let orders = docks.orders(i);
    let foreman = research.has(Tech::Foreman);
    let sell = if foreman {
        match orders.sell {
            crate::components::AutoDispatch::Off => "HAND",
            crate::components::AutoDispatch::Half => "1/2",
            crate::components::AutoDispatch::Full => "FULL",
            crate::components::AutoDispatch::Thrashing => "THRASH",
        }
    } else {
        "R&D"
    };
    let hold = if !foreman { "R&D" } else if orders.hold_rares { "HOLD" } else { "ANY" };
    let sell_children = sell_q.iter().map(|c| (c, sell));
    let hold_children = hold_q.iter().map(|c| (c, hold));
    for (children, v) in sell_children.chain(hold_children) {
        {
            for &c in children.iter() {
                if let Ok(mut t) = order_texts.get_mut(c) {
                    if t.sections[0].value != v {
                        t.sections[0].value = v.into();
                    }
                    t.sections[0].style.color = if foreman { C_AMBER } else { C_RED };
                }
            }
        }
    }
}

/// Cartridge presses select a crew member or hire into an empty spot (the
/// armed crew chip, else a Mongolian); toggles set the dock's orders.
#[allow(clippy::too_many_arguments)]
pub fn dock_panel_buttons(
    mut commands: Commands,
    slots: Query<(&Interaction, &CrewSlotButton), Changed<Interaction>>,
    sell: Query<&Interaction, (Changed<Interaction>, With<OrderSellButton>)>,
    hold: Query<&Interaction, (Changed<Interaction>, With<OrderHoldButton>)>,
    selected_dock: Res<SelectedDock>,
    mut selected_build: ResMut<SelectedBuild>,
    uncles_q: Query<(Entity, &Uncle)>,
    marked: Query<Entity, With<SelectedUncleMarker>>,
    mut actions: EventWriter<TileActionEvent>,
    research: Res<Research>,
    mut active: ResMut<ActiveTab>,
    mut focus: ResMut<crate::systems::upgrades::UpgradeFocus>,
    (pointer, mut confirm): (Res<crate::resources::Pointer>, ResMut<crate::systems::confirm::PendingConfirm>),
) {
    let Some(i) = selected_dock.0 else { return };
    for (interaction, slot) in slots.iter() {
        if *interaction != Interaction::Pressed {
            continue;
        }
        if let Some((e, _)) = uncles_q.iter().find(|(_, u)| dock_of(u) == Some(i) && u.slot == slot.0) {
            for m in marked.iter() {
                commands.entity(m).remove::<SelectedUncleMarker>();
            }
            commands.entity(e).insert(SelectedUncleMarker);
        } else if !research.has(Tech::FootUncle) {
            // Hiring is an R&D chip: show where to get it.
            active.0 = Tab::Upgrades;
            focus.0 = Some(Tech::FootUncle);
        } else {
            let who = match selected_build.0 {
                BuildSelection::Uncle(u) => u,
                _ => UncleType::Mongolian,
            };
            // An empty cartridge asks before it hires.
            confirm.ask(TileAction::HireAtDock(i, who), UVec2::ZERO, pointer.screen.unwrap_or(Vec2::new(1230.0, 200.0)));
            selected_build.0 = BuildSelection::None;
        }
    }
    let sell_pressed = sell.iter().any(|i| *i == Interaction::Pressed);
    let hold_pressed = hold.iter().any(|i| *i == Interaction::Pressed);
    if (sell_pressed || hold_pressed) && !research.has(Tech::Foreman) {
        active.0 = Tab::Upgrades;
        focus.0 = Some(Tech::Foreman);
        return;
    }
    if sell_pressed {
        actions.send(TileActionEvent { x: 0, y: 0, action: TileAction::CycleDockSell(i) });
    }
    if hold_pressed {
        actions.send(TileActionEvent { x: 0, y: 0, action: TileAction::ToggleHoldRares(i) });
    }
}
