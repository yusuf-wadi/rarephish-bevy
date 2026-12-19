use bevy::prelude::*;
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use crate::components::{Fish, FishPart, FishParts, FishRarity, LoreTag, Uncle, UncleState, UncleType};
use crate::constants::*;
use crate::data_loader::PartCatalog;
use crate::events::FishCaughtEvent;
use crate::resources::{LoreEventDirector, ShrimpMarket, WindField, WorldSeed};

/// Updates fishing timers and adds fish to individual uncle baskets
pub fn uncle_fishing_system(
    mut uncles_q: Query<(Entity, &mut Uncle)>,
    mut world_seed: ResMut<WorldSeed>,
    catalog: Res<PartCatalog>,
    market: Res<ShrimpMarket>,
    director: Res<LoreEventDirector>,
    (wind, aura, progress, research): (
        Res<WindField>,
        Res<crate::resources::KerimovAura>,
        Res<crate::resources::Progress>,
        Res<super::research::Research>,
    ),
    time: Res<Time>,
    mut caught_events: EventWriter<FishCaughtEvent>,
) {
    for (entity, mut uncle) in uncles_q.iter_mut() {
        // Full baskets and uncles on the road to market don't fish.
        // Sleeping uncles don't either.
        // A fish on the hook holds the line until it's landed or lost.
        if uncle.hand || uncle.hooked.is_some() || uncle.basket.is_full() || uncle.state != UncleState::Fishing || uncle.mood.is_asleep() {
            continue;
        }

        let speed = director.catch_speed_mult() * uncle.mood.speed_mult() * wind.slow(uncle.pos) * aura.speed(uncle.pos) * research.catch_speed();
        uncle.fishing_timer.tick(time.delta().mul_f32(speed));

        if uncle.fishing_timer.just_finished() {
            let luck = uncle.uncle_type.part_luck() + market.chum_luck() + progress.relics as f32 * RELIC_LUCK + research.luck();
            let fish = roll_modular_fish(&mut world_seed.rng, &catalog, luck, uncle.uncle_type);
            if fish.rarity >= FishRarity::Uncommon {
                // Worth a fight: signal it and give the player a moment to take the reel.
                uncle.hooked = Some((fish, super::handline::HOOK_SECS));
                continue;
            }
            caught_events.send(FishCaughtEvent { uncle: entity, fish: fish.clone() });
            uncle.basket.add_fish(fish);
        }
    }
}

/// Picks one part by weight. Luck scales up parts with more rarity points.
pub fn roll_weighted_part(rng: &mut ChaCha8Rng, parts: &[FishPart], luck: f32) -> FishPart {
    let weight_of = |p: &FishPart| {
        p.weight as f32 * (1.0 + luck.max(0.0) * p.rarity_points as f32 / LUCK_POINT_SCALE)
    };
    let total: f32 = parts.iter().map(weight_of).sum();
    let mut roll = rng.gen::<f32>() * total;
    for part in parts {
        roll -= weight_of(part);
        if roll < 0.0 {
            return part.clone();
        }
    }
    // Float rounding can leave a sliver at the end.
    parts.last().expect("catalog slots are validated non-empty").clone()
}

/// 3+ parts sharing a non-Standard tag.
fn has_synergy(parts: &FishParts) -> bool {
    let tags: Vec<LoreTag> = parts.iter().map(|p| p.tag).collect();
    tags.iter()
        .any(|&tag| tag != LoreTag::Standard && tags.iter().filter(|&&t| t == tag).count() >= 3)
}

fn display_name(parts: &FishParts) -> String {
    let name = parts.iter()
        .map(|p| p.name.as_str())
        .filter(|n| !n.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if name.is_empty() { "Mystery Fish".to_string() } else { name }
}

/// Rolls a fish from four slots. Deterministic for a given RNG state and catalog.
pub fn roll_modular_fish(
    rng: &mut ChaCha8Rng,
    catalog: &PartCatalog,
    luck: f32,
    caught_by: UncleType,
) -> Fish {
    let parts = FishParts {
        aura: roll_weighted_part(rng, &catalog.auras, luck),
        tech_mod: roll_weighted_part(rng, &catalog.tech_mods, luck),
        species: roll_weighted_part(rng, &catalog.species, luck),
        tail: roll_weighted_part(rng, &catalog.tails, luck),
    };

    let points: u32 = parts.iter().map(|p| p.rarity_points).sum();
    let synergy = has_synergy(&parts);
    let mult: f32 = parts.iter().map(|p| p.value_mult).product();
    let synergy_mult = if synergy { SYNERGY_VALUE_MULT } else { 1.0 };
    let value = (FISH_BASE_VALUE * mult * synergy_mult).round().max(1.0) as u32;

    Fish {
        thrash: None,
        name: display_name(&parts),
        signature: parts.iter().map(|p| p.id.as_str()).collect::<Vec<_>>().join(":"),
        rarity: FishRarity::from_points(points),
        value,
        synergy,
        parts,
        time_alive: 0.0,
        caught_by_uncle: caught_by,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn part(id: &str, name: &str, weight: u32, points: u32, mult: f32, tag: LoreTag) -> FishPart {
        FishPart { id: id.into(), name: name.into(), weight, rarity_points: points, value_mult: mult, escape_delta: 0.0, tag, stabilizer: 0.0 }
    }

    #[test]
    fn same_seed_same_fish() {
        let catalog = PartCatalog::embedded();
        let mut a = ChaCha8Rng::seed_from_u64(9);
        let mut b = ChaCha8Rng::seed_from_u64(9);
        for _ in 0..50 {
            let fa = roll_modular_fish(&mut a, &catalog, 0.5, UncleType::Japanese);
            let fb = roll_modular_fish(&mut b, &catalog, 0.5, UncleType::Japanese);
            assert_eq!(fa.signature, fb.signature);
            assert_eq!(fa.value, fb.value);
        }
    }

    #[test]
    fn synergy_doubles_value_and_names_skip_blank_parts() {
        let g = |id| part(id, "", 1, 0, 1.0, LoreTag::FiveG);
        let catalog = PartCatalog {
            auras: vec![part("a", "5G-Enabled", 1, 8, 2.0, LoreTag::FiveG)],
            tech_mods: vec![g("t")],
            species: vec![part("s", "Signal Eel", 1, 12, 1.0, LoreTag::FiveG)],
            tails: vec![part("l", "", 1, 0, 1.0, LoreTag::Standard)],
        };
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let fish = roll_modular_fish(&mut rng, &catalog, 0.0, UncleType::Mongolian);
        assert!(fish.synergy);
        assert_eq!(fish.value, (FISH_BASE_VALUE * 2.0 * SYNERGY_VALUE_MULT) as u32);
        assert_eq!(fish.name, "5G-Enabled Signal Eel");
        assert_eq!(fish.signature, "a:t:s:l");
        assert_eq!(fish.rarity, FishRarity::Uncommon); // 20 points
    }

    #[test]
    fn luck_shifts_rolls_toward_rarer_parts() {
        let parts = vec![
            part("common", "", 90, 0, 1.0, LoreTag::Standard),
            part("rare", "", 10, 15, 1.0, LoreTag::Caspian),
        ];
        let count_rare = |luck| {
            let mut rng = ChaCha8Rng::seed_from_u64(3);
            (0..5000).filter(|_| roll_weighted_part(&mut rng, &parts, luck).id == "rare").count()
        };
        assert!(count_rare(1.0) > count_rare(0.0) * 2);
    }

    #[test]
    fn average_value_stays_near_old_economy() {
        // The old 3-tier fish averaged about 10g. Keep early-game income in that range.
        let catalog = PartCatalog::embedded();
        let mut rng = ChaCha8Rng::seed_from_u64(11);
        let n = 20_000;
        let total: u64 = (0..n)
            .map(|_| roll_modular_fish(&mut rng, &catalog, 0.0, UncleType::Mongolian).value as u64)
            .sum();
        let avg = total as f32 / n as f32;
        assert!((7.0..=16.0).contains(&avg), "average fish value {avg}");
    }
}
