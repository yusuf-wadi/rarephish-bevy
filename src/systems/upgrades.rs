//! The R&D scene: the AzTech tech tree drawn as a circuit board. Eras run left
//! to right, lanes top to bottom; lit traces join what's owned, amber traces
//! lead to what can be bought now, the future stays dim. Hover or click a chip
//! to see it in the details panel; the big key buys it.

use bevy::prelude::*;
use crate::art::palette::{self, *};
use crate::art::UiAssets;
use crate::components::BlocksPointer;
use crate::resources::{GameState, Progress};
use crate::systems::gameplay::{def, leads_to, ChipState, Lane, Research, Tech, ERA_NAMES, ERA_NUMERALS, TECHS};
use crate::systems::hud::*;

/// The chip shown in the details panel.
#[derive(Resource, Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpgradeFocus(pub Option<Tech>);

#[derive(Component)]
pub struct UpgradesRoot;

#[derive(Component)]
pub struct TechChip(pub Tech);

#[derive(Component)]
pub struct ChipIcon;

#[derive(Component)]
pub struct ChipNote;

/// A trace between two chips in a lane.
#[derive(Component)]
pub struct Trace(pub Tech, pub Tech);

#[derive(Component)]
pub struct DetailsPanel;

#[derive(Component)]
pub struct BuyKey(pub Tech);

#[derive(Component)]
pub struct EraYouMarker;

const LABEL_W: f32 = 74.0;
const COL_W: f32 = 82.0;
const HEADER_H: f32 = 46.0;
const LANE_H: f32 = 118.0;
const CHIP: f32 = 66.0;
const PCB: Color = Color::srgb(0.047, 0.094, 0.075);
const PCB_BAND: Color = Color::srgb(0.063, 0.122, 0.098);
const TRACE_DIM: Color = Color::srgb(0.14, 0.24, 0.2);

fn chip_pos(tech: Tech) -> Vec2 {
    let d = def(tech);
    let lane = Lane::ALL.iter().position(|&l| l == d.lane).unwrap();
    Vec2::new(LABEL_W + d.col as f32 * COL_W + (COL_W - CHIP) / 2.0, HEADER_H + lane as f32 * LANE_H + (LANE_H - CHIP) / 2.0)
}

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

pub fn spawn_upgrades(mut commands: Commands, ui: Res<UiAssets>) {
    let ui = ui.into_inner();
    use crate::systems::setup::{GAP, LEFT_W, OUTER_PAD};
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
                    height: Val::Px(900.0 - OUTER_PAD - top),
                    padding: UiRect::all(Val::Px(10.0)),
                    column_gap: Val::Px(10.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                background_color: C_CASE.into(),
                border_color: C_DEEP.into(),
                visibility: Visibility::Hidden,
                z_index: ZIndex::Global(30),
                ..default()
            },
            UpgradesRoot,
            BlocksPointer,
            Interaction::default(),
        ))
        .with_children(|root| {
            bevel(root, 3.0, true);
            screws(root);
            // The board.
            let board_w = LABEL_W + 9.0 * COL_W + 8.0;
            root.spawn(NodeBundle {
                style: Style { width: Val::Px(board_w), height: Val::Px(HEADER_H + 5.0 * LANE_H + 8.0), border: UiRect::all(Val::Px(2.0)), ..default() },
                background_color: PCB.into(),
                border_color: C_LO.into(),
                ..default()
            })
            .with_children(|pcb| {
                // Era bands and headers.
                for era in 0..5 {
                    let cols = if era < 4 { 2.0 } else { 1.0 };
                    let x = LABEL_W + era as f32 * 2.0 * COL_W;
                    if era % 2 == 1 {
                        pcb.spawn(NodeBundle { style: abs(x, 0.0, cols * COL_W, HEADER_H + 5.0 * LANE_H), background_color: PCB_BAND.into(), ..default() });
                    }
                    pcb.spawn(NodeBundle { style: Style { flex_direction: FlexDirection::Column, align_items: AlignItems::Center, ..abs(x, 4.0, cols * COL_W, HEADER_H - 6.0) }, ..default() })
                        .with_children(|h| {
                            h.spawn(text(ERA_NUMERALS[era], &ui.lcd, 20.0, if era == 4 { C_MYST } else { C_PHOS }));
                            h.spawn(text(ERA_NAMES[era], &ui.display, 8.0, Color::srgb(0.62, 0.70, 0.67)));
                        });
                }
                // "YOU" marker under the current era header.
                pcb.spawn((
                    NodeBundle {
                        style: Style { padding: UiRect::axes(Val::Px(4.0), Val::Px(0.0)), ..abs(LABEL_W, HEADER_H - 12.0, 34.0, 12.0) },
                        background_color: C_AMBER.into(),
                        ..default()
                    },
                    EraYouMarker,
                ))
                .with_children(|m| {
                    m.spawn(text("YOU", &ui.display, 8.0, C_INK));
                });
                // Lane labels and their bus lines.
                for (i, lane) in Lane::ALL.iter().enumerate() {
                    let y = HEADER_H + i as f32 * LANE_H;
                    pcb.spawn(NodeBundle { style: abs(6.0, y + LANE_H / 2.0 - 8.0, LABEL_W - 8.0, 16.0), ..default() })
                        .with_children(|l| {
                            l.spawn(text(lane.label(), &ui.display, 10.0, C_CREAM));
                        });
                    pcb.spawn(NodeBundle { style: abs(LABEL_W - 4.0, y + 6.0, 1.0, LANE_H - 12.0), background_color: TRACE_DIM.into(), ..default() });
                }
                // Traces first, chips over them.
                for lane in Lane::ALL {
                    let chips: Vec<Tech> = TECHS.iter().filter(|d| d.lane == lane).map(|d| d.tech).collect();
                    for w in chips.windows(2) {
                        let (a, b) = (chip_pos(w[0]), chip_pos(w[1]));
                        let y = a.y + CHIP / 2.0 - 2.0;
                        pcb.spawn((NodeBundle { style: abs(a.x + CHIP, y, b.x - a.x - CHIP, 4.0), background_color: TRACE_DIM.into(), ..default() }, Trace(w[0], w[1])));
                    }
                }
                for d in TECHS {
                    let p = chip_pos(d.tech);
                    pcb.spawn((
                        ButtonBundle {
                            style: Style {
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::Center,
                                border: UiRect::all(Val::Px(2.0)),
                                ..abs(p.x, p.y, CHIP, CHIP)
                            },
                            background_color: C_DEEP.into(),
                            border_color: C_LO.into(),
                            ..default()
                        },
                        TechChip(d.tech),
                    ))
                    .with_children(|chip| {
                        // Pins on both sides, like a real chip.
                        for (x, y) in [(-5.0, 14.0), (-5.0, 34.0), (CHIP - 1.0, 14.0), (CHIP - 1.0, 34.0)] {
                            chip.spawn(NodeBundle { style: abs(x, y, 4.0, 3.0), background_color: palette::color(AZ_SCREW).into(), ..default() });
                        }
                        match ui.tech.get(&d.tech) {
                            Some(icon) => {
                                chip.spawn((ImageBundle { image: UiImage::new(icon.clone()), style: Style { width: Val::Px(34.0), height: Val::Px(34.0), ..default() }, ..default() }, ChipIcon));
                            }
                            None => {
                                chip.spawn(text("?", &ui.display, 26.0, C_MYST));
                            }
                        }
                        chip.spawn((text("", &ui.lcd, 16.0, C_AMBER), ChipNote));
                    });
                }
            });
            // Details panel, rebuilt when the focus changes.
            root.spawn((
                NodeBundle {
                    style: Style { flex_grow: 1.0, flex_direction: FlexDirection::Column, row_gap: Val::Px(8.0), padding: UiRect::all(Val::Px(4.0)), ..default() },
                    ..default()
                },
                DetailsPanel,
            ));
        });
}

/// Shows the board on the R&D tab.
pub fn upgrades_visibility(
    active: Res<ActiveTab>,
    mut root: Query<&mut Visibility, With<UpgradesRoot>>,
    mut side: Query<&mut Visibility, (With<crate::systems::setup::CoastSidePanel>, Without<UpgradesRoot>)>,
) {
    if !active.is_changed() {
        return;
    }
    let open = active.0 == Tab::Upgrades;
    for mut v in root.iter_mut() {
        *v = if open { Visibility::Visible } else { Visibility::Hidden };
    }
    for mut v in side.iter_mut() {
        if open {
            *v = Visibility::Hidden;
        } else if active.0 == Tab::Coast {
            *v = Visibility::Inherited;
        }
    }
}

/// Chip, trace and era-marker colors from what's owned and affordable.
#[allow(clippy::too_many_arguments)]
pub fn upgrades_visuals(
    research: Res<Research>,
    progress: Res<Progress>,
    game_state: Res<GameState>,
    focus: Res<UpgradeFocus>,
    active: Res<ActiveTab>,
    mut chips: Query<(&TechChip, &Interaction, &Children, &mut BorderColor, &mut BackgroundColor)>,
    mut icons: Query<&mut UiImage, With<ChipIcon>>,
    mut notes: Query<&mut Text, With<ChipNote>>,
    mut traces: Query<(&Trace, &mut BackgroundColor), Without<TechChip>>,
    mut you: Query<&mut Style, With<EraYouMarker>>,
) {
    if active.0 != Tab::Upgrades {
        return;
    }
    for mut s in you.iter_mut() {
        s.left = Val::Px(LABEL_W + progress.stage().min(4) as f32 * 2.0 * COL_W + 4.0);
    }
    for (chip, interaction, children, mut border, mut bg) in chips.iter_mut() {
        let state = research.state(chip.0, &progress);
        let cost = def(chip.0).cost;
        let focused = focus.0.unwrap_or(Tech::BaitTin) == chip.0 || *interaction == Interaction::Hovered;
        let (b, fill, alpha, note, note_color) = match state {
            ChipState::Owned => (C_PHOS, C_DEEP, 1.0, "OK".to_string(), C_PHOS),
            ChipState::Next => (C_AMBER, palette::color(AZ_AMBER_GHOST), 1.0, short_gold(cost), if game_state.gold >= cost { C_AMBER } else { C_RED }),
            ChipState::Locked => (C_LO, C_DEEP, 0.38, short_gold(cost), Color::srgb(0.45, 0.5, 0.48)),
            ChipState::Future => (C_LO, C_DEEP, 0.3, "SOON".to_string(), Color::srgb(0.45, 0.5, 0.48)),
            ChipState::Mystery => (C_MYST, C_DEEP, 1.0, String::new(), C_MYST),
        };
        *border = if focused { C_CREAM.into() } else { b.into() };
        *bg = fill.into();
        for &c in children.iter() {
            if let Ok(mut img) = icons.get_mut(c) {
                img.color = Color::srgba(1.0, 1.0, 1.0, alpha);
            }
            if let Ok(mut t) = notes.get_mut(c) {
                if t.sections[0].value != note {
                    t.sections[0].value = note.clone();
                }
                t.sections[0].style.color = note_color;
            }
        }
    }
    for (trace, mut bg) in traces.iter_mut() {
        let (a, b) = (research.has(trace.0), research.state(trace.1, &progress));
        *bg = match (a, b) {
            (true, ChipState::Owned) => C_PHOS.into(),
            (true, ChipState::Next) => C_AMBER.into(),
            _ => TRACE_DIM.into(),
        };
    }
}

pub fn short_gold(g: u32) -> String {
    if g >= 1000 {
        let k = g as f32 / 1000.0;
        if k.fract() == 0.0 { format!("{k:.0}K") } else { format!("{k:.1}K") }
    } else {
        format!("{g}g")
    }
}

/// Click a chip to focus it; the buy key researches the focused chip. Hover
/// doesn't move the focus, so the way across the board to the buy key can't
/// swap the chip you meant to buy.
pub fn upgrades_input(
    chips: Query<(&Interaction, &TechChip), Changed<Interaction>>,
    keys: Query<(&Interaction, &BuyKey), Changed<Interaction>>,
    mut focus: ResMut<UpgradeFocus>,
    mut research: ResMut<Research>,
    progress: Res<Progress>,
    mut game_state: ResMut<GameState>,
) {
    for (interaction, chip) in chips.iter() {
        if *interaction == Interaction::Pressed && focus.0 != Some(chip.0) {
            focus.0 = Some(chip.0);
        }
    }
    for (interaction, key) in keys.iter() {
        if *interaction == Interaction::Pressed && research.try_buy(key.0, &progress, &mut game_state) {
            println!("🔬 Researched {}", def(key.0).name);
        }
    }
}

/// Rebuilds the details panel for the focused chip.
#[allow(clippy::too_many_arguments)]
pub fn upgrades_details(
    mut commands: Commands,
    ui: Res<UiAssets>,
    focus: Res<UpgradeFocus>,
    research: Res<Research>,
    progress: Res<Progress>,
    game_state: Res<GameState>,
    active: Res<ActiveTab>,
    panel: Query<Entity, With<DetailsPanel>>,
    mut shown: Local<Option<(Tech, ChipState, bool, usize)>>,
) {
    if active.0 != Tab::Upgrades {
        *shown = None;
        return;
    }
    let tech = focus.0.unwrap_or(Tech::BaitTin);
    let d = def(tech);
    let state = research.state(tech, &progress);
    // Rebuild only when what the panel says changes, not on every gold tick:
    // a buy key respawned each frame could miss the press.
    let now = (tech, state, game_state.gold >= d.cost, progress.stage());
    if *shown == Some(now) {
        return;
    }
    *shown = Some(now);
    let Ok(panel) = panel.get_single() else { return };
    commands.entity(panel).despawn_descendants();
    commands.entity(panel).with_children(|p| {
        // Nameplate.
        p.spawn(NodeBundle {
            style: Style { padding: UiRect::axes(Val::Px(8.0), Val::Px(4.0)), border: UiRect::all(Val::Px(2.0)), flex_direction: FlexDirection::Column, ..default() },
            background_color: C_CREAM.into(),
            border_color: C_INK.into(),
            ..default()
        })
        .with_children(|plate| {
            plate.spawn(text(d.name, &ui.display, 14.0, C_INK));
            plate.spawn(text(format!("ERA {} · {} · {}", ERA_NUMERALS[d.era()], ERA_NAMES[d.era()], d.lane.label()), &ui.display, 8.0, C_INK));
        });
        // Preview: the thing itself, big.
        p.spawn(screen(Style { height: Val::Px(150.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, column_gap: Val::Px(12.0), ..default() }))
            .with_children(|s| {
                let before = crate::systems::gameplay::prerequisite(tech);
                if let (Some(b), true) = (before.and_then(|b| ui.tech.get(&b)), ui.tech.contains_key(&tech)) {
                    s.spawn(ImageBundle { image: UiImage::new(b.clone()).with_color(Color::srgba(1.0, 1.0, 1.0, 0.5)), style: Style { width: Val::Px(64.0), height: Val::Px(64.0), ..default() }, ..default() });
                    s.spawn(text(">", &ui.lcd, 30.0, C_AMBER));
                }
                match ui.tech.get(&tech) {
                    Some(icon) => {
                        s.spawn(ImageBundle { image: UiImage::new(icon.clone()), style: Style { width: Val::Px(96.0), height: Val::Px(96.0), ..default() }, ..default() });
                    }
                    None => {
                        s.spawn(text("?", &ui.display, 64.0, C_MYST));
                    }
                }
            });
        // Gains.
        for g in d.gains {
            p.spawn(NodeBundle { style: Style { column_gap: Val::Px(6.0), align_items: AlignItems::Center, ..default() }, ..default() })
                .with_children(|r| {
                    r.spawn(NodeBundle { style: Style { width: Val::Px(8.0), height: Val::Px(8.0), ..default() }, background_color: C_PHOS.into(), ..default() });
                    r.spawn(text(*g, &ui.body, 12.0, C_CREAM));
                });
        }
        // Trade-offs, in red.
        if !d.costs.is_empty() {
            p.spawn(NodeBundle {
                style: Style { flex_direction: FlexDirection::Column, padding: UiRect::all(Val::Px(6.0)), border: UiRect::all(Val::Px(2.0)), ..default() },
                background_color: Color::srgb(0.2, 0.08, 0.05).into(),
                border_color: C_RED.into(),
                ..default()
            })
            .with_children(|b| {
                for c in d.costs {
                    b.spawn(text(c.to_uppercase(), &ui.display, 9.0, C_RED));
                }
            });
        }
        // Leads to.
        let next = leads_to(tech);
        if !next.is_empty() {
            p.spawn(text("LEADS TO", &ui.display, 8.0, Color::srgb(0.75, 0.8, 0.78)));
            p.spawn(NodeBundle { style: Style { column_gap: Val::Px(6.0), ..default() }, ..default() }).with_children(|r| {
                for n in next {
                    r.spawn(screen(Style { width: Val::Px(40.0), height: Val::Px(40.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }))
                        .with_children(|m| match ui.tech.get(&n) {
                            Some(icon) => {
                                m.spawn(ImageBundle { image: UiImage::new(icon.clone()), style: Style { width: Val::Px(28.0), height: Val::Px(28.0), ..default() }, ..default() });
                            }
                            None => {
                                m.spawn(text("?", &ui.display, 16.0, C_MYST));
                            }
                        });
                }
            });
        }
        p.spawn(NodeBundle { style: Style { flex_grow: 1.0, ..default() }, ..default() });
        // The big key, or why it can't be pressed.
        let (label, color, live) = match state {
            ChipState::Owned => ("INSTALLED".to_string(), C_PHOS, false),
            ChipState::Next if game_state.gold >= d.cost => (format!("BUY {}", short_gold(d.cost)), C_AMBER, true),
            ChipState::Next => (format!("NEED {}", short_gold(d.cost)), C_RED, false),
            ChipState::Locked if progress.stage() < d.era() => (format!("STAGE {}", ERA_NUMERALS[d.era()]), C_RED, false),
            ChipState::Locked => ("NEEDS THE CHIP BEFORE".to_string(), C_RED, false),
            ChipState::Future => ("COMING SOON".to_string(), Color::srgb(0.6, 0.65, 0.63), false),
            ChipState::Mystery => ("UNKNOWN".to_string(), C_MYST, false),
        };
        let mut key = p.spawn(keycap(Style { height: Val::Px(54.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }));
        if live {
            key.insert(BuyKey(tech));
        }
        key.with_children(|k| {
            bevel(k, 3.0, true);
            k.spawn(text(label, &ui.lcd, 26.0, color));
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chips_never_overlap() {
        for a in TECHS {
            for b in TECHS {
                if a.tech != b.tech {
                    let d = (chip_pos(a.tech) - chip_pos(b.tech)).abs();
                    assert!(d.x >= CHIP || d.y >= CHIP, "{:?} and {:?}", a.tech, b.tech);
                }
            }
        }
    }

    #[test]
    fn prices_read_short() {
        assert_eq!(short_gold(600), "600g");
        assert_eq!(short_gold(1500), "1.5K");
        assert_eq!(short_gold(12000), "12K");
    }
}
