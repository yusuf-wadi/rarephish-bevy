use bevy::prelude::*;
use rand::Rng;
use crate::components::Uncle;
use crate::events::FishEscapedEvent;
use crate::resources::{LoreEventDirector, WorldSeed};

/// Rolls an escape check for every fish in every basket, scaled by frame time.
pub fn fish_escape_system(
    mut uncles_q: Query<(Entity, &mut Uncle)>,
    mut world_seed: ResMut<WorldSeed>,
    director: Res<LoreEventDirector>,
    time: Res<Time>,
    mut escaped_events: EventWriter<FishEscapedEvent>,
) {
    let rng = &mut world_seed.rng;
    let delta = time.delta_seconds();

    for (entity, mut uncle) in uncles_q.iter_mut() {
        let mut escaped_indices = Vec::new();

        for (i, fish) in uncle.basket.fish.iter_mut().enumerate() {
            fish.time_alive += delta;
            let escape_chance_per_second = fish.calculate_escape_chance() * director.escape_mult();
            let escape_chance_this_frame = escape_chance_per_second * delta;

            if rng.gen::<f32>() < escape_chance_this_frame {
                escaped_indices.push(i);
            } else {
                fish.failed_escape_attempts += 1;
            }
        }

        for &i in escaped_indices.iter().rev() {
            let fish = uncle.basket.fish.remove(i);
            escaped_events.send(FishEscapedEvent { uncle: entity, fish });
        }
    }
}
