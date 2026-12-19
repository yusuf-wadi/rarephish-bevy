//! Hands-on fishing: your own uncle on the first dock fishes only when you do.
//! Cast (F or the reel key), wait for the bobber to dip, strike inside the
//! window, then hold to keep the needle in the drifting green zone until the
//! fish is landed. Rarer fish get a narrower, faster zone. A reel that never
//! leaves the zone is perfect and adds HAND_PERFECT_BONUS to the fish's value.

use bevy::prelude::*;
use rand::Rng;
use rand_chacha::ChaCha8Rng;
use crate::art::{palette, UiAssets, WorldArt};
use crate::components::{BlocksPointer, Fish, FishRarity, FloatText, Uncle, UncleKit, UncleState, UncleType};
use crate::constants::*;
use crate::data_loader::PartCatalog;
use crate::events::FishCaughtEvent;
use crate::resources::{ShrimpMarket, TileGrid, WorldSeed};
use crate::systems::hud::{bevel, keycap, screen, text, ActiveTab, Tab, C_AMBER, C_CREAM, C_LO, C_PHOS, C_RED};
use crate::systems::tilemap::tile_world_pos;

/// Seconds the bobber sits before a bite.
pub const HAND_WAIT: (f32, f32) = (1.2, 3.5);
/// Seconds to strike once the bobber dips.
pub const HAND_STRIKE_WINDOW: f32 = 0.8;
/// Landing meter: fills in the zone, drains outside it.
pub const HAND_FILL_PER_SECOND: f32 = 0.55;
pub const HAND_DRAIN_PER_SECOND: f32 = 0.3;
pub const HAND_START_FILL: f32 = 0.3;
/// Needle physics (0..1 track): holding pushes up, letting go drops.
pub const HAND_LIFT: f32 = 1.8;
pub const HAND_GRAVITY: f32 = 1.5;
/// A perfect reel adds this share to the fish's value.
pub const HAND_PERFECT_BONUS: f32 = 0.25;
/// Seconds a result shows on the reel screen.
pub const HAND_RESULT_SECS: f32 = 1.4;
/// A hired uncle's uncommon-or-better bite waits this long for you to take over.
pub const HOOK_SECS: f32 = 4.0;
/// Click radius (world px) around a hooked uncle.
pub const HOOK_CLICK_RADIUS: f32 = 40.0;

/// Odds a hired uncle lands a fish alone: steady on commons, shakier the
/// rarer. `skill` (0..1, from gear R&D) closes that share of the gap to sure.
pub fn auto_land_chance(rarity: FishRarity, skill: f32) -> f32 {
    let base = base_land_chance(rarity);
    base + (1.0 - base) * skill.clamp(0.0, 1.0)
}

fn base_land_chance(rarity: FishRarity) -> f32 {
    match rarity {
        FishRarity::Common => 1.0,
        FishRarity::Uncommon => 0.6,
        FishRarity::Rare => 0.35,
        FishRarity::CaspianElite => 0.2,
        FishRarity::AzerbaijanSovereign => 0.1,
    }
}

/// Zone width and drift speed by rarity: rarer is narrower and quicker.
pub fn zone_for(rarity: FishRarity) -> (f32, f32) {
    match rarity {
        FishRarity::Common => (0.36, 0.25),
        FishRarity::Uncommon => (0.30, 0.35),
        FishRarity::Rare => (0.24, 0.45),
        FishRarity::CaspianElite => (0.19, 0.55),
        FishRarity::AzerbaijanSovereign => (0.15, 0.65),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Cast {
    #[default]
    Idle,
    /// Bobber in the water.
    Waiting(f32),
    /// The bobber dipped: strike before this runs out.
    Bite(f32),
    Reeling(Reel),
    /// What happened, shown briefly: landed (perfect?) or lost.
    Result { landed: bool, perfect: bool, left: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Reel {
    pub fish: Fish,
    /// A hired uncle whose bite you took over; None for your own line.
    pub owner: Option<Entity>,
    /// Zone centre and width on the 0..1 track, and its drift.
    pub zone: f32,
    pub width: f32,
    pub drift: f32,
    pub needle: f32,
    pub needle_vel: f32,
    pub fill: f32,
    pub perfect: bool,
}

impl Reel {
    pub fn new(fish: Fish) -> Self {
        let (width, speed) = zone_for(fish.rarity);
        Self { fish, owner: None, zone: 0.5, width, drift: speed, needle: 0.5, needle_vel: 0.0, fill: HAND_START_FILL, perfect: true }
    }

    pub fn in_zone(&self) -> bool {
        (self.needle - self.zone).abs() <= self.width * 0.5
    }

    /// One step: `holding` lifts the needle. Returns Some(landed) when done.
    pub fn step(&mut self, dt: f32, holding: bool, rng: &mut ChaCha8Rng) -> Option<bool> {
        // The zone wanders, turning at the ends and now and then on its own.
        if rng.gen::<f32>() < dt * 0.8 {
            self.drift = -self.drift;
        }
        self.zone += self.drift * dt;
        let half = self.width * 0.5;
        if self.zone < half || self.zone > 1.0 - half {
            self.zone = self.zone.clamp(half, 1.0 - half);
            self.drift = -self.drift;
        }
        self.needle_vel += if holding { HAND_LIFT } else { -HAND_GRAVITY } * dt;
        self.needle_vel = self.needle_vel.clamp(-1.0, 1.0);
        self.needle += self.needle_vel * dt;
        if self.needle <= 0.0 || self.needle >= 1.0 {
            self.needle = self.needle.clamp(0.0, 1.0);
            self.needle_vel = 0.0;
        }
        if self.in_zone() {
            self.fill += HAND_FILL_PER_SECOND * dt;
        } else {
            self.fill -= HAND_DRAIN_PER_SECOND * dt;
            self.perfect = false;
        }
        if self.fill >= 1.0 {
            Some(true)
        } else if self.fill <= 0.0 {
            Some(false)
        } else {
            None
        }
    }
}

/// The hand line's state.
#[derive(Resource, Default)]
pub struct HandLine {
    pub cast: Cast,
    /// A hooked uncle you clicked: their reel starts as soon as your line is free.
    pub takeover: Option<Entity>,
}

/// Value of a hand-landed fish.
pub fn landed_value(value: u32, perfect: bool) -> u32 {
    if perfect {
        (value as f32 * (1.0 + HAND_PERFECT_BONUS)).round() as u32
    } else {
        value
    }
}

/// Keeps exactly one hand uncle: on the first start dock once the world exists.
#[allow(clippy::too_many_arguments)]
pub fn ensure_hand_uncle(
    mut commands: Commands,
    uncles: Query<(Entity, &Uncle)>,
    grid: Res<TileGrid>,
    ui: Res<UiAssets>,
    world_art: Res<WorldArt>,
    research: Res<super::Research>,
    docks: Res<super::Docks>,
) {
    if grid.0.is_empty() {
        return;
    }
    let hands: Vec<(Entity, &Uncle)> = uncles.iter().filter(|(_, u)| u.hand).collect();
    if hands.len() > 1 {
        // A load can briefly meet a fresh one: keep the one with fish.
        let keep = hands.iter().max_by_key(|(_, u)| u.basket.fish.len()).map(|(e, _)| *e);
        for (e, _) in hands.iter().filter(|(e, _)| Some(*e) != keep) {
            commands.entity(*e).despawn_recursive();
        }
        return;
    }
    if !hands.is_empty() {
        return;
    }
    let Some(dock) = START_DOCKS.iter().copied().find(|&i| docks.is_built(i)) else { return };
    let site = super::dock_site(&grid.0, dock);
    let (x, y) = (site.x as usize, site.y as usize);
    let crew: Vec<u8> = uncles.iter().filter(|(_, u)| u.x == x && u.y == y).map(|(_, u)| u.slot).collect();
    let Some(slot) = (0..CREW_MAX as u8).find(|s| !crew.contains(s)) else { return };
    let kit = UncleKit { hand: true, ..default() };
    super::placement::spawn_uncle(&mut commands, &ui, &world_art, UncleType::Mongolian, tile_world_pos(x, y), x, y, Vec::new(), slot, kit, research.rod_tier());
}

#[derive(Component)]
pub struct ReelPanel;
#[derive(Component)]
pub struct ReelKey;
#[derive(Component)]
pub struct ReelKeyLabel;
#[derive(Component)]
pub struct ReelZone;
#[derive(Component)]
pub struct ReelNeedle;
#[derive(Component)]
pub struct ReelFill;

const TRACK_W: f32 = 150.0;

/// The reel screen in the board's bottom-left corner: a key, the track, the landing bar.
pub fn spawn_reel_panel(mut commands: Commands, ui: Res<UiAssets>) {
    commands
        .spawn((
            NodeBundle {
                style: Style {
                    position_type: PositionType::Absolute,
                    left: Val::Px(290.0),
                    top: Val::Px(712.0),
                    padding: UiRect::all(Val::Px(6.0)),
                    column_gap: Val::Px(8.0),
                    align_items: AlignItems::Center,
                    ..default()
                },
                background_color: crate::systems::hud::C_CASE.into(),
                visibility: Visibility::Hidden,
                ..default()
            },
            ReelPanel,
            BlocksPointer,
        ))
        .with_children(|p| {
            bevel(p, 2.0, true);
            p.spawn((keycap(Style { width: Val::Px(64.0), height: Val::Px(52.0), justify_content: JustifyContent::Center, align_items: AlignItems::Center, ..default() }), ReelKey))
                .with_children(|k| {
                    bevel(k, 2.0, true);
                    k.spawn((text("CAST", &ui.display, 10.0, C_CREAM), ReelKeyLabel));
                });
            p.spawn(NodeBundle { style: Style { flex_direction: FlexDirection::Column, row_gap: Val::Px(6.0), ..default() }, ..default() })
                .with_children(|col| {
                    // The track: green zone and the needle.
                    col.spawn(screen(Style { width: Val::Px(TRACK_W), height: Val::Px(22.0), ..default() }))
                        .with_children(|t| {
                            t.spawn((NodeBundle { style: Style { position_type: PositionType::Absolute, height: Val::Percent(100.0), ..default() }, background_color: C_PHOS.with_alpha(0.55).into(), ..default() }, ReelZone));
                            t.spawn((NodeBundle { style: Style { position_type: PositionType::Absolute, width: Val::Px(4.0), height: Val::Percent(100.0), ..default() }, background_color: C_AMBER.into(), ..default() }, ReelNeedle));
                        });
                    // Landing bar.
                    col.spawn(NodeBundle { style: Style { width: Val::Px(TRACK_W), height: Val::Px(8.0), border: UiRect::all(Val::Px(1.0)), ..default() }, border_color: C_LO.into(), ..default() })
                        .with_children(|b| {
                            b.spawn((NodeBundle { style: Style { width: Val::Percent(0.0), height: Val::Percent(100.0), ..default() }, background_color: C_PHOS.into(), ..default() }, ReelFill));
                        });
                });
        });
}

/// Cast, strike and reel. F or the reel key; holding either reels in.
#[allow(clippy::too_many_arguments)]
pub fn hand_line_system(
    mut commands: Commands,
    mut line: ResMut<HandLine>,
    keys: Res<ButtonInput<KeyCode>>,
    key_q: Query<&Interaction, With<ReelKey>>,
    mut uncles: Query<(Entity, &mut Uncle)>,
    mut world_seed: ResMut<WorldSeed>,
    catalog: Res<PartCatalog>,
    (market, research, progress, active): (Res<ShrimpMarket>, Res<super::Research>, Res<crate::resources::Progress>, Res<ActiveTab>),
    ui: Res<UiAssets>,
    time: Res<Time>,
    mut pressed_before: Local<bool>,
    mut caught: EventWriter<FishCaughtEvent>,
) {
    let dt = time.delta_seconds();
    let Some(entity) = uncles.iter().find(|(_, u)| u.hand).map(|(e, _)| e) else {
        line.cast = Cast::Idle;
        return;
    };
    let holding = active.0 == Tab::Coast && (keys.pressed(KeyCode::KeyF) || key_q.iter().any(|i| *i == Interaction::Pressed));
    // A tap can start and end inside one frame, so just_pressed counts too.
    let pressed = active.0 == Tab::Coast && (keys.just_pressed(KeyCode::KeyF) || (holding && !*pressed_before));
    *pressed_before = holding;
    // Taking over a hired uncle's bite: a click on them, or F when one is waiting.
    let free = matches!(line.cast, Cast::Idle | Cast::Waiting(_) | Cast::Result { .. });
    if free {
        let wanted = line.takeover.take().filter(|e| uncles.get(*e).is_ok_and(|(_, u)| u.hooked.is_some())).or_else(|| {
            pressed.then(|| {
                uncles.iter().filter(|(_, u)| u.hooked.is_some()).max_by_key(|(_, u)| u.hooked.as_ref().map(|(f, _)| f.rarity)).map(|(e, _)| e)
            })?
        });
        if let Some(owner) = wanted {
            if let Ok((_, mut u)) = uncles.get_mut(owner) {
                if let Some((fish, _)) = u.hooked.take() {
                    let mut reel = Reel::new(fish);
                    reel.owner = Some(owner);
                    line.cast = Cast::Reeling(reel);
                    return;
                }
            }
        }
    }
    line.takeover = None;
    let Ok((_, mut uncle)) = uncles.get_mut(entity) else { return };
    let ready = uncle.state == UncleState::Fishing && !uncle.basket.is_full();
    let float = |commands: &mut Commands, label: &str, color: Color, pos: Vec2| {
        commands.spawn((
            Text2dBundle {
                text: Text::from_section(label.to_string(), TextStyle { font: ui.display.clone(), font_size: 22.0, color }),
                transform: Transform::from_xyz(pos.x, pos.y + TILE_SIZE * 1.2, 9.5),
                ..default()
            },
            FloatText(Timer::from_seconds(0.9, TimerMode::Once)),
        ));
    };
    let next = match std::mem::take(&mut line.cast) {
        Cast::Idle => {
            if pressed && ready {
                Cast::Waiting(world_seed.rng.gen_range(HAND_WAIT.0..HAND_WAIT.1))
            } else {
                Cast::Idle
            }
        }
        Cast::Waiting(_) if !ready => Cast::Idle,
        Cast::Waiting(left) => {
            if pressed {
                // Struck too early: the fish spooks.
                Cast::Result { landed: false, perfect: false, left: HAND_RESULT_SECS }
            } else if left - dt <= 0.0 {
                float(&mut commands, "!", palette::GOLD, uncle.pos);
                Cast::Bite(HAND_STRIKE_WINDOW)
            } else {
                Cast::Waiting(left - dt)
            }
        }
        Cast::Bite(left) => {
            if pressed && ready {
                let luck = uncle.uncle_type.part_luck() + market.chum_luck() + progress.relics as f32 * RELIC_LUCK + research.luck();
                let fish = super::roll_modular_fish(&mut world_seed.rng, &catalog, luck, uncle.uncle_type);
                Cast::Reeling(Reel::new(fish))
            } else if left - dt <= 0.0 || !ready {
                Cast::Result { landed: false, perfect: false, left: HAND_RESULT_SECS }
            } else {
                Cast::Bite(left - dt)
            }
        }
        Cast::Reeling(mut reel) => match reel.step(dt, holding, &mut world_seed.rng) {
            Some(true) => {
                let mut fish = reel.fish.clone();
                fish.value = landed_value(fish.value, reel.perfect);
                let who = reel.owner.unwrap_or(entity);
                drop(uncle);
                if let Ok((_, mut u)) = uncles.get_mut(who) {
                    if reel.perfect {
                        float(&mut commands, "PERFECT", palette::GOLD, u.pos);
                    }
                    caught.send(FishCaughtEvent { uncle: who, fish: fish.clone() });
                    u.basket.add_fish(fish);
                }
                Cast::Result { landed: true, perfect: reel.perfect, left: HAND_RESULT_SECS }
            }
            Some(false) => {
                let who = reel.owner.unwrap_or(entity);
                drop(uncle);
                if let Ok((_, u)) = uncles.get(who) {
                    float(&mut commands, "SNAP", palette::ALERT, u.pos);
                }
                Cast::Result { landed: false, perfect: false, left: HAND_RESULT_SECS }
            }
            None => Cast::Reeling(reel),
        },
        Cast::Result { landed, perfect, left } => {
            if left - dt <= 0.0 || pressed {
                Cast::Idle
            } else {
                Cast::Result { landed, perfect, left: left - dt }
            }
        }
    };
    line.cast = next;
}

/// Hired uncles' bites: count down, then the uncle tries alone.
pub fn hook_system(
    mut commands: Commands,
    mut uncles: Query<(Entity, &mut Uncle)>,
    mut world_seed: ResMut<WorldSeed>,
    research: Res<super::Research>,
    ui: Res<UiAssets>,
    time: Res<Time>,
    mut caught: EventWriter<FishCaughtEvent>,
) {
    let dt = time.delta_seconds();
    let skill = research.auto_reel();
    for (e, mut uncle) in uncles.iter_mut() {
        let Some((_, left)) = uncle.hooked.as_mut() else { continue };
        *left -= dt;
        if *left > 0.0 {
            continue;
        }
        let (fish, _) = uncle.hooked.take().unwrap();
        let landed = world_seed.rng.gen::<f32>() < auto_land_chance(fish.rarity, skill);
        let (label, color) = if landed { ("+", palette::color(palette::RARITY[fish.rarity as usize])) } else { ("SNAP", palette::ALERT) };
        commands.spawn((
            Text2dBundle {
                text: Text::from_section(label, TextStyle { font: ui.display.clone(), font_size: 20.0, color }),
                transform: Transform::from_xyz(uncle.pos.x, uncle.pos.y + TILE_SIZE * 1.2, 9.5),
                ..default()
            },
            FloatText(Timer::from_seconds(0.9, TimerMode::Once)),
        ));
        if landed {
            caught.send(FishCaughtEvent { uncle: e, fish: fish.clone() });
            uncle.basket.add_fish(fish);
        }
    }
}

/// A click on a hooked uncle asks for the reel.
pub fn hook_click(
    mouse: Res<ButtonInput<MouseButton>>,
    pointer: Res<crate::resources::Pointer>,
    active: Res<ActiveTab>,
    uncles: Query<(Entity, &Uncle)>,
    mut line: ResMut<HandLine>,
) {
    if active.0 != Tab::Coast || pointer.over_ui || !mouse.just_pressed(MouseButton::Left) {
        return;
    }
    let Some(at) = pointer.world else { return };
    line.takeover = uncles
        .iter()
        .filter(|(_, u)| u.hooked.is_some() && u.pos.distance(at) < HOOK_CLICK_RADIUS + TILE_SIZE * 0.5)
        .min_by(|a, b| a.1.pos.distance(at).total_cmp(&b.1.pos.distance(at)))
        .map(|(e, _)| e)
        .or(line.takeover);
}

#[derive(Component)]
pub struct HookMarker(pub Entity);

/// A "!" in the fish's rarity color over every hooked uncle, blinking faster as time runs out.
pub fn hook_markers(
    mut commands: Commands,
    uncles: Query<(Entity, &Uncle)>,
    mut markers: Query<(Entity, &HookMarker, &mut Transform, &mut Text, &mut Visibility)>,
    ui: Res<UiAssets>,
    time: Res<Time>,
) {
    let mut have = Vec::new();
    for (m, marker, mut tf, mut text, mut vis) in markers.iter_mut() {
        let Some((_, u)) = uncles.get(marker.0).ok().filter(|(_, u)| u.hooked.is_some()) else {
            commands.entity(m).despawn_recursive();
            continue;
        };
        let (fish, left) = u.hooked.as_ref().unwrap();
        have.push(marker.0);
        tf.translation = Vec3::new(u.pos.x, u.pos.y + TILE_SIZE * 1.1, 9.4);
        text.sections[0].style.color = palette::color(palette::RARITY[fish.rarity as usize]);
        let rate = if *left < 1.5 { 8.0 } else { 3.0 };
        *vis = if (time.elapsed_seconds() * rate) as i32 % 2 == 0 { Visibility::Inherited } else { Visibility::Hidden };
    }
    for (e, u) in uncles.iter() {
        let Some((fish, _)) = &u.hooked else { continue };
        if have.contains(&e) {
            continue;
        }
        commands.spawn((
            Text2dBundle {
                text: Text::from_section("!", TextStyle { font: ui.display.clone(), font_size: 42.0, color: palette::color(palette::RARITY[fish.rarity as usize]) }),
                transform: Transform::from_xyz(u.pos.x, u.pos.y + TILE_SIZE * 1.1, 9.4),
                ..default()
            },
            HookMarker(e),
        ));
    }
}

/// Draws the reel screen: key label, zone, needle and landing bar.
#[allow(clippy::too_many_arguments)]
pub fn reel_panel_visuals(
    line: Res<HandLine>,
    active: Res<ActiveTab>,
    uncles: Query<&Uncle>,
    mut panel: Query<&mut Visibility, With<ReelPanel>>,
    mut label: Query<&mut Text, With<ReelKeyLabel>>,
    mut zone: Query<(&mut Style, &mut BackgroundColor), (With<ReelZone>, Without<ReelNeedle>, Without<ReelFill>)>,
    mut needle: Query<(&mut Style, &mut BackgroundColor), (With<ReelNeedle>, Without<ReelZone>, Without<ReelFill>)>,
    mut fill: Query<(&mut Style, &mut BackgroundColor), (With<ReelFill>, Without<ReelZone>, Without<ReelNeedle>)>,
    time: Res<Time>,
) {
    let hand = uncles.iter().find(|u| u.hand);
    let show = hand.is_some() && active.0 == Tab::Coast;
    for mut v in panel.iter_mut() {
        let want = if show { Visibility::Inherited } else { Visibility::Hidden };
        if *v != want {
            *v = want;
        }
    }
    let Some(hand) = hand else { return };
    let blink = (time.elapsed_seconds() * 6.0) as i32 % 2 == 0;
    let waiting_hook = uncles.iter().filter_map(|u| u.hooked.as_ref().map(|(f, _)| f.rarity)).max();
    let (word, color) = match &line.cast {
        Cast::Idle | Cast::Waiting(_) | Cast::Result { .. } if waiting_hook.is_some() => {
            ("!", if blink { palette::color(palette::RARITY[waiting_hook.unwrap() as usize]) } else { C_CREAM })
        }
        Cast::Idle if hand.basket.is_full() => ("FULL", C_RED),
        Cast::Idle if hand.state != UncleState::Fishing => ("...", C_LO),
        Cast::Idle => ("CAST", C_CREAM),
        Cast::Waiting(_) => ("~ ~", C_LO),
        Cast::Bite(_) => ("!", if blink { C_AMBER } else { C_CREAM }),
        Cast::Reeling(_) => ("REEL", C_AMBER),
        Cast::Result { landed: true, perfect: true, .. } => ("+25%", palette::GOLD),
        Cast::Result { landed: true, .. } => ("OK", C_PHOS),
        Cast::Result { landed: false, .. } => ("X", C_RED),
    };
    for mut t in label.iter_mut() {
        if t.sections[0].value != word {
            t.sections[0].value = word.to_string();
        }
        t.sections[0].style.color = color;
    }
    let reel = match &line.cast {
        Cast::Reeling(r) => Some(r),
        _ => None,
    };
    for (mut s, mut bg) in zone.iter_mut() {
        let (c, w) = reel.map_or((0.5, 0.0), |r| (r.zone, r.width));
        s.left = Val::Px((c - w * 0.5) * TRACK_W);
        s.width = Val::Px(w * TRACK_W);
        bg.0 = if reel.is_some_and(|r| r.in_zone()) { C_PHOS.with_alpha(0.75) } else { C_PHOS.with_alpha(0.4) };
    }
    for (mut s, mut bg) in needle.iter_mut() {
        let n = reel.map_or(0.5, |r| r.needle);
        s.left = Val::Px(n * (TRACK_W - 4.0));
        bg.0 = if reel.is_some() { C_AMBER } else { C_LO };
    }
    for (mut s, mut bg) in fill.iter_mut() {
        let f = reel.map_or(0.0, |r| r.fill);
        s.width = Val::Percent(f.clamp(0.0, 1.0) * 100.0);
        bg.0 = if reel.is_some_and(|r| !r.perfect) { C_AMBER } else { C_PHOS };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn fish(rarity: FishRarity) -> Fish {
        let part = crate::components::FishPart { id: "x".into(), name: "".into(), weight: 1, rarity_points: 0, value_mult: 1.0, escape_delta: 0.0, tag: crate::components::LoreTag::Standard, stabilizer: 0.0 };
        Fish {
            name: "Test".into(),
            signature: "x".into(),
            parts: crate::components::FishParts { aura: part.clone(), tech_mod: part.clone(), species: part.clone(), tail: part },
            rarity,
            value: 100,
            synergy: false,
            time_alive: 0.0,
            thrash: None,
            caught_by_uncle: UncleType::Mongolian,
        }
    }

    /// Holds when the needle is below the zone centre: a decent player.
    fn play(rarity: FishRarity, seed: u64) -> Option<bool> {
        let mut rng = ChaCha8Rng::seed_from_u64(seed);
        let mut reel = Reel::new(fish(rarity));
        for _ in 0..2000 {
            let hold = reel.needle < reel.zone - reel.needle_vel * 0.15;
            if let Some(done) = reel.step(1.0 / 60.0, hold, &mut rng) {
                return Some(done);
            }
        }
        None
    }

    #[test]
    fn letting_go_loses_the_fish() {
        let mut rng = ChaCha8Rng::seed_from_u64(1);
        let mut reel = Reel::new(fish(FishRarity::Common));
        let mut out = None;
        for _ in 0..2000 {
            if let Some(d) = reel.step(1.0 / 60.0, false, &mut rng) {
                out = Some(d);
                break;
            }
        }
        assert_eq!(out, Some(false));
    }

    #[test]
    fn a_steady_hand_lands_commons() {
        let landed = (0..20).filter(|&s| play(FishRarity::Common, s) == Some(true)).count();
        assert!(landed >= 15, "{landed}/20");
    }

    #[test]
    fn rarer_fish_are_harder() {
        let (cw, cs) = zone_for(FishRarity::Common);
        let (sw, ss) = zone_for(FishRarity::AzerbaijanSovereign);
        assert!(sw < cw && ss > cs);
    }

    #[test]
    fn hired_uncles_land_commons_and_fumble_rares() {
        assert_eq!(auto_land_chance(FishRarity::Common, 0.0), 1.0);
        let order = [FishRarity::Uncommon, FishRarity::Rare, FishRarity::CaspianElite, FishRarity::AzerbaijanSovereign];
        assert!(order.windows(2).all(|w| auto_land_chance(w[0], 0.0) > auto_land_chance(w[1], 0.0)));
        assert!(auto_land_chance(FishRarity::Rare, 0.0) < 0.5, "a rare is worth taking over");
        // Gear upgrades make hired uncles better at it, never perfect from one chip.
        assert!(auto_land_chance(FishRarity::Rare, 0.15) > auto_land_chance(FishRarity::Rare, 0.0));
        assert!(auto_land_chance(FishRarity::AzerbaijanSovereign, 0.6) < 1.0);
    }

    #[test]
    fn a_perfect_reel_pays_a_quarter_more() {
        assert_eq!(landed_value(100, true), 125);
        assert_eq!(landed_value(100, false), 100);
    }
}
