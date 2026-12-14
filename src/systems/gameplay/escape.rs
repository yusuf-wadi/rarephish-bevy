use bevy::prelude::*;
use rand::Rng;
use crate::components::{Uncle, UncleTrip};
use crate::events::FishEscapedEvent;
use crate::resources::{LoreEventDirector, WorldSeed};

/// Rolls an escape check for every fish in every basket, scaled by frame time.
/// Once an uncle sets off for the market their fish are safe: no rolls on the walk.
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
        if uncle.trip != UncleTrip::Fishing {
            continue;
        }
        let mut escaped_indices = Vec::new();

        for (i, fish) in uncle.basket.fish.iter_mut().enumerate() {
            fish.time_alive += delta;
            let escape_chance_per_second = fish.calculate_escape_chance() * director.escape_mult();
            let escape_chance_this_frame = escape_chance_per_second * delta;

            if rng.gen::<f32>() < escape_chance_this_frame {
                escaped_indices.push(i);
            }
        }

        for &i in escaped_indices.iter().rev() {
            let fish = uncle.basket.fish.remove(i);
            escaped_events.send(FishEscapedEvent { uncle: entity, fish });
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::components::{FishRarity, LoreTag, UncleType};
    use crate::data_loader::PartCatalog;
    use crate::systems::gameplay::roll_modular_fish;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    /// Share of fish of a rarity lost over `seconds` in the basket (plain parts, Mongolian).
    fn loss_over(rarity: FishRarity, seconds: f32) -> f32 {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let mut fish = roll_modular_fish(&mut rng, &PartCatalog::embedded(), 0.0, UncleType::Mongolian);
        for p in [&mut fish.parts.aura, &mut fish.parts.tech_mod, &mut fish.parts.species, &mut fish.parts.tail] {
            p.escape_delta = 0.0;
            p.tag = LoreTag::Standard;
        }
        fish.rarity = rarity;
        let (dt, mut survive) = (0.05, 1.0f32);
        let mut t = 0.0;
        while t < seconds {
            fish.time_alive = t;
            survive *= 1.0 - fish.calculate_escape_chance() * dt;
            t += dt;
        }
        1.0 - survive
    }

    #[test]
    fn waiting_gets_riskier_and_rarer_fish_slip_more() {
        let common = loss_over(FishRarity::Common, 30.0);
        let rare = loss_over(FishRarity::Rare, 30.0);
        let sovereign = loss_over(FishRarity::AzerbaijanSovereign, 30.0);
        assert!((0.06..0.15).contains(&common), "common {common}");
        assert!((0.28..0.42).contains(&rare), "rare {rare}");
        assert!((0.5..0.7).contains(&sovereign), "sovereign {sovereign}");
        // The second 30s costs more than the first.
        let first = loss_over(FishRarity::Rare, 30.0);
        let both = loss_over(FishRarity::Rare, 60.0);
        assert!(both - first > first * (1.0 - first));
    }
}
