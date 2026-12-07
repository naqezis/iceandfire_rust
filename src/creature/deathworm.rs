//! Death worms (`EntityDeathWorm` with its `DeathWormAI*` goals, `DeathwormAITargetItems`,
//! `EntityGroundAIRide`, `BlockLaunchExplosion`, `ModelDeathWorm`, `RenderDeathWorm`) and what
//! hatches from their eggs (`EntityDeathWormEgg`).
//!
//! Worms swim through the sand of the deserts as through air: sand never stops them, anything
//! else does, and in sand they float. They leap from it at players, bite, and the bigger ones
//! blow the ground apart where they bite. One that eats TNT dropped on sand explodes. Two fishing
//! rods ride one.
//!
//! It copies the wolf (a tameable animal that doesn't burn and stays in peace), whose goals are
//! all taken away but its owner's two target goals. It moves without the game's physics
//! (`noPhysics`) through a collision of its own that lets sand through, and runs Ice and Fire's
//! goals in a small goal selector with their priorities, flags and interruptibility.
use super::{flag, CreatureData, CREATURE};
use crate::anim::Anim;
use crate::models::{deathworm as model, deathworm_anim as tables};
use crate::ride::{self, input};
use crate::tabula;
use mod_api::{
    BlockEntityDrawContext, BlockUpdateFlags, Compound, EntityRef, EntityRenderState, EntityRenderer, ExplosionCalculator,
    ExplosionInteraction, ExplosionResistance, ExplosionSettings, Hand, Holder, InteractionResult, ItemStack, LevelRef,
    LightLayer, LivingRef, MobRef, ModelPart, ParticleKey, ParticleOptions, ServerHost, SoundSource, Tag,
};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, OnceLock};

pub const TYPE: &str = "iceandfire:deathworm";
pub const EGG: &str = "iceandfire:deathworm_egg";
pub const EGG_GIANT: &str = "iceandfire:deathworm_egg_giant";
/// `sized(0.8F, 0.8F)`, times its size.
const BASE_SIZE: f64 = 0.8;
/// The wolf's box (0.6 wide) to the client: `minecraft:scale` makes it as wide as the worm.
const WOLF_WIDTH: f64 = 0.6;
/// `deathWormTargetSearchLength`, `deathWormMaxHealth`, `deathWormAttackStrength`.
const SEARCH: f64 = 64.0;
const BASE_HEALTH: f64 = 10.0;
const BASE_ATTACK: f64 = 3.0;
/// `setMaxUpStep(1F)`.
const STEP: f64 = 1.0;
const SAND: &str = "minecraft:sand";
/// The kinds that are a `Monster` (vanilla's and the port's creatures that copy one).
const MONSTERS: [&str; 44] = [
    "minecraft:zombie",
    "minecraft:husk",
    "minecraft:drowned",
    "minecraft:zombie_villager",
    "minecraft:zombified_piglin",
    "minecraft:giant",
    "minecraft:skeleton",
    "minecraft:stray",
    "minecraft:wither_skeleton",
    "minecraft:bogged",
    "minecraft:creeper",
    "minecraft:spider",
    "minecraft:cave_spider",
    "minecraft:enderman",
    "minecraft:endermite",
    "minecraft:silverfish",
    "minecraft:witch",
    "minecraft:vindicator",
    "minecraft:pillager",
    "minecraft:evoker",
    "minecraft:illusioner",
    "minecraft:ravager",
    "minecraft:vex",
    "minecraft:guardian",
    "minecraft:elder_guardian",
    "minecraft:blaze",
    "minecraft:wither",
    "minecraft:piglin",
    "minecraft:piglin_brute",
    "minecraft:zoglin",
    "minecraft:warden",
    "minecraft:breeze",
    "minecraft:creaking",
    "iceandfire:troll",
    "iceandfire:gorgon",
    "iceandfire:cyclops",
    "iceandfire:stymphalian_bird",
    "iceandfire:ghost",
    "iceandfire:dread_thrall",
    "iceandfire:dread_ghoul",
    "iceandfire:dread_beast",
    "iceandfire:dread_scuttler",
    "iceandfire:dread_knight",
    "iceandfire:dread_lich",
];

/// Its one animation (`ANIMATION_BITE`, 10 ticks), in [`CreatureData::anim`]'s low bits.
const BITE: u8 = 1;
const BITE_TICKS: u32 = 10;

/// The goals (`registerGoals`), by priority, with their flags (`MOVE` 1, `LOOK` 2, `JUMP` 4)
/// and whether a goal of higher priority may stop them.
mod goal {
    pub const RIDE: usize = 0;
    pub const FLOAT: usize = 1;
    pub const ATTACK: usize = 2;
    pub const JUMP: usize = 3;
    pub const FIND_SAND: usize = 4;
    pub const GET_IN_SAND: usize = 5;
    pub const WANDER: usize = 6;
    pub const COUNT: usize = 7;
    pub const FLAGS: [u8; COUNT] = [1 | 2, 4, 1 | 2, 1 | 4, 0, 1, 1];
    pub const INTERRUPTIBLE: [bool; COUNT] = [true, true, false, false, true, true, true];
}

/// Its own target goals besides the wolf's two it keeps (`OwnerHurtByTargetGoal`,
/// `OwnerHurtTargetGoal`): who hurt it, TNT on sand, and the nearest it hunts.
#[derive(Clone, Copy, PartialEq, Eq)]
enum TargetGoal {
    HurtBy,
    Items,
    Nearest,
}

/// The wolf's target goals a worm keeps.
const KEPT_TARGETS: [&str; 2] = ["OwnerHurtBy", "OwnerHurt"];

/// Its own fields (`EntityDeathWorm`'s, its goals', its move control's and navigation's).
struct Brain {
    rng: u64,
    ticks: u64,
    anim: u8,
    anim_tick: u32,
    /// The goals that run, a bit each, and the goal that holds each flag.
    running: u8,
    owners: [Option<usize>; 3],
    /// `DeathWormAIAttack.jumpCooldown`, `DeathWormAIJump.jumpCooldown` and its `inWater`.
    attack_cooldown: i32,
    jump_cooldown: i32,
    jumped_in_sand: bool,
    /// The move control's wanted position (`SandMoveHelper` keeps going there).
    wanted: Option<[f64; 3]>,
    /// The ridden move control's speed, while the rider's goal set it this tick.
    walk_speed: Option<f64>,
    /// A navigation's destination (`moveTo`), dropped when reached or stuck.
    nav: Option<[f64; 3]>,
    nav_ticks: u32,
    nav_check: [f64; 3],
    /// Its collision last tick: standing on something, and stopped sideways.
    on_ground: bool,
    h_collision: bool,
    /// Its head's tilt (`xRot`), which the jumping goals set.
    pitch: f32,
    /// `JUMP_TICKS` (`wormJumping`).
    jumping: i32,
    /// The target goal of its own that runs, the TNT it goes to eat, the hurt it answers.
    target_goal: Option<TargetGoal>,
    target_unseen: u32,
    item: Option<u32>,
    /// `growthCounter` (kept in [`CreatureData::level`] now and then).
    growth: u16,
    /// Whether it set its own velocity last tick (the template's drag is put right then).
    moved: bool,
}

impl Brain {
    fn new(id: u32) -> Self {
        Brain {
            rng: mix(id as u64 ^ 0xD3A7_1F0E) | 1,
            ticks: 0,
            anim: 0,
            anim_tick: 0,
            running: 0,
            owners: [None; 3],
            attack_cooldown: 0,
            jump_cooldown: 0,
            jumped_in_sand: false,
            wanted: None,
            walk_speed: None,
            nav: None,
            nav_ticks: 0,
            nav_check: [0.0; 3],
            on_ground: false,
            h_collision: false,
            pitch: 0.0,
            jumping: 0,
            target_goal: None,
            target_unseen: 0,
            item: None,
            growth: 0,
            moved: false,
        }
    }

    fn runs(&self, g: usize) -> bool {
        self.running & (1 << g) != 0
    }
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Each worm's size (`getScale`), for its box (`entity_size` reads no attachment).
static SIZES: LazyLock<Mutex<HashMap<u32, f32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Who hurt each worm since its last look (`getLastHurtByMob` for `HurtByTargetGoal`).
static HURT: LazyLock<Mutex<HashMap<u32, u32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// The player riding each worm.
static RIDERS: LazyLock<Mutex<HashMap<u32, u32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// What tamed worms killed and ate.
static EATEN: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
/// `minecraft:block` (sand at the surface), `minecraft:happy_villager` (growing) and
/// `minecraft:item` (a hatching egg).
pub static PARTICLES: OnceLock<[ParticleKey; 3]> = OnceLock::new();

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

fn gaussian(rng: &mut u64) -> f64 {
    let (a, b) = (unit(rng).max(1.0e-12), unit(rng));
    (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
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

/// `Mth.rotLerp`-like `MoveControl.rotlerp`: from `from` towards `to` by at most `max`.
fn rotlerp(from: f32, to: f32, max: f32) -> f32 {
    from + wrap(to - from).clamp(-max, max)
}

fn is_sand(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level.block(host, pos).is_some_and(|b| host.block_in_tag(b, SAND) == Some(true))
}

fn is_air(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level
        .block_state(host, pos)
        .and_then(|s| host.block_state_string(s))
        .is_some_and(|s| matches!(s.split('[').next(), Some("minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")))
}

/// `getSurface`: the first empty block at or above `pos`.
fn surface(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> i32 {
    let mut y = pos[1];
    while y < pos[1] + 64 && !is_air(host, level, [pos[0], y, pos[2]]) {
        y += 1;
    }
    y
}

/// `getScale`: its `Scale` times its age over five, at most 7.
fn size_of(data: &CreatureData) -> f64 {
    let age = data.count.max(1) as f64;
    (data.size as f64 * age / 5.0).min(7.0)
}

/// The size of worm `id`, for its box and its experience.
pub fn size(id: u32) -> [f32; 3] {
    let s = SIZES.lock().unwrap_or_else(|p| p.into_inner()).get(&id).copied().unwrap_or(1.0) as f64 * BASE_SIZE;
    [s as f32, s as f32, (s * 0.85) as f32]
}

/// `getExperienceReward`: 20 for a giant, else 10. Its experience comes at the end of its dying,
/// after it was otherwise forgotten: its size goes with it.
pub fn experience(id: u32) -> i32 {
    let s = SIZES.lock().unwrap_or_else(|p| p.into_inner()).remove(&id).unwrap_or(1.0);
    if s > 3.0 { 20 } else { 10 }
}

/// `updateAttributes`: health, bite and speed by its size, and its health full; its box.
fn apply_size(host: &mut dyn ServerHost, id: u32, living: LivingRef, data: &CreatureData) {
    let s = size_of(data);
    SIZES.lock().unwrap_or_else(|p| p.into_inner()).insert(id, s as f32);
    let health = (BASE_HEALTH * s).max(6.0);
    let _ = living.set_attribute_base(host, "minecraft:max_health", health);
    let _ = living.set_attribute_base(host, "minecraft:attack_damage", (BASE_ATTACK * s).max(1.0));
    let _ = living.set_attribute_base(host, "minecraft:movement_speed", (0.15 * s).min(0.2));
    let _ = living.set_attribute_base(host, "minecraft:follow_range", SEARCH);
    let _ = living.set_attribute_base(host, "minecraft:armor", 3.0);
    let _ = living.set_attribute_base(host, "minecraft:step_height", STEP);
    let _ = living.set_attribute_base(host, "minecraft:scale", (BASE_SIZE * s / WOLF_WIDTH).clamp(0.0625, 16.0));
    let _ = living.set_health(host, health as f32);
}

fn loot_table(data: &CreatureData) -> String {
    let colour = match data.variant {
        1 => "red",
        2 => "white",
        _ => "tan",
    };
    let giant = if size_of(data) > 3.0 { "_giant" } else { "" };
    format!("iceandfire:entities/deathworm_{colour}{giant}")
}

fn sound(host: &mut dyn ServerHost, level: LevelRef, at: [f64; 3], data: &CreatureData, kind: &str) {
    let giant = if size_of(data) > 3.0 { "giant_" } else { "" };
    let _ = level.play_sound(host, &format!("iceandfire:deathworm_{giant}{kind}"), at, SoundSource::Hostile, 1.0, 1.0);
}

fn start_anim(data: &mut CreatureData, brain: &mut Brain, now: i64) {
    let counter = (data.anim >> 4).wrapping_add(1) & 15;
    data.anim = (counter << 4) | BITE;
    data.anim_at = now;
    brain.anim = BITE;
    brain.anim_tick = 0;
}

/// A worm joined its level. The first time: its colour and size (`finalizeSpawn`, or what its
/// egg gave it), its loot. Each time: the wolf's goals gone, its size's values, full health
/// (`setDeathWormScale` from `readAdditionalSaveData`), no physics of the game's own.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    let mut brain = Brain::new(id);
    if data.ready == 0 {
        let tags = entity.tags(&*host).unwrap_or_default();
        let tag = |prefix: &str| tags.iter().find_map(|t| t.strip_prefix(prefix).map(str::to_owned));
        data.variant = tag("iaf_variant_").and_then(|v| v.parse::<u8>().ok()).unwrap_or(int(&mut brain.rng, 3) as u8).min(2);
        // `0.25F + Math.random() * 0.35F`, four times that one time in 20 (or from a giant egg).
        let mut size = 0.25 + unit(&mut brain.rng) * 0.35;
        if tags.iter().any(|t| t == "iaf_worm_giant") || (!tags.iter().any(|t| t == "iaf_worm_egg") && int(&mut brain.rng, 20) == 0) {
            size *= 4.0;
        }
        data.size = tag("iaf_worm_size_").and_then(|v| v.parse::<f32>().ok()).unwrap_or(size as f32);
        // `WORM_AGE` is 10 unless an egg set it to 1.
        data.count = if tags.iter().any(|t| t == "iaf_worm_egg") { 1 } else { 10 };
        if let Some(age) = tag("iaf_worm_age_").and_then(|v| v.parse::<u8>().ok()) {
            data.count = age.clamp(1, 10);
        }
        if tags.iter().any(|t| t == "iaf_worm_egg")
            && let Some(pos) = entity.position(&*host)
        {
            data.home = block_pos(pos);
            data.set(flag::HOME, true);
        }
        for t in tags.iter().filter(|t| t.starts_with("iaf_variant_") || t.starts_with("iaf_worm_")) {
            let _ = entity.remove_tag(host, t);
        }
        data.ready = 1;
        let mut nbt = Compound::new();
        nbt.insert("DeathLootTable".into(), Tag::String(loot_table(&data).as_str().into()));
        let _ = entity.merge_nbt(host, nbt);
    }
    brain.growth = data.level;
    super::goals::on_first_tick(id, super::goals::Plan::keeping(&[], Vec::new(), &KEPT_TARGETS, Vec::new()));
    let _ = mob.set_persistence_required(host);
    let _ = entity.set_no_physics(host, true);
    apply_size(host, id, living, &data);
    let _ = CREATURE.set(host, Holder::Entity(id), data);
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
}

/// A worm died: its brain and rider go; its size stays for its experience and box.
pub fn forget(id: u32) {
    RIDERS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    HURT.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

pub fn forget_all() {
    RIDERS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    EATEN.lock().unwrap_or_else(|p| p.into_inner()).clear();
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    SIZES.lock().unwrap_or_else(|p| p.into_inner()).clear();
    HURT.lock().unwrap_or_else(|p| p.into_inner()).clear();
    LOOKS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// `hurt` and `checkFallDamage`: no harm from being in a wall, from falling blocks or from a
/// fall. True to cancel.
pub fn immune(damage_type: &str) -> bool {
    matches!(damage_type, "minecraft:in_wall" | "minecraft:falling_block" | "minecraft:fall")
}

/// `hurt`: its rider can't hurt it. True to cancel.
pub fn ridden_by(worm: u32, causing: i32) -> bool {
    causing > 0 && RIDERS.lock().unwrap_or_else(|p| p.into_inner()).get(&worm) == Some(&(causing as u32))
}

/// Something was hurt by `attacker`: a worm's `HurtByTargetGoal` hears it at the next look.
pub fn hurt_by(worm: u32, attacker: i32) {
    if attacker > 0 && SIZES.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&worm) {
        HURT.lock().unwrap_or_else(|p| p.into_inner()).insert(worm, attacker as u32);
    }
}

/// `killedEntity`: a tamed worm that killed `victim` heals 14 and eats it: nothing of it drops,
/// neither loot nor experience (`die` skips `dropAllDeathLoot`).
pub fn killed(host: &mut dyn ServerHost, victim: u32, killer: i32) {
    if killer <= 0 {
        return;
    }
    let Some(e) = host.entity(killer as u32) else { return };
    if e.kind(&*host).map(|k| k.id(&*host)).as_deref() != Some(TYPE) {
        return;
    }
    let Some(l) = host.living(e) else { return };
    if l.owner(&*host).is_none() {
        return;
    }
    let _ = l.heal(host, 14.0);
    EATEN.lock().unwrap_or_else(|p| p.into_inner()).insert(victim);
}

/// Whether a tamed worm ate `victim`: its drops are none. Its experience, which comes last, ends
/// the record when `last`.
pub fn eaten(victim: u32, last: bool) -> bool {
    let mut eaten = EATEN.lock().unwrap_or_else(|p| p.into_inner());
    if last { eaten.remove(&victim) } else { eaten.contains(&victim) }
}

/// One tick of a worm, before its template's: the end of its last tick (`aiStep` after the
/// travel, `tick`), then its goals and its move control, then its own collision.
pub fn tick(host: &mut dyn ServerHost, id: u32) {
    let taken = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    let mut brain = taken.unwrap_or_else(|| Brain::new(id));
    tick_with(host, id, &mut brain);
    if host.entity(id).is_some() {
        BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
    }
}

/// The player riding `entity`, if one does (`getControllingPassenger`).
fn rider_of(host: &dyn ServerHost, entity: EntityRef) -> Option<EntityRef> {
    entity
        .passengers(host)
        .unwrap_or_default()
        .into_iter()
        .find(|p| p.kind(host).map(|k| k.id(host)).as_deref() == Some("minecraft:player"))
}

fn tick_with(host: &mut dyn ServerHost, id: u32, brain: &mut Brain) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let (Some(level), Some(mut pos)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 || living.health(&*host).is_none_or(|h| h <= 0.0) {
        return;
    }
    let before = data.clone();
    brain.ticks += 1;
    let now = level.game_time(&*host).unwrap_or(0);
    let s = size_of(&data);
    let _ = entity.set_no_physics(host, true);
    let rider = rider_of(&*host, entity);
    {
        let mut riders = RIDERS.lock().unwrap_or_else(|p| p.into_inner());
        match rider {
            Some(r) => riders.insert(id, r.id()),
            None => riders.remove(&id),
        };
    }
    let keys = rider.and_then(|r| r.uuid(host)).map(ride::keys).unwrap_or(0);
    data.set(flag::RIDDEN, rider.is_some());
    let mut v = entity.velocity(&*host).unwrap_or([0.0; 3]);
    let in_water = entity.is_in_water(&*host).unwrap_or(false);
    // The template's drag after its move was the air's (its `onGround` stands still without
    // physics): the ground's friction (0.6) where this worm stood.
    if brain.moved && !in_water {
        let template = if entity.on_ground(&*host).unwrap_or(false) { 0.6 } else { 1.0 };
        let own = if brain.on_ground { 0.6 } else { 1.0 };
        v[0] *= own / template;
        v[2] *= own / template;
    }
    let feet = block_pos(pos);
    let in_sand_strict = is_sand(&*host, level, feet);
    let in_sand = rider.is_none() && in_sand_strict;

    // ---- `aiStep` after the travel ----
    if in_sand && brain.h_collision {
        v[1] += 0.05;
    }
    if brain.jumping > 0 {
        brain.pitch = -(v[1] as f32).to_degrees();
        if in_sand || brain.on_ground {
            brain.jumping -= 1;
        }
    }
    let mut target = mob.target(&*host);
    if let Some(t) = target {
        let gone = t.health(&*host).is_none_or(|h| h <= 0.0);
        let peaceful_player = level.difficulty(&*host) == Some("peaceful") && is_player(&*host, t.entity());
        if gone || peaceful_player {
            let _ = mob.set_target(host, None);
            target = None;
        }
    }
    if data.until != 0 && now >= data.until {
        explode(host, level, entity, &mut data, pos, s);
    }
    if in_sand_strict {
        v[1] += 0.08;
    }
    if brain.growth > 1000 && data.count < 5 {
        brain.growth = 0;
        data.count = (data.count + 1).min(5);
        data.level = 0;
        apply_size(host, id, living, &data);
        grow_particles(host, level, pos, &data, brain);
    }
    if data.count < 5 {
        brain.growth = brain.growth.saturating_add(1);
        if brain.growth % 100 == 0 {
            data.level = brain.growth;
        }
    }
    if rider.is_some() && target.is_some() {
        brain.nav = None;
        let _ = mob.set_target(host, None);
        target = None;
    }
    if let Some(t) = target
        && brain.anim == BITE
        && brain.anim_tick == 5
        && let Some(tp) = t.entity().position(&*host)
        && dist2(pos, tp).sqrt() < (4.0 * s).min(4.0)
    {
        let attack = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(BASE_ATTACK) as f32;
        let _ = t.entity().hurt(host, "minecraft:mob_attack", attack, Some(entity), Some(entity));
        v[1] -= 0.4;
    }

    // ---- `tick` after `aiStep` ----
    if let Some(r) = rider
        && keys & input::BITE != 0
    {
        let attack = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(BASE_ATTACK);
        let bitten = rider_looking_at(host, entity, r, 3.0);
        if brain.anim != BITE {
            start_anim(&mut data, brain, now);
            sound(host, level, pos, &data, "attack");
            if int(&mut brain.rng, 3) == 0 && s > 1.0 {
                // `yBodyRot`, which `positionRider` sets to the rider's yaw every tick: the blast
                // lands in front of where the rider looks, whichever way the worm last walked.
                let yaw = (r.rotation(&*host).map(|[y, _]| y).or_else(|| entity.body_yaw(&*host)).unwrap_or(0.0) as f64).to_radians();
                let radius = 1.5 * s;
                let eye = entity.eye_height(&*host).unwrap_or(0.0);
                let at = [pos[0] - radius * yaw.sin(), pos[1] - eye, pos[2] + radius * yaw.cos()];
                launch_blast(host, level, entity, at, (s * 0.75) as f32, brain);
            }
        }
        if let Some(b) = bitten {
            let _ = b.entity().hurt(host, "minecraft:mob_attack", attack.floor() as f32, Some(entity), Some(entity));
        }
    }
    if in_sand {
        sand_effects(host, level, entity, pos, s, brain);
    }
    if keys & input::JUMP != 0 && brain.on_ground {
        v[1] = 0.42;
    }
    // `AnimationHandler.updateAnimations`.
    if brain.anim != 0 {
        brain.anim_tick += 1;
        if brain.anim_tick >= BITE_TICKS {
            brain.anim = 0;
            brain.anim_tick = 0;
        }
    }

    // ---- `serverAiStep`: the selectors every other tick, then the navigation and move control ----
    brain.walk_speed = None;
    if (brain.ticks + id as u64) % 2 == 0 || brain.ticks <= 1 {
        // Without AI (`Mob.isNoAi`) no goal runs: it keeps and takes nobody.
        if mob.no_ai(&*host) == Some(true) {
            if mob.target(&*host).is_some() {
                let _ = mob.set_target(host, None);
            }
        } else {
            targets(host, entity, living, mob, level, &mut data, brain, pos, s, now);
        }
        target = mob.target(&*host);
        goals(host, entity, living, mob, level, &mut data, brain, &mut pos, &mut v, s, now, rider, keys, target, in_sand, in_sand_strict);
    } else if brain.runs(goal::FLOAT) {
        float(entity, &*host, &mut v, brain);
    }
    navigate(&*host, entity, brain, pos, v);
    steer(host, entity, living, brain, pos, &mut v, rider.is_some());

    // ---- its own collision, then the template's travel moves it as far ----
    let (moved, on_ground, h_collision) = collide(&*host, level, pos, s, v, brain.on_ground);
    brain.on_ground = on_ground;
    brain.h_collision = h_collision;
    brain.moved = true;
    let _ = entity.set_velocity(host, moved);
    data.set(flag::HOVERING, brain.jumping > 0);
    if brain.ticks % 10 == 1 {
        data.crack = light_above(&*host, level, entity, pos);
    }
    if let Some([yaw, _]) = entity.rotation(&*host) {
        let _ = entity.set_rotation(host, yaw, brain.pitch);
    }
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
}

fn is_player(host: &dyn ServerHost, e: EntityRef) -> bool {
    e.kind(host).map(|k| k.id(host)).as_deref() == Some("minecraft:player")
}

/// `getWormBrightness`: the sky and block light above the first empty block from its eyes up,
/// packed as `sky << 4 | block` for the client to draw it with.
fn light_above(host: &dyn ServerHost, level: LevelRef, entity: EntityRef, pos: [f64; 3]) -> u8 {
    let eye = entity.eye_position(host).unwrap_or(pos);
    let mut p = block_pos(eye);
    let start = p[1];
    while p[1] < 320 && p[1] < start + 64 && !is_air(host, level, p) {
        p[1] += 1;
    }
    p[1] += 1;
    let sky = level.brightness(host, LightLayer::Sky, p).unwrap_or(15).clamp(0, 15) as u8;
    let block = level.brightness(host, LightLayer::Block, p).unwrap_or(0).clamp(0, 15) as u8;
    (sky << 4) | block
}

/// In sand: a crumb of the surface above it each tick, the sand's sound every tenth.
fn sand_effects(host: &mut dyn ServerHost, level: LevelRef, entity: EntityRef, pos: [f64; 3], s: f64, brain: &mut Brain) {
    let feet = block_pos(pos);
    let top = surface(&*host, level, feet);
    let below = [feet[0], top - 1, feet[2]];
    if let (Some(state), Some(keys)) = (level.block_state(&*host, below), PARTICLES.get())
        && !is_air(&*host, level, below)
    {
        let w = BASE_SIZE * s;
        let at = [pos[0] + unit(&mut brain.rng) * w * 2.0 - w, top as f64 + 0.5, pos[2] + unit(&mut brain.rng) * w * 2.0 - w];
        let spread = [gaussian(&mut brain.rng) * 0.02, gaussian(&mut brain.rng) * 0.02, gaussian(&mut brain.rng) * 0.02];
        let _ = level.send_particles(host, &ParticleOptions::simple(keys[0]), Some(state), at, spread, 1.0, 0);
    }
    if brain.ticks % 10 == 0 {
        let _ = entity.level(&*host).map(|l| l.play_sound(host, "minecraft:block.sand.break", pos, SoundSource::Hostile, 1.0, 0.5));
    }
}

/// Growing a step: happy sparks at the surface about it, `10 * getScale()` of them.
fn grow_particles(host: &mut dyn ServerHost, level: LevelRef, pos: [f64; 3], data: &CreatureData, brain: &mut Brain) {
    let Some(keys) = PARTICLES.get() else { return };
    let s = size_of(data);
    let w = BASE_SIZE * s;
    let top = surface(&*host, level, block_pos(pos)) as f64 + 0.5;
    for _ in 0..((10.0 * s) as i32).max(1) {
        let at = [pos[0] + unit(&mut brain.rng) * w * 2.0 - w, top, pos[2] + unit(&mut brain.rng) * w * 2.0 - w];
        let _ = level.send_particles(host, &ParticleOptions::simple(keys[1]), None, at, [0.02, 0.02, 0.02], 0.0, 1);
    }
}

// ---- the goals ---------------------------------------------------------------------------------

/// `GoalSelector.tick`: goals that may not go on stop, then each goal not running starts if all
/// its flags are free or held by interruptible goals of lower priority and it can be used, then
/// every running goal ticks.
#[allow(clippy::too_many_arguments)]
fn goals(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    mob: MobRef,
    level: LevelRef,
    data: &mut CreatureData,
    brain: &mut Brain,
    pos: &mut [f64; 3],
    v: &mut [f64; 3],
    s: f64,
    now: i64,
    rider: Option<EntityRef>,
    keys: i32,
    target: Option<LivingRef>,
    in_sand: bool,
    in_sand_strict: bool,
) {
    let mut cx = Cx { host, entity, living, mob, level, data, brain, pos, v, s, now, rider, keys, target, in_sand, in_sand_strict };
    for g in 0..goal::COUNT {
        if cx.brain.runs(g) && !cx.can_continue(g) {
            cx.stop(g);
        }
    }
    for g in 0..goal::COUNT {
        if cx.brain.runs(g) {
            continue;
        }
        let flags = goal::FLAGS[g];
        let free = (0..3).all(|f| {
            flags & (1 << f) == 0 || cx.brain.owners[f].is_none_or(|o| goal::INTERRUPTIBLE[o] && g < o)
        });
        if !free || !cx.can_use(g) {
            continue;
        }
        for f in 0..3 {
            if flags & (1 << f) != 0 {
                if let Some(o) = cx.brain.owners[f] {
                    cx.stop(o);
                }
                cx.brain.owners[f] = Some(g);
            }
        }
        cx.brain.running |= 1 << g;
        cx.start(g);
    }
    for g in 0..goal::COUNT {
        if cx.brain.runs(g) {
            cx.tick_goal(g);
        }
    }
}

/// What a goal sees of its worm this tick.
struct Cx<'a> {
    host: &'a mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    mob: MobRef,
    level: LevelRef,
    data: &'a mut CreatureData,
    brain: &'a mut Brain,
    pos: &'a mut [f64; 3],
    v: &'a mut [f64; 3],
    s: f64,
    now: i64,
    rider: Option<EntityRef>,
    keys: i32,
    target: Option<LivingRef>,
    in_sand: bool,
    in_sand_strict: bool,
}

impl Cx<'_> {
    fn stop(&mut self, g: usize) {
        self.brain.running &= !(1 << g);
        for f in 0..3 {
            if self.brain.owners[f] == Some(g) {
                self.brain.owners[f] = None;
            }
        }
        match g {
            goal::ATTACK | goal::JUMP => self.brain.pitch = 0.0,
            goal::GET_IN_SAND | goal::WANDER => {}
            _ => {}
        }
    }

    fn target_pos(&self) -> Option<[f64; 3]> {
        self.target.and_then(|t| t.entity().position(&*self.host))
    }

    fn can_use(&mut self, g: usize) -> bool {
        match g {
            goal::RIDE => self.rider.is_some(),
            goal::FLOAT => self.entity.is_in_water(&*self.host).unwrap_or(false) || self.entity.is_in_lava(&*self.host).unwrap_or(false),
            goal::ATTACK => {
                if self.brain.attack_cooldown > 0 {
                    self.brain.attack_cooldown -= 1;
                }
                self.target.is_some()
                    && self.rider.is_none()
                    && (self.brain.on_ground || self.in_sand_strict)
                    && self.brain.attack_cooldown <= 0
            }
            goal::JUMP => {
                if self.brain.jump_cooldown > 0 {
                    self.brain.jump_cooldown -= 1;
                }
                if int(&mut self.brain.rng, 12) != 0 || self.rider.is_some() || self.target.is_some() {
                    return false;
                }
                let (dx, dz) = facing(self.entity, &*self.host);
                let at = block_pos(*self.pos);
                [0, 1, 4, 5, 6, 7].iter().all(|k| {
                    let p = [at[0] + dx * k, at[1], at[2] + dz * k];
                    is_sand(&*self.host, self.level, p)
                        && is_air(&*self.host, self.level, [p[0], p[1] + 1, p[2]])
                        && is_air(&*self.host, self.level, [p[0], p[1] + 2, p[2]])
                })
            }
            goal::FIND_SAND => {
                if self.target.is_some() || !self.in_sand || self.rider.is_some() {
                    return false;
                }
                if unit(&mut self.brain.rng) >= 0.5 {
                    return false;
                }
                self.brain.nav = None;
                match self.find_sand() {
                    Some(p) => {
                        self.brain.wanted = Some([p[0] as f64, p[1] as f64, p[2] as f64]);
                        true
                    }
                    None => false,
                }
            }
            goal::GET_IN_SAND => {
                let target_dry = self.target.is_some_and(|t| !t.entity().is_in_water(&*self.host).unwrap_or(false));
                if self.rider.is_some() || self.in_sand || target_dry || self.brain.item.is_some() {
                    return false;
                }
                let base = block_pos(*self.pos);
                for _ in 0..10 {
                    let p = [
                        base[0] + int(&mut self.brain.rng, 20) as i32 - 10,
                        base[1] + int(&mut self.brain.rng, 6) as i32 - 3,
                        base[2] + int(&mut self.brain.rng, 20) as i32 - 10,
                    ];
                    if is_sand(&*self.host, self.level, p) {
                        self.brain.nav = Some([p[0] as f64, p[1] as f64, p[2] as f64]);
                        return true;
                    }
                }
                false
            }
            goal::WANDER => {
                if self.in_sand || self.rider.is_some() || int(&mut self.brain.rng, 60) != 0 {
                    return false;
                }
                match self.stroll_spot() {
                    Some(p) => {
                        self.brain.nav = Some(p);
                        true
                    }
                    None => false,
                }
            }
            _ => false,
        }
    }

    fn can_continue(&mut self, g: usize) -> bool {
        match g {
            goal::RIDE | goal::FLOAT => self.can_use_quietly(g),
            goal::ATTACK => self.target.is_some(),
            goal::JUMP => {
                let vy = self.v[1];
                self.brain.jump_cooldown > 0
                    && (vy * vy >= 0.03 || self.brain.pitch == 0.0 || self.brain.pitch.abs() >= 10.0 || !self.in_sand)
                    && !self.brain.on_ground
            }
            goal::FIND_SAND => false,
            goal::GET_IN_SAND => self.brain.nav.is_some(),
            goal::WANDER => !self.in_sand && self.rider.is_none() && self.brain.nav.is_some(),
            _ => false,
        }
    }

    /// `canContinueToUse` for the goals whose answer is their `canUse` and draws nothing.
    fn can_use_quietly(&self, g: usize) -> bool {
        match g {
            goal::RIDE => self.rider.is_some(),
            goal::FLOAT => self.entity.is_in_water(&*self.host).unwrap_or(false) || self.entity.is_in_lava(&*self.host).unwrap_or(false),
            _ => false,
        }
    }

    fn start(&mut self, g: usize) {
        match g {
            goal::RIDE => self.brain.nav = None,
            goal::ATTACK => {
                // Out of the sand to its top first.
                if self.in_sand {
                    let mut top = block_pos(*self.pos);
                    while is_sand(&*self.host, self.level, [top[0], top[1] + 1, top[2]]) {
                        top[1] += 1;
                    }
                    let to = [self.pos[0], top[1] as f64 + 0.5, self.pos[2]];
                    let _ = self.entity.teleport_to(self.host, to, None);
                    *self.pos = to;
                }
                if self.should_jump() {
                    self.jump_attack();
                } else if let Some(tp) = self.target_pos() {
                    self.brain.nav = Some(tp);
                }
            }
            goal::JUMP => {
                let (dx, dz) = facing(self.entity, &*self.host);
                let up = if self.s > 3.0 { 0.7 } else { 0.4 } + unit(&mut self.brain.rng) * 0.4;
                self.v[0] += dx as f64 * 0.6;
                self.v[1] += up;
                self.v[2] += dz as f64 * 0.6;
                self.brain.nav = None;
                self.brain.jumping = 30;
                self.brain.jump_cooldown = int(&mut self.brain.rng, 65) as i32 + 32;
            }
            _ => {}
        }
    }

    fn tick_goal(&mut self, g: usize) {
        match g {
            goal::RIDE => self.ride(),
            goal::FLOAT => float(self.entity, &*self.host, self.v, self.brain),
            goal::ATTACK => {
                if self.brain.attack_cooldown > 0 {
                    self.brain.attack_cooldown -= 1;
                }
                if let Some(t) = self.target
                    && let Some(tp) = self.target_pos()
                    && self.living.has_line_of_sight(&*self.host, t.entity()).unwrap_or(false)
                    && dist2(*self.pos, tp).sqrt() < 3.0
                {
                    self.do_hurt_target(t, tp);
                }
                self.tilt();
                if self.should_jump() {
                    self.jump_attack();
                } else if self.brain.nav.is_none()
                    && let Some(tp) = self.target_pos()
                {
                    self.brain.nav = Some(tp);
                }
            }
            goal::JUMP => {
                if !self.brain.jumped_in_sand {
                    self.brain.jumped_in_sand = self.in_sand_strict;
                }
                self.tilt();
            }
            _ => {}
        }
    }

    /// The jumping goals' tilt: back to level when it hardly rises or falls, else along its
    /// motion.
    fn tilt(&mut self) {
        let v = *self.v;
        if v[1] * v[1] < 0.1 && self.brain.pitch != 0.0 {
            self.brain.pitch = rotlerp(self.brain.pitch, 0.0, 0.2);
        } else {
            let h = (v[0] * v[0] + v[2] * v[2]).sqrt();
            let len = (h * h + v[1] * v[1]).sqrt();
            if len > 1.0e-9 {
                self.brain.pitch = ((-v[1]).signum() * (h / len).clamp(-1.0, 1.0).acos()).to_degrees() as f32;
            }
        }
    }

    /// `DeathWormAIAttack.shouldJump`: 2 to 12 across from its target, not standing on anything.
    fn should_jump(&self) -> bool {
        let Some(tp) = self.target_pos() else { return false };
        let d = ((tp[0] - self.pos[0]).powi(2) + (tp[2] - self.pos[2]).powi(2)).sqrt();
        d < 12.0 && d > 2.0 && self.brain.attack_cooldown <= 0 && !self.brain.on_ground
    }

    /// `jumpAttack`: at its target and up, 64 to 95 goal ticks before the next.
    fn jump_attack(&mut self) {
        let Some(tp) = self.target_pos() else { return };
        let _ = self.mob.look_at(self.host, tp);
        let (dx, dz) = (tp[0] - self.pos[0], tp[2] - self.pos[2]);
        let (sx, sz) = (dx.abs().clamp(0.0, 1.0), dz.abs().clamp(0.0, 1.0));
        let up = if self.s > 3.0 { 0.8 } else { 0.5 } + unit(&mut self.brain.rng) * 0.5;
        self.v[0] += dx * 0.2 * sx * 0.3;
        self.v[1] += up;
        self.v[2] += dz * 0.2 * sz * 0.3;
        self.brain.nav = None;
        self.brain.jumping = 20;
        self.brain.attack_cooldown = int(&mut self.brain.rng, 32) as i32 + 64;
    }

    /// `doHurtTarget`: the bite and its sound unless it bites already; a big worm, one time in
    /// three with `mobGriefing`, throws the ground about its target apart.
    fn do_hurt_target(&mut self, _t: LivingRef, tp: [f64; 3]) {
        if self.brain.anim != BITE {
            start_anim(self.data, self.brain, self.now);
            sound(self.host, self.level, *self.pos, self.data, "attack");
        }
        if int(&mut self.brain.rng, 3) == 0 && self.s > 1.0 && crate::dragon::grief::mob_griefing(&*self.host) {
            launch_blast(self.host, self.level, self.entity, tp, self.s as f32, self.brain);
        }
    }

    /// `EntityGroundAIRide`: where the rider looks, ten blocks on (half a turn back, a quarter
    /// to a side), at 1.8 times its speed (a quarter of that sideways, 0.15 of it back).
    fn ride(&mut self) {
        self.brain.nav = None;
        if self.target.is_some() {
            let _ = self.mob.set_target(self.host, None);
        }
        let Some(r) = self.rider else { return };
        let [yaw, pitch] = r.rotation(&*self.host).unwrap_or([0.0, 0.0]);
        let (mut x, y, mut z) = (self.pos[0], self.pos[1], self.pos[2]);
        let mut speed = 1.8;
        let moving = self.keys & (input::FORWARD | input::BACKWARD | input::LEFT | input::RIGHT) != 0;
        if moving {
            let (look, _) = ride::look(yaw, pitch);
            let turn = if self.keys & input::BACKWARD != 0 {
                std::f64::consts::PI
            } else if self.keys & input::LEFT != 0 {
                std::f64::consts::FRAC_PI_2
            } else if self.keys & input::RIGHT != 0 {
                -std::f64::consts::FRAC_PI_2
            } else {
                0.0
            };
            let (c, sn) = (turn.cos(), turn.sin());
            let lx = look[0] * c + look[2] * sn;
            let lz = look[2] * c - look[0] * sn;
            if self.keys & (input::LEFT | input::RIGHT) != 0 {
                speed *= 0.25;
            }
            if self.keys & input::BACKWARD != 0 {
                speed *= 0.15;
            }
            x += lx * 10.0;
            z += lz * 10.0;
        }
        self.brain.wanted = Some([x, y, z]);
        self.brain.walk_speed = Some(speed);
    }

    /// `DeathWormAIFindSandTarget.findSandTarget`: a sand block in the cube within 10 of it (a
    /// tamed worm's: within 25 of its home), drawn at random.
    fn find_sand(&mut self) -> Option<[i32; 3]> {
        let tame = self.living.owner(&*self.host).is_some() && self.data.has(flag::HOME);
        let (centre, range) = if tame {
            (self.data.home, 25)
        } else {
            ([self.pos[0] as i32, self.pos[1] as i32, self.pos[2] as i32], 10)
        };
        for _ in 0..96 {
            let p = [
                centre[0] - range + int(&mut self.brain.rng, 2 * range as i64) as i32,
                centre[1] - range + int(&mut self.brain.rng, 2 * range as i64) as i32,
                centre[2] - range + int(&mut self.brain.rng, 2 * range as i64) as i32,
            ];
            if is_sand(&*self.host, self.level, p) {
                return Some(p);
            }
        }
        None
    }

    /// `LandRandomPos.getPos(mob, 10, 7)`: a dry place on the ground within 10 across and 7 up
    /// or down.
    fn stroll_spot(&mut self) -> Option<[f64; 3]> {
        let base = block_pos(*self.pos);
        for _ in 0..10 {
            let x = base[0] + int(&mut self.brain.rng, 21) as i32 - 10;
            let z = base[2] + int(&mut self.brain.rng, 21) as i32 - 10;
            let mut y = base[1] + int(&mut self.brain.rng, 15) as i32 - 7;
            let mut guard = 0;
            while guard < 8 && !is_air(&*self.host, self.level, [x, y, z]) {
                y += 1;
                guard += 1;
            }
            while guard < 16 && is_air(&*self.host, self.level, [x, y - 1, z]) {
                y -= 1;
                guard += 1;
            }
            if is_air(&*self.host, self.level, [x, y, z]) && !is_air(&*self.host, self.level, [x, y - 1, z]) {
                let wet = self.level.fluid_state(&*self.host, [x, y, z]).is_some_and(|f| !f.is_empty());
                if !wet {
                    return Some([x as f64 + 0.5, y as f64, z as f64 + 0.5]);
                }
            }
        }
        None
    }
}

/// `FloatGoal.tick`: in water or lava it rises, four times in five.
fn float(_entity: EntityRef, _host: &dyn ServerHost, v: &mut [f64; 3], brain: &mut Brain) {
    if unit(&mut brain.rng) < 0.8 {
        v[1] += 0.04;
    }
}

/// `getDirection`: the horizontal way it faces, as a step of x and z.
fn facing(entity: EntityRef, host: &dyn ServerHost) -> (i32, i32) {
    let yaw = entity.rotation(host).map(|r| r[0]).unwrap_or(0.0);
    let i = ((yaw / 90.0 + 0.5).floor() as i32).rem_euclid(4);
    match i {
        0 => (0, 1),
        1 => (-1, 0),
        2 => (0, -1),
        _ => (1, 0),
    }
}

/// The navigation: straight for its destination (`canMoveDirectly` through sand), the move
/// control's wanted place kept there; done there (`followThePath`'s reach), or when it moved
/// less than 1.5 blocks in 100 ticks.
fn navigate(host: &dyn ServerHost, entity: EntityRef, brain: &mut Brain, pos: [f64; 3], v: [f64; 3]) {
    let Some(dest) = brain.nav else {
        brain.nav_ticks = 0;
        return;
    };
    // `getGoal(x, y, z)`: the node at (x - 0.4, y + 0.5, z - 0.4), its bottom centre.
    let node = [(dest[0] - 0.4).floor() + 0.5, (dest[1] + 0.5).floor(), (dest[2] - 0.4).floor() + 0.5];
    brain.wanted = Some(node);
    let w = entity.dimensions(host).map(|d| d[0]).unwrap_or(0.8);
    let mut reach = if w > 0.75 { w / 2.0 } else { 0.75 - w / 2.0 };
    if v[0].abs() > 0.2 || v[2].abs() > 0.2 {
        reach *= (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() * 6.0;
    }
    let mob_y = pos[1] + 0.5;
    if (pos[0] - node[0]).abs() < reach && (pos[2] - node[2]).abs() < reach && (mob_y - node[1]).abs() < reach * 2.0 {
        brain.nav = None;
        brain.nav_ticks = 0;
        return;
    }
    if brain.nav_ticks == 0 {
        brain.nav_check = pos;
    }
    brain.nav_ticks += 1;
    if brain.nav_ticks % 100 == 0 {
        if dist2(pos, brain.nav_check) < 2.25 {
            brain.nav = None;
            brain.nav_ticks = 0;
            return;
        }
        brain.nav_check = pos;
    }
}

/// The move control. Unridden, always `SandMoveHelper` (`switchNavigator`: in sand, or with no
/// rider): a push of 0.05 a tick at the wanted place, turned along its motion. Ridden, vanilla's
/// `MoveControl`: turned at most 90 degrees a tick towards it and walked there.
fn steer(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, brain: &mut Brain, pos: [f64; 3], v: &mut [f64; 3], ridden: bool) {
    let Some(w) = brain.wanted else { return };
    let d = [w[0] - pos[0], w[1] - pos[1], w[2] - pos[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let [yaw, _] = entity.rotation(&*host).unwrap_or([0.0, 0.0]);
    if !ridden {
        if len < 2.500_000_3e-7 {
            return;
        }
        for i in 0..3 {
            v[i] += d[i] * 0.05 / len;
        }
        let to = (-(v[0].atan2(v[2]))).to_degrees() as f32;
        let _ = entity.set_rotation(host, to, brain.pitch);
        return;
    }
    let Some(speed) = brain.walk_speed else { return };
    if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < 2.500_000_3e-7 {
        return;
    }
    let to = (d[2].atan2(d[0]).to_degrees() - 90.0) as f32;
    let yaw = rotlerp(yaw, to, 90.0);
    let _ = entity.set_rotation(host, yaw, brain.pitch);
    let attr = living.attribute_value(&*host, "minecraft:movement_speed").unwrap_or(0.15);
    // `moveRelative`: on the ground its speed (friction 0.6 makes `0.216 / f^3` one), else
    // the ridden flying speed, a tenth of it.
    let accel = if brain.on_ground { attr * speed } else { attr * speed * 0.1 };
    let r = (yaw as f64).to_radians();
    v[0] += -r.sin() * accel;
    v[2] += r.cos() * accel;
}

// ---- the collision -----------------------------------------------------------------------------

const EPS: f64 = 1.0e-7;

/// The boxes that stop a worm in `area`: every block's collision boxes but sand's
/// (`ICustomCollisions.canPassThrough`).
fn solid_boxes(host: &dyn ServerHost, level: LevelRef, area: [f64; 6]) -> Vec<[f64; 6]> {
    let Some(boxes) = level.collision_boxes(host, area) else { return Vec::new() };
    let mut sand: HashMap<[i32; 3], bool> = HashMap::new();
    boxes
        .into_iter()
        .filter(|b| {
            let c = [((b[0] + b[3]) * 0.5).floor() as i32, ((b[1] + b[4]) * 0.5).floor() as i32, ((b[2] + b[5]) * 0.5).floor() as i32];
            !*sand.entry(c).or_insert_with(|| is_sand(host, level, c))
        })
        .collect()
}

/// `Shapes.collide` along one axis (0 x, 1 y, 2 z).
fn collide_axis(axis: usize, b: [f64; 6], shapes: &[[f64; 6]], mut d: f64) -> f64 {
    if d.abs() < EPS {
        return 0.0;
    }
    let (o1, o2) = match axis {
        0 => (1, 2),
        1 => (0, 2),
        _ => (0, 1),
    };
    for s in shapes {
        if s[o1 + 3] <= b[o1] + EPS || s[o1] >= b[o1 + 3] - EPS || s[o2 + 3] <= b[o2] + EPS || s[o2] >= b[o2 + 3] - EPS {
            continue;
        }
        if d > 0.0 && s[axis] >= b[axis + 3] - EPS {
            d = d.min(s[axis] - b[axis + 3]);
        } else if d < 0.0 && s[axis + 3] <= b[axis] + EPS {
            d = d.max(s[axis + 3] - b[axis]);
        }
    }
    d
}

fn shift(b: [f64; 6], m: [f64; 3]) -> [f64; 6] {
    [b[0] + m[0], b[1] + m[1], b[2] + m[2], b[3] + m[0], b[4] + m[1], b[5] + m[2]]
}

/// `Entity.collideWithShapes`: y first, then the shorter of x and z after the longer.
fn collide_box(m: [f64; 3], mut b: [f64; 6], shapes: &[[f64; 6]]) -> [f64; 3] {
    let (mut x, mut y, mut z) = (m[0], m[1], m[2]);
    if y != 0.0 {
        y = collide_axis(1, b, shapes, y);
        if y != 0.0 {
            b = shift(b, [0.0, y, 0.0]);
        }
    }
    let z_first = x.abs() < z.abs();
    if z_first && z != 0.0 {
        z = collide_axis(2, b, shapes, z);
        if z != 0.0 {
            b = shift(b, [0.0, 0.0, z]);
        }
    }
    if x != 0.0 {
        x = collide_axis(0, b, shapes, x);
        if !z_first && x != 0.0 {
            b = shift(b, [x, 0.0, 0.0]);
        }
    }
    if !z_first && z != 0.0 {
        z = collide_axis(2, b, shapes, z);
    }
    [x, y, z]
}

/// `Entity.collide` with its step of 1: how far `v` takes a worm of size `s` at `pos` before
/// something other than sand stops it; whether it then stands on something and whether it was
/// stopped sideways.
fn collide(host: &dyn ServerHost, level: LevelRef, pos: [f64; 3], s: f64, v: [f64; 3], on_ground: bool) -> ([f64; 3], bool, bool) {
    let half = BASE_SIZE * s / 2.0;
    let b = [pos[0] - half, pos[1], pos[2] - half, pos[0] + half, pos[1] + BASE_SIZE * s, pos[2] + half];
    let area = [
        b[0] + v[0].min(0.0) - EPS,
        b[1] + v[1].min(0.0) - EPS,
        b[2] + v[2].min(0.0) - EPS,
        b[3] + v[0].max(0.0) + EPS,
        b[4] + v[1].max(0.0) + STEP + EPS,
        b[5] + v[2].max(0.0) + EPS,
    ];
    let shapes = solid_boxes(host, level, area);
    let horiz = |m: [f64; 3]| m[0] * m[0] + m[2] * m[2];
    let mut out = if v == [0.0; 3] { v } else { collide_box(v, b, &shapes) };
    let (cx, cy, cz) = (v[0] != out[0], v[1] != out[1], v[2] != out[2]);
    if (on_ground || cy && v[1] < 0.0) && (cx || cz) {
        let mut stepped = collide_box([v[0], STEP, v[2]], b, &shapes);
        let up = collide_box([0.0, STEP, 0.0], [b[0] + v[0].min(0.0), b[1], b[2] + v[2].min(0.0), b[3] + v[0].max(0.0), b[4], b[5] + v[2].max(0.0)], &shapes);
        if up[1] < STEP {
            let over = collide_box([v[0], 0.0, v[2]], shift(b, up), &shapes);
            let over = [over[0] + up[0], over[1] + up[1], over[2] + up[2]];
            if horiz(over) > horiz(stepped) {
                stepped = over;
            }
        }
        if horiz(stepped) > horiz(out) {
            let down = collide_box([0.0, -stepped[1] + v[1], 0.0], shift(b, stepped), &shapes);
            out = [stepped[0] + down[0], stepped[1] + down[1], stepped[2] + down[2]];
        }
    }
    let landed = v[1] < 0.0 && out[1] > v[1] + EPS || (v[1] < 0.0 && out[1] != v[1]);
    let sideways = (v[0] - out[0]).abs() > EPS || (v[2] - out[2]).abs() > EPS;
    (out, landed, sideways)
}

// ---- the blasts --------------------------------------------------------------------------------

/// `BlockLaunchExplosion` of `power` at `at`: `Explosion.explode` hurts and pushes what is about
/// (no sound reaches anyone, and only a puff shows), then each block its rays reach is gone,
/// dropping nothing (Ice and Fire builds falling blocks for them that it never adds).
fn launch_blast(host: &mut dyn ServerHost, level: LevelRef, worm: EntityRef, at: [f64; 3], power: f32, brain: &mut Brain) {
    let settings = ExplosionSettings {
        calculator: Some(ExplosionCalculator { explodes_blocks: false, damages_entities: true, knockback_multiplier: None, immune_blocks: None }),
        small_particle: Some("minecraft:poof".into()),
        large_particle: Some("minecraft:poof".into()),
        block_particles: Some(Vec::new()),
        sound: Some("minecraft:intentionally_empty".into()),
        ..Default::default()
    };
    let _ = level.explode(host, Some(worm), at, power, false, ExplosionInteraction::None, settings);
    let mut resist: HashMap<[i32; 3], Option<f32>> = HashMap::new();
    let mut hit: HashSet<[i32; 3]> = HashSet::new();
    for j in 0..16 {
        for k in 0..16 {
            for l in 0..16 {
                if !(j == 0 || j == 15 || k == 0 || k == 15 || l == 0 || l == 15) {
                    continue;
                }
                let mut d = [j as f32 / 15.0 * 2.0 - 1.0, k as f32 / 15.0 * 2.0 - 1.0, l as f32 / 15.0 * 2.0 - 1.0].map(|c| c as f64);
                let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                d = d.map(|c| c / len);
                let mut f = power * (0.7 + unit(&mut brain.rng) as f32 * 0.6);
                let mut p = at;
                while f > 0.0 {
                    let cell = block_pos(p);
                    if !(-64..320).contains(&cell[1]) {
                        break;
                    }
                    let r = *resist.entry(cell).or_insert_with(|| {
                        match level.explosion_resistance(host, cell, Some(worm), at, power, false, ExplosionInteraction::Mob) {
                            Some(ExplosionResistance::Resists(r)) => Some(r),
                            _ => None,
                        }
                    });
                    if let Some(r) = r {
                        f -= (r + 0.3) * 0.3;
                    }
                    if f > 0.0 {
                        hit.insert(cell);
                    }
                    p = [p[0] + d[0] * 0.3, p[1] + d[1] * 0.3, p[2] + d[2] * 0.3];
                    f -= 0.225_000_01;
                }
            }
        }
    }
    let Some(air) = host.block_state_id("minecraft:air") else { return };
    let mut cells: Vec<[i32; 3]> = hit.into_iter().collect();
    cells.sort_unstable();
    for i in (1..cells.len()).rev() {
        let jdx = int(&mut brain.rng, i as i64 + 1) as usize;
        cells.swap(i, jdx);
    }
    for cell in cells {
        if !is_air(&*host, level, cell) {
            let _ = level.set_block(host, cell, air, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
        }
    }
}

/// `willExplode`: 2.5 times its size, its TNT's thrower the blast's source the first time; it
/// goes on exploding each tick after that (Ice and Fire never clears the flag).
fn explode(host: &mut dyn ServerHost, level: LevelRef, worm: EntityRef, data: &mut CreatureData, pos: [f64; 3], s: f64) {
    let thrower = (data.commander != 0).then(|| host.player(data.commander)).flatten().map(|p| p.entity());
    data.commander = 0;
    let _ = worm;
    let _ = level.explode(host, thrower, pos, (2.5 * s) as f32, false, ExplosionInteraction::Mob, ExplosionSettings::default());
}

// ---- the targets -------------------------------------------------------------------------------

/// Its target selector, every other tick: the running goal of its own goes on or stops, then
/// one may start, by priority (who hurt it and TNT at 4, the nearest at 5).
#[allow(clippy::too_many_arguments)]
fn targets(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    mob: MobRef,
    level: LevelRef,
    data: &mut CreatureData,
    brain: &mut Brain,
    pos: [f64; 3],
    s: f64,
    now: i64,
) {
    let _ = s;
    let current = mob.target(&*host);
    if let Some(g) = brain.target_goal {
        let keep = match g {
            TargetGoal::Items => item_goes_on(host, entity, level, data, brain, pos, now),
            TargetGoal::HurtBy | TargetGoal::Nearest => {
                let ok = match current {
                    Some(t) => can_attack(host, entity, living, t) && t.entity().position(&*host).is_some_and(|tp| dist2(pos, tp) <= SEARCH * SEARCH),
                    None => false,
                };
                if ok && g == TargetGoal::HurtBy
                    && let Some(t) = current
                {
                    if living.has_line_of_sight(&*host, t.entity()).unwrap_or(false) {
                        brain.target_unseen = 0;
                        true
                    } else {
                        brain.target_unseen += 1;
                        brain.target_unseen <= 150
                    }
                } else {
                    ok
                }
            }
        };
        if !keep {
            if g != TargetGoal::Items {
                let _ = mob.set_target(host, None);
            }
            brain.target_goal = None;
            brain.item = None;
        }
    }
    let hurt = HURT.lock().unwrap_or_else(|p| p.into_inner()).remove(&entity.id());
    if brain.target_goal.is_none_or(|g| g == TargetGoal::Nearest)
        && let Some(a) = hurt.and_then(|a| host.entity(a)).and_then(|a| host.living(a))
        && can_attack(host, entity, living, a)
    {
        let _ = mob.set_target(host, Some(a));
        brain.target_goal = Some(TargetGoal::HurtBy);
        brain.target_unseen = 0;
        return;
    }
    if brain.target_goal.is_none_or(|g| g == TargetGoal::Nearest) && int(&mut brain.rng, 10) == 0 {
        if let Some(item) = nearest_tnt(&*host, level, entity, pos) {
            if brain.target_goal == Some(TargetGoal::Nearest) {
                let _ = mob.set_target(host, None);
            }
            brain.item = Some(item);
            brain.target_goal = Some(TargetGoal::Items);
            if let Some(ip) = host.entity(item).and_then(|e| e.position(&*host)) {
                brain.nav = Some(ip);
            }
            return;
        }
    }
    if brain.target_goal.is_none() && int(&mut brain.rng, 10) == 0 {
        if let Some(t) = nearest_prey(host, entity, living, level, data, pos) {
            let _ = mob.set_target(host, Some(t));
            brain.target_goal = Some(TargetGoal::Nearest);
        }
    }
}

/// `TargetingConditions` for combat: alive, not itself, not a player in creative or spectator
/// mode or in peace, not its owner (a tamed worm's allies are its owner and the owner's pets).
fn can_attack(host: &mut dyn ServerHost, me: EntityRef, living: LivingRef, t: LivingRef) -> bool {
    let te = t.entity();
    if te.id() == me.id() || t.health(&*host).is_none_or(|h| h <= 0.0) {
        return false;
    }
    if is_player(&*host, te) {
        let uuid = te.uuid(host);
        if let Some(p) = uuid.and_then(|u| host.player(u))
            && (p.is_creative(&*host).unwrap_or(false) || p.is_spectator(&*host).unwrap_or(false))
        {
            return false;
        }
        if me.level(&*host).and_then(|l| l.difficulty(&*host)) == Some("peaceful") {
            return false;
        }
        if living.owner(&*host).is_some() && living.owner(&*host) == uuid {
            return false;
        }
    }
    if let Some(owner) = living.owner(&*host)
        && t.owner(&*host) == Some(owner)
    {
        return false;
    }
    true
}

/// `DeathWormAITarget`: the nearest living thing within 64 across and 6 up or down that is not
/// in water and not its owner; taken only when it is a player (by a wild worm) or a monster
/// (from age 4), never another death worm.
fn nearest_prey(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, level: LevelRef, data: &CreatureData, pos: [f64; 3]) -> Option<LivingRef> {
    let bb = entity.bounding_box(&*host).unwrap_or([pos, pos]);
    let min = [bb[0][0] - SEARCH, bb[0][1] - 6.0, bb[0][2] - SEARCH];
    let max = [bb[1][0] + SEARCH, bb[1][1] + 6.0, bb[1][2] + SEARCH];
    let eye = entity.eye_position(&*host).unwrap_or(pos);
    let mut best: Option<(f64, LivingRef)> = None;
    // The distance first: the tests behind it cost several calls each, and only one nearer than
    // the best so far could be taken (the same pick as testing everything in the box).
    for e in level.entities_in(&*host, min, max).unwrap_or_default() {
        let Some(p) = e.position(&*host) else { continue };
        let d = dist2(eye, p);
        if d > SEARCH * SEARCH || best.as_ref().is_some_and(|(bd, _)| d >= *bd) {
            continue;
        }
        let Some(l) = host.living(e) else { continue };
        if !can_attack(host, entity, living, l) || e.is_in_water(&*host).unwrap_or(false) {
            continue;
        }
        best = Some((d, l));
    }
    let (_, t) = best?;
    let te = t.entity();
    let kind = te.kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
    if kind == TYPE {
        return None;
    }
    let tame = living.owner(&*host).is_some();
    if is_player(&*host, te) {
        return (!tame).then_some(t);
    }
    // `target instanceof Monster && getWormAge() > 2`, and every monster is a `PathfinderMob`:
    // older than 3.
    (MONSTERS.contains(&kind.as_str()) && data.count > 3).then_some(t)
}

/// `DeathwormAITargetItems`: the nearest TNT lying on sand within 64 across and 4 up or down.
fn nearest_tnt(host: &dyn ServerHost, level: LevelRef, entity: EntityRef, pos: [f64; 3]) -> Option<u32> {
    let bb = entity.bounding_box(host).unwrap_or([pos, pos]);
    let min = [bb[0][0] - SEARCH, bb[0][1] - 4.0, bb[0][2] - SEARCH];
    let max = [bb[1][0] + SEARCH, bb[1][1] + 4.0, bb[1][2] + SEARCH];
    let mut best: Option<(f64, u32)> = None;
    for e in level.entities_in(host, min, max).unwrap_or_default() {
        // An item entity's handle, without reading every entity's kind as a string.
        let Some(stack) = host.item_entity(e).and_then(|ie| ie.stack(host)) else { continue };
        if stack.item().id(host) != "minecraft:tnt" {
            continue;
        }
        let Some(p) = e.position(host) else { continue };
        let at = block_pos(p);
        let below = [at[0], at[1] - 1, at[2]];
        if !is_sand(host, level, below) {
            continue;
        }
        let d = dist2(pos, p);
        if best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, e.id()));
        }
    }
    best.map(|(_, id)| id)
}

/// The TNT goal's tick: within a block it eats one of the stack (and explodes 60 ticks on, its
/// thrower the cause); else it heads there. False when the goal is over.
fn item_goes_on(host: &mut dyn ServerHost, worm: EntityRef, level: LevelRef, data: &mut CreatureData, brain: &mut Brain, pos: [f64; 3], now: i64) -> bool {
    let Some(item) = brain.item.and_then(|i| host.entity(i)) else { return false };
    let Some(ip) = item.position(&*host) else { return false };
    if dist2(pos, ip) > SEARCH * SEARCH {
        return false;
    }
    if dist2(pos, ip) < 1.0 {
        // `ItemEntity.getOwner`: the one who threw it, a player.
        let ie = host.item_entity(item);
        let thrower = ie.and_then(|ie| ie.owner(&*host)).filter(|o| is_player(&*host, *o)).and_then(|o| o.uuid(host));
        match ie.and_then(|ie| ie.stack(&*host)).and_then(|s| s.shrink(1)) {
            Some(rest) => {
                if let Some(ie) = ie {
                    let _ = ie.set_stack(host, rest);
                }
            }
            None => {
                let _ = item.discard(host);
            }
        }
        let _ = level.play_sound(host, "minecraft:entity.generic.eat", pos, SoundSource::Hostile, 1.0, 1.0);
        start_anim(data, brain, now);
        data.until = now + 60;
        data.commander = thrower.filter(|u| host.player(*u).is_some()).unwrap_or(0);
        let _ = worm;
        return false;
    }
    if brain.nav.is_none() {
        brain.nav = Some(ip);
    }
    true
}

/// `DragonUtils.riderLookingAtEntity`: the living thing nearest along the rider's look within
/// `reach`, its box grown by 2 and its pick radius, not the worm or the rider.
fn rider_looking_at(host: &mut dyn ServerHost, worm: EntityRef, rider: EntityRef, reach: f64) -> Option<LivingRef> {
    let eye = rider.eye_position(&*host)?;
    let [yaw, pitch] = rider.rotation(&*host)?;
    let (look, _) = ride::look(yaw, pitch);
    let end = [eye[0] + look[0] * reach, eye[1] + look[1] * reach, eye[2] + look[2] * reach];
    let level = rider.level(&*host)?;
    let min = [eye[0].min(end[0]) - 3.0, eye[1].min(end[1]) - 3.0, eye[2].min(end[2]) - 3.0];
    let max = [eye[0].max(end[0]) + 3.0, eye[1].max(end[1]) + 3.0, eye[2].max(end[2]) + 3.0];
    let mut best: Option<(f64, LivingRef)> = None;
    for e in level.entities_in(&*host, min, max).unwrap_or_default() {
        if e.id() == worm.id() || e.id() == rider.id() {
            continue;
        }
        let Some(l) = host.living(e) else { continue };
        if l.health(&*host).is_none_or(|h| h <= 0.0) {
            continue;
        }
        let Some(bb) = e.bounding_box(&*host) else { continue };
        let g = 2.0;
        let b = [bb[0][0] - g, bb[0][1] - g, bb[0][2] - g, bb[1][0] + g, bb[1][1] + g, bb[1][2] + g];
        let inside = (0..3).all(|i| eye[i] >= b[i] && eye[i] <= b[i + 3]);
        let d = if inside { Some(0.0) } else { clip_box(b, eye, end) };
        if let Some(d) = d
            && best.as_ref().is_none_or(|(bd, _)| d < *bd)
        {
            best = Some((d, l));
        }
    }
    best.map(|(_, l)| l)
}

/// Where the segment `from`..`to` first meets box `b`, as a distance from `from`.
fn clip_box(b: [f64; 6], from: [f64; 3], to: [f64; 3]) -> Option<f64> {
    let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for i in 0..3 {
        if d[i].abs() < 1.0e-12 {
            if from[i] < b[i] || from[i] > b[i + 3] {
                return None;
            }
            continue;
        }
        let (a, c) = ((b[i] - from[i]) / d[i], (b[i + 3] - from[i]) / d[i]);
        let (lo, hi) = if a < c { (a, c) } else { (c, a) };
        t0 = t0.max(lo);
        t1 = t1.min(hi);
        if t0 > t1 {
            return None;
        }
    }
    Some(t0 * (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt())
}

// ---- hands and eggs ----------------------------------------------------------------------------

/// `mobInteract`: with fishing rods in both hands, a player not riding anything mounts a worm
/// older than 4. Every other click is the worm's (the wolf's own clicks are kept away).
pub fn interact(host: &mut dyn ServerHost, id: u32, _stack: Option<&ItemStack>, hand: Hand) -> Option<InteractionResult> {
    let entity = host.entity(id)?;
    let player = host.players().acting_player()?;
    let pe = player.entity();
    let data = CREATURE.get(host, Holder::Entity(id)).ok()?;
    if hand != Hand::Main {
        return Some(InteractionResult::Consume);
    }
    let pl = host.living(pe)?;
    let rod = |h| pl.hand_item(&*host, h).is_some_and(|s| s.item().id(&*host) == "minecraft:fishing_rod");
    let riding = pe.vehicle(&*host).is_some();
    if data.count > 4 && !riding && rod(Hand::Main) && rod(Hand::Off) {
        let _ = pe.start_riding(host, entity, true);
        return Some(InteractionResult::Success);
    }
    Some(InteractionResult::Consume)
}

/// `EntityDeathWormEgg.onHit`: a tamed worm of age 1 hatches where the egg broke,
/// owned by its thrower, at home there; a giant egg's four times the size.
pub fn hatch(host: &mut dyn ServerHost, owner: u128, dimension: &str, at: [f64; 3], giant: bool) {
    let mut nbt = Compound::new();
    let mut tags = vec![Tag::String("iaf_worm_egg".into())];
    if giant {
        tags.push(Tag::String("iaf_worm_giant".into()));
    }
    nbt.insert("Tags".into(), Tag::List(tags));
    if owner != 0 {
        nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(owner).to_vec()));
    }
    let _ = host.summon(dimension, TYPE, at, nbt);
}

/// The egg's crumbs where it broke (`handleEntityEvent(3)`: eight of its item).
pub fn egg_crumbs(host: &mut dyn ServerHost, level: LevelRef, at: [f64; 3], giant: bool) {
    let Some(keys) = PARTICLES.get() else { return };
    let Some(stack) = super::stack(&*host, if giant { EGG_GIANT } else { EGG }, 1) else { return };
    let _ = level.send_particles(host, &ParticleOptions::item_stack(keys[2], stack), None, at, [0.0; 3], 0.04, 8);
}

// ---- the client --------------------------------------------------------------------------------

/// What the client keeps of each worm: `jumpProgress` and Citadel's `ChainBuffer` of its body's
/// turning, and its animation.
#[derive(Default)]
struct Look {
    jump: f32,
    prev_jump: f32,
    var: f32,
    prev_var: f32,
    timer: i32,
    last_body: Option<f32>,
    anim: u8,
}

static LOOKS: LazyLock<Mutex<HashMap<u32, Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Each client tick: each worm's jump towards 5 while it jumps (`jumpProgress`), and the swing
/// its body builds as it turns (`calculateChainSwingBuffer(90, 20, 5)`).
pub fn client_tick(host: &mut dyn mod_api::ClientHost) {
    let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
    looks.retain(|id, _| super::seen(*id).is_some());
    for (id, look) in looks.iter_mut() {
        let data = super::seen(*id).unwrap_or_default();
        look.prev_jump = look.jump;
        if data.has(flag::HOVERING) && look.jump < 5.0 {
            look.jump += 1.0;
        } else if !data.has(flag::HOVERING) && look.jump > 0.0 {
            look.jump -= 1.0;
        }
        let Some(e) = host.entity(*id) else { continue };
        // Horizon's client keeps no body yaw for this mob (None): the yaw it turns by stands in
        // for `yBodyRot`, which follows it while the worm moves.
        let body = e.body_yaw(&*host).or_else(|| e.rotation(&*host).map(|[y, _]| y)).unwrap_or(0.0);
        look.prev_var = look.var;
        // Ice and Fire's `ChainBuffer` counts only a turn of under 0.1 of a degree a tick
        // (`calculateChainSwingBuffer`), so the body hardly ever bends out of a turn.
        if let Some(last) = look.last_body
            && last != body
            && (last - body).abs() < 0.1
            && look.var.abs() < 90.0
        {
            look.var += last - body;
        }
        look.last_body = Some(body);
        let dec = 5.0;
        if look.var > 0.7 * dec {
            if look.timer > 20 {
                look.var -= dec;
                if look.var.abs() < dec {
                    look.var = 0.0;
                    look.timer = 0;
                }
            } else {
                look.timer += 1;
            }
        } else if look.var < -0.7 * dec {
            if look.timer > 20 {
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

/// `ModelDeathWorm.setupAnim`.
#[allow(clippy::too_many_arguments)]
fn pose(walk: f32, amount: f32, age: f32, pitch: f32, jump: f32, swing: f32, jumping: bool, bite: Option<f32>) -> Vec<tabula::Pose> {
    use model::*;
    let mut a = Anim::new(&POSE);
    if let Some(t) = bite {
        a.keyframes(&tables::BITE, t);
    }
    let (speed_idle, degree_idle) = (0.1, 0.5);
    let (speed_walk, degree_walk) = (0.2, 0.15);
    let worm = [BODY, BODY2, BODY3, BODY4, BODY5, BODY6, BODY7, BODY8, BODY9, TAIL1, TAIL2, TAIL3, TAIL4];
    a.walk(TOOTHT, speed_idle, degree_idle * 0.15, true, 0.1, 0.0, age, 1.0);
    a.walk(TOOTHB, speed_idle, degree_idle * 0.15, false, 0.1, 0.0, age, 1.0);
    a.swing(TOOTHL, speed_idle, degree_idle * 0.15, true, 0.1, 0.0, age, 1.0);
    a.swing(TOOTHL_1, speed_idle, degree_idle * 0.15, false, 0.1, 0.0, age, 1.0);
    a.walk(TOPJAW, speed_idle * 0.5, degree_idle * 0.15, true, -0.1, 0.0, age, 1.0);
    a.walk(BOTTOMJAW, speed_idle * 0.5, degree_idle * 0.15, false, -0.1, 0.0, age, 1.0);
    a.chain_swing(&worm, speed_walk, degree_walk * 0.1, -3.0, age, 1.0);
    a.chain_swing(&worm, speed_walk, degree_walk, -3.0, walk, amount);
    a.chain_flap(&worm, speed_walk, degree_walk * 0.75, -3.0, walk, amount);
    a.progress_rotations(&tables::JUMP, jump);
    // `applyChainSwingBuffer`: the turn's swing shared out along the body.
    let each = swing.to_radians() / worm.len() as f32;
    for p in worm {
        a.pose[p][4] += each;
    }
    if jumping {
        a.pose[BODY][3] += pitch.to_radians();
    }
    a.pose
}

/// `RenderDeathWorm`: its colour's skin at its size, lit by the light above the sand it is in.
pub struct WormRenderer {
    model: Mutex<ModelPart>,
}

impl WormRenderer {
    pub fn new() -> Self {
        WormRenderer { model: Mutex::new(tabula::build(&model::PARTS, &model::POSE, model::TEX[0], model::TEX[1])) }
    }
}

impl Default for WormRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl EntityRenderer for WormRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(living) = entity.living else { return Ok(()) };
        let data = super::seen(entity.id).unwrap_or_default();
        let game_time = draw.game_time();
        let (jump, swing, bite) = {
            let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
            // First seen in a jump, it is already in its jumping pose.
            let look = looks.entry(entity.id).or_insert_with(|| {
                let jump = if data.has(flag::HOVERING) { 5.0 } else { 0.0 };
                Look { jump, prev_jump: jump, ..Default::default() }
            });
            if data.anim != look.anim {
                look.anim = data.anim;
            }
            let t = crate::creature::elapsed(game_time, data.anim_at, entity.partial);
            let bite = (data.anim & 15 == BITE && t >= 0.0 && t < BITE_TICKS as f32).then_some(t);
            let jump = look.prev_jump + (look.jump - look.prev_jump) * entity.partial;
            let swing = look.prev_var + (look.var - look.prev_var) * entity.partial;
            (jump, swing, bite)
        };
        let s = size_of(&data) as f32;
        let pose = pose(living.walk_animation_pos, living.walk_animation_speed, entity.age, living.x_rot, jump, swing, data.has(flag::HOVERING), bite);
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        let light = draw.light();
        let packed = data.crack as u32;
        let (sky, block) = (packed >> 4, packed & 15);
        draw.set_light((sky << 4) | (block << 12));
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if living.death_time > 0.0 {
            let f = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.scale([s, s, s]);
        draw.translate([0.0, -1.501, 0.0]);
        let skin = match data.variant {
            2 => "iceandfire:entity/deathworm/deathworm_white",
            1 => "iceandfire:entity/deathworm/deathworm_red",
            _ => "iceandfire:entity/deathworm/deathworm_yellow",
        };
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "death worm model lock poisoned".to_string())?;
            tabula::apply(&mut model, &pose);
            draw.model_part(&model, skin, tint)
        };
        draw.pop();
        draw.set_light(light);
        if !drawn {
            return Err(format!("death worm texture {skin} is missing"));
        }
        Ok(())
    }
}
