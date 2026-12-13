//! Art: the Caspian Dusk palette, pixel sprites built from text grids, and the
//! fonts and textures the UI shares.

pub mod icons;
pub mod palette;
pub mod pixel;
pub mod uncles;

use std::collections::HashMap;
use bevy::prelude::*;
use crate::components::UncleType;

/// Fonts and generated textures, built once at startup.
#[derive(Resource)]
pub struct UiAssets {
    /// Silkscreen: headings and big numbers.
    pub display: Handle<Font>,
    /// JetBrains Mono: body text.
    pub body: Handle<Font>,
    pub body_bold: Handle<Font>,
    pub uncles: HashMap<UncleType, Handle<Image>>,
    pub coin: Handle<Image>,
    pub fish: Handle<Image>,
    pub multiplier: Handle<Image>,
    pub moon: Handle<Image>,
    pub sun: Handle<Image>,
    pub lock: Handle<Image>,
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

    commands.insert_resource(UiAssets {
        display: asset_server.load("fonts/Silkscreen-Regular.ttf"),
        body: asset_server.load("fonts/JetBrainsMono-Regular.ttf"),
        body_bold: asset_server.load("fonts/JetBrainsMono-Bold.ttf"),
        uncles,
        coin: images.add(icons::coin()),
        fish: images.add(icons::fish()),
        multiplier: images.add(icons::multiplier()),
        moon: images.add(icons::moon()),
        sun: images.add(icons::sun()),
        lock: images.add(icons::lock()),
    });
}
