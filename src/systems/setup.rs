use bevy::prelude::*;
use crate::art::palette::{self, *};
use crate::art::UiAssets;
use crate::components::*;
use crate::constants::*;

/// Window is 1400 x 900. These keep the board centered in the gap between panels.
pub const OUTER_PAD: f32 = 16.0;
pub const GAP: f32 = 14.0;
pub const HEADER_H: f32 = 72.0;
pub const LEFT_W: f32 = 228.0;
pub const RIGHT_W: f32 = 304.0;

// ---------- small builders ----------

fn text(value: impl Into<String>, font: &Handle<Font>, size: f32, color: Color) -> TextBundle {
    TextBundle::from_section(value, TextStyle { font: font.clone(), font_size: size, color })
}

fn panel(style: Style) -> NodeBundle {
    NodeBundle {
        style: Style { border: UiRect::all(Val::Px(2.0)), ..style },
        background_color: PANEL.into(),
        border_color: BORDER.into(),
        border_radius: BorderRadius::all(Val::Px(14.0)),
        ..default()
    }
}

fn icon(image: &Handle<Image>, w: f32, h: f32) -> ImageBundle {
    ImageBundle {
        image: UiImage::new(image.clone()),
        style: Style { width: Val::Px(w), height: Val::Px(h), ..default() },
        ..default()
    }
}

fn spacer() -> NodeBundle {
    NodeBundle { style: Style { flex_grow: 1.0, ..default() }, ..default() }
}

/// A rounded stat chip in the top bar: icon, small label, big value.
fn stat_chip<M: Component>(
    parent: &mut ChildBuilder,
    ui: &UiAssets,
    image: &Handle<Image>,
    label: impl Bundle,
    value: &str,
    value_color: Color,
    marker: M,
    width: f32,
) {
    parent
        .spawn(NodeBundle {
            style: Style {
                width: Val::Px(width),
                height: Val::Px(50.0),
                padding: UiRect::horizontal(Val::Px(12.0)),
                column_gap: Val::Px(10.0),
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            background_color: BG.into(),
            border_color: BORDER.into(),
            border_radius: BorderRadius::all(Val::Px(10.0)),
            ..default()
        })
        .with_children(|chip| {
            chip.spawn(icon(image, 24.0, 24.0));
            chip.spawn(NodeBundle {
                style: Style { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() },
                ..default()
            })
            .with_children(|col| {
                col.spawn(label);
                col.spawn((text(value, &ui.display, 16.0, value_color), marker));
            });
        });
}

fn small_label(value: &str, ui: &UiAssets) -> TextBundle {
    text(value, &ui.body, 10.0, TEXT_MUTED)
}

// ---------- layout ----------

pub fn setup_ui(mut commands: Commands, ui: Res<UiAssets>) {
    let ui = ui.into_inner();
    spawn_lore_banner(&mut commands, ui);
    // Raid warning over the board, hidden until raiders show up.
    commands
        .spawn(NodeBundle {
            style: Style {
                position_type: PositionType::Absolute,
                left: Val::Px(266.0),
                top: Val::Px(112.0),
                width: Val::Px(792.0),
                justify_content: JustifyContent::Center,
                ..default()
            },
            ..default()
        })
        .with_children(|row| {
            row.spawn((
                text("", &ui.display, 18.0, ALERT).with_background_color(BG.with_alpha(0.85)),
                RaidAlertText,
            ));
        });
    commands
        .spawn(NodeBundle {
            style: Style {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                flex_direction: FlexDirection::Column,
                padding: UiRect::all(Val::Px(OUTER_PAD)),
                row_gap: Val::Px(GAP),
                ..default()
            },
            ..default()
        })
        .with_children(|root| {
            spawn_header(root, ui);
            root.spawn(NodeBundle {
                style: Style {
                    flex_grow: 1.0,
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(GAP),
                    ..default()
                },
                ..default()
            })
            .with_children(|main| {
                spawn_hire_panel(main, ui);
                main.spawn(spacer()); // the board shows through here
                spawn_basket_panel(main, ui);
            });
        });
}

/// Lore event strip under the board: icon, title, what it does, time left.
fn spawn_lore_banner(commands: &mut Commands, ui: &UiAssets) {
    use crate::resources::ActiveLoreEvent;
    // The board frame spans x 266..1058 and ends at y 793 (see setup_camera).
    commands
        .spawn((
            NodeBundle {
                style: Style {
                    position_type: PositionType::Absolute,
                    left: Val::Px(266.0),
                    top: Val::Px(808.0),
                    width: Val::Px(792.0),
                    height: Val::Px(68.0),
                    padding: UiRect::new(Val::Px(14.0), Val::Px(16.0), Val::Px(8.0), Val::Px(8.0)),
                    column_gap: Val::Px(14.0),
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                background_color: PANEL.into(),
                border_color: BORDER.into(),
                border_radius: BorderRadius::all(Val::Px(14.0)),
                ..default()
            },
            LoreBanner,
            BlocksPointer,
        ))
        .with_children(|bar| {
            bar.spawn(NodeBundle {
                style: Style {
                    width: Val::Px(48.0),
                    height: Val::Px(48.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                background_color: BG.into(),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            })
            .with_children(|well| {
                well.spawn((icon(&ui.lore_icons[&ActiveLoreEvent::None], 36.0, 36.0), LoreIcon));
            });
            bar.spawn(NodeBundle {
                style: Style { flex_direction: FlexDirection::Column, row_gap: Val::Px(5.0), flex_grow: 1.0, ..default() },
                ..default()
            })
            .with_children(|col| {
                col.spawn((text(ActiveLoreEvent::None.title(), &ui.display, 16.0, TEXT_MUTED), LoreTitleText));
                col.spawn((text(ActiveLoreEvent::None.detail(), &ui.body, 11.0, TEXT_MAIN), LoreDetailText));
                col.spawn(NodeBundle {
                    style: Style { height: Val::Px(4.0), ..default() },
                    background_color: BG.into(),
                    border_radius: BorderRadius::all(Val::Px(2.0)),
                    ..default()
                })
                .with_children(|track| {
                    track.spawn((
                        NodeBundle {
                            style: Style { width: Val::Percent(0.0), ..default() },
                            background_color: BORDER.into(),
                            border_radius: BorderRadius::all(Val::Px(2.0)),
                            ..default()
                        },
                        LoreBarFill,
                    ));
                });
            });
            // Market demand and the Bulgarian Ghost Army meter.
            bar.spawn(NodeBundle {
                style: Style {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(4.0),
                    width: Val::Px(176.0),
                    align_items: AlignItems::FlexEnd,
                    ..default()
                },
                ..default()
            })
            .with_children(|col| {
                col.spawn((text("DEMAND 1.00x", &ui.display, 16.0, TEXT_MAIN), DemandText));
                col.spawn((text("GHOST ARMY 0%", &ui.body, 11.0, TEXT_MUTED), GhostMeterText));
            });
        });
}

fn spawn_header(root: &mut ChildBuilder, ui: &UiAssets) {
    root.spawn((panel(Style {
        height: Val::Px(HEADER_H),
        padding: UiRect::horizontal(Val::Px(18.0)),
        align_items: AlignItems::Center,
        column_gap: Val::Px(12.0),
        ..default()
    }), BlocksPointer))
    .with_children(|bar| {
        // Azerbaijan Technology brand block: emblem badge, wordmark, the
        // corporate tricolour rule, then the farm's stage line.
        bar.spawn(NodeBundle {
            style: Style {
                width: Val::Px(52.0),
                height: Val::Px(52.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            background_color: BG.into(),
            border_color: palette::color(palette::SAFFRON).with_alpha(0.6).into(),
            border_radius: BorderRadius::all(Val::Px(10.0)),
            ..default()
        })
        .with_children(|badge| {
            badge.spawn(icon(&ui.emblem, 40.0, 40.0));
        });
        bar.spawn(NodeBundle {
            style: Style { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), ..default() },
            ..default()
        })
        .with_children(|title| {
            title.spawn(NodeBundle {
                style: Style { align_items: AlignItems::FlexEnd, column_gap: Val::Px(8.0), ..default() },
                ..default()
            })
            .with_children(|row| {
                row.spawn(text("AZERBAIJAN TECHNOLOGY", &ui.display, 22.0, GOLD));
                row.spawn(text("AZ-TECH", &ui.body_bold, 9.0, palette::color(palette::SHALLOW[1])));
            });
            // Tricolour rule: Caspian teal, Land-of-Fire ember, steppe green.
            title.spawn(NodeBundle {
                style: Style { column_gap: Val::Px(2.0), ..default() },
                ..default()
            })
            .with_children(|rule| {
                for c in [palette::SHALLOW[0], palette::EMBER, palette::GRASS[2]] {
                    rule.spawn(NodeBundle {
                        style: Style { width: Val::Px(70.0), height: Val::Px(3.0), ..default() },
                        background_color: palette::color(c).into(),
                        ..default()
                    });
                }
            });
            title.spawn((text("RARE FISH FARM · STAGE 1/5 · COASTAL HUSTLE", &ui.body, 10.0, TEXT_MUTED), crate::systems::gameplay::StageText));
        });

        bar.spawn(spacer());

        stat_chip(bar, ui, &ui.coin, small_label("GOLD", ui), "100", GOLD, GoldCountText, 150.0);
        stat_chip(bar, ui, &ui.fish, small_label("FISH SOLD", ui), "0", TEXT_MAIN, FishCountText, 150.0);
        stat_chip(bar, ui, &ui.multiplier, small_label("MULTIPLIER", ui), "1.0x", GOOD, MultiplierText, 150.0);

        // Clock chip: the label is the day line, the icon swaps sun/moon.
        bar.spawn(NodeBundle {
            style: Style {
                width: Val::Px(196.0),
                height: Val::Px(50.0),
                padding: UiRect::horizontal(Val::Px(12.0)),
                column_gap: Val::Px(10.0),
                align_items: AlignItems::Center,
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            background_color: BG.into(),
            border_color: BORDER.into(),
            border_radius: BorderRadius::all(Val::Px(10.0)),
            ..default()
        })
        .with_children(|chip| {
            chip.spawn((icon(&ui.sun, 24.0, 24.0), TimeOfDayIcon));
            chip.spawn(NodeBundle {
                style: Style { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() },
                ..default()
            })
            .with_children(|col| {
                col.spawn((small_label("DAY 1 · MORNING", ui), DayNumberText));
                col.spawn((text("6:00 AM", &ui.display, 16.0, TEXT_MAIN), TimeOfDayText));
            });
        });

        bar.spawn(NodeBundle {
            style: Style { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), margin: UiRect::left(Val::Px(6.0)), ..default() },
            ..default()
        })
        .with_children(|col| {
            col.spawn(small_label("FISH MARKET", ui));
            col.spawn((text("OPEN", &ui.display, 16.0, GOOD), CashOutStatusText));
            col.spawn((text("SEED 0", &ui.body, 9.0, BORDER), SeedText));
        });
    });
}

fn spawn_hire_panel(main: &mut ChildBuilder, ui: &UiAssets) {
    main.spawn((panel(Style {
        width: Val::Px(LEFT_W),
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(Val::Px(12.0)),
        row_gap: Val::Px(7.0),
        ..default()
    }), BlocksPointer))
    .with_children(|side| {
        side.spawn(text("AZTECH WORKFORCE", &ui.display, 16.0, TEXT_MUTED));

        for uncle in UncleType::ALL {
            spawn_uncle_card(side, ui, uncle);
        }

        spawn_pond_card(side, ui);

        side.spawn(spacer());

        spawn_shrimp_market(side, ui);

        side.spawn(text(
            "Hover to inspect · right-click for options.\nDrag uncles to market · right-click sprints.\nWheel zoom · arrows pan · L lease land.\nKeys 6-0 build · G ghosts · P ascend.",
            &ui.body,
            10.0,
            TEXT_MUTED,
        ));
        side.spawn((text("F5 save · F9 load", &ui.body, 10.0, BORDER), SaveStatusText));
    });
}

/// The little "1" / "5" key chip on a hire card.
fn key_chip(parent: &mut ChildBuilder, ui: &UiAssets, label: &str) {
    parent
        .spawn(NodeBundle {
            style: Style {
                width: Val::Px(22.0),
                height: Val::Px(18.0),
                justify_content: JustifyContent::Center,
                align_items: AlignItems::Center,
                margin: UiRect::top(Val::Px(2.0)),
                border: UiRect::all(Val::Px(1.0)),
                ..default()
            },
            background_color: BG.into(),
            border_color: BORDER.into(),
            border_radius: BorderRadius::all(Val::Px(4.0)),
            ..default()
        })
        .with_children(|key| {
            key.spawn(text(label, &ui.body_bold, 11.0, TEXT_MAIN));
        });
}

fn spawn_pond_card(parent: &mut ChildBuilder, ui: &UiAssets) {
    parent
        .spawn((
            ButtonBundle {
                style: Style {
                    padding: UiRect::all(Val::Px(8.0)),
                    column_gap: Val::Px(10.0),
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                background_color: PANEL.into(),
                border_color: BORDER.into(),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            ShrimpPondButton,
        ))
        .with_children(|card| {
            // Pond on a steppe swatch
            card.spawn(NodeBundle {
                style: Style {
                    width: Val::Px(54.0),
                    height: Val::Px(54.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                background_color: palette::color(STEPPE[2]).into(),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            })
            .with_children(|frame| {
                frame.spawn(icon(&ui.pond, 42.0, 42.0));
            });

            card.spawn(NodeBundle {
                style: Style { flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), ..default() },
                ..default()
            })
            .with_children(|col| {
                col.spawn(text("Shrimp Pond", &ui.body_bold, 15.0, TEXT_MAIN));
                col.spawn(text("Euro Shrimp · steppe", &ui.body, 11.0, CORAL));
                let tons_per_sec = SHRIMP_POND_UNITS as f32 * SHRIMP_TONS_PER_UNIT / SHRIMP_HARVEST_SECONDS;
                col.spawn(NodeBundle {
                    style: Style { column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() },
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(text(format!("{}g · {:.1}t/s", SHRIMP_POND_COST, tons_per_sec), &ui.body, 11.0, GOLD));
                    key_chip(row, ui, "5");
                });
            });
        });
}

/// Shrimp Index V3: biomass, price with a sparkline, and the V / C actions.
fn spawn_shrimp_market(side: &mut ChildBuilder, ui: &UiAssets) {
    side.spawn(text("SHRIMP INDEX V3", &ui.display, 16.0, TEXT_MUTED));

    // Biomass and price
    side.spawn(NodeBundle {
        style: Style { align_items: AlignItems::Center, column_gap: Val::Px(6.0), ..default() },
        ..default()
    })
    .with_children(|row| {
        row.spawn(icon(&ui.shrimp, 18.0, 18.0));
        row.spawn((text("0.0t", &ui.display, 16.0, CORAL), BiomassText));
        row.spawn(spacer());
        row.spawn((text("6.00", &ui.display, 16.0, GOLD), ShrimpPriceText));
        row.spawn(text("g/t", &ui.body, 10.0, TEXT_MUTED));
        row.spawn((text("-", &ui.body_bold, 12.0, TEXT_MUTED), ShrimpTrendText));
    });

    // Price sparkline
    side.spawn(NodeBundle {
        style: Style {
            height: Val::Px(40.0),
            padding: UiRect::all(Val::Px(4.0)),
            column_gap: Val::Px(2.0),
            align_items: AlignItems::FlexEnd,
            ..default()
        },
        background_color: BG.into(),
        border_radius: BorderRadius::all(Val::Px(8.0)),
        ..default()
    })
    .with_children(|chart| {
        for i in 0..SHRIMP_PRICE_HISTORY {
            chart.spawn((
                NodeBundle {
                    style: Style { width: Val::Px(6.0), height: Val::Percent(40.0), ..default() },
                    background_color: BORDER.into(),
                    border_radius: BorderRadius::top(Val::Px(2.0)),
                    ..default()
                },
                PriceSparkBar(i),
            ));
        }
    });

    market_button(side, ui, "SELL FUTURES", "V", SellShrimpButton, None, |col| {
        col.spawn((text("nothing to sell", &ui.body, 10.0, TEXT_MUTED), SellShrimpValueText));
    });

    market_button(side, ui, "DEPLOY CHUM", "C", ChumButton, Some(&ui.chum), |col| {
        col.spawn((
            text(format!("{:.0}t · +{:.2} luck {:.0}s", CHUM_COST_TONS, CHUM_LUCK_BONUS, CHUM_DURATION_SECONDS), &ui.body, 10.0, TEXT_MUTED),
            ChumStatusText,
        ));
    });

    // Chum time left
    side.spawn(NodeBundle {
        style: Style { height: Val::Px(4.0), ..default() },
        background_color: BG.into(),
        border_radius: BorderRadius::all(Val::Px(2.0)),
        ..default()
    })
    .with_children(|bar| {
        bar.spawn((
            NodeBundle {
                style: Style { width: Val::Percent(0.0), ..default() },
                background_color: CORAL.into(),
                border_radius: BorderRadius::all(Val::Px(2.0)),
                ..default()
            },
            ChumBarFill,
        ));
    });
}

fn market_button<M: Component>(
    parent: &mut ChildBuilder,
    ui: &UiAssets,
    label: &str,
    key: &str,
    marker: M,
    image: Option<&Handle<Image>>,
    detail: impl FnOnce(&mut ChildBuilder),
) {
    parent
        .spawn((
            ButtonBundle {
                style: Style {
                    height: Val::Px(46.0),
                    padding: UiRect::horizontal(Val::Px(12.0)),
                    column_gap: Val::Px(8.0),
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                background_color: PANEL.into(),
                border_color: BORDER.into(),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            marker,
        ))
        .with_children(|b| {
            if let Some(image) = image {
                b.spawn(icon(image, 18.0, 18.0));
            }
            b.spawn(NodeBundle {
                style: Style { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), flex_grow: 1.0, ..default() },
                ..default()
            })
            .with_children(|col| {
                col.spawn(text(label, &ui.display, 14.0, TEXT_MAIN));
                detail(col);
            });
            b.spawn(text(key, &ui.body_bold, 11.0, TEXT_MAIN));
        });
}

fn spawn_uncle_card(parent: &mut ChildBuilder, ui: &UiAssets, uncle: UncleType) {
    parent
        .spawn((
            ButtonBundle {
                style: Style {
                    padding: UiRect::all(Val::Px(8.0)),
                    column_gap: Val::Px(10.0),
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                background_color: PANEL.into(),
                border_color: BORDER.into(),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            UncleSelectButton { uncle_type: uncle },
        ))
        .with_children(|card| {
            // Portrait on a grass swatch
            card.spawn(NodeBundle {
                style: Style {
                    width: Val::Px(54.0),
                    height: Val::Px(62.0),
                    justify_content: JustifyContent::Center,
                    align_items: AlignItems::Center,
                    ..default()
                },
                background_color: palette::color(GRASS[1]).into(),
                border_radius: BorderRadius::all(Val::Px(10.0)),
                ..default()
            })
            .with_children(|frame| {
                frame.spawn(icon(&ui.uncle(uncle), 50.0, 60.0));
            });

            card.spawn(NodeBundle {
                style: Style { flex_direction: FlexDirection::Column, row_gap: Val::Px(3.0), ..default() },
                ..default()
            })
            .with_children(|col| {
                col.spawn(text(short_name(uncle), &ui.body_bold, 15.0, TEXT_MAIN));
                col.spawn(text(uncle.ability(), &ui.body, 11.0, GOOD));
                // Price line with the hotkey chip beside it.
                col.spawn(NodeBundle {
                    style: Style { column_gap: Val::Px(8.0), align_items: AlignItems::Center, ..default() },
                    ..default()
                })
                .with_children(|row| {
                    row.spawn(text(
                        format!(
                            "{}g · {:.1}s · {}",
                            uncle.cost(),
                            uncle.speed_ms() as f32 / 1000.0,
                            uncle.basket_capacity()
                        ),
                        &ui.body,
                        11.0,
                        GOLD,
                    ));
                    key_chip(row, ui, uncle.hotkey_label());
                });
            });
        });
}

fn short_name(uncle: UncleType) -> &'static str {
    uncle.name().trim_end_matches(" Uncle")
}

fn spawn_basket_panel(main: &mut ChildBuilder, ui: &UiAssets) {
    main.spawn((panel(Style {
        width: Val::Px(RIGHT_W),
        flex_direction: FlexDirection::Column,
        padding: UiRect::all(Val::Px(12.0)),
        row_gap: Val::Px(10.0),
        ..default()
    }), BlocksPointer))
    .with_children(|side| {
        side.spawn((text("BASKET", &ui.display, 16.0, TEXT_MUTED), BasketTitleText));

        // Fish cards are rebuilt here by `update_basket_display`.
        side.spawn((
            NodeBundle {
                style: Style {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    height: Val::Px(400.0),
                    overflow: Overflow::clip_y(),
                    ..default()
                },
                ..default()
            },
            UncleBasketDisplay,
        ));

        side.spawn(spacer());

        side.spawn(NodeBundle {
            style: Style { flex_direction: FlexDirection::Column, row_gap: Val::Px(2.0), ..default() },
            ..default()
        })
        .with_children(|col| {
            col.spawn(small_label("HAUL VALUE (+15%/EXTRA FISH, +50% TAG COMBO)", ui));
            col.spawn((text("—", &ui.display, 16.0, GOLD), CatchValueText));
        });

        spawn_button(side, ui, "WALK TO MARKET", "SPACE", CashOutButton);
        spawn_button(side, ui, "EVERYONE TO MARKET", "A", CashOutAllButton);

        side.spawn((text("Select an uncle to send them to market", &ui.body_bold, 11.0, BORDER), UncleStatusText));
        side.spawn(text("R throws back the cheapest fish", &ui.body, 10.0, BORDER));

        side.spawn(NodeBundle {
            style: Style {
                height: Val::Px(1.0),
                margin: UiRect::vertical(Val::Px(4.0)),
                ..default()
            },
            background_color: BORDER.into(),
            ..default()
        });
        side.spawn(text("AZTECH FISHDEX", &ui.display, 16.0, TEXT_MUTED));
        side.spawn((text("0 discovered\nBest: none yet", &ui.body, 11.0, TEXT_MAIN), FishDexText));
    });
}

fn spawn_button<M: Component>(parent: &mut ChildBuilder, ui: &UiAssets, label: &str, key: &str, marker: M) {
    parent
        .spawn((
            ButtonBundle {
                style: Style {
                    height: Val::Px(46.0),
                    padding: UiRect::horizontal(Val::Px(16.0)),
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            marker,
        ))
        .with_children(|b| {
            b.spawn(text(label, &ui.display, 16.0, palette::color(INK)));
            b.spawn(text(key, &ui.body_bold, 11.0, palette::color(INK)));
        });
}
