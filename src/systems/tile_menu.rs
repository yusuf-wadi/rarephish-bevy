//! Right-click tile menu: what you can do on the tile under the cursor.

use bevy::prelude::*;
use crate::art::{palette, UiAssets, WorldArt};
use crate::components::{
    BlocksPointer, MarketTile, SelectedUncleMarker, ShrimpPond, TileAction, TileMenuButton, TileMenuRoot, TileType,
    Uncle, UncleMood, UncleTrip, UncleType,
};
use crate::constants::*;
use crate::events::{FishDiscardedEvent, HaulDispatchedEvent, ShrimpPondBuiltEvent, TileActionEvent, UncleWokenEvent};
use crate::resources::{GameState, Pointer, TileGrid, TileMenu};
use crate::systems::gameplay::{send_to_market, tile_taken, try_dig_pond, try_hire, uncle_at, wake_uncle};

/// Right-click opens the menu for that tile; Escape, or a left click off the
/// menu, closes it.
pub fn tile_menu_input(
    mouse: Res<ButtonInput<MouseButton>>,
    keys: Res<ButtonInput<KeyCode>>,
    pointer: Res<Pointer>,
    mut menu: ResMut<TileMenu>,
) {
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

/// One menu entry: label, the price or note on the right, and the action if it's
/// available (None draws it greyed out).
struct Entry(String, String, Option<TileAction>);

/// The entries a tile offers right now.
fn entries_for(
    tile: UVec2,
    world: Vec2,
    grid: &TileGrid,
    gold: u32,
    uncles: &[(Entity, &Uncle)],
    taken: bool,
    is_market: bool,
    pond: Option<&ShrimpPond>,
) -> (String, Vec<Entry>) {
    if let Some(e) = uncle_at(uncles, world, tile) {
        let uncle = uncles.iter().find(|(id, _)| *id == e).unwrap().1;
        let fishing = uncle.trip == UncleTrip::Fishing;
        let has_fish = !uncle.basket.fish.is_empty();
        let mut list = vec![Entry("Open basket".into(), String::new(), Some(TileAction::Select(e)))];
        list.push(Entry(
            "Send to market".into(),
            format!("{}g", uncle.basket.total_value()),
            (fishing && has_fish).then_some(TileAction::SendToMarket(e)),
        ));
        list.push(Entry("Let cheapest fish go".into(), String::new(), has_fish.then_some(TileAction::LetGoCheapest(e))));
        match uncle.mood {
            UncleMood::Dozing => list.push(Entry("Wake up".into(), "2x 10s".into(), Some(TileAction::Wake(e)))),
            UncleMood::Burnout(s) => list.push(Entry("Burnt out".into(), format!("{:.0}s", s.ceil()), None)),
            _ => {}
        }
        return (uncle.uncle_type.name().to_uppercase(), list);
    }
    if is_market {
        return ("RARE FISH MARKET".into(), vec![Entry("Drag uncles here to sell".into(), String::new(), None)]);
    }
    if let Some(pond) = pond {
        return (
            "SHRIMP POND".into(),
            vec![Entry(format!("{} euro shrimp unit(s)", pond.euro_shrimp_units), String::new(), None)],
        );
    }
    match grid.at(tile.x as i32, tile.y as i32) {
        Some(TileType::CoastalLand) if !taken => (
            "COAST".into(),
            UncleType::ALL
                .iter()
                .map(|&u| Entry(format!("Hire {}", u.name()), format!("{}g", u.cost()), (gold >= u.cost()).then_some(TileAction::Hire(u))))
                .collect(),
        ),
        Some(TileType::InlandLand) if !taken => (
            "STEPPE".into(),
            vec![Entry(
                "Dig shrimp pond".into(),
                format!("{SHRIMP_POND_COST}g"),
                (gold >= SHRIMP_POND_COST).then_some(TileAction::DigPond),
            )],
        ),
        Some(TileType::Water) => ("CASPIAN WATER".into(), vec![Entry("Nothing to build on water".into(), String::new(), None)]),
        _ => ("".into(), vec![]),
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
    old: Query<Entity, With<TileMenuRoot>>,
    uncles_q: Query<(Entity, &Uncle)>,
    ponds_q: Query<&ShrimpPond>,
    market_q: Query<&MarketTile>,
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
    let taken = tile_taken(uncles.iter().map(|(_, u)| (u.x, u.y)), &ponds_q, &market_q, x, y);
    let is_market = market_q.iter().any(|m| m.x == x && m.y == y);
    let pond = ponds_q.iter().find(|p| p.x == x && p.y == y);
    let (title, entries) = entries_for(tile, world, &grid, game_state.gold, &uncles, taken, is_market, pond);
    if entries.is_empty() {
        menu.tile = None;
        return;
    }

    let width = 230.0;
    let height = 34.0 + entries.len() as f32 * 30.0;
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
                border_radius: BorderRadius::all(Val::Px(10.0)),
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
                    border_radius: BorderRadius::all(Val::Px(6.0)),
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
    mut pond_built: EventWriter<ShrimpPondBuiltEvent>,
    mut dispatched: EventWriter<HaulDispatchedEvent>,
    mut woken: EventWriter<UncleWokenEvent>,
    mut discarded: EventWriter<FishDiscardedEvent>,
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
            TileAction::SendToMarket(e) => {
                let Ok(market) = market_q.get_single() else { continue };
                let market = IVec2::new(market.x as i32, market.y as i32);
                let ponds: Vec<IVec2> = ponds_q.iter().map(|p| IVec2::new(p.x as i32, p.y as i32)).collect();
                if let Ok((_, mut uncle)) = uncles_q.get_mut(e) {
                    let fish_count = uncle.basket.fish.len();
                    if send_to_market(&mut uncle, &grid, market, &ponds) {
                        dispatched.send(HaulDispatchedEvent { uncle: e, fish_count });
                    }
                }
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
            TileAction::Hire(uncle_type) => {
                let taken = tile_taken(uncles_q.iter().map(|(_, u)| (u.x, u.y)), &ponds_q, &market_q, x, y);
                let _ = try_hire(&mut commands, &ui, &world_art, &mut game_state, &grid, taken, uncle_type, x, y);
            }
            TileAction::DigPond => {
                let taken = tile_taken(uncles_q.iter().map(|(_, u)| (u.x, u.y)), &ponds_q, &market_q, x, y);
                let _ = try_dig_pond(&mut commands, &world_art, &mut game_state, &grid, taken, x, y, &mut pond_built);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::components::UncleBasket;

    fn uncle_at_tile(x: usize, y: usize, mood: UncleMood) -> Uncle {
        Uncle {
            uncle_type: UncleType::Mongolian,
            x,
            y,
            fishing_timer: Timer::from_seconds(1.0, TimerMode::Repeating),
            basket: UncleBasket::new(5),
            trip: UncleTrip::Fishing,
            path: vec![],
            pos: crate::systems::tilemap::tile_world_pos(x, y),
            faces_left: false,
            mood,
        }
    }

    #[test]
    fn coast_offers_hires_greyed_out_when_poor() {
        let grid = TileGrid(vec![vec![TileType::CoastalLand, TileType::Water]]);
        let world = crate::systems::tilemap::tile_world_pos(0, 0);
        let (title, list) = entries_for(UVec2::ZERO, world, &grid, 100, &[], false, false, None);
        assert_eq!(title, "COAST");
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].2, Some(TileAction::Hire(UncleType::Mongolian)));
        assert_eq!(list[1].2, None, "Somali costs 150");
    }

    #[test]
    fn dozing_uncle_offers_wake_but_empty_basket_cant_go_to_market() {
        let grid = TileGrid(vec![vec![TileType::CoastalLand, TileType::Water]]);
        let u = uncle_at_tile(0, 0, UncleMood::Dozing);
        let e = Entity::from_raw(7);
        let (_, list) = entries_for(UVec2::ZERO, u.pos, &grid, 0, &[(e, &u)], true, false, None);
        assert!(list.iter().any(|en| en.2 == Some(TileAction::Wake(e))));
        assert!(list.iter().any(|en| en.0 == "Send to market" && en.2.is_none()));
    }
}
