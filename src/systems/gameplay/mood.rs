//! Uncle moods: night-time dozing, burnout after an emergency sprint, and the
//! Hustle Surge a click buys.

use bevy::prelude::*;
use rand::Rng;
use crate::art::palette;
use crate::components::{MoodMarker, Uncle, UncleMood, UncleState};
use crate::constants::*;
use crate::events::UncleDozedEvent;
use crate::resources::{DayNightCycle, WorldSeed};

/// Counts burnout and hustle down; at night uncles nod off now and then, and
/// dawn wakes any who are still dozing.
pub fn uncle_mood_system(
    mut uncles_q: Query<(Entity, &mut Uncle)>,
    cycle: Res<DayNightCycle>,
    mut world_seed: ResMut<WorldSeed>,
    time: Res<Time>,
    mut dozed: EventWriter<UncleDozedEvent>,
) {
    let dt = time.delta_seconds();
    let night = !cycle.is_daytime();
    for (entity, mut uncle) in uncles_q.iter_mut() {
        uncle.mood = tick_mood(uncle.mood, dt, night);
        let can_doze = night && !uncle.hand && uncle.mood == UncleMood::Awake && uncle.state == UncleState::Fishing;
        if can_doze && world_seed.rng.gen::<f32>() < DOZE_CHANCE_PER_SECOND * dt {
            uncle.mood = UncleMood::Dozing;
            dozed.send(UncleDozedEvent { uncle: entity });
        }
    }
}

/// One frame of a mood: timers run down, and morning ends a doze.
pub fn tick_mood(mood: UncleMood, dt: f32, night: bool) -> UncleMood {
    match mood {
        UncleMood::Burnout(s) if s > dt => UncleMood::Burnout(s - dt),
        UncleMood::Hustle(s) if s > dt => UncleMood::Hustle(s - dt),
        UncleMood::Burnout(_) | UncleMood::Hustle(_) => UncleMood::Awake,
        UncleMood::Dozing if !night => UncleMood::Awake,
        m => m,
    }
}

/// "Zz" over sleepers, a saffron spark over hustlers; sleepers are dimmed.
pub fn update_mood_markers(
    uncles_q: Query<(&Uncle, &Children, &mut Sprite)>,
    mut markers: Query<&mut Text, With<MoodMarker>>,
    time: Res<Time>,
) {
    let mut uncles_q = uncles_q;
    let t = time.elapsed_seconds();
    for (uncle, children, mut sprite) in uncles_q.iter_mut() {
        let (label, color) = if uncle.has_thrashing_fish() {
            ("!!", palette::ALERT)
        } else if uncle.sprinting {
            (">>", palette::GOLD)
        } else {
            match uncle.mood {
            UncleMood::Dozing => (if (t * 1.5) as i32 % 2 == 0 { "Zz" } else { "zZ" }, palette::TEXT_MAIN),
            UncleMood::Burnout(_) => ("Zz", palette::ALERT),
            UncleMood::Hustle(_) => (if (t * 6.0) as i32 % 2 == 0 { "*" } else { "+" }, palette::GOLD),
            UncleMood::Awake => ("", palette::TEXT_MAIN),
            }
        };
        // Thrashing fish: flash red. Sprinting: warm. Asleep: dim.
        let flash = (t * 10.0) as i32 % 2 == 0;
        let tint = if uncle.has_thrashing_fish() && flash {
            Color::srgb(1.0, 0.45, 0.40)
        } else if uncle.sprinting {
            Color::srgb(1.0, 0.92, 0.75)
        } else if uncle.mood.is_asleep() {
            Color::srgb(0.62, 0.62, 0.75)
        } else {
            Color::WHITE
        };
        if sprite.color != tint {
            sprite.color = tint;
        }
        for &child in children.iter() {
            if let Ok(mut text) = markers.get_mut(child) {
                if text.sections[0].value != label {
                    text.sections[0].value = label.to_string();
                }
                text.sections[0].style.color = color;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moods_run_down_and_dawn_wakes_dozers() {
        assert_eq!(tick_mood(UncleMood::Hustle(1.0), 0.4, false), UncleMood::Hustle(0.6));
        assert_eq!(tick_mood(UncleMood::Hustle(0.3), 0.4, false), UncleMood::Awake);
        assert_eq!(tick_mood(UncleMood::Burnout(0.3), 0.4, true), UncleMood::Awake);
        assert_eq!(tick_mood(UncleMood::Dozing, 0.4, true), UncleMood::Dozing);
        assert_eq!(tick_mood(UncleMood::Dozing, 0.4, false), UncleMood::Awake);
    }
}
