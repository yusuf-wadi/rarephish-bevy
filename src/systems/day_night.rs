use bevy::prelude::*;
use crate::resources::DayNightCycle;
use crate::art::palette::{GOLD, GOOD};
use crate::art::UiAssets;
use crate::components::{CashOutStatusText, DayNumberText, TimeOfDayIcon, TimeOfDayText, Uncle, UncleState};
use crate::constants::*;

/// Updates the day/night cycle progression
pub fn day_night_cycle_system(
    mut day_night: ResMut<DayNightCycle>,
    time: Res<Time>,
) {
    day_night.time_elapsed += time.delta_seconds();

    // Calculate progress through day (0.0 to 1.0)
    day_night.day_progress = (day_night.time_elapsed / DAY_LENGTH_SECONDS) % 1.0;

    // Check if new day started
    if day_night.time_elapsed >= DAY_LENGTH_SECONDS {
        day_night.time_elapsed = 0.0;
        day_night.new_day();
        println!("☀️ Day {} begins!", day_night.day_number);
    }

    // Update day/night state
    let was_day = day_night.is_day;
    day_night.is_day = day_night.is_daytime();

    // Transition events
    if !was_day && day_night.is_day {
        println!("🌅 Dawn - daytime begins");
    } else if was_day && !day_night.is_day {
        println!("🌆 Dusk - nighttime begins");
    }
}

/// Updates the clock chip and cash-out counter in the top bar.
pub fn update_day_night_ui(
    cycle: Res<DayNightCycle>,
    uncles_q: Query<&Uncle>,
    ui: Res<UiAssets>,
    mut texts: ParamSet<(
        Query<&mut Text, With<DayNumberText>>,
        Query<&mut Text, With<TimeOfDayText>>,
        Query<&mut Text, With<CashOutStatusText>>,
    )>,
    mut icon_q: Query<&mut UiImage, With<TimeOfDayIcon>>,
) {
    if let Ok(mut text) = texts.p0().get_single_mut() {
        text.sections[0].value = format!("DAY {} · {}", cycle.day_number, cycle.time_of_day_text().to_uppercase());
    }
    if let Ok(mut text) = texts.p1().get_single_mut() {
        text.sections[0].value = cycle.time_string();
        text.sections[0].style.color = cycle.time_of_day_color();
    }
    if let Ok(mut text) = texts.p2().get_single_mut() {
        // How many uncles are out walking to market or back.
        let walking = uncles_q.iter().filter(|u| u.state != UncleState::Fishing).count();
        let (value, color) = if walking > 0 {
            (format!("{walking} WALKING"), GOLD)
        } else {
            ("OPEN".to_string(), GOOD)
        };
        if text.sections[0].value != value {
            text.sections[0].value = value;
        }
        text.sections[0].style.color = color;
    }
    if let Ok(mut image) = icon_q.get_single_mut() {
        let want = if cycle.is_daytime() { &ui.sun } else { &ui.moon };
        if image.texture != *want {
            image.texture = want.clone();
        }
    }
}
