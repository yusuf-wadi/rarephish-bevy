//! Icons for the lore event banner, one per event plus a calm-weather one.

use super::palette::*;
use super::pixel::{grid, image_from_grid};
use crate::resources::ActiveLoreEvent;
use bevy::prelude::Image;

fn pal(ch: char) -> Option<Rgb> {
    Some(match ch {
        'o' => INK,
        'w' => WOOD[0],
        'W' => WOOD[1],
        'b' => WOOD[2],
        'r' => EMBER,
        'g' => SAFFRON,
        's' => SHALLOW[0],
        'S' => SHALLOW[1],
        'F' => SHALLOW[2],
        'f' => FOAM,
        't' => TEXT[1],
        'T' => TEXT[0],
        'm' => GRASS[2],
        'p' => SHRIMP[0],
        'P' => SHRIMP[1],
        'q' => SHRIMP[2],
        _ => return None,
    })
}

/// A worn boot with a red "down" arrow.
const BOOT: [&str; 12] = [
    "........oo..",
    ".oooo..orro.",
    ".oWbo..orro.",
    ".oWbo.orrrro",
    ".oWbo..orro.",
    ".oWbo...oo..",
    ".oWWbo......",
    ".oWWWbooo...",
    ".oWWWWWbbo..",
    ".owwwwwwwwo.",
    ".oooooooooo.",
    "............",
];

/// Swirling gale lines.
const STORM: [&str; 12] = [
    "............",
    "..oooooo....",
    ".oFFFFFFo...",
    "..oooooFo...",
    ".......oSo..",
    ".ooooooooSo.",
    "oSSSSSSSSSo.",
    ".oooooooooo.",
    "...oooooo...",
    "..osssssso..",
    "...oooooso..",
    "........oo..",
];

/// A friendly sheet ghost in a little helmet.
const GHOST: [&str; 12] = [
    "....oooo....",
    "...ommmmo...",
    "..ommmmmmo..",
    "..offffffo..",
    ".offoffoffo.",
    ".offoffoffo.",
    ".offffffffo.",
    ".offfTTfffo.",
    ".offffffffo.",
    ".offffffffo.",
    ".ofoffofofo.",
    "..o.oo.o.o..",
];

/// A shrimp wearing a tiny headset.
const CODING_SHRIMP: [&str; 12] = [
    "...ooooo....",
    "..oTTTTTo...",
    ".oTooooqTo..",
    ".oToqPPPPo..",
    "..oqPoPPPPo.",
    "..oPPPPPPPo.",
    "...ooPPPPpo.",
    ".....oPPpo..",
    "....oPpo.o..",
    "...oPpoopo..",
    "...oppppo...",
    "....oooo....",
];

/// Little sun over a wave.
const CALM: [&str; 12] = [
    "............",
    ".....oo.....",
    "...oogggo...",
    "..ogggggo...",
    "..ogggggo...",
    "...ooooo....",
    "............",
    ".oo...oo....",
    "oSSoooSSoooo",
    "SFSSSSFSSSSS",
    "SSSSSSSSSSSS",
    "............",
];

pub fn icon(event: ActiveLoreEvent) -> Image {
    let rows = match event {
        ActiveLoreEvent::None => CALM,
        ActiveLoreEvent::BootMarketCrash => BOOT,
        ActiveLoreEvent::ZaraWindMaxingStorm => STORM,
        ActiveLoreEvent::GhostArmyCounterattack => GHOST,
        ActiveLoreEvent::RotterdamCodingShrimp => CODING_SHRIMP,
    };
    image_from_grid(&grid(&rows), pal)
}

/// Accent color for an event's title and timer bar.
pub fn accent(event: ActiveLoreEvent) -> Rgb {
    match event {
        ActiveLoreEvent::None => TEXT[1],
        ActiveLoreEvent::BootMarketCrash => EMBER,
        ActiveLoreEvent::ZaraWindMaxingStorm => SHALLOW[2],
        ActiveLoreEvent::GhostArmyCounterattack => RARITY[1],
        ActiveLoreEvent::RotterdamCodingShrimp => SHRIMP[1],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_event_has_a_12px_icon() {
        for e in [ActiveLoreEvent::None].into_iter().chain(ActiveLoreEvent::ALL) {
            let img = icon(e);
            assert_eq!((img.width(), img.height()), (12, 12));
        }
    }
}
