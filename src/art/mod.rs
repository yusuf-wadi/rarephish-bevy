//! Art: the Caspian Dusk palette, pixel sprites built from text grids, and the
//! fonts and textures the UI shares.

pub mod azertech;
pub mod canvas;
pub mod fish;
pub mod fishing;
pub mod icons;
pub mod lore;
pub mod courier;
pub mod docks;
pub mod market;
pub mod palette;
pub mod pixel;
pub mod raider;
pub mod shrimp;
pub mod terrain;
pub mod uncles;
pub mod zara;

use std::collections::HashMap;
use bevy::prelude::*;
use crate::components::UncleType;
use crate::resources::ActiveLoreEvent;

/// Fonts and generated textures, built once at startup.
#[derive(Resource)]
pub struct UiAssets {
    /// Silkscreen: headings and big numbers.
    pub display: Handle<Font>,
    /// VT323: LCD readouts.
    pub lcd: Handle<Font>,
    /// JetBrains Mono: body text.
    pub body: Handle<Font>,
    pub body_bold: Handle<Font>,
    pub uncles: HashMap<UncleType, Handle<Image>>,
    pub coin: Handle<Image>,
    pub fish: Handle<Image>,
    pub multiplier: Handle<Image>,
    pub moon: Handle<Image>,
    pub sun: Handle<Image>,
    pub pond: Handle<Image>,
    pub shrimp: Handle<Image>,
    pub chum: Handle<Image>,
    /// Azerbaijan Technology emblem.
    pub emblem: Handle<Image>,
    pub lore_icons: HashMap<ActiveLoreEvent, Handle<Image>>,
}

/// Board art shared by every uncle.
#[derive(Resource)]
pub struct WorldArt {
    /// Rod, line and bobber overlay for each rod tier and facing (world coords).
    pub rods: HashMap<(IVec2, usize), Handle<Image>>,
    /// A built dock, an empty dock slot, and a free village plot.
    pub pier: Handle<Image>,
    pub dock_plot: Handle<Image>,
    pub plot: Handle<Image>,
    pub selection_bracket: Handle<Image>,
    /// Shrimp pond, two frames that swap on each harvest tick.
    pub pond_frames: [Handle<Image>; 2],
    pub raider: Handle<Image>,
    pub market: Handle<Image>,
    pub horse: Handle<Image>,
    pub stable: Handle<Image>,
    pub road: Handle<Image>,
    pub portal: Handle<Image>,
    pub drone: Handle<Image>,
    pub drone_pad: Handle<Image>,
    pub turbine_mast: Handle<Image>,
    pub turbine_blades: Handle<Image>,
    pub kerimov: Handle<Image>,
    pub launcher: Handle<Image>,
}

impl WorldArt {
    pub fn rod(&self, facing: IVec2, tier: usize) -> Handle<Image> {
        self.rods[&(facing, tier.min(fishing::ROD_TIERS - 1))].clone()
    }
}

impl UiAssets {
    pub fn uncle(&self, uncle: UncleType) -> Handle<Image> {
        self.uncles[&uncle].clone()
    }
}

pub fn load_ui_assets(
    mut commands: Commands,
    asset_server: Res<AssetServer>,
    mut images: ResMut<Assets<Image>>,
) {
    let uncles = UncleType::ALL
        .into_iter()
        .map(|u| (u, images.add(uncles::image(u))))
        .collect();

    commands.insert_resource(WorldArt {
        rods: fishing::FACING_ORDER
            .into_iter()
            .flat_map(|f| (0..fishing::ROD_TIERS).map(move |t| (f, t)))
            .map(|(f, t)| ((f, t), images.add(fishing::rod_overlay(f, t))))
            .collect(),
        pier: images.add(docks::pier()),
        dock_plot: images.add(docks::dock_plot()),
        plot: images.add(docks::plot()),
        selection_bracket: images.add(fishing::selection_bracket()),
        pond_frames: shrimp::pond_frames().map(|frame| images.add(frame)),
        raider: images.add(raider::raider()),
        market: images.add(market::hall()),
        horse: images.add(courier::horse()),
        stable: images.add(courier::stable()),
        road: images.add(courier::road()),
        portal: images.add(raider::portal()),
        drone: images.add(courier::drone()),
        drone_pad: images.add(courier::drone_pad()),
        turbine_mast: images.add(zara::mast()),
        turbine_blades: images.add(zara::blades()),
        kerimov: images.add(azertech::kerimov()),
        launcher: images.add(azertech::launcher()),
    });

    commands.insert_resource(UiAssets {
        display: asset_server.load("fonts/Silkscreen-Regular.ttf"),
        lcd: asset_server.load("fonts/VT323-Regular.ttf"),
        body: asset_server.load("fonts/JetBrainsMono-Regular.ttf"),
        body_bold: asset_server.load("fonts/JetBrainsMono-Bold.ttf"),
        uncles,
        coin: images.add(icons::coin()),
        fish: images.add(icons::fish()),
        multiplier: images.add(icons::multiplier()),
        moon: images.add(icons::moon()),
        sun: images.add(icons::sun()),
        pond: images.add(shrimp::pond_frames()[0].clone()),
        shrimp: images.add(shrimp::shrimp_icon()),
        chum: images.add(shrimp::chum_icon()),
        emblem: images.add(azertech::emblem()),
        lore_icons: [ActiveLoreEvent::None]
            .into_iter()
            .chain(ActiveLoreEvent::ALL)
            .map(|e| (e, images.add(lore::icon(e))))
            .collect(),
    });
}
