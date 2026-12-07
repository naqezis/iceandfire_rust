//! A dragon's day: when it sleeps (`IafDragonLogic`, `isTimeToWake`), what a wild one hunts
//! (`DragonAITargetNonTamed` and the dragons' `shouldTarget`), and its voice by stage
//! (`getAmbientSound`, `getHurtSound`, `getDeathSound`).
use super::{DragonKind, DRAGON};
use mod_api::{EntityRef, Holder, Identifier, LevelRef, LivingRef, ServerHost};

/// `Level.isDay` (1.20.1): the sky's darkness under 4, from the time of day, the rain and the
/// thunder (`updateSkyBrightness`); never in a dimension with fixed time.
pub fn is_day(host: &mut dyn ServerHost, level: LevelRef) -> bool {
    let dimension = level.dimension_id();
    if matches!(dimension.as_ref(), "minecraft:the_nether" | "minecraft:the_end") {
        return false;
    }
    let time = level.day_time(&*host).unwrap_or(0);
    let (rain, thunder) = level.weather(&*host).unwrap_or((0.0, 0.0));
    // `getTimeOfDay`: the sun's angle as a fraction of the day.
    let d0 = ((time.rem_euclid(24000)) as f64 / 24000.0 - 0.25).rem_euclid(1.0);
    let d1 = 0.5 - (d0 * std::f64::consts::PI).cos() / 2.0;
    let angle = ((d0 * 2.0 + d1) / 3.0) as f32;
    let r = 1.0 - (rain * 5.0) as f64 / 16.0;
    let t = 1.0 - (thunder * 5.0) as f64 / 16.0;
    let d2 = 0.5 + 2.0 * ((angle * std::f32::consts::TAU).cos() as f64).clamp(-0.25, 0.25);
    let darkness = ((1.0 - d2 * r * t) * 11.0) as i32;
    darkness < 4
}

/// `isTimeToWake`: by day for a fire or ice dragon, by night for a lightning dragon, and always
/// while it escorts its owner.
pub fn time_to_wake(host: &mut dyn ServerHost, entity: EntityRef, kind: DragonKind, command: u8) -> bool {
    if command == 2 {
        return true;
    }
    let Some(level) = entity.level(&*host) else { return true };
    let day = is_day(host, level);
    match kind {
        DragonKind::Lightning => !day,
        _ => day,
    }
}

/// `canSeeSkyFromBelowWater(blockPosition())`.
pub fn sees_sky(host: &mut dyn ServerHost, entity: EntityRef) -> bool {
    let (Some(level), Some(pos)) = (entity.level(&*host), entity.block_position(&*host)) else { return false };
    level.can_see_sky(&*host, pos).unwrap_or(false)
}

/// The water animals an ice dragon hunts (`WaterAnimal`).
const WATER_ANIMALS: [&str; 9] = [
    "minecraft:squid",
    "minecraft:glow_squid",
    "minecraft:cod",
    "minecraft:salmon",
    "minecraft:pufferfish",
    "minecraft:tropical_fish",
    "minecraft:dolphin",
    "minecraft:tadpole",
    "iceandfire:hippocampus",
];

fn kind_tag(kind: DragonKind) -> &'static str {
    match kind {
        DragonKind::Fire => "iceandfire:fire_dragon_targets",
        DragonKind::Ice => "iceandfire:ice_dragon_targets",
        DragonKind::Lightning => "iceandfire:lightning_dragon_targets",
    }
}

fn width(host: &dyn ServerHost, e: EntityRef) -> f64 {
    e.bounding_box(host).map_or(0.0, |b| b[1][0] - b[0][0])
}

/// `shouldTarget` for a wild dragon: a player, its kind's target tag, a villager, for an ice dragon
/// a water animal, and another kind of dragon no wider than itself that isn't dead.
fn should_target(host: &dyn ServerHost, dragon: EntityRef, kind: DragonKind, target: EntityRef, type_id: &str) -> bool {
    if let Some(other) = DragonKind::of_type(type_id) {
        return other != kind && width(host, dragon) >= width(host, target) && !crate::creature::is_dead_mob(target.id());
    }
    host.entity_type_in_tag(type_id, kind_tag(kind))
        || host.entity_type_in_tag(type_id, "iceandfire:villagers")
        || (kind == DragonKind::Ice && WATER_ANIMALS.contains(&type_id))
}

/// `DragonAITargetNonTamed`: the nearest living thing within the dragon's follow range (its box grown
/// that far every way) that a player outside creative is, or, when `accept(false)` (Ice and Fire's
/// hunger roll, asked for each one), another kind it hunts. Its goal doesn't need sight of it
/// (`checkSight` false).
pub fn nearest_prey(host: &mut dyn ServerHost, dragon: EntityRef, kind: DragonKind, mut accept: impl FnMut(bool) -> bool) -> Option<EntityRef> {
    let level = dragon.level(&*host)?;
    let at = dragon.position(&*host)?;
    let bb = dragon.bounding_box(&*host)?;
    let range = host.living(dragon).and_then(|l| l.attribute_value(&*host, "minecraft:follow_range")).unwrap_or(128.0);
    let min = [bb[0][0] - range, bb[0][1] - range, bb[0][2] - range];
    let max = [bb[1][0] + range, bb[1][1] + range, bb[1][2] + range];
    let own = dragon.kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
    // `canAttack` (vanilla's, which the dragon's calls): no player in peaceful.
    let peaceful = level.difficulty(&*host) == Some("peaceful");
    let mut best: Option<(f64, EntityRef)> = None;
    for e in level.entities_in(&*host, min, max).unwrap_or_default() {
        if e.id() == dragon.id() || host.living(e).and_then(|l| l.alive(&*host)) != Some(true) {
            continue;
        }
        let Some(p) = e.position(&*host) else { continue };
        let d = (p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2);
        if d > range * range {
            continue;
        }
        let type_id = e.kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
        let ok = if type_id == "minecraft:player" {
            let player = e.uuid(host).and_then(|u| host.player(u));
            let creative = player.is_some_and(|p| p.is_creative(&*host).unwrap_or(false));
            let spectator = e.spectator(&*host).unwrap_or(false);
            !creative && !spectator && !peaceful && accept(true)
        } else {
            type_id != own
                && !crate::creature::is_dead_mob(e.id())
                && accept(false)
                && should_target(host, dragon, kind, e, &type_id)
        };
        if ok && best.is_none_or(|(b, _)| d < b) {
            best = Some((d, e));
        }
    }
    best.map(|(_, e)| e)
}

/// `updateCheckPlayer` for a sleeping wild dragon: the nearest player who isn't a spectator within
/// three times its box's mean edge (`getBoundingBox().getSize() * 3`), unless they are in creative;
/// at least 4 blocks, as its target goal takes a player that near while it sleeps.
pub fn player_to_wake(host: &mut dyn ServerHost, dragon: EntityRef) -> Option<LivingRef> {
    let level = dragon.level(&*host)?;
    let at = dragon.position(&*host)?;
    let bb = dragon.bounding_box(&*host)?;
    let size = ((bb[1][0] - bb[0][0]) + (bb[1][1] - bb[0][1]) + (bb[1][2] - bb[0][2])) / 3.0;
    let range = (size * 3.0).max(4.0);
    let mut best: Option<(f64, mod_api::PlayerRef)> = None;
    for p in level.online_players(&*host).unwrap_or_default() {
        let e = p.entity();
        if e.spectator(&*host).unwrap_or(false) {
            continue;
        }
        let Some(pos) = e.position(&*host) else { continue };
        let d = (pos[0] - at[0]).powi(2) + (pos[1] - at[1]).powi(2) + (pos[2] - at[2]).powi(2);
        if d < range * range && best.is_none_or(|(b, _)| d < b) {
            best = Some((d, p));
        }
    }
    let (_, player) = best?;
    if player.is_creative(&*host).unwrap_or(false) {
        return None;
    }
    host.living(player.entity())
}

/// `getHeadPosition` for a dragon standing on the ground, awake and not sitting: 0.51 × its render
/// size ahead of its feet along its yaw (+90°), 0.21 × its render size up.
pub fn head_position(host: &dyn ServerHost, dragon: EntityRef, render_size: f32) -> Option<[f64; 3]> {
    let at = dragon.position(host)?;
    let [yaw, _] = dragon.rotation(host)?;
    let s = render_size as f64;
    let xz = 1.7 * s * 0.3;
    let angle = ((yaw as f64) + 90.0).to_radians();
    Some([at[0] + xz * angle.cos(), at[1] + 0.7 * s * 0.3, at[2] + xz * angle.sin()])
}

/// The dragon sounds the entity type plays (its teen's), by kind and what they are.
fn teen_sound(sound: &str) -> Option<(&str, &str)> {
    let rest = sound.strip_prefix("iceandfire:")?;
    let (kind, what) = rest.split_once("dragon_teen_")?;
    matches!(kind, "fire" | "ice" | "lightning").then_some(())?;
    matches!(what, "idle" | "hurt" | "death").then_some((kind, what))
}

/// The voice for a dragon of `stage` (`isTeen`: stage 3; `shouldDropLoot`: 4 and up; a child below).
fn voice(kind: &str, what: &str, stage: i32) -> String {
    let age = if stage == 3 {
        "teen"
    } else if stage >= 4 {
        "adult"
    } else {
        "child"
    };
    format!("iceandfire:{kind}dragon_{age}_{what}")
}

/// On the client: the voice for dragon `id`'s stage, from its synced data, when `sound` is a teen's
/// the type plays and the dragon isn't a teen. A sound bound to its emitter reaches the client by
/// the name the type gave it (the server's change of name is not heard), so it changes here, as a
/// siren's naga voice does.
pub fn client_voice(id: u32, sound: &str) -> Option<Identifier> {
    let (kind, what) = teen_sound(sound)?;
    let data = super::client::seen_data(id)?;
    let new = voice(kind, what, data.stage());
    if new == sound {
        return None;
    }
    Identifier::parse(&new).ok()
}

/// Whether `sound` is a dragon's voice or cry as its type plays them (a teen's): it speaks on them
/// (`playAmbientSound`, `playHurtSound`).
pub fn speaks(sound: &str) -> bool {
    matches!(teen_sound(sound), Some((_, "idle" | "hurt")))
}

/// On the client: the dragon standing where its voice or cry `sound` plays.
pub fn client_speaker_at(host: &dyn mod_api::ClientHost, at: [f64; 3], sound: &str) -> Option<u32> {
    if !speaks(sound) {
        return None;
    }
    super::client::seen_ids().into_iter().find(|id| crate::creature::client_at(host, *id, at))
}

/// The same for a sound at a position: the dragon the client sees standing there.
pub fn client_voice_at(host: &dyn mod_api::ClientHost, at: [f64; 3], sound: &str) -> Option<Identifier> {
    teen_sound(sound)?;
    let id = super::client::seen_ids().into_iter().find(|id| crate::creature::client_at(host, *id, at))?;
    client_voice(id, sound)
}

/// A sound about to play from `dragon` (or a dragon at its position): the teen's voice the type
/// plays becomes the dragon's own by stage. True when it changed.
pub fn voice_of(host: &mut dyn ServerHost, dragon: Option<EntityRef>, level: Option<LevelRef>, at: [f64; 3], sound: &mut Identifier) -> bool {
    let id = sound.to_string();
    let Some((kind, what)) = teen_sound(&id) else { return false };
    let dragon = dragon.or_else(|| {
        let level = level?;
        let e = 0.05;
        level
            .entities_in(&*host, [at[0] - e, at[1] - e, at[2] - e], [at[0] + e, at[1] + e, at[2] + e])
            .unwrap_or_default()
            .into_iter()
            .find(|d| d.kind(&*host).map(|k| k.id(&*host)).is_some_and(|t| DragonKind::of_type(&t).is_some()))
    });
    let Some(dragon) = dragon else { return false };
    let Ok(data) = DRAGON.get(host, Holder::Entity(dragon.id())) else { return false };
    let new = voice(kind, what, data.stage() as i32);
    if new == id {
        return false;
    }
    match Identifier::parse(&new) {
        Ok(n) => {
            *sound = n;
            true
        }
        Err(_) => false,
    }
}
