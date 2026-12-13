use bevy::prelude::*;
use crate::events::{FishCaughtEvent, FishDiscoveredEvent};
use crate::resources::FishDex;

/// Records every catch in the FishDex and announces first-time combinations.
pub fn update_fishdex_system(
    mut caught: EventReader<FishCaughtEvent>,
    mut fishdex: ResMut<FishDex>,
    mut discovered: EventWriter<FishDiscoveredEvent>,
) {
    for ev in caught.read() {
        if fishdex.record(&ev.fish) {
            discovered.send(FishDiscoveredEvent { fish: ev.fish.clone() });
        }
    }
}
