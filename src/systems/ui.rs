use bevy::prelude::*;
use crate::art::palette::{self, *};
use crate::art::UiAssets;
use crate::art::fish::{FishSprites, SPRITE_H, SPRITE_W};
use crate::components::*;
use crate::data_loader::PartCatalog;
use crate::resources::{DayNightCycle, FishDex, GameState, WorldSeed, SelectedUncle};

/// Top bar numbers, seed and cooldown line.
pub fn update_ui_system(
    game_state: Res<GameState>,
    world_seed: Res<WorldSeed>,
    mut texts: ParamSet<(
        Query<&mut Text, With<FishCountText>>,
        Query<&mut Text, With<GoldCountText>>,
        Query<&mut Text, With<MultiplierText>>,
        Query<&mut Text, With<SeedText>>,
        Query<&mut Text, With<CooldownText>>,
    )>,
) {
    if let Ok(mut t) = texts.p0().get_single_mut() {
        t.sections[0].value = game_state.fish_count.to_string();
    }
    if let Ok(mut t) = texts.p1().get_single_mut() {
        t.sections[0].value = game_state.gold.to_string();
    }
    if let Ok(mut t) = texts.p2().get_single_mut() {
        t.sections[0].value = format!("{:.1}x", game_state.multiplier);
    }
    if let Ok(mut t) = texts.p3().get_single_mut() {
        t.sections[0].value = format!("SEED {}", world_seed.seed);
    }
    if let Ok(mut t) = texts.p4().get_single_mut() {
        if game_state.cash_out_cooldown > 0.0 {
            t.sections[0].value = format!("COOLDOWN {:.0}s", game_state.cash_out_cooldown.ceil());
            t.sections[0].style.color = ALERT;
        } else {
            t.sections[0].value = "READY".to_string();
            t.sections[0].style.color = GOOD;
        }
    }
}

/// Basket value of the selected uncle, after the multiplier.
pub fn update_basket_value_display(
    uncles_q: Query<&Uncle, With<SelectedUncleMarker>>,
    mut value_text_q: Query<&mut Text, With<CatchValueText>>,
    game_state: Res<GameState>,
) {
    let Ok(mut text) = value_text_q.get_single_mut() else { return };
    text.sections[0].value = match uncles_q.get_single() {
        Ok(uncle) => {
            let total = uncle.basket.total_value();
            let with_mult = (total as f32 * game_state.multiplier) as u32;
            format!("{total}g x {:.1} = {with_mult}g", game_state.multiplier)
        }
        Err(_) => "—".to_string(),
    };
}

fn ui_text(value: impl Into<String>, font: &Handle<Font>, size: f32, color: Color) -> TextBundle {
    TextBundle::from_section(value, TextStyle { font: font.clone(), font_size: size, color })
}

/// Escape chance per second, scaled to fill the risk bar. 0.3/s or more reads as full.
fn risk_fraction(fish: &Fish) -> f32 {
    (fish.calculate_escape_chance() / 0.3).clamp(0.04, 1.0)
}

/// Rebuilds the fish cards for the selected uncle whenever their basket changes.
pub fn update_basket_display(
    uncles_q: Query<&Uncle, With<SelectedUncleMarker>>,
    changed_q: Query<(), (With<SelectedUncleMarker>, Changed<Uncle>)>,
    removed: RemovedComponents<SelectedUncleMarker>,
    ui: Res<UiAssets>,
    mut commands: Commands,
    basket_container: Query<Entity, With<UncleBasketDisplay>>,
    existing_entries: Query<Entity, With<FishFeedEntry>>,
    mut title_q: Query<&mut Text, With<BasketTitleText>>,
    mut initialized: Local<bool>,
    mut sprites: ResMut<FishSprites>,
    mut images: ResMut<Assets<Image>>,
) {
    let selection_lost = !removed.is_empty() && uncles_q.is_empty();
    if changed_q.is_empty() && !selection_lost && *initialized {
        return;
    }
    *initialized = true;
    let Ok(container) = basket_container.get_single() else { return };
    for entry in existing_entries.iter() {
        commands.entity(entry).despawn_recursive();
    }

    let Ok(uncle) = uncles_q.get_single() else {
        if let Ok(mut title) = title_q.get_single_mut() {
            title.sections[0].value = "BASKET".to_string();
            title.sections[0].style.color = TEXT_MUTED;
        }
        commands.entity(container).with_children(|parent| {
            parent.spawn((
                ui_text("Click an uncle on the map\nto open their basket.", &ui.body, 12.0, TEXT_MUTED),
                FishFeedEntry,
            ));
        });
        return;
    };

    if let Ok(mut title) = title_q.get_single_mut() {
        title.sections[0].value = format!(
            "{} {}/{}",
            uncle.uncle_type.name().trim_end_matches(" Uncle").to_uppercase(),
            uncle.basket.fish.len(),
            uncle.basket.capacity
        );
        title.sections[0].style.color = if uncle.basket.is_full() { ALERT } else { TEXT_MUTED };
    }

    if uncle.basket.fish.is_empty() {
        commands.entity(container).with_children(|parent| {
            parent.spawn((ui_text("Nothing biting yet...", &ui.body, 12.0, TEXT_MUTED), FishFeedEntry));
        });
        return;
    }

    for fish in uncle.basket.fish.iter() {
        let rarity = fish.rarity.color();
        let sprite = sprites.get_or_render(fish, &mut images);
        commands.entity(container).with_children(|parent| {
            parent
                .spawn((
                    NodeBundle {
                        style: Style {
                            min_height: Val::Px(58.0),
                            column_gap: Val::Px(10.0),
                            padding: UiRect::new(Val::Px(0.0), Val::Px(10.0), Val::Px(7.0), Val::Px(7.0)),
                            border: UiRect::all(Val::Px(1.0)),
                            ..default()
                        },
                        background_color: RAISED.into(),
                        border_color: BORDER.into(),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        ..default()
                    },
                    FishFeedEntry,
                ))
                .with_children(|card| {
                    // Rarity stripe
                    card.spawn(NodeBundle {
                        style: Style { width: Val::Px(6.0), ..default() },
                        background_color: rarity.into(),
                        border_radius: BorderRadius::left(Val::Px(9.0)),
                        ..default()
                    });
                    // Layered fish sprite at 2x on a deep-water swatch
                    card.spawn(NodeBundle {
                        style: Style {
                            width: Val::Px(SPRITE_W as f32 * 2.0 + 4.0),
                            align_self: AlignSelf::Center,
                            justify_content: JustifyContent::Center,
                            align_items: AlignItems::Center,
                            padding: UiRect::all(Val::Px(2.0)),
                            ..default()
                        },
                        background_color: BG.into(),
                        border_radius: BorderRadius::all(Val::Px(6.0)),
                        ..default()
                    })
                    .with_children(|well| {
                        well.spawn(ImageBundle {
                            style: Style {
                                width: Val::Px(SPRITE_W as f32 * 2.0),
                                height: Val::Px(SPRITE_H as f32 * 2.0),
                                ..default()
                            },
                            image: UiImage::new(sprite),
                            ..default()
                        });
                    });
                    card.spawn(NodeBundle {
                        style: Style {
                            flex_grow: 1.0,
                            flex_direction: FlexDirection::Column,
                            row_gap: Val::Px(3.0),
                            ..default()
                        },
                        ..default()
                    })
                    .with_children(|col| {
                        col.spawn(ui_text(fish.name.clone(), &ui.body_bold, 12.0, TEXT_MAIN));
                        col.spawn(NodeBundle {
                            style: Style { justify_content: JustifyContent::SpaceBetween, ..default() },
                            ..default()
                        })
                        .with_children(|row| {
                            let tier = if fish.synergy {
                                format!("{} · set", fish.rarity.name())
                            } else {
                                fish.rarity.name().to_string()
                            };
                            row.spawn(ui_text(tier, &ui.body, 10.0, rarity));
                            row.spawn(ui_text(format!("{}g", fish.value), &ui.display, 16.0, GOLD));
                        });
                        // Escape risk bar
                        col.spawn(NodeBundle {
                            style: Style { height: Val::Px(5.0), ..default() },
                            background_color: BG.into(),
                            border_radius: BorderRadius::all(Val::Px(3.0)),
                            ..default()
                        })
                        .with_children(|bar| {
                            bar.spawn(NodeBundle {
                                style: Style { width: Val::Percent(risk_fraction(fish) * 100.0), ..default() },
                                background_color: ALERT.into(),
                                border_radius: BorderRadius::all(Val::Px(3.0)),
                                ..default()
                            });
                        });
                    });
                });
        });
    }
}

/// Click a card to choose which uncle to hire.
pub fn handle_uncle_selection(
    interaction_q: Query<(&Interaction, &UncleSelectButton), Changed<Interaction>>,
    mut selected_uncle: ResMut<SelectedUncle>,
) {
    for (interaction, button) in interaction_q.iter() {
        if *interaction == Interaction::Pressed {
            selected_uncle.uncle_type = button.uncle_type;
        }
    }
}

/// Keys 1-3 choose which uncle to hire.
pub fn uncle_hotkeys(keyboard: Res<ButtonInput<KeyCode>>, mut selected_uncle: ResMut<SelectedUncle>) {
    for uncle in UncleType::ALL {
        if keyboard.just_pressed(uncle.hotkey()) {
            selected_uncle.uncle_type = uncle;
        }
    }
}

/// Handles cash out button clicks (selected uncle only)
pub fn handle_cash_out_button(
    interaction_q: Query<&Interaction, (Changed<Interaction>, With<CashOutButton>)>,
    mut uncles_q: Query<&mut Uncle, With<SelectedUncleMarker>>,
    mut game_state: ResMut<GameState>,
) {
    for interaction in interaction_q.iter() {
        if *interaction == Interaction::Pressed {
            if game_state.cash_out_cooldown > 0.0 {
                continue;
            }

            // Cash out selected uncle if any
            if let Ok(mut uncle) = uncles_q.get_single_mut() {
                if uncle.basket.fish.is_empty() {
                    continue;
                }

                let caught_fish = uncle.basket.cash_out();
                let total_value: u32 = caught_fish.iter().map(|f| f.value).sum();
                let gold_earned = (total_value as f32 * game_state.multiplier) as u32;

                game_state.gold += gold_earned;
                game_state.fish_count += caught_fish.len() as u32;
                game_state.multiplier = (game_state.multiplier + 0.1).min(5.0);
                game_state.cash_out_cooldown = 30.0;
            }
        }
    }
}

/// Handles cash out ALL button clicks
pub fn handle_cash_out_all_button(
    interaction_q: Query<&Interaction, (Changed<Interaction>, With<CashOutAllButton>)>,
    mut uncles_q: Query<&mut Uncle>,
    mut game_state: ResMut<GameState>,
) {
    for interaction in interaction_q.iter() {
        if *interaction == Interaction::Pressed {
            if game_state.cash_out_cooldown > 0.0 {
                continue;
            }

            let mut total_fish = 0;
            let mut total_value = 0;

            for mut uncle in uncles_q.iter_mut() {
                if !uncle.basket.fish.is_empty() {
                    let caught_fish = uncle.basket.cash_out();
                    total_fish += caught_fish.len();
                    total_value += caught_fish.iter().map(|f| f.value).sum::<u32>();
                }
            }

            if total_fish > 0 {
                let gold_earned = (total_value as f32 * game_state.multiplier) as u32;
                game_state.gold += gold_earned;
                game_state.fish_count += total_fish as u32;
                game_state.multiplier = (game_state.multiplier + 0.1).min(5.0);
                game_state.cash_out_cooldown = 30.0;
            }
        }
    }
}

fn button_colors(ready: bool, interaction: Interaction, base: Rgb, light: Rgb) -> (Color, Color) {
    if !ready {
        return (RAISED, BORDER);
    }
    let fill = match interaction {
        Interaction::Pressed => palette::color(base).darker(0.08),
        Interaction::Hovered => palette::color(light),
        Interaction::None => palette::color(base),
    };
    (fill, palette::color(light))
}

/// Cash-out buttons: colored when ready, grayed out during the cooldown.
pub fn cash_out_button_visual(
    game_state: Res<GameState>,
    day_night: Res<DayNightCycle>,
    mut buttons: ParamSet<(
        Query<(&Interaction, &mut BackgroundColor, &mut BorderColor), With<CashOutButton>>,
        Query<(&Interaction, &mut BackgroundColor, &mut BorderColor), With<CashOutAllButton>>,
    )>,
) {
    let ready = game_state.cash_out_cooldown <= 0.0 && day_night.cashouts_remaining > 0;
    for (interaction, mut bg, mut border) in buttons.p0().iter_mut() {
        let (f, b) = button_colors(ready, *interaction, GRASS[1], GRASS[3]);
        *bg = f.into();
        *border = b.into();
    }
    for (interaction, mut bg, mut border) in buttons.p1().iter_mut() {
        let (f, b) = button_colors(ready, *interaction, SHALLOW[0], SHALLOW[2]);
        *bg = f.into();
        *border = b.into();
    }
}

/// Hire cards: saffron border on the selected uncle, lighter on hover.
pub fn uncle_button_visual(
    selected: Res<SelectedUncle>,
    mut cards: Query<(&Interaction, &UncleSelectButton, &mut BackgroundColor, &mut BorderColor)>,
) {
    for (interaction, card, mut bg, mut border) in cards.iter_mut() {
        let is_selected = card.uncle_type == selected.uncle_type;
        *border = if is_selected { GOLD } else { BORDER }.into();
        *bg = match (interaction, is_selected) {
            (Interaction::Hovered | Interaction::Pressed, _) => RAISED,
            (_, true) => RAISED,
            _ => PANEL,
        }
        .into();
    }
}

/// Handles new world generation button click (currently unused but ready for future)
pub fn handle_new_world(
    interaction_q: Query<&Interaction, (Changed<Interaction>, With<NewWorldButton>)>,
    mut commands: Commands,
    mut world_seed: ResMut<WorldSeed>,
    mut game_state: ResMut<GameState>,
    mut fishdex: ResMut<FishDex>,
    tiles_q: Query<Entity, With<Tile>>,
    uncles_q: Query<Entity, With<Uncle>>,
) {
    for interaction in interaction_q.iter() {
        if *interaction == Interaction::Pressed {
            world_seed.new_seed();
            game_state.fish_count = 0;
            *fishdex = FishDex::default();
            game_state.gold = 100;
            game_state.multiplier = 1.0;
            game_state.cash_out_cooldown = 0.0;

            for entity in tiles_q.iter() {
                commands.entity(entity).despawn();
            }
            for entity in uncles_q.iter() {
                commands.entity(entity).despawn();
            }
        }
    }
}

/// FishDex progress in the right panel.
pub fn update_fishdex_display(
    fishdex: Res<FishDex>,
    catalog: Res<PartCatalog>,
    mut text_q: Query<&mut Text, With<FishDexText>>,
) {
    if !fishdex.is_changed() {
        return;
    }
    let Ok(mut text) = text_q.get_single_mut() else { return };
    let best = match &fishdex.best_catch {
        Some((name, value)) => format!("{name} ({value}g)"),
        None => "none yet".to_string(),
    };
    text.sections[0].value = format!(
        "{} / {} combos discovered\nBest: {}",
        fishdex.discovered_signatures.len(),
        catalog.combination_count(),
        best,
    );
}
