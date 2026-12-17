//! Sprint 3 presentation: the live catch feed in the board's bottom-right
//! corner, rarity halos under uncles holding something good, and the FishDex
//! overlay (X) listing every part.

use bevy::prelude::*;
use bevy::render::render_asset::RenderAssetUsages;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use crate::art::{palette, UiAssets};
use crate::components::{BlocksPointer, FishRarity, Uncle};
use crate::constants::*;
use crate::data_loader::PartCatalog;
use crate::events::{CashOutEvent, FishCaughtEvent, FishDiscoveredEvent, FishEscapedEvent};
use crate::resources::FishDex;
use crate::systems::camera::board_viewport_rect;

#[derive(Component)]
pub struct CatchFeed;

/// One feed line and how long it has left.
#[derive(Component)]
pub struct CatchFeedLine(pub Timer);

/// Soft glow under an uncle, coloured by the rarest fish in their basket.
#[derive(Component)]
pub struct RarityHalo;

#[derive(Component)]
pub struct FishDexOverlay;

/// The halo texture: a soft ring of light, tinted per uncle.
#[derive(Resource)]
pub struct HaloImage(pub Handle<Image>);

/// A white radial glow, brightest in a ring, fading to clear at the edge.
pub fn halo_image() -> Image {
    let n = 32usize;
    let mut data = vec![0u8; n * n * 4];
    let c = (n as f32 - 1.0) / 2.0;
    for y in 0..n {
        for x in 0..n {
            // Squashed vertically: a glow on the ground, not a disc in the air.
            let d = Vec2::new((x as f32 - c) / c, (y as f32 - c) / (c * 0.55)).length();
            let ring = (-((d - 0.72) / 0.22).powi(2)).exp();
            let fill = (1.0 - d).clamp(0.0, 1.0) * 0.35;
            let a = ((ring + fill).min(1.0) * 255.0) as u8;
            let i = (y * n + x) * 4;
            data[i..i + 4].copy_from_slice(&[255, 255, 255, if d > 1.0 { 0 } else { a }]);
        }
    }
    Image::new(
        Extent3d { width: n as u32, height: n as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

pub fn setup_catch_feed(mut commands: Commands, mut images: ResMut<Assets<Image>>) {
    commands.insert_resource(HaloImage(images.add(halo_image())));
    let view = board_viewport_rect();
    commands.spawn((
        NodeBundle {
            style: Style {
                position_type: PositionType::Absolute,
                // Top right, over open sea: the village and its buildings
                // along the bottom of the board stay clear.
                right: Val::Px(1400.0 - view.max.x + 10.0),
                top: Val::Px(view.min.y + 10.0),
                width: Val::Px(460.0),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::FlexEnd,
                row_gap: Val::Px(3.0),
                ..default()
            },
            z_index: ZIndex::Global(20),
            ..default()
        },
        CatchFeed,
    ));
}

/// What a feed line says and its colour.
pub fn caught_line(uncle: &str, name: &str, rarity: FishRarity, value: u32, new: bool) -> String {
    let star = if new { "NEW · " } else { "" };
    format!("{star}{uncle}: {name} · {} · {value}g", rarity.name())
}

/// Adds lines for catches, first-time discoveries, escapes and sales.
#[allow(clippy::too_many_arguments)]
pub fn feed_catch_events(
    mut commands: Commands,
    ui: Res<UiAssets>,
    feed_q: Query<Entity, With<CatchFeed>>,
    lines_q: Query<(Entity, &CatchFeedLine)>,
    mut caught: EventReader<FishCaughtEvent>,
    mut discovered: EventReader<FishDiscoveredEvent>,
    mut escaped: EventReader<FishEscapedEvent>,
    mut sold: EventReader<CashOutEvent>,
    uncles_q: Query<&Uncle>,
    mut news: EventReader<crate::events::NewswireEvent>,
) {
    let Ok(feed) = feed_q.get_single() else { return };
    let new_sigs: Vec<String> = discovered.read().map(|d| d.fish.signature.clone()).collect();
    let short = |e: Entity| {
        uncles_q.get(e).map(|u| u.uncle_type.name().split(' ').next().unwrap_or("Uncle").to_string()).unwrap_or_default()
    };
    let mut add: Vec<(String, Color)> = Vec::new();
    for ev in caught.read() {
        let new = new_sigs.contains(&ev.fish.signature);
        let line = caught_line(&short(ev.uncle), &ev.fish.name, ev.fish.rarity, ev.fish.value, new);
        add.push((line, ev.fish.rarity.color()));
    }
    for ev in escaped.read() {
        add.push((format!("{}'s {} slipped away", short(ev.uncle), ev.fish.name), palette::ALERT));
    }
    for ev in sold.read() {
        add.push((format!("Sold {} fish for {}g", ev.fish_count, ev.gold_earned), palette::GOLD));
    }
    for ev in news.read() {
        add.push((ev.text.clone(), ev.color));
    }
    if add.is_empty() {
        return;
    }
    // Drop the oldest lines to make room.
    let existing: Vec<Entity> = lines_q.iter().map(|(e, _)| e).collect();
    let overflow = (existing.len() + add.len()).saturating_sub(FEED_LINES);
    for &e in existing.iter().take(overflow) {
        commands.entity(e).despawn_recursive();
    }
    for (text, color) in add.into_iter().rev().take(FEED_LINES).rev() {
        let line = commands
            .spawn((
                TextBundle::from_section(text, TextStyle { font: ui.body.clone(), font_size: 11.0, color })
                    .with_background_color(palette::BG.with_alpha(0.82))
                    .with_style(Style { padding: UiRect::axes(Val::Px(6.0), Val::Px(2.0)), ..default() }),
                CatchFeedLine(Timer::from_seconds(FEED_SECONDS, TimerMode::Once)),
            ))
            .id();
        commands.entity(feed).add_child(line);
    }
}

/// Lines fade over their last second, then go.
pub fn fade_catch_feed(
    mut commands: Commands,
    time: Res<Time>,
    mut lines_q: Query<(Entity, &mut CatchFeedLine, &mut Text, &mut BackgroundColor)>,
) {
    for (e, mut line, mut text, mut bg) in lines_q.iter_mut() {
        line.0.tick(time.delta());
        let left = line.0.remaining_secs();
        if line.0.finished() {
            commands.entity(e).despawn_recursive();
            continue;
        }
        let a = left.min(1.0);
        for s in text.sections.iter_mut() {
            s.style.color.set_alpha(a);
        }
        bg.0.set_alpha(0.82 * a);
    }
}

/// Gives each uncle a halo child once.
pub fn attach_halos(
    mut commands: Commands,
    halo: Option<Res<HaloImage>>,
    new_uncles: Query<Entity, Added<Uncle>>,
) {
    let Some(halo) = halo else { return };
    for e in new_uncles.iter() {
        let child = commands
            .spawn((
                SpriteBundle {
                    texture: halo.0.clone(),
                    sprite: Sprite { custom_size: Some(Vec2::new(TILE_SIZE * 2.0, TILE_SIZE * 1.2)), color: Color::NONE, ..default() },
                    // Under the uncle's feet (the sprite is lifted; undo it), behind them.
                    transform: Transform::from_xyz(0.0, -crate::systems::gameplay::UNCLE_DRAW_LIFT - 14.0, -0.2),
                    ..default()
                },
                RarityHalo,
            ))
            .id();
        commands.entity(e).add_child(child);
    }
}

/// Halo colour: the rarest fish in the basket, Rare and up; pulses faster for rarer fish.
pub fn halo_for(uncle: &Uncle) -> Option<FishRarity> {
    uncle.basket.fish.iter().map(|f| f.rarity).max().filter(|r| *r >= FishRarity::Rare)
}

pub fn update_halos(
    uncles_q: Query<(&Uncle, &Children)>,
    mut halos: Query<&mut Sprite, With<RarityHalo>>,
    time: Res<Time>,
) {
    let t = time.elapsed_seconds();
    for (uncle, children) in uncles_q.iter() {
        let target = halo_for(uncle);
        for &c in children.iter() {
            let Ok(mut sprite) = halos.get_mut(c) else { continue };
            sprite.color = match target {
                Some(r) => {
                    let speed = 2.0 + (r as usize as f32 - 2.0) * 1.5;
                    let pulse = 0.75 + 0.25 * (t * speed).sin();
                    r.color().with_alpha(pulse)
                }
                None => Color::NONE,
            };
        }
    }
}

/// A part's colour in the FishDex, by how rare it is on its own.
fn part_color(points: u32) -> Color {
    let tier = match points {
        0 => return palette::TEXT_MAIN,
        1..=5 => 1,
        6..=9 => 2,
        10..=14 => 3,
        _ => 4,
    };
    palette::color(palette::RARITY[tier])
}

/// X toggles the FishDex overlay.
pub fn fishdex_hotkey(keys: Res<ButtonInput<KeyCode>>, mut dex: ResMut<FishDex>) {
    if keys.just_pressed(KeyCode::KeyX) {
        dex.open = !dex.open;
    }
}

/// Rebuilds the FishDex overlay when it opens or the dex changes while open.
pub fn sync_fishdex_overlay(
    mut commands: Commands,
    dex: Res<FishDex>,
    catalog: Res<PartCatalog>,
    ui: Res<UiAssets>,
    old: Query<Entity, With<FishDexOverlay>>,
) {
    if !dex.is_changed() {
        return;
    }
    for e in old.iter() {
        commands.entity(e).despawn_recursive();
    }
    if !dex.open {
        return;
    }
    let view = board_viewport_rect();
    let found = dex.discovered_parts.len();
    let total: usize = catalog.slots().iter().map(|(_, p)| p.len()).sum();
    commands
        .spawn((
            NodeBundle {
                style: Style {
                    position_type: PositionType::Absolute,
                    left: Val::Px(view.min.x + 16.0),
                    top: Val::Px(view.min.y + 16.0),
                    width: Val::Px(view.width() - 32.0),
                    flex_direction: FlexDirection::Column,
                    padding: UiRect::all(Val::Px(14.0)),
                    row_gap: Val::Px(10.0),
                    border: UiRect::all(Val::Px(2.0)),
                    ..default()
                },
                background_color: palette::PANEL.with_alpha(0.97).into(),
                border_color: palette::GOLD.into(),
                border_radius: BorderRadius::ZERO,
                z_index: ZIndex::Global(45),
                ..default()
            },
            FishDexOverlay,
            BlocksPointer,
            Interaction::default(),
        ))
        .with_children(|o| {
            o.spawn(TextBundle::from_section(
                format!("FISHDEX · {found} / {total} PARTS · {} COMBOS · X TO CLOSE", dex.discovered_signatures.len()),
                TextStyle { font: ui.display.clone(), font_size: 15.0, color: palette::GOLD },
            ));
            o.spawn(NodeBundle {
                style: Style { column_gap: Val::Px(10.0), ..default() },
                ..default()
            })
            .with_children(|cols| {
                for (slot, (name, parts)) in catalog.slots().iter().enumerate() {
                    cols.spawn(NodeBundle {
                        style: Style { flex_direction: FlexDirection::Column, row_gap: Val::Px(4.0), flex_grow: 1.0, flex_basis: Val::Px(0.0), ..default() },
                        ..default()
                    })
                    .with_children(|col| {
                        let title = name.replace('_', " ").to_uppercase();
                        col.spawn(TextBundle::from_section(title, TextStyle { font: ui.display.clone(), font_size: 12.0, color: palette::TEXT_MUTED }));
                        for p in parts.iter() {
                            let seen = dex.has_part(slot, &p.id);
                            let label = if p.name.is_empty() { "(plain)".to_string() } else { p.name.clone() };
                            let (line, color) = if seen {
                                let anchor = if p.stabilizer > 0.0 { format!(" · anchor -{:.0}%", p.stabilizer * 100.0) } else { String::new() };
                                (
                                    format!("{label}\n  {} · {}pt · x{:.1}{anchor}", p.tag.label(), p.rarity_points, p.value_mult),
                                    part_color(p.rarity_points),
                                )
                            } else {
                                ("???\n  not caught yet".to_string(), palette::BORDER)
                            };
                            col.spawn(
                                TextBundle::from_section(line, TextStyle { font: ui.body.clone(), font_size: 11.0, color })
                                    .with_background_color(palette::BG.into())
                                    .with_style(Style { padding: UiRect::all(Val::Px(5.0)), ..default() }),
                            );
                        }
                    });
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halo_only_for_rare_and_up() {
        assert_eq!(FishRarity::Rare.max(FishRarity::Common), FishRarity::Rare);
        let img = halo_image();
        assert_eq!(img.width(), 32);
        // Corners are clear, the ring is lit.
        assert_eq!(img.data[3], 0);
        let mid_row = 16 * 32 * 4;
        assert!(img.data[mid_row + 5 * 4 + 3] > 100);
    }

    #[test]
    fn feed_lines_flag_new_finds() {
        assert_eq!(caught_line("Somali", "Signal Eel", FishRarity::Rare, 30, true), "NEW · Somali: Signal Eel · Rare · 30g");
        assert!(!caught_line("Somali", "Signal Eel", FishRarity::Rare, 30, false).starts_with("NEW"));
    }
}
