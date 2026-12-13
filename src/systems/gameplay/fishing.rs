use bevy::prelude::*;
use rand::Rng;
use crate::components::{Uncle, UncleType, FishRarity, Fish};
use crate::constants::*;
use crate::events::FishCaughtEvent;
use crate::resources::WorldSeed;

/// Updates fishing timers and adds fish to individual uncle baskets
pub fn uncle_fishing_system(
    mut uncles_q: Query<(Entity, &mut Uncle)>,
    mut world_seed: ResMut<WorldSeed>,
    time: Res<Time>,
    mut caught_events: EventWriter<FishCaughtEvent>,
) {
    for (entity, mut uncle) in uncles_q.iter_mut() {
        // Skip if basket is full
        if uncle.basket.is_full() {
            continue;
        }

        uncle.fishing_timer.tick(time.delta());

        if uncle.fishing_timer.just_finished() {
            let fish = generate_fish(&mut world_seed, uncle.uncle_type);
            caught_events.send(FishCaughtEvent { uncle: entity, fish: fish.clone() });
            uncle.basket.add_fish(fish);
        }
    }
}

/// Generates a fish with random attributes
pub fn generate_fish(
    world_seed: &mut WorldSeed,
    uncle_type: UncleType,
) -> Fish {
    let rng = &mut world_seed.rng;

    let rare_threshold = RARE_CHANCE + uncle_type.rare_bonus();
    let uncommon_threshold = rare_threshold + UNCOMMON_CHANCE;

    let roll = rng.gen::<f32>();
    let rarity = if roll < rare_threshold {
        FishRarity::Rare
    } else if roll < uncommon_threshold {
        FishRarity::Uncommon
    } else {
        FishRarity::Common
    };

    let color = FISH_COLORS[rng.gen_range(0..FISH_COLORS.len())];
    let pattern = FISH_PATTERNS[rng.gen_range(0..FISH_PATTERNS.len())];
    let shape = FISH_SHAPES[rng.gen_range(0..FISH_SHAPES.len())];
    let name = format!("{} {} {}fish", color, pattern, shape);

    let value = match rarity {
        FishRarity::Common => rng.gen_range(COMMON_VALUE_MIN..=COMMON_VALUE_MAX),
        FishRarity::Uncommon => rng.gen_range(UNCOMMON_VALUE_MIN..=UNCOMMON_VALUE_MAX),
        FishRarity::Rare => rng.gen_range(RARE_VALUE_MIN..=RARE_VALUE_MAX),
    };

    Fish {
        name,
        rarity,
        value,
        time_alive: 0.0,
        failed_escape_attempts: 0,
        caught_by_uncle: uncle_type,
    }
}
