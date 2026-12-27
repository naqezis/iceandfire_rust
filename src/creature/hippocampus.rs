//! Hippocampi (`EntityHippocampus` with its `HippoMoveControl`, `AquaticAIFindWaterTarget`,
//! `AquaticAIGetInWater`, `HippocampusAIWander`, `ModelHippocampus`, `RenderHippocampus`): the sea
//! horses of the oceans. Kelp heals them and tames a wild one now and then; prismarine crystals
//! breed them; a saddled one carries its owner under the water, who breathes there while riding.
//! Their saddle, chest, armour (the horse's) and chest slots are the hippogryph's menu.
//!
//! It copies the wolf (tameable), whose goals are all taken away: its own run in its tick. It
//! moves with the game's physics. In water it steers itself as `HippoMoveControl` and its own
//! `travel` do (a push of a tenth of its speed, nine tenths kept each tick, no gravity): the
//! template's water drag (0.8 and 0.005 down) is put right at its next tick. On land the
//! template's move control walks it, as slowly as Ice and Fire's.
use super::hippogryph_menu;
use super::{flag, CreatureData, CREATURE};
use crate::anim::Anim;
use crate::models::{hippocampus as model, hippocampus_anim as tables};
use crate::ride::{self, input};
use crate::tabula;
use mod_api::{
    BlockEntityDrawContext, ClientHost, Compound, EntityRef, EntityRenderState, EntityRenderer, Hand, Holder,
    InteractionResult, ItemStack, LevelRef, LivingRef, MobRef, ModelPart, ParticleKey, ParticleOptions, ServerHost,
    SoundSource, Tag,
};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, OnceLock};

pub const TYPE: &str = "iceandfire:hippocampus";
/// `sized(1.95F, 0.95F)`, its eyes at 0.85 of its height.
pub const SIZE: [f32; 3] = [1.95, 0.95, 0.95 * 0.85];
pub const MAX_HEALTH: f32 = 40.0;
/// The wolf's box (0.6 x 0.85) to the client, times this: 1.2 x 1.7 about its 1.95 x 0.95.
pub const PICK_SCALE: f64 = 2.0;
const SPEED: f64 = 0.3;
/// `hippocampusSwimSpeedMod`.
const SWIM_SPEED: f64 = 1.0;
static HEAL: super::FoodTag = super::FoodTag::new("iceandfire:heal_hippocampus");
static BREED: super::FoodTag = super::FoodTag::new("iceandfire:breed_hippocampus");
static TEMPT: super::FoodTag = super::FoodTag::new("iceandfire:tempt_hippocampus");
/// `ANIMATION_SPEAK`, in [`CreatureData::anim`]'s low bits.
const SPEAK: u8 = 1;

/// The goals (`registerGoals`), by priority, with their flags (`MOVE` 1, `LOOK` 2).
mod goal {
    pub const TEMPT: usize = 0;
    pub const FIND_WATER: usize = 1;
    pub const GET_IN_WATER: usize = 2;
    pub const WANDER: usize = 3;
    pub const BREED: usize = 4;
    pub const COUNT: usize = 5;
    pub const FLAGS: [u8; COUNT] = [1 | 2, 1, 1, 1, 1 | 2];
}

/// `particle_key`s: `minecraft:heart`, `minecraft:happy_villager`.
pub static PARTICLES: OnceLock<[ParticleKey; 2]> = OnceLock::new();

#[derive(Default)]
struct Brain {
    started: bool,
    rng: u64,
    ticks: u64,
    running: u8,
    owners: [Option<usize>; 2],
    /// A navigation's destination and when it began checking whether it got stuck.
    nav: Option<[f64; 3]>,
    nav_ticks: u32,
    nav_check: [f64; 3],
    nav_speed: f64,
    /// `HippoMoveControl`: its wanted place (`MOVE_TO` until the navigation ends) and its speed.
    wanted: Option<[f64; 3]>,
    speed: f64,
    /// It was in water last tick (the template dragged it as water does), and the up or down
    /// speed it was given then.
    was_in_water: bool,
    last_vy: f64,
    /// `inLove` ticks left, ticks courting, who fed it.
    love: i32,
    courting: i32,
    love_cause: u128,
    /// `TemptGoal`: its player and its rest after it lost them.
    tempter: Option<u32>,
    calm_down: i32,
    saved_health: f32,
    rider: Option<u32>,
}

impl Brain {
    fn runs(&self, g: usize) -> bool {
        self.running & (1 << g) != 0
    }
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn next(rng: &mut u64) -> u64 {
    *rng = mix(*rng);
    *rng
}

fn int(rng: &mut u64, bound: i64) -> i64 {
    if bound <= 0 { 0 } else { (next(rng) % bound as u64) as i64 }
}

fn unit(rng: &mut u64) -> f64 {
    (next(rng) >> 11) as f64 / (1u64 << 53) as f64
}

fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

fn block_pos(p: [f64; 3]) -> [i32; 3] {
    [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32]
}

fn wrap(mut d: f32) -> f32 {
    d %= 360.0;
    if d >= 180.0 {
        d -= 360.0;
    }
    if d < -180.0 {
        d += 360.0;
    }
    d
}

fn rotlerp(from: f32, to: f32, max: f32) -> f32 {
    from + wrap(to - from).clamp(-max, max)
}

fn is_water(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level
        .block_state(host, pos)
        .and_then(|s| host.block_state_string(s))
        .is_some_and(|s| s.split('[').next() == Some("minecraft:water"))
}

/// `moveRelative`: `amount` along the input (`strafe` left, `forward`), turned by `yaw`.
fn move_relative(amount: f64, strafe: f64, forward: f64, yaw: f32) -> [f64; 2] {
    let len = strafe * strafe + forward * forward;
    if len < 1.0e-7 {
        return [0.0, 0.0];
    }
    let n = if len > 1.0 { len.sqrt() } else { 1.0 };
    let (x, z) = (strafe / n * amount, forward / n * amount);
    let (s, c) = ((yaw as f64).to_radians().sin(), (yaw as f64).to_radians().cos());
    [x * c - z * s, z * c + x * s]
}

fn sound(host: &mut dyn ServerHost, entity: EntityRef, id: &str, volume: f32, pitch: f32) {
    if let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) {
        let _ = level.play_sound(host, id, at, SoundSource::Neutral, volume, pitch);
    }
}

fn particles(host: &mut dyn ServerHost, entity: EntityRef, which: usize, count: i32, item: Option<&ItemStack>) {
    let (Some(level), Some(at), Some(keys)) = (entity.level(&*host), entity.position(&*host), PARTICLES.get()) else { return };
    let options = match item {
        Some(stack) => ParticleOptions::item_stack(keys[which], stack.clone()),
        None => ParticleOptions::simple(keys[which]),
    };
    let _ = level.send_particles(host, &options, None, [at[0], at[1] + 0.5, at[2]], [0.9, 0.4, 0.9], 0.0, count);
}

/// Its `AgeableMob` age and forced age (`Age`, `ForcedAge`): below 0 a foal, above 0 resting
/// after breeding.
fn ages(host: &mut dyn ServerHost, entity: EntityRef) -> (i32, i32) {
    let nbt = entity.nbt(host).unwrap_or_default();
    let int = |key: &str| match nbt.get(&key.into()) {
        Some(Tag::Int(v)) => *v,
        _ => 0,
    };
    (int("Age"), int("ForcedAge"))
}

fn set_ages(host: &mut dyn ServerHost, entity: EntityRef, age: i32, forced: i32) {
    let Some(living) = host.living(entity) else { return };
    let mut nbt = Compound::new();
    nbt.insert("Age".into(), Tag::Int(age));
    nbt.insert("ForcedAge".into(), Tag::Int(forced));
    merge(host, entity, living, nbt);
}

/// `merge_nbt` on a wolf-template mob re-runs the wolf's taming side effects (its health to 8 or
/// 40): merge, then put its health back.
fn merge(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, nbt: Compound) {
    let health = living.health(&*host);
    let _ = entity.merge_nbt(host, nbt);
    let _ = living.set_attribute_base(host, "minecraft:max_health", MAX_HEALTH as f64);
    if let Some(h) = health {
        let _ = living.set_health(host, h.min(MAX_HEALTH));
    }
}

/// A hippocampus joined its level. The first time it draws one of six kinds (`finalizeSpawn`, or
/// the tag `iaf_variant_<n>`); each time the wolf's goals go and its values come back.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 {
        let tags = entity.tags(&*host).unwrap_or_default();
        let mut rng = mix(id as u64 ^ 0x4199_C7A5) | 1;
        data.variant = tags
            .iter()
            .find_map(|t| t.strip_prefix("iaf_variant_").and_then(|n| n.parse::<u8>().ok()))
            .unwrap_or(int(&mut rng, 6) as u8)
            .min(5);
        for t in tags.iter().filter(|t| t.starts_with("iaf_variant_")) {
            let _ = entity.remove_tag(host, t);
        }
        data.health = MAX_HEALTH;
        data.ready = 1;
        let mut nbt = Compound::new();
        nbt.insert("DeathLootTable".into(), Tag::String("iceandfire:entities/hippocampus".into()));
        merge(host, entity, living, nbt);
    }
    super::goals::on_first_tick(id, super::goals::Plan::replace(Vec::new(), Vec::new()));
    let _ = mob.set_persistence_required(host);
    let alive = living.health(&*host).is_some_and(|h| h > 0.0);
    let _ = living.set_attribute_base(host, "minecraft:max_health", MAX_HEALTH as f64);
    if data.health > 0.0 && alive {
        let _ = living.set_health(host, data.health.min(MAX_HEALTH));
    }
    let _ = living.set_attribute_base(host, "minecraft:movement_speed", SPEED);
    let _ = living.set_attribute_base(host, "minecraft:attack_damage", 1.0);
    let _ = living.set_attribute_base(host, "minecraft:step_height", 1.0);
    let _ = living.set_attribute_base(host, "minecraft:scale", PICK_SCALE);
    super::hippogryph::apply_armor(host, living, data.gear);
    let _ = CREATURE.set(host, Holder::Entity(id), data);
}

pub fn forget(id: u32) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    LOOKS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// A hippocampus died: its slots fall out with its loot (`dropEquipment`).
pub fn on_death(host: &mut dyn ServerHost, id: u32) {
    forget(id);
    if let Some(entity) = host.entity(id) {
        hippogryph_menu::drop_all(host, entity);
    }
}

fn rider_of(host: &dyn ServerHost, entity: EntityRef) -> Option<EntityRef> {
    entity
        .passengers(host)
        .unwrap_or_default()
        .into_iter()
        .find(|p| p.kind(host).map(|k| k.id(host)).as_deref() == Some("minecraft:player"))
}

/// One server tick of a hippocampus, before its template's.
pub fn tick(host: &mut dyn ServerHost, id: u32) {
    let taken = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    let mut brain = taken.unwrap_or_default();
    tick_with(host, id, &mut brain);
    if host.entity(id).is_some() {
        BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
    }
}

fn tick_with(host: &mut dyn ServerHost, id: u32, brain: &mut Brain) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 || living.health(&*host).is_none_or(|h| h <= 0.0) {
        return;
    }
    let before = data.clone();
    if !brain.started {
        brain.started = true;
        brain.rng = mix(id as u64 ^ 0x4CA3_9F01) | 1;
        brain.saved_health = data.health;
    }
    super::keep_max_health(host, living, MAX_HEALTH, brain.saved_health);
    brain.ticks += 1;
    let in_water = entity.is_in_water(&*host).unwrap_or(false);
    let mut v = entity.velocity(&*host).unwrap_or([0.0; 3]);
    // The template dragged it as water does (0.8, 0.005 down): its own `travel` keeps nine tenths
    // and has no gravity. The template's leap up a wall it swims against (0.3 up) is not Ice and
    // Fire's: it keeps nine tenths of its own speed there too.
    if brain.was_in_water {
        v[0] = v[0] / 0.8 * 0.9;
        v[1] = if (v[1] - 0.3f32 as f64).abs() < 1.0e-6 { brain.last_vy * 0.9 } else { (v[1] + 0.005) / 0.8 * 0.9 };
        v[2] = v[2] / 0.8 * 0.9;
    }
    let rider = rider_of(&*host, entity);
    data.set(flag::RIDDEN, rider.is_some());
    brain.rider = rider.map(|r| r.id());
    let baby = living.baby(&*host).unwrap_or(false);
    // Ridden only with a saddle (`getControllingPassenger`).
    let controller = rider.filter(|_| data.gear & super::hippogryph::gear::SADDLE != 0);
    match controller {
        Some(r) => ridden(host, entity, living, &mut data, brain, r, in_water, &mut v),
        None => {
            if (brain.ticks + id as u64) % 2 == 0 || brain.ticks <= 1 {
                goals(host, entity, living, mob, level, &mut data, brain, pos, in_water, baby);
            }
            // `Animal.aiStep`: a heart every ten ticks in love (the client that fed it sets its own
            // `inLove` too).
            if brain.love > 0 {
                brain.love -= 1;
                if brain.love % 10 == 0 {
                    particles(host, entity, 0, 1, None);
                }
            }
            navigate(&*host, entity, brain, pos, v);
            steer(host, entity, mob, brain, pos, in_water, &mut v);
        }
    }
    let _ = entity.set_velocity(host, v);
    brain.was_in_water = in_water;
    brain.last_vy = v[1];
    // What it wears, as its slots hold it; a saddle put on is heard (`containerChanged`).
    if brain.ticks % 5 == 1 {
        let saddled = data.gear & super::hippogryph::gear::SADDLE != 0;
        hippogryph_menu::refresh(host, entity, living, &mut data);
        if !saddled && data.gear & super::hippogryph::gear::SADDLE != 0 && brain.ticks > 20 {
            sound(host, entity, "minecraft:entity.horse.saddle", 0.5, 1.0);
        }
    }
    // `random.nextInt(900) == 0`: it heals a point.
    if int(&mut brain.rng, 900) == 0 {
        let _ = living.heal(host, 1.0);
    }
    if let Some(h) = living.health(&*host)
        && h > 0.0
        && ((h - brain.saved_health).abs() >= 1.0 || (brain.ticks % 100 == 0 && h != brain.saved_health))
    {
        data.health = h;
        brain.saved_health = h;
    }
    // The client draws the sitting and singing poses only on the ground (`onGround()`), and
    // Horizon's client keeps no reliable `on_ground` for this mob: the server's goes to it.
    data.set(flag::AIRBORNE, !entity.on_ground(&*host).unwrap_or(false));
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
}

/// Ridden (`travelRidden`, `tickRidden`, `travel`): turned as its rider looks (half the pitch);
/// in water a push of a tenth of the rider's input (sideways at half, backwards at a quarter), up
/// 0.04 on jump and down 0.025 on X; on land a walk at a fifth of its swimming speed, jump
/// leaping. The rider breathes under water (`WATER_BREATHING` for 30 ticks every 20).
#[allow(clippy::too_many_arguments)]
fn ridden(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, data: &mut CreatureData, brain: &mut Brain, rider: EntityRef, in_water: bool, v: &mut [f64; 3]) {
    let _ = data;
    let k = rider.uuid(host).map(ride::keys).unwrap_or(0);
    let [yaw, pitch] = rider.rotation(&*host).unwrap_or([0.0, 0.0]);
    let _ = entity.set_rotation(host, yaw, pitch * 0.5);
    let _ = entity.set_head_yaw(host, yaw);
    let mut forward = if k & input::FORWARD != 0 { 0.98 } else if k & input::BACKWARD != 0 { -0.98 } else { 0.0 };
    if forward <= 0.0 {
        forward *= 0.25;
    }
    let strafe = 0.5 * if k & input::LEFT != 0 { 0.98 } else if k & input::RIGHT != 0 { -0.98 } else { 0.0 };
    if in_water {
        let [dx, dz] = move_relative(0.1, strafe, forward, yaw);
        v[0] += dx;
        v[2] += dz;
        if k & input::JUMP != 0 {
            v[1] += 0.04;
        }
        if k & input::DOWN != 0 {
            v[1] -= 0.025;
        }
    } else {
        let speed = living.attribute_value(&*host, "minecraft:movement_speed").unwrap_or(SPEED) * 0.6 * 0.2;
        let on_ground = entity.on_ground(&*host).unwrap_or(false);
        // In the air a ridden mob pushes with a tenth of its speed (`getFlyingSpeed`).
        let [dx, dz] = move_relative(if on_ground { speed } else { speed * 0.1 }, strafe, forward, yaw);
        v[0] += dx;
        v[2] += dz;
        if k & input::JUMP != 0 && on_ground {
            v[1] = 0.42;
        }
    }
    if brain.ticks % 20 == 0
        && let Some(rl) = host.living(rider)
        && let Some(key) = host.effect_key("minecraft:water_breathing")
    {
        let _ = rl.add_effect(host, &mod_api::ActiveEffect::new(key, 30, 0, true, false, true));
    }
}

/// `HippoMoveControl.tick` with the navigation's place. In water: 0.005 up each tick, turned
/// towards it at most 90 degrees a tick, its speed an eighth of the way to its most (0.3 x 0.6)
/// each tick, up or down by a tenth of its speed along the way there, then its `travel`'s push of
/// a tenth of that speed. On land the template's move control walks it at the speed Ice and
/// Fire's comes to there (`max(speed / 4, 0.06)` eased towards a fifth of the most).
fn steer(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, brain: &mut Brain, pos: [f64; 3], in_water: bool, v: &mut [f64; 3]) {
    if in_water {
        v[1] += 0.005;
    } else if entity.on_ground(&*host).unwrap_or(false) {
        brain.speed = (brain.speed / 4.0).max(0.06);
    }
    let (Some(w), true) = (brain.wanted, brain.nav.is_some()) else {
        brain.speed = 0.0;
        return;
    };
    let d = [w[0] - pos[0], w[1] - pos[1], w[2] - pos[2]];
    let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if dist < 1.0e-5 {
        brain.speed = 0.0;
        return;
    }
    let [yaw, pitch] = entity.rotation(&*host).unwrap_or([0.0, 0.0]);
    let to = (d[2].atan2(d[0]).to_degrees() - 90.0) as f32;
    let yaw = rotlerp(yaw, to, 90.0);
    let mut most = brain.nav_speed * SPEED * 0.6;
    most *= if in_water { SWIM_SPEED } else { 0.2 };
    brain.speed += 0.125 * (most - brain.speed);
    if in_water {
        let _ = entity.set_rotation(host, yaw, pitch);
        v[1] += brain.speed * (d[1] / dist) * 0.1;
        let [dx, dz] = move_relative(0.1, 0.0, brain.speed * 0.98, yaw);
        v[0] += dx;
        v[2] += dz;
    } else {
        let _ = mob.set_wanted_position(host, w, brain.speed / SPEED);
    }
}

/// The navigation: straight for its destination, done within reach of it, or stuck
/// (`doStuckDetection`): it moved less than its speed (squared below 1) x 25 in 100 ticks.
fn navigate(host: &dyn ServerHost, entity: EntityRef, brain: &mut Brain, pos: [f64; 3], v: [f64; 3]) {
    let Some(dest) = brain.nav else {
        brain.nav_ticks = 0;
        return;
    };
    let node = [dest[0].floor() + 0.5, dest[1].floor(), dest[2].floor() + 0.5];
    brain.wanted = Some(node);
    let w = entity.dimensions(host).map(|d| d[0]).unwrap_or(1.95);
    let mut reach = if w > 0.75 { w / 2.0 } else { 0.75 - w / 2.0 };
    if v[0].abs() > 0.2 || v[2].abs() > 0.2 {
        reach *= (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() * 6.0;
    }
    if (pos[0] - node[0]).abs() < reach && (pos[2] - node[2]).abs() < reach && (pos[1] - node[1]).abs() < 1.0_f64.max(reach) {
        brain.nav = None;
        brain.nav_ticks = 0;
        return;
    }
    if brain.nav_ticks == 0 {
        brain.nav_check = pos;
    }
    brain.nav_ticks += 1;
    if brain.nav_ticks % 100 == 0 {
        let s = if brain.speed >= 1.0 { brain.speed } else { brain.speed * brain.speed };
        let least = s * 100.0 * 0.25;
        if dist2(pos, brain.nav_check) < least * least {
            brain.nav = None;
            brain.nav_ticks = 0;
            return;
        }
        brain.nav_check = pos;
    }
}

/// Whether a hippocampus stands where a sound plays: the wolf template's shake after a swim
/// (`entity.wolf.shake`) is not heard from one.
pub fn stands_at(host: &dyn ServerHost, level: LevelRef, at: [f64; 3]) -> bool {
    let r = 0.5;
    level
        .entities_in(host, [at[0] - r, at[1] - r, at[2] - r], [at[0] + r, at[1] + r, at[2] + r])
        .unwrap_or_default()
        .into_iter()
        .any(|e| {
            e.kind(host).map(|k| k.id(host)).as_deref() == Some(TYPE)
                && e.position(host).is_some_and(|p| dist2(p, at) < r * r)
        })
}

fn move_to(brain: &mut Brain, at: [f64; 3], speed: f64) {
    brain.nav = Some(at);
    brain.nav_speed = speed;
    brain.nav_ticks = 0;
}

/// Its goal selector, every other tick: goals that may not go on stop; each that is free to
/// (all its flags free or held by a goal of lower priority) and can be used starts; all run.
#[allow(clippy::too_many_arguments)]
fn goals(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, level: LevelRef, data: &mut CreatureData, brain: &mut Brain, pos: [f64; 3], in_water: bool, baby: bool) {
    let sitting = data.has(flag::SITTING);
    let tame = living.owner(&*host).is_some();
    for g in 0..goal::COUNT {
        if brain.runs(g) {
            let keep = match g {
                goal::TEMPT => tempter(host, entity, pos).is_some_and(|t| Some(t.id()) == brain.tempter),
                goal::FIND_WATER => false,
                goal::GET_IN_WATER => brain.nav.is_some(),
                goal::WANDER => !sitting && !in_water && brain.nav.is_some(),
                goal::BREED => brain.love > 0 && brain.courting < 60 * 2,
                _ => false,
            };
            if !keep {
                stop(brain, g);
            }
        }
    }
    for g in 0..goal::COUNT {
        if brain.runs(g) {
            continue;
        }
        let flags = goal::FLAGS[g];
        let free = (0..2).all(|f| flags & (1 << f) == 0 || brain.owners[f].is_none_or(|o| g < o));
        if !free {
            continue;
        }
        let usable = match g {
            goal::TEMPT => {
                if brain.calm_down > 0 {
                    brain.calm_down -= 1;
                    false
                } else if let Some(t) = tempter(host, entity, pos) {
                    brain.tempter = Some(t.id());
                    true
                } else {
                    false
                }
            }
            goal::FIND_WATER => {
                if !in_water || entity.vehicle(&*host).is_some() {
                    false
                } else {
                    let near_end = brain.nav.is_some_and(|n| dist2(pos, n) < 3.0);
                    if unit(&mut brain.rng) < 0.15 || near_end {
                        brain.nav = None;
                        match water_near(host, level, brain, pos, (10, 3, 3)) {
                            Some(p) => {
                                move_to(brain, p, 1.0);
                                true
                            }
                            None => false,
                        }
                    } else {
                        false
                    }
                }
            }
            goal::GET_IN_WATER => {
                if tame || in_water {
                    false
                } else {
                    match water_near(host, level, brain, pos, (10, 3, 3)) {
                        Some(p) => {
                            move_to(brain, p, 1.0);
                            true
                        }
                        None => false,
                    }
                }
            }
            goal::WANDER => {
                if sitting || in_water || int(&mut brain.rng, 60) != 0 {
                    false
                } else {
                    let base = block_pos(pos);
                    let p = [
                        base[0] as f64 + int(&mut brain.rng, 21) as f64 - 10.0 + 0.5,
                        base[1] as f64 + int(&mut brain.rng, 15) as f64 - 7.0,
                        base[2] as f64 + int(&mut brain.rng, 21) as f64 - 10.0 + 0.5,
                    ];
                    move_to(brain, p, 1.0);
                    true
                }
            }
            goal::BREED => brain.love > 0 && !baby,
            _ => false,
        };
        if !usable {
            continue;
        }
        for f in 0..2 {
            if flags & (1 << f) != 0 {
                if let Some(o) = brain.owners[f] {
                    stop(brain, o);
                }
                brain.owners[f] = Some(g);
            }
        }
        brain.running |= 1 << g;
    }
    if brain.runs(goal::TEMPT)
        && let Some(t) = brain.tempter.and_then(|t| host.entity(t))
        && let Some(tp) = t.position(&*host)
    {
        let eye = t.eye_position(&*host).unwrap_or(tp);
        let _ = mob.look_at(host, eye);
        if dist2(pos, tp) < 6.25 {
            brain.nav = None;
        } else {
            move_to(brain, tp, 1.0);
        }
    }
    if brain.runs(goal::BREED) {
        court(host, entity, data, brain, pos);
    }
}

fn stop(brain: &mut Brain, g: usize) {
    brain.running &= !(1 << g);
    for f in 0..2 {
        if brain.owners[f] == Some(g) {
            brain.owners[f] = None;
        }
    }
    match g {
        goal::TEMPT => {
            brain.tempter = None;
            brain.calm_down = 50;
            brain.nav = None;
        }
        goal::BREED => brain.courting = 0,
        _ => {}
    }
}

/// `TemptGoal`: the nearest player within 10 holding kelp or prismarine crystals. Only a player
/// tempts, so the level's players are asked, nearest-first by distance before anything else: a
/// search of every entity in the box around it cost most of a hippocampus's tick.
fn tempter(host: &mut dyn ServerHost, entity: EntityRef, pos: [f64; 3]) -> Option<EntityRef> {
    let level = entity.level(&*host)?;
    let mut best: Option<(f64, EntityRef)> = None;
    for p in level.online_players(&*host).unwrap_or_default() {
        let e = p.entity();
        let Some(at) = e.position(&*host) else { continue };
        let d = dist2(pos, at);
        if d > 100.0 || best.as_ref().is_some_and(|(bd, _)| d >= *bd) || p.is_spectator(&*host).unwrap_or(false) {
            continue;
        }
        let Some(l) = host.living(e) else { continue };
        let holds = [Hand::Main, Hand::Off]
            .iter()
            .any(|h| TEMPT.matches(host, l.hand_item(&*host, *h).as_ref()));
        if holds {
            best = Some((d, e));
        }
    }
    best.map(|(_, e)| e)
}

/// `findWaterTarget` / `findPossibleShelter`: ten tries for a water block within `xz` across and
/// `-down..up` (up not included) up or down of its feet: both draw `nextInt(6) - 3`.
fn water_near(host: &dyn ServerHost, level: LevelRef, brain: &mut Brain, pos: [f64; 3], (xz, down, up): (i64, i64, i64)) -> Option<[f64; 3]> {
    let base = block_pos(pos);
    for _ in 0..10 {
        let p = [
            base[0] + (int(&mut brain.rng, xz * 2) - xz) as i32,
            base[1] + (int(&mut brain.rng, down + up) - down) as i32,
            base[2] + (int(&mut brain.rng, xz * 2) - xz) as i32,
        ];
        if is_water(host, level, p) {
            return Some([p[0] as f64, p[1] as f64, p[2] as f64]);
        }
    }
    None
}

/// `BreedGoal`: to the nearest other hippocampus in love within 8; after 60 ticks near it, a
/// foal with one of their kinds, and some experience for whoever fed it.
fn court(host: &mut dyn ServerHost, entity: EntityRef, data: &CreatureData, brain: &mut Brain, pos: [f64; 3]) {
    let Some(level) = entity.level(&*host) else { return };
    let mut mate: Option<(f64, EntityRef)> = None;
    for other in level.entities_in(&*host, [pos[0] - 8.0, pos[1] - 8.0, pos[2] - 8.0], [pos[0] + 8.0, pos[1] + 8.0, pos[2] + 8.0]).unwrap_or_default() {
        if other.id() == entity.id() || other.kind(&*host).map(|k| k.id(&*host)).as_deref() != Some(TYPE) {
            continue;
        }
        let in_love = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get(&other.id()).is_some_and(|b| b.love > 0);
        if !in_love || host.living(other).and_then(|l| l.baby(&*host)).unwrap_or(true) {
            continue;
        }
        let Some(op) = other.position(&*host) else { continue };
        let d2 = dist2(pos, op);
        if mate.as_ref().is_none_or(|(d, _)| d2 < *d) {
            mate = Some((d2, other));
        }
    }
    let Some((d2, other)) = mate else {
        brain.courting = 0;
        return;
    };
    let op = other.position(&*host).unwrap_or(pos);
    move_to(brain, op, 1.0);
    brain.courting += 2;
    if brain.courting >= 60 && d2 < 9.0 {
        // `spawnChildFromBreeding`: both rest 6000 ticks (`setAge(6000)`), hearts over this one,
        // and experience (`doMobLoot`).
        brain.courting = 0;
        brain.love = 0;
        let other_variant = CREATURE.get(host, Holder::Entity(other.id())).map(|d| d.variant).unwrap_or(data.variant);
        if let Some(b) = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&other.id()) {
            b.love = 0;
            b.courting = 0;
        }
        for parent in [entity, other] {
            let (_, forced) = ages(host, parent);
            set_ages(host, parent, 6000, forced);
        }
        let variant = if int(&mut brain.rng, 2) == 0 { data.variant } else { other_variant };
        let mut nbt = Compound::new();
        nbt.insert("Age".into(), Tag::Int(-24000));
        nbt.insert("Tags".into(), Tag::List(vec![Tag::String(format!("iaf_variant_{variant}").as_str().into())]));
        let _ = host.summon(level.dimension_id(), TYPE, pos, nbt);
        particles(host, entity, 0, 7, None);
        let loot = !matches!(level.game_rule(&*host, "minecraft:mob_drops"), Ok(Some(mod_api::GameRuleValue::Bool(false))));
        if loot {
            let xp = int(&mut brain.rng, 7) as u32 + 1;
            let _ = level.award_experience(host, pos[0], pos[1], pos[2], xp);
        }
    }
}

/// `mobInteract`: prismarine crystals bring a grown one into love, or a foal a tenth of its time
/// nearer grown (`Animal.mobInteract`); kelp heals 5 and tames a wild one one time in three;
/// its owner's stick sits or stands it, the owner sneaking with an empty hand opens its menu,
/// and the owner rides a saddled grown one. Every other click is its own (the wolf's are kept
/// away). Ice and Fire adds the kelp's crumbs and the hearts on the server, where they are not
/// seen; the hearts of a taming are sent.
pub fn interact(host: &mut dyn ServerHost, id: u32, stack_in_hand: Option<&ItemStack>, hand: Hand) -> Option<InteractionResult> {
    let entity = host.entity(id)?;
    let living = host.living(entity)?;
    let player = host.players().acting_player()?;
    if hand != Hand::Main {
        return Some(InteractionResult::Consume);
    }
    let item = stack_in_hand.map(|s| s.item().id(&*host)).unwrap_or_default();
    if item == "minecraft:lead" || item == "minecraft:name_tag" {
        return None;
    }
    let mut data = CREATURE.get(host, Holder::Entity(id)).ok()?;
    let pe = player.entity();
    let creative = player.is_creative(&*host).unwrap_or(false);
    let use_one = |host: &mut dyn ServerHost| {
        if !creative
            && let (Some(s), Some(l)) = (stack_in_hand, host.living(pe))
        {
            let _ = l.set_hand_item(host, hand, s.clone().shrink(1));
        }
    };
    let baby = living.baby(&*host).unwrap_or(false);
    let owned = living.owner(&*host) == Some(player.uuid());
    let mut brain = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id).unwrap_or_default();
    let mut result = InteractionResult::Consume;
    let (age, forced) = ages(host, entity);
    let breeding_food = BREED.matches(host, stack_in_hand);
    if breeding_food && age == 0 && brain.love == 0 {
        data.set(flag::SITTING, false);
        brain.love = 600;
        brain.love_cause = player.uuid();
        sound(host, entity, "minecraft:entity.generic.eat", 1.0, 1.0);
        particles(host, entity, 0, 7, None);
        use_one(host);
        result = InteractionResult::Success;
    } else if HEAL.matches(host, stack_in_hand) {
        let _ = living.heal(host, 5.0);
        sound(host, entity, "minecraft:entity.generic.eat", 1.0, 1.0);
        use_one(host);
        if living.owner(&*host).is_none() && int(&mut brain.rng, 3) == 0 {
            let mut nbt = Compound::new();
            nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(player.uuid()).to_vec()));
            merge(host, entity, living, nbt);
            super::award_taming(host, living, player.uuid(), "hippocampus");
            particles(host, entity, 0, 6, None);
        }
        result = InteractionResult::Success;
    } else if owned && item == "minecraft:stick" {
        let sit = !data.has(flag::SITTING);
        data.set(flag::SITTING, sit);
        result = InteractionResult::Success;
    } else if owned && item.is_empty() && pe.is_shift_key_down(&*host).unwrap_or(false) {
        BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
        let _ = CREATURE.set(host, Holder::Entity(id), data);
        hippogryph_menu::open(host, player, entity);
        return Some(InteractionResult::Success);
    } else if owned && data.gear & super::hippogryph::gear::SADDLE != 0 && !baby && pe.vehicle(&*host).is_none() {
        data.set(flag::SITTING, false);
        let _ = pe.start_riding(host, entity, true);
        result = InteractionResult::Success;
    } else if breeding_food && age < 0 {
        // `ageUp(getSpeedUpSecondsWhenFeeding(-age), true)`, with its green sparks.
        let seconds = ((-age / 20) as f32 * 0.1) as i32;
        let grown = (age + seconds * 20).min(0);
        let forced = forced + (grown - age);
        set_ages(host, entity, if grown == 0 { forced } else { grown }, forced);
        particles(host, entity, 1, 10, None);
        use_one(host);
        result = InteractionResult::Success;
    }
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
    let _ = CREATURE.set(host, Holder::Entity(id), data);
    Some(result)
}

// ---- the client --------------------------------------------------------------------------------

/// What the client keeps of each hippocampus: `onLandProgress`, `sitProgress`, its tail's swing
/// (`calculateChainSwingBuffer(40, 10, 1)`), its name's rainbow and its cry.
#[derive(Default)]
struct Look {
    land: f32,
    prev_land: f32,
    sit: f32,
    prev_sit: f32,
    var: f32,
    prev_var: f32,
    timer: i32,
    last_body: Option<f32>,
    rainbow: bool,
    on_ground: bool,
    red: bool,
    speak_start: Option<f32>,
    anim: u8,
    anim_start: f32,
}

static LOOKS: LazyLock<Mutex<HashMap<u32, Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));


/// Each client tick: its poses towards land or water and sitting, and its tail's swing.
pub fn client_tick(host: &mut dyn ClientHost) {
    let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
    looks.retain(|id, _| super::seen(*id).is_some());
    for (id, look) in looks.iter_mut() {
        let data = super::seen(*id).unwrap_or_default();
        let Some(e) = host.entity(*id) else { continue };
        let in_water = e.is_in_water(host).unwrap_or(false);
        look.prev_land = look.land;
        if !in_water && look.land < 20.0 {
            look.land += 1.0;
        } else if in_water && look.land > 0.0 {
            look.land -= 1.0;
        }
        let sitting = data.has(flag::SITTING);
        look.prev_sit = look.sit;
        if sitting && look.sit < 20.0 {
            look.sit += 0.5;
        } else if !sitting && look.sit > 0.0 {
            look.sit -= 0.5;
        }
        look.on_ground = !data.has(flag::AIRBORNE) && !in_water;
        look.rainbow = e.name(host).is_some_and(|n| n.to_lowercase().contains("rainbow"));
        // Horizon's client keeps no body yaw for this mob (None): the yaw it turns by stands in
        // for `yBodyRot`, which follows it while it swims.
        let body = e.body_yaw(host).or_else(|| e.rotation(host).map(|[y, _]| y)).unwrap_or(0.0);
        look.prev_var = look.var;
        // Ice and Fire's `ChainBuffer` counts only a turn of under 0.1 of a degree a tick
        // (`calculateChainSwingBuffer`), so the body hardly ever bends out of a turn.
        if let Some(last) = look.last_body
            && last != body
            && (last - body).abs() < 0.1
            && look.var.abs() < 40.0
        {
            look.var += last - body;
        }
        look.last_body = Some(body);
        let dec = 1.0;
        if look.var > 0.7 * dec {
            if look.timer > 10 {
                look.var -= dec;
                if look.var.abs() < dec {
                    look.var = 0.0;
                    look.timer = 0;
                }
            } else {
                look.timer += 1;
            }
        } else if look.var < -0.7 * dec {
            if look.timer > 10 {
                look.var += dec;
                if look.var.abs() < dec {
                    look.var = 0.0;
                    look.timer = 0;
                }
            } else {
                look.timer += 1;
            }
        }
    }
}

/// `ModelHippocampus.setupAnim`.
#[allow(clippy::too_many_arguments)]
fn pose(walk: f32, amount: f32, age: f32, land: f32, sit: f32, swim: bool, grounded: bool, swing: f32, speak: Option<f32>, baby: bool) -> Vec<tabula::Pose> {
    use model::*;
    let mut a = Anim::new(&POSE);
    if let Some(t) = speak {
        a.keyframes(&tables::SPEAK, t);
    }
    // A foal (`setupAnim` when `young`): its body higher and further back, its jaws further out.
    if baby {
        a.pose[BODY][0..3].copy_from_slice(&[0.0, 12.5, 4.0]);
        a.pose[TOPJAW][0..3].copy_from_slice(&[0.0, -0.1, -7.6]);
        a.pose[BOTTOMJAW][0..3].copy_from_slice(&[0.0, 0.3, -7.5]);
    }
    let (speed_walk, speed_idle, speed_swim) = (0.9, 0.05, 0.35);
    let (degree_walk, degree_idle, degree_swim) = (1.5, 0.5, 0.75);
    a.progress_rotations(&tables::LAND, land);
    a.progress_position(BODY, land, 0.0, 20.0, 0.0);
    a.progress_rotations(&tables::SIT, sit);
    a.progress_rotations(&tables::SIT_LAND, sit * land * 0.05);
    a.progress_position(BODY, sit * land * 0.05, 0.0, 10.0, 0.0);
    if grounded {
        a.progress_rotations(&tables::SIT_GROUND, sit);
    }
    a.progress_rotations(&tables::SIT_LAND2, sit * land * 0.05);
    let tail = [TAIL_1, TAIL_2, TAIL_3];
    let tail_body = [BODY, TAIL_1, TAIL_2, TAIL_3];
    let leg_l = [FRONTTHIGHL, FRONTLEGL];
    let leg_r = [FRONTTHIGHR, FRONTLEGR];
    let neck = [NECK, HEAD];
    if swim {
        a.chain_wave(&neck, speed_swim, degree_swim * 0.15, -2.0, walk, amount);
        a.chain_wave(&tail_body, speed_swim, degree_swim * 0.15, -3.0, walk, amount);
        a.walk(TAIL_3, speed_swim, degree_swim * -0.5, false, 0.0, 0.0, walk, amount);
        a.chain_wave(&leg_l, speed_swim, degree_swim * 0.75, 1.0, walk, amount);
        a.chain_wave(&leg_r, speed_swim, degree_swim * 0.75, 1.0, walk, amount);
        a.walk(TAIL_1, speed_idle, degree_idle * 0.15, false, 0.0, 0.0, age, 1.0);
        a.walk(TAIL_2, speed_idle, degree_idle * 0.25, false, 0.0, 0.0, age, 1.0);
    } else {
        a.chain_wave(&leg_l, speed_walk, degree_walk * 0.5, 1.0, walk, amount);
        a.chain_wave(&leg_r, speed_walk, degree_walk * 0.5, 1.0, walk, amount);
        a.walk(BODY, speed_walk, degree_walk * 0.05, false, 0.0, 0.1, walk, amount);
        a.walk(TAIL_1, speed_walk, degree_walk * 0.05, false, 1.0, 0.1, walk, amount);
        a.walk(TAIL_2, speed_walk, degree_walk * 0.05, false, 2.0, 0.1, walk, amount);
        a.walk(FRONTTHIGHL, speed_idle, degree_idle * 0.25, false, 0.0, -0.1, age, 1.0);
        a.walk(FRONTTHIGHR, speed_idle, degree_idle * 0.25, false, 0.0, -0.1, age, 1.0);
        a.walk(FRONTLEGL, speed_idle, degree_idle * 0.25, false, 0.0, -0.1, age, 1.0);
        a.walk(FRONTLEGR, speed_idle, degree_idle * 0.25, false, 0.0, -0.1, age, 1.0);
        a.swing(FINLBACK, speed_idle, degree_idle * 0.25, false, 0.0, -0.1, age, 1.0);
        a.swing(FINRBACK, speed_idle, degree_idle * 0.25, true, 0.0, -0.1, age, 1.0);
    }
    a.chain_wave(&neck, speed_idle, degree_idle * 0.15, -2.0, age, 1.0);
    let each = swing.to_radians() / tail.len() as f32;
    for p in tail {
        a.pose[p][4] += each;
    }
    a.pose
}

/// `RenderHippocampus`: its kind's skin (blinking), a rainbow over it when its name says so, its
/// saddle, bridle (ridden), chest and armour drawn over the same model; a foal's body at half
/// size and head at one and a half.
pub struct HippocampusRenderer {
    model: Mutex<ModelPart>,
}

impl HippocampusRenderer {
    pub fn new() -> Self {
        HippocampusRenderer { model: Mutex::new(tabula::build(&model::PARTS, &model::POSE, model::TEX[0], model::TEX[1])) }
    }
}

impl Default for HippocampusRenderer {
    fn default() -> Self {
        Self::new()
    }
}

fn part_mut(root: &mut ModelPart, index: usize) -> Option<&mut ModelPart> {
    fn walk<'a>(part: &'a mut ModelPart, index: usize, next: &mut usize) -> Option<&'a mut ModelPart> {
        if *next == index {
            return Some(part);
        }
        *next += 1;
        for (_, child) in part.children_mut() {
            if let Some(found) = walk(child, index, next) {
                return Some(found);
            }
        }
        None
    }
    let mut next = 0usize;
    for (_, child) in root.children_mut() {
        if let Some(found) = walk(child, index, &mut next) {
            return Some(found);
        }
    }
    None
}

fn set_scale(root: &mut ModelPart, index: usize, s: f32) {
    if let Some(p) = part_mut(root, index) {
        p.x_scale = s;
        p.y_scale = s;
        p.z_scale = s;
    }
}

/// The sheep's dye colours (`Sheep.getColorArray`), the rainbow's steps.
const DYES: [u32; 16] = [
    0xF9FFFE, 0xF9801D, 0xC74EBD, 0x3AB3DA, 0xFED83D, 0x80C71F, 0xF38BAA, 0x474F52, 0x9D9D97, 0x169C9C, 0x8932B8, 0x3C44AA,
    0x835432, 0x5E7C16, 0xB02E26, 0x1D1D21,
];

fn blend(a: u32, b: u32, f: f32) -> u32 {
    let ch = |c: u32, s: u32| ((c >> s) & 0xFF) as f32;
    let mix = |s: u32| ((ch(a, s) * (1.0 - f) + ch(b, s) * f).round() as u32).min(255) << s;
    mix(16) | mix(8) | mix(0)
}

impl EntityRenderer for HippocampusRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(living) = entity.living else { return Ok(()) };
        let data = super::seen(entity.id).unwrap_or_default();
        let (land, sit, swing, grounded, rainbow, speak) = {
            let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
            let look = looks.entry(entity.id).or_default();
            if data.anim != look.anim {
                look.anim = data.anim;
                look.anim_start = data.anim_at as f32;
            }
            if (super::spoke(entity.id) || living.has_red_overlay && !look.red && living.death_time <= 0.0) && look.speak_start.is_none() {
                look.speak_start = Some(entity.age);
            }
            look.red = living.has_red_overlay;
            let mut speak = None;
            if let Some(start) = look.speak_start {
                let t = entity.age - start;
                if t < 15.0 {
                    speak = Some(t);
                } else {
                    look.speak_start = None;
                }
            }
            let p = entity.partial;
            (
                look.prev_land + (look.land - look.prev_land) * p,
                look.prev_sit + (look.sit - look.prev_sit) * p,
                look.prev_var + (look.var - look.prev_var) * p,
                look.on_ground,
                look.rainbow,
                speak,
            )
        };
        let _ = SPEAK;
        let mut pose = pose(living.walk_animation_pos, living.walk_animation_speed, entity.age, land, sit, living.is_in_water, grounded, swing, speak, living.is_baby);
        // Citadel's head scale is the head's own (its children keep the body's): here a part's
        // scale reaches its children, so the head's children are scaled back and sit where they
        // would unscaled.
        if living.is_baby {
            for (i, part) in model::PARTS.iter().enumerate() {
                if part.parent == model::HEAD as i16 {
                    for c in &mut pose[i][0..3] {
                        *c /= 1.5;
                    }
                }
            }
        }
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        let blink = (entity.age.floor() as i64).rem_euclid(50) > 43;
        let variant = data.variant.min(5);
        let skin = format!("iceandfire:entity/hippocampus/hippocampus_{variant}{}", if blink { "_blinking" } else { "" });
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if living.death_time > 0.0 {
            let f = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "hippocampus model lock poisoned".to_string())?;
            tabula::apply(&mut model, &pose);
            // A foal (`young`): the body at half size with all it carries, the head one and a
            // half times that.
            set_scale(&mut model, model::BODY, if living.is_baby { 0.5 } else { 1.0 });
            set_scale(&mut model, model::HEAD, if living.is_baby { 1.5 } else { 1.0 });
            for (i, part) in model::PARTS.iter().enumerate() {
                if part.parent == model::HEAD as i16 {
                    set_scale(&mut model, i, if living.is_baby { 1.0 / 1.5 } else { 1.0 });
                }
            }
            let body = draw.model_part(&model, &skin, tint);
            if rainbow {
                let step = (entity.age / 25.0).floor() as i64 + entity.id as i64;
                let k = step.rem_euclid(16) as usize;
                let f = (entity.age % 25.0) / 25.0;
                let colour = blend(DYES[k], DYES[(k + 1) % 16], f);
                let over = if blink { "rainbow_blink" } else { "rainbow" };
                draw.model_part(&model, &format!("iceandfire:entity/hippocampus/{over}"), colour);
            }
            if data.gear & super::hippogryph::gear::SADDLE != 0 {
                draw.model_part(&model, "iceandfire:entity/hippocampus/saddle", tint);
                if data.has(flag::RIDDEN) {
                    draw.model_part(&model, "iceandfire:entity/hippocampus/bridle", tint);
                }
            }
            if data.gear & super::hippogryph::gear::CHEST != 0 {
                draw.model_part(&model, "iceandfire:entity/hippocampus/chest", tint);
            }
            let armor = super::hippogryph::gear::armor(data.gear);
            if armor > 0 {
                let tex = ["armor_iron", "armor_gold", "armor_diamond"][armor as usize - 1];
                draw.model_part(&model, &format!("iceandfire:entity/hippocampus/{tex}"), tint);
            }
            body
        };
        draw.pop();
        if !drawn {
            return Err(format!("hippocampus texture {skin} is missing"));
        }
        Ok(())
    }
}
