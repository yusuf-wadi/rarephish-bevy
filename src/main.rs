use bevy::prelude::*;

mod art;
mod components;
mod constants;
mod data_loader;
mod events;
mod resources;
mod systems;

use data_loader::DataLoaderPlugin;
use events::GameEventsPlugin;
use resources::*;
use systems::*;

/// Per-frame ordering. Each set runs after the one before it, so input is read
/// before the simulation ticks, and the UI always draws the settled state.
#[derive(SystemSet, Debug, Clone, PartialEq, Eq, Hash)]
pub enum GameSet {
    /// Mouse and keyboard: placement, selection, UI button presses.
    Input,
    /// Timers and RNG: day/night clock, fishing, escapes, cooldown.
    Simulation,
    /// Spending and payouts, then anything that reacts to gameplay events.
    EventsAndResolution,
    /// Text, colours and highlights that mirror game state.
    UiSync,
}

fn main() {
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Rarephish".into(),
                        resolution: (1400.0_f32, 900.0_f32).into(),
                        resizable: false,
                        // Web build: draw into the page's canvas (see web/index.html).
                        canvas: Some("#rarephish".into()),
                        ..default()
                    }),
                    ..default()
                })
                // Static web hosts often answer missing .meta files with an
                // HTML page; there are no .meta files, so don't ask for them.
                .set(AssetPlugin { meta_check: bevy::asset::AssetMetaCheck::Never, ..default() })
                // Pixel art stays crisp when scaled up.
                .set(ImagePlugin::default_nearest()),
        )
        .insert_resource(ClearColor(art::palette::BG))
        .add_plugins((GameEventsPlugin, DataLoaderPlugin))
        // Resources
        .init_resource::<GameState>()
        .init_resource::<WorldSeed>()
        .init_resource::<SelectedBuild>()
        .init_resource::<ShrimpMarket>()
        .init_resource::<LoreEventDirector>()
        .init_resource::<RaidDirector>()
        .init_resource::<DayNightCycle>()
        .init_resource::<FishDex>()
        .init_resource::<TileGrid>()
        .init_resource::<art::fish::FishSprites>()
        .configure_sets(
            Update,
            (
                GameSet::Input,
                GameSet::Simulation,
                GameSet::EventsAndResolution,
                GameSet::UiSync,
            )
                .chain(),
        )
        // Startup systems
        .add_systems(Startup, (setup::setup_camera, (art::load_ui_assets, setup::setup_ui).chain()))
        .add_systems(Startup, tilemap::generate_tilemap)
        .add_systems(Update, (
            gameplay::handle_board_click,  // hire, dig ponds, select uncles
            tilemap::regenerate_world_if_empty,
            gameplay::sync_market_stall,
            gameplay::remove_fish_from_basket,
            ui::handle_uncle_selection,
            ui::uncle_hotkeys,
            ui::handle_new_world,
            ui::handle_let_go_buttons,
            gameplay::shrimp_market_input,
            (save::save_load_hotkeys, save::apply_pending_load).chain(),
        ).in_set(GameSet::Input))
        .add_systems(Update, (
            day_night::day_night_cycle_system,
            gameplay::uncle_fishing_system,
            gameplay::fish_escape_system,
            gameplay::uncle_trip_system,
            gameplay::shrimp_production_system,
            gameplay::shrimp_price_system,
            gameplay::chum_buff_system,
            gameplay::lore_event_director_system,
            (gameplay::raid_director_system, gameplay::raider_movement_system).chain(),
        ).in_set(GameSet::Simulation))
        .add_systems(Update, (
            (
                gameplay::cash_out_selected_uncle,
                gameplay::cash_out_all_uncles,
                gameplay::update_fishdex_system,
                gameplay::handle_raider_bonks,
            ),
            gameplay::log_gameplay_events,
        ).chain().in_set(GameSet::EventsAndResolution))
        .add_systems(Update, (
            ui::update_ui_system,
            ui::update_basket_display,
            ui::update_risk_bars,
            ui::let_go_button_visual,
            ui::update_basket_value_display,
            ui::cash_out_button_visual,
            ui::uncle_button_visual,
            ui::update_fishdex_display,
            ui::update_shrimp_market_ui,
            ui::update_lore_banner,
            tilemap::update_lore_tint,
            gameplay::close_raid_portals,
            gameplay::spin_raid_portals,
            gameplay::float_text_system,
            gameplay::update_raid_alert,
            day_night::update_day_night_ui,
            tilemap::update_day_tint,
            gameplay::update_uncle_badges,
            gameplay::update_selection_bracket,
            gameplay::uncle_trip_visuals,
        ).in_set(GameSet::UiSync))
        .run();
}
