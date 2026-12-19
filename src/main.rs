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
                        title: "Azerbaijan Technology: Rare Fish Farm".into(),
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
        .init_resource::<Pointer>()
        .init_resource::<UncleDrag>()
        .init_resource::<TileMenu>()
        .init_resource::<LandLease>()
        .init_resource::<MarketSite>()
        .init_resource::<Roads>()
        .init_resource::<MarketDemand>()
        .init_resource::<GhostArmy>()
        .init_resource::<WindField>()
        .init_resource::<Progress>()
        .init_resource::<KerimovAura>()
        .init_resource::<Streaks>()
        .init_resource::<gameplay::Docks>()
        .init_resource::<gameplay::HandLine>()
        .init_resource::<gameplay::SelectedDock>()
        .init_resource::<gameplay::Research>()
        .init_resource::<systems::hud::ActiveTab>()
        .init_resource::<systems::hud::BuildCategory>()
        .init_resource::<systems::upgrades::UpgradeFocus>()
        .init_resource::<gameplay::StaffDirector>()
        .init_resource::<systems::confirm::PendingConfirm>()
        .init_resource::<gameplay::WorldState>()
        .init_resource::<systems::world_map::WorldUi>()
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
        .add_systems(Startup, (camera::setup_cameras, (art::load_ui_assets, setup::setup_ui, systems::upgrades::spawn_upgrades, systems::world_map::spawn_world_map).chain()))
        .add_systems(Startup, tilemap::generate_tilemap)
        .add_systems(Startup, catch_feed::setup_catch_feed)
        .add_systems(Startup, gameplay::spawn_reel_panel.after(art::load_ui_assets))
        .add_systems(Startup, (gameplay::spawn_hover_tooltip.after(art::load_ui_assets), gameplay::configure_gizmos))
        // Pointer state is read by every input system, after UI focus is known.
        .add_systems(PreUpdate, (camera::sync_world_viewport, gameplay::update_pointer, systems::confirm::confirm_input, systems::confirm::gate_board_keys).chain().after(bevy::ui::UiSystem::Focus))
        .add_systems(PreUpdate, gameplay::economy_tick)
        .add_systems(Update, camera::camera_controls.in_set(GameSet::Input))
        .add_systems(Update, (
            (
                gameplay::handle_board_click,  // hire, dig ponds, select uncles, start drags
                gameplay::drag_dispatch_system, // drop on the market, sweep to wake
                tile_menu::tile_menu_buttons,
                tile_menu::tile_menu_input,     // right-click menu
            ).chain(),
            (tile_menu::lease_hotkey, gameplay::hook_click),
            gameplay::ghost_army_hotkey,
            save::ascend_hotkey,
            gameplay::paint_roads,
            catch_feed::fishdex_hotkey,
            tilemap::regenerate_world_if_empty,
            gameplay::sync_market_stall,
            gameplay::sync_docks,
            gameplay::remove_fish_from_basket,
            systems::hud::tab_buttons,
            systems::hud::build_chip_press,
            systems::hud::dock_panel_buttons,
            systems::upgrades::upgrades_input,
            systems::world_map::world_map_input.after(systems::hud::tab_buttons),
            ui::uncle_hotkeys,
            ui::handle_new_world,
            ui::handle_let_go_buttons,
            gameplay::shrimp_market_input,
            (save::save_load_hotkeys, save::apply_pending_load).chain(),
        ).in_set(GameSet::Input))
        .add_systems(Update, (
            day_night::day_night_cycle_system,
            gameplay::uncle_mood_system,
            gameplay::uncle_fishing_system,
            (gameplay::ensure_hand_uncle, gameplay::hook_system, gameplay::hand_line_system).chain(),
            gameplay::fish_escape_system,
            gameplay::uncle_trip_system,
            gameplay::courier_system,
            gameplay::shrimp_production_system,
            gameplay::shrimp_price_system,
            gameplay::chum_buff_system,
            gameplay::lore_event_director_system,
            (gameplay::raid_director_system, gameplay::raider_movement_system).chain(),
            gameplay::turbine_system,
            gameplay::market_demand_system,
            (gameplay::sync_kerimov_aura, gameplay::tick_azertech),
            (gameplay::apply_dock_orders, gameplay::hold_rares_system),
            (gameplay::staff_director_system, gameplay::staff_movement_system, gameplay::guard_system, gameplay::staff_defenses).chain(),
            gameplay::raid_report_system,
            (gameplay::sync_fleet_tech, gameplay::voyage_system).chain(),
        ).in_set(GameSet::Simulation))
        .add_systems(Update, (
            (
                gameplay::cash_out_selected_uncle,
                gameplay::cash_out_all_uncles,
                gameplay::update_fishdex_system,
                gameplay::handle_raider_bonks,
                gameplay::apply_staff_hits,
                tile_menu::apply_tile_actions,
                gameplay::handle_turbine_hits,
                gameplay::ghost_charge_system,
                gameplay::auto_dispatch_system,
            ),
            gameplay::launcher_dispatch,
            gameplay::assign_couriers,
            (gameplay::log_gameplay_events, gameplay::log_ghost_army, gameplay::track_progress, gameplay::intercept_escapes),
        ).chain().in_set(GameSet::EventsAndResolution))
        .add_systems(Update, (
            ui::update_ui_system,
            ui::update_basket_display,
            ui::update_risk_bars,
            ui::let_go_button_visual,
            ui::update_basket_value_display,
            ui::cash_out_button_visual,
            ui::update_fishdex_display,
            ui::update_shrimp_market_ui,
            ui::update_lore_banner,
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
        .add_systems(Update, (
            gameplay::update_hover_tooltip,
            gameplay::update_mood_markers,
            tile_menu::rebuild_tile_menu,
            tilemap::sync_locked_overlay,
            catch_feed::feed_catch_events,
            catch_feed::fade_catch_feed,
            catch_feed::attach_halos,
            catch_feed::update_halos,
            catch_feed::sync_fishdex_overlay,
            gameplay::courier_visuals,
            gameplay::turbine_visuals,
            ui::update_demand_ui,
            gameplay::azertech_visuals,
            gameplay::update_stage_text,
            gameplay::sync_rods,
            setup::shrimp_panel_visibility,
            systems::upgrades::upgrades_visibility,
            systems::upgrades::upgrades_visuals,
            systems::upgrades::upgrades_details,
            (gameplay::staff_visuals, gameplay::guard_facing),
        ).in_set(GameSet::UiSync))
        .add_systems(Update, (
            systems::hud::build_bar_system,
            systems::hud::build_chip_visuals,
            systems::hud::update_dock_panel,
            systems::hud::tab_visuals,
            systems::confirm::sync_confirm,
            gameplay::reel_panel_visuals,
            gameplay::hook_markers,
        ).in_set(GameSet::UiSync))
        .add_systems(Update, (
            systems::world_map::world_visibility,
            systems::world_map::redraw_chart,
            systems::world_map::sync_chart_markers,
            systems::world_map::update_side_panel,
            systems::world_map::update_fleet_strip,
        ).in_set(GameSet::UiSync))
        .run();
}
