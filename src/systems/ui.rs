use bevy::prelude::*;
use crate::art::palette::{self, *};
use crate::art::UiAssets;
use crate::art::fish::{FishSprites, SPRITE_H, SPRITE_W};
use crate::components::*;
use crate::data_loader::PartCatalog;
use crate::constants::*;
use crate::resources::{
    ActiveLoreEvent, BuildSelection, FishDex, GameState, LoreEventDirector, SelectedBuild, ShrimpMarket,
    WorldSeed,
};

/// What the selected uncle is up to, for the line under the cash-out buttons.
fn uncle_status(uncle: Option<&Uncle>) -> (String, Color) {
    match uncle {
        None => ("Select an uncle to send them to market".into(), BORDER),
        Some(u) => match u.state {
            UncleState::ToMarket => (format!("Walking to market · fish safe · {} tiles", u.path.len()), GOLD),
            UncleState::Returning => (format!("Heading home · {} tiles", u.path.len()), TEXT_MUTED),
            UncleState::Fishing if u.basket.fish.is_empty() => ("Fishing · basket empty".into(), TEXT_MUTED),
            UncleState::Fishing => ("Ready to walk to market".into(), GOOD),
        },
    }
}

/// Top bar numbers, seed and the selected uncle's status line.
pub fn update_ui_system(
    game_state: Res<GameState>,
    world_seed: Res<WorldSeed>,
    selected_q: Query<&Uncle, With<SelectedUncleMarker>>,
    mut texts: ParamSet<(
        Query<&mut Text, With<FishCountText>>,
        Query<&mut Text, With<GoldCountText>>,
        Query<&mut Text, With<MultiplierText>>,
        Query<&mut Text, With<SeedText>>,
        Query<&mut Text, With<UncleStatusText>>,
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
        let (value, color) = uncle_status(selected_q.get_single().ok());
        if t.sections[0].value != value {
            t.sections[0].value = value;
        }
        t.sections[0].style.color = color;
    }
}

/// Basket value of the selected uncle, after the multiplier.
pub fn update_basket_value_display(
    uncles_q: Query<&Uncle, With<SelectedUncleMarker>>,
    mut value_text_q: Query<&mut Text, With<CatchValueText>>,
    game_state: Res<GameState>,
    director: Res<LoreEventDirector>,
    demand: Res<crate::resources::MarketDemand>,
    progress: Res<crate::resources::Progress>,
) {
    let Ok(mut text) = value_text_q.get_single_mut() else { return };
    let crash = director.cash_out_mult() * demand.value();
    text.sections[0].value = match uncles_q.get_single() {
        Ok(uncle) => {
            let total = uncle.basket.total_value();
            let (haul, _) = crate::components::haul_multiplier(&uncle.basket.fish);
            let with_mult = crate::systems::gameplay::sale_value(total, haul, game_state.multiplier * progress.relic_mult(), crash);
            format!("{total}g x{haul:.2} haul x{:.1} x{crash:.2} demand = {with_mult}g", game_state.multiplier)
        }
        Err(_) => "—".to_string(),
    };
}

fn ui_text(value: impl Into<String>, font: &Handle<Font>, size: f32, color: Color) -> TextBundle {
    TextBundle::from_section(value, TextStyle { font: font.clone(), font_size: size, color })
}

/// Escape odds over the next 10s fill the risk bar; a thrashing fish is full.
fn risk_fraction(fish: &Fish) -> f32 {
    if fish.thrash.is_some() {
        return 1.0;
    }
    (fish.escape_odds(1.0) / 0.5).clamp(0.04, 1.0)
}

/// Rebuilds the fish cards for the selected uncle when the basket's contents
/// change (a catch, an escape, a release, a cash-out, another uncle selected).
/// Risk bars move every frame, so `update_risk_bars` fills those in place.
#[allow(clippy::too_many_arguments)]
pub fn update_basket_display(
    uncles_q: Query<(Entity, &Uncle), With<SelectedUncleMarker>>,
    ui: Res<UiAssets>,
    mut commands: Commands,
    basket_container: Query<Entity, With<UncleBasketDisplay>>,
    existing_entries: Query<Entity, With<FishFeedEntry>>,
    mut title_q: Query<&mut Text, With<BasketTitleText>>,
    mut shown: Local<Option<String>>,
    mut sprites: ResMut<FishSprites>,
    mut images: ResMut<Assets<Image>>,
) {
    // What the panel shows: which uncle, and which fish in which order.
    let key = match uncles_q.get_single() {
        Ok((e, u)) => format!("{e:?}|{}|{}", u.basket.capacity, u.basket.fish.iter().map(|f| f.signature.as_str()).collect::<Vec<_>>().join(",")),
        Err(_) => "none".to_string(),
    };
    if shown.as_deref() == Some(key.as_str()) {
        return;
    }
    *shown = Some(key);
    let selected = uncles_q.get_single().ok().map(|(_, u)| u);
    let Ok(container) = basket_container.get_single() else { return };
    for entry in existing_entries.iter() {
        commands.entity(entry).despawn_recursive();
    }

    let Some(uncle) = selected else {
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

    for (index, fish) in uncle.basket.fish.iter().enumerate() {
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
                        // Escape risk bar, and the button to let this fish go
                        col.spawn(NodeBundle {
                            style: Style { align_items: AlignItems::Center, column_gap: Val::Px(8.0), ..default() },
                            ..default()
                        })
                        .with_children(|row| {
                            row.spawn(NodeBundle {
                                style: Style { height: Val::Px(5.0), flex_grow: 1.0, ..default() },
                                background_color: BG.into(),
                                border_radius: BorderRadius::all(Val::Px(3.0)),
                                ..default()
                            })
                            .with_children(|bar| {
                                bar.spawn((
                                    NodeBundle {
                                        style: Style { width: Val::Percent(risk_fraction(fish) * 100.0), ..default() },
                                        background_color: ALERT.into(),
                                        border_radius: BorderRadius::all(Val::Px(3.0)),
                                        ..default()
                                    },
                                    RiskBarFill(index),
                                ));
                            });
                            row.spawn((
                                ButtonBundle {
                                    style: Style {
                                        padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)),
                                        border: UiRect::all(Val::Px(1.0)),
                                        ..default()
                                    },
                                    background_color: BG.into(),
                                    border_color: BORDER.into(),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    ..default()
                                },
                                RemoveFishButton { fish_index: index },
                            ))
                            .with_children(|b| {
                                b.spawn(ui_text("LET GO", &ui.display, 10.0, TEXT_MUTED));
                            });
                        });
                    });
                });
        });
    }
}

/// Click a card to choose which uncle to hire.
pub fn handle_uncle_selection(
    uncle_q: Query<(&Interaction, &UncleSelectButton), Changed<Interaction>>,
    pond_q: Query<&Interaction, (Changed<Interaction>, With<ShrimpPondButton>)>,
    mut selected: ResMut<SelectedBuild>,
) {
    for (interaction, button) in uncle_q.iter() {
        if *interaction == Interaction::Pressed {
            selected.0 = BuildSelection::Uncle(button.uncle_type);
        }
    }
    if pond_q.iter().any(|i| *i == Interaction::Pressed) {
        selected.0 = BuildSelection::ShrimpPond;
    }
}

/// Keys 1-4 choose which uncle to hire; 5 pond, 6 road, 7 stable, 8 drone pad.
pub fn uncle_hotkeys(keyboard: Res<ButtonInput<KeyCode>>, mut selected: ResMut<SelectedBuild>) {
    for uncle in UncleType::ALL {
        if keyboard.just_pressed(uncle.hotkey()) {
            selected.0 = BuildSelection::Uncle(uncle);
        }
    }
    if keyboard.just_pressed(KeyCode::Digit5) {
        selected.0 = BuildSelection::ShrimpPond;
    }
    if keyboard.just_pressed(KeyCode::Digit6) {
        selected.0 = BuildSelection::Road;
    }
    if keyboard.just_pressed(KeyCode::Digit7) {
        selected.0 = BuildSelection::Stable;
    }
    if keyboard.just_pressed(KeyCode::Digit8) {
        selected.0 = BuildSelection::DronePad;
    }
    if keyboard.just_pressed(KeyCode::Digit9) {
        selected.0 = BuildSelection::KerimovHq;
    }
    if keyboard.just_pressed(KeyCode::Digit0) {
        selected.0 = BuildSelection::Launcher;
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

/// Market buttons: colored when someone can go, grayed out otherwise.
pub fn cash_out_button_visual(
    uncles_q: Query<(&Uncle, Has<SelectedUncleMarker>)>,
    mut buttons: ParamSet<(
        Query<(&Interaction, &mut BackgroundColor, &mut BorderColor), With<CashOutButton>>,
        Query<(&Interaction, &mut BackgroundColor, &mut BorderColor), With<CashOutAllButton>>,
    )>,
) {
    let can_go = |u: &Uncle| u.state == UncleState::Fishing && !u.basket.fish.is_empty();
    let selected_ready = uncles_q.iter().any(|(u, sel)| sel && can_go(u));
    let any_ready = uncles_q.iter().any(|(u, _)| can_go(u));
    for (interaction, mut bg, mut border) in buttons.p0().iter_mut() {
        let (f, b) = button_colors(selected_ready, *interaction, GRASS[1], GRASS[3]);
        *bg = f.into();
        *border = b.into();
    }
    for (interaction, mut bg, mut border) in buttons.p1().iter_mut() {
        let (f, b) = button_colors(any_ready, *interaction, SHALLOW[0], SHALLOW[2]);
        *bg = f.into();
        *border = b.into();
    }
}

/// Hire cards: saffron border on the selected uncle, lighter on hover.
pub fn uncle_button_visual(
    selected: Res<SelectedBuild>,
    mut uncle_cards: Query<(&Interaction, &UncleSelectButton, &mut BackgroundColor, &mut BorderColor)>,
    mut pond_card: Query<(&Interaction, &mut BackgroundColor, &mut BorderColor), (With<ShrimpPondButton>, Without<UncleSelectButton>)>,
) {
    let paint = |interaction: &Interaction, is_selected: bool, bg: &mut BackgroundColor, border: &mut BorderColor| {
        *border = if is_selected { GOLD } else { BORDER }.into();
        *bg = match (interaction, is_selected) {
            (Interaction::Hovered | Interaction::Pressed, _) | (_, true) => RAISED,
            _ => PANEL,
        }
        .into();
    };
    for (interaction, card, mut bg, mut border) in uncle_cards.iter_mut() {
        paint(interaction, selected.0 == BuildSelection::Uncle(card.uncle_type), &mut bg, &mut border);
    }
    for (interaction, mut bg, mut border) in pond_card.iter_mut() {
        paint(interaction, selected.0 == BuildSelection::ShrimpPond, &mut bg, &mut border);
    }
}

/// Shrimp Index V3 panel: biomass, price and trend, sparkline, button states.
pub fn update_shrimp_market_ui(
    market: Res<ShrimpMarket>,
    mut texts: ParamSet<(
        Query<&mut Text, With<BiomassText>>,
        Query<&mut Text, With<ShrimpPriceText>>,
        Query<&mut Text, With<ShrimpTrendText>>,
        Query<&mut Text, With<SellShrimpValueText>>,
        Query<&mut Text, With<ChumStatusText>>,
    )>,
    mut bars: Query<(&PriceSparkBar, &mut Style, &mut BackgroundColor), Without<ChumBarFill>>,
    mut chum_fill: Query<&mut Style, With<ChumBarFill>>,
    mut sell_btn: Query<(&Interaction, &mut BackgroundColor, &mut BorderColor), (With<SellShrimpButton>, Without<PriceSparkBar>)>,
    mut chum_btn: Query<
        (&Interaction, &mut BackgroundColor, &mut BorderColor),
        (With<ChumButton>, Without<SellShrimpButton>, Without<PriceSparkBar>),
    >,
) {
    if !market.is_changed() {
        return;
    }
    let price = market.index_v3_price;
    let prev = market.price_history.iter().rev().nth(1).copied().unwrap_or(price);

    if let Ok(mut t) = texts.p0().get_single_mut() {
        t.sections[0].value = format!("{:.1}t", market.biomass_tons);
    }
    if let Ok(mut t) = texts.p1().get_single_mut() {
        t.sections[0].value = format!("{price:.2}");
    }
    if let Ok(mut t) = texts.p2().get_single_mut() {
        let (arrow, color) = if price > prev + 0.005 {
            ("▲", GOOD)
        } else if price < prev - 0.005 {
            ("▼", ALERT)
        } else {
            ("-", TEXT_MUTED)
        };
        t.sections[0].value = arrow.to_string();
        t.sections[0].style.color = color;
    }
    let value = market.futures_value();
    if let Ok(mut t) = texts.p3().get_single_mut() {
        t.sections[0].value = if value > 0 { format!("= {value}g now") } else { "nothing to sell".to_string() };
        t.sections[0].style.color = if value > 0 { GOLD } else { TEXT_MUTED };
    }
    let chum_ready = market.biomass_tons >= CHUM_COST_TONS;
    if let Ok(mut t) = texts.p4().get_single_mut() {
        if market.chum_buff_remaining > 0.0 {
            t.sections[0].value = format!("ACTIVE · {:.0}s left", market.chum_buff_remaining.ceil());
            t.sections[0].style.color = CORAL;
        } else {
            t.sections[0].value =
                format!("{:.0}t · +{:.2} luck {:.0}s", CHUM_COST_TONS, CHUM_LUCK_BONUS, CHUM_DURATION_SECONDS);
            t.sections[0].style.color = if chum_ready { TEXT_MAIN } else { TEXT_MUTED };
        }
    }

    // Sparkline: bar height spans the price band; the newest bar is lit.
    let last = market.price_history.len().saturating_sub(1);
    for (bar, mut style, mut bg) in bars.iter_mut() {
        let Some(&p) = market.price_history.get(bar.0) else { continue };
        let t = ((p - SHRIMP_PRICE_MIN) / (SHRIMP_PRICE_MAX - SHRIMP_PRICE_MIN)).clamp(0.0, 1.0);
        style.height = Val::Percent(12.0 + 88.0 * t);
        *bg = if bar.0 == last { GOLD } else if t > 0.5 { palette::color(SHALLOW[1]) } else { BORDER }.into();
    }

    if let Ok(mut style) = chum_fill.get_single_mut() {
        style.width = Val::Percent((market.chum_buff_remaining / CHUM_DURATION_SECONDS).min(1.0) * 100.0);
    }

    let paint = |interaction: &Interaction, enabled: bool, fill: Color, bg: &mut BackgroundColor, border: &mut BorderColor| {
        let hovered = matches!(interaction, Interaction::Hovered | Interaction::Pressed);
        *bg = if enabled { fill } else { PANEL }.into();
        *border = if enabled && hovered { GOLD } else if enabled { fill } else { BORDER }.into();
    };
    if let Ok((interaction, mut bg, mut border)) = sell_btn.get_single_mut() {
        paint(interaction, value > 0, palette::color(SHALLOW[0]), &mut bg, &mut border);
    }
    if let Ok((interaction, mut bg, mut border)) = chum_btn.get_single_mut() {
        paint(interaction, chum_ready, palette::color(SHRIMP[0]), &mut bg, &mut border);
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
    ponds_q: Query<Entity, With<ShrimpPond>>,
    mut market: ResMut<ShrimpMarket>,
) {
    for interaction in interaction_q.iter() {
        if *interaction == Interaction::Pressed {
            world_seed.new_seed();
            game_state.fish_count = 0;
            *fishdex = FishDex::default();
            game_state.gold = 100;
            game_state.multiplier = 1.0;

            for entity in tiles_q.iter() {
                commands.entity(entity).despawn();
            }
            for entity in uncles_q.iter() {
                commands.entity(entity).despawn();
            }
            for entity in ponds_q.iter() {
                commands.entity(entity).despawn();
            }
            *market = ShrimpMarket::default();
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
    let parts_total: usize = catalog.slots().iter().map(|(_, p)| p.len()).sum();
    text.sections[0].value = format!(
        "{} / {} combos · {} / {} parts\nBest: {}\nX opens the FishDex",
        fishdex.discovered_signatures.len(),
        catalog.combination_count(),
        fishdex.discovered_parts.len(),
        parts_total,
        best,
    );
}

/// Lore banner: icon, title and detail for the running event, and a bar for
/// the time left in it (or, when calm, the time until the next one).
pub fn update_lore_banner(
    director: Res<LoreEventDirector>,
    ui: Res<UiAssets>,
    mut icon_q: Query<&mut UiImage, With<LoreIcon>>,
    mut texts: ParamSet<(Query<&mut Text, With<LoreTitleText>>, Query<&mut Text, With<LoreDetailText>>)>,
    mut fill_q: Query<(&mut Style, &mut BackgroundColor), With<LoreBarFill>>,
    mut banner_q: Query<&mut BorderColor, With<LoreBanner>>,
) {
    let event = director.current_event;
    let accent = palette::color(crate::art::lore::accent(event));
    let calm = event == ActiveLoreEvent::None;
    let left = director.seconds_left();

    if let Ok(mut image) = icon_q.get_single_mut() {
        let want = &ui.lore_icons[&event];
        if image.texture != *want {
            image.texture = want.clone();
        }
    }
    if let Ok(mut t) = texts.p0().get_single_mut() {
        let title = if calm {
            format!("AZTECH NEWSWIRE · {} · next event in {:.0}s", event.title(), left.ceil())
        } else {
            format!("AZTECH NEWSWIRE · {} · {:.0}s", event.title(), left.ceil())
        };
        if t.sections[0].value != title {
            t.sections[0].value = title;
        }
        t.sections[0].style.color = accent;
    }
    if let Ok(mut t) = texts.p1().get_single_mut() {
        if t.sections[0].value != event.detail() {
            t.sections[0].value = event.detail().to_string();
        }
    }
    if let Ok((mut style, mut bg)) = fill_q.get_single_mut() {
        let total = if calm {
            director.next_event_cooldown.duration().as_secs_f32()
        } else {
            director.event_timer.duration().as_secs_f32()
        };
        let frac = if total > 0.0 { left / total } else { 0.0 };
        style.width = Val::Percent(frac.clamp(0.0, 1.0) * 100.0);
        *bg = if calm { BORDER } else { accent }.into();
    }
    if let Ok(mut border) = banner_q.get_single_mut() {
        *border = if calm { BORDER } else { accent }.into();
    }
}

/// Fills each card's risk bar as its fish gets restless, without rebuilding the card.
pub fn update_risk_bars(
    uncles_q: Query<&Uncle, With<SelectedUncleMarker>>,
    mut bars: Query<(&RiskBarFill, &mut Style)>,
) {
    let Ok(uncle) = uncles_q.get_single() else { return };
    for (bar, mut style) in bars.iter_mut() {
        if let Some(fish) = uncle.basket.fish.get(bar.0) {
            // A sprinting uncle holds the basket tight: the bars empty out.
            let risk = if uncle.sprinting { 0.0 } else { risk_fraction(fish) };
            let width = Val::Percent(risk * 100.0);
            if style.width != width {
                style.width = width;
            }
        }
    }
}

/// "LET GO" on a fish card releases that fish back into the water.
pub fn handle_let_go_buttons(
    buttons: Query<(&Interaction, &RemoveFishButton), Changed<Interaction>>,
    mut uncles_q: Query<(Entity, &mut Uncle), With<SelectedUncleMarker>>,
    mut released: EventWriter<crate::events::FishDiscardedEvent>,
) {
    let Some(index) = buttons.iter().find(|(i, _)| **i == Interaction::Pressed).map(|(_, b)| b.fish_index) else {
        return;
    };
    let Ok((entity, mut uncle)) = uncles_q.get_single_mut() else { return };
    if let Some(fish) = uncle.basket.remove_fish(index) {
        released.send(crate::events::FishDiscardedEvent { uncle: entity, fish });
    }
}

/// Hover highlight for the LET GO buttons.
pub fn let_go_button_visual(
    mut buttons: Query<(&Interaction, &mut BorderColor, &Children), (With<RemoveFishButton>, Changed<Interaction>)>,
    mut texts: Query<&mut Text>,
) {
    for (interaction, mut border, children) in buttons.iter_mut() {
        let hot = matches!(interaction, Interaction::Hovered | Interaction::Pressed);
        *border = if hot { ALERT } else { BORDER }.into();
        for &child in children.iter() {
            if let Ok(mut t) = texts.get_mut(child) {
                t.sections[0].style.color = if hot { TEXT_MAIN } else { TEXT_MUTED };
            }
        }
    }
}

/// Demand and Ghost Army readouts on the lore banner.
pub fn update_demand_ui(
    demand: Res<crate::resources::MarketDemand>,
    director: Res<LoreEventDirector>,
    ghost: Res<crate::resources::GhostArmy>,
    time: Res<Time>,
    mut texts: ParamSet<(Query<&mut Text, With<DemandText>>, Query<&mut Text, With<GhostMeterText>>)>,
) {
    let value = director.cash_out_mult() * demand.value();
    if let Ok(mut t) = texts.p0().get_single_mut() {
        let rebound = demand.rebound_left > 0.0 && demand.rebound_peak > demand.walk;
        t.sections[0].value = if rebound { format!("REBOUND {value:.2}x") } else { format!("DEMAND {value:.2}x") };
        t.sections[0].style.color = if value >= 1.5 {
            GOLD
        } else if value >= 1.0 {
            GOOD
        } else {
            ALERT
        };
    }
    if let Ok(mut t) = texts.p1().get_single_mut() {
        let pct = (ghost.charge * 100.0).round() as u32;
        let filled = (ghost.charge * 10.0).floor() as usize;
        let bar: String = (0..10).map(|i| if i < filled { '|' } else { '.' }).collect();
        t.sections[0].value = if ghost.ready() {
            "GHOST ARMY READY · press G".to_string()
        } else {
            format!("GHOST ARMY [{bar}] {pct}%")
        };
        let blink = (time.elapsed_seconds() * 3.0) as i32 % 2 == 0;
        t.sections[0].style.color = if ghost.ready() && blink { GOLD } else if ghost.ready() { TEXT_MAIN } else { TEXT_MUTED };
    }
}
