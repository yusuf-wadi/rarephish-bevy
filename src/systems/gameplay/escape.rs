use bevy::prelude::*;
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use crate::components::{Fish, Uncle};
use crate::constants::*;
use crate::events::FishEscapedEvent;
use crate::resources::{LoreEventDirector, WorldSeed};

/// Every basket fish ages and rolls for escape, at home and on the road. A fish
/// that wins its roll thrashes for THRASH_SECONDS first (the basket shakes and
/// flashes red), then breaks free unless the uncle sprints or lets it go.
/// A sprinting uncle holds the basket tight: no rolls until they sell.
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
        let tight = uncle.sprinting;
        let calm = uncle.basket.anchor_calm();
        for fish in roll_escapes(&mut uncle.basket.fish, rng, director.escape_mult() * calm, tight, delta) {
            escaped_events.send(FishEscapedEvent { uncle: entity, fish });
        }
    }
}

/// One frame of escape for a basket (an uncle's or a courier's cargo). Every
/// fish ages; unless held tight, calm fish roll to start thrashing and
/// thrashing fish count down and break free. Returns the escapees.
pub fn roll_escapes(fish: &mut Vec<Fish>, rng: &mut ChaCha8Rng, mult: f32, held_tight: bool, delta: f32) -> Vec<Fish> {
    let mut escaped_indices = Vec::new();
    for (i, f) in fish.iter_mut().enumerate() {
        f.time_alive += delta;
        if held_tight {
            continue;
        }
        match f.thrash {
            Some(left) if left <= delta => escaped_indices.push(i),
            Some(left) => f.thrash = Some(left - delta),
            None => {
                if rng.gen::<f32>() < f.calculate_escape_chance() * mult * delta {
                    f.thrash = Some(THRASH_SECONDS);
                }
            }
        }
    }
    escaped_indices.iter().rev().map(|&i| fish.remove(i)).collect()
}

#[cfg(test)]
mod tests {
    use crate::components::{FishRarity, LoreTag, UncleType};
    use crate::data_loader::PartCatalog;
    use crate::systems::gameplay::roll_modular_fish;
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    fn plain_fish(rarity: FishRarity) -> crate::components::Fish {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let mut fish = roll_modular_fish(&mut rng, &PartCatalog::embedded(), 0.0, UncleType::Mongolian);
        for p in [&mut fish.parts.aura, &mut fish.parts.tech_mod, &mut fish.parts.species, &mut fish.parts.tail] {
            p.escape_delta = 0.0;
            p.tag = LoreTag::Standard;
        }
        fish.rarity = rarity;
        fish
    }

    /// Share of fish of a rarity lost over `seconds` in the basket (plain parts, Mongolian).
    fn loss_over(rarity: FishRarity, seconds: f32) -> f32 {
        let mut fish = plain_fish(rarity);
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
        let uncommon = loss_over(FishRarity::Uncommon, 30.0);
        let rare = loss_over(FishRarity::Rare, 30.0);
        let sovereign = loss_over(FishRarity::AzerbaijanSovereign, 30.0);
        assert!((0.06..0.14).contains(&common), "common {common}");
        assert!((0.14..0.22).contains(&uncommon), "uncommon {uncommon}");
        assert!((0.28..0.40).contains(&rare), "rare {rare}");
        assert!((0.5..0.65).contains(&sovereign), "sovereign {sovereign}");
        // The second 30s costs more than the first.
        let first = loss_over(FishRarity::Rare, 30.0);
        let both = loss_over(FishRarity::Rare, 60.0);
        assert!(both - first > first * (1.0 - first));
    }

    #[test]
    fn anchor_fish_calm_the_basket_down_to_half() {
        let mut basket = crate::components::UncleBasket::new(8);
        basket.fish.push(plain_fish(FishRarity::Rare));
        assert_eq!(basket.anchor_calm(), 1.0);
        let mut anchor = plain_fish(FishRarity::Common);
        anchor.parts.tech_mod.stabilizer = 0.15;
        basket.fish.push(anchor.clone());
        assert!((basket.anchor_calm() - 0.85).abs() < 1e-6);
        for _ in 0..5 {
            basket.fish.push(anchor.clone());
        }
        assert_eq!(basket.anchor_calm(), 0.5);
    }

    #[test]
    fn fresh_fish_show_low_odds_that_climb() {
        let mut fish = plain_fish(FishRarity::Uncommon);
        let fresh = fish.escape_odds(1.0);
        assert!((0.02..0.06).contains(&fresh), "fresh {fresh}");
        fish.time_alive = 60.0;
        assert!(fish.escape_odds(1.0) > fresh * 4.0);
    }
}
