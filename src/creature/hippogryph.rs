//! Hippogryphs (`EntityHippogryph`, `EnumHippogryphTypes`, `ModelHippogryph`, `RenderHippogryph`
//! with its saddle layer, `EntityHippogryphEgg`): half eagle, half horse, of ten kinds (seven by
//! the lands they live in), hunting smaller animals and now and then a player, taking off to
//! circle and land again. Rabbit's feet thrown to a wild one tame it; its owner saddles and rides
//! it through the air, orders it with a stick, breeds it with rabbit stew for an egg, and throws
//! the egg to hatch a tame foal.
//!
//! It copies the wolf (a tameable creature that sits on command); its goals are Ice and Fire's
//! but for the wolf's sitting and its owner's defence. Flying and being ridden it is steered
//! here, its template's AI paused, as the dragons are (`dragon::server`).
//!
//! Its saddle, chest, armour and chest slots are `hippogryph_menu`'s: the owner opens them while
//! sneaking with an empty hand, and what it wears follows them.
use super::{flag, stack, CreatureData, CREATURE};
use crate::anim::{self, Anim};
use crate::models::{hippogryph as model, hippogryph_anim as tables};
use crate::ride::{chance, input, keys, look, next, unit};
use crate::tabula;
use mod_api::{
    BlockEntityDrawContext, Compound, EntityRef, EntityRenderState, EntityRenderer, GoalSpec, Hand, Holder, HostSide,
    InteractionResult, ItemPart, ItemStack, LivingRef, MobRef, ModelPart, ParticleKey, ServerHost, SoundSource, Tag,
    Text, UseItemEvent,
};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, OnceLock};

pub const TYPE: &str = "iceandfire:hippogryph";
/// `EnumHippogryphTypes`, by ordinal: the seven of the wild, then three Ice and Fire gives only
/// its developers (and the dodo, to a glistering melon slice).
pub const VARIANTS: [&str; 10] = ["black", "brown", "gray", "chestnut", "creamy", "dark_brown", "white", "raptor", "alex", "dodo"];
const BLACK: u8 = 0;
const BROWN: u8 = 1;
const CREAMY: u8 = 4;
const DARK_BROWN: u8 = 5;
const WHITE: u8 = 6;
const DODO: u8 = 9;
static TAME: super::FoodTag = super::FoodTag::new("iceandfire:tame_hippogryph");
static BREED: super::FoodTag = super::FoodTag::new("iceandfire:breed_hippogryph");
static TEMPT: super::FoodTag = super::FoodTag::new("iceandfire:tempt_hippogryph");
/// `MAX_HEALTH`.
pub const MAX_HEALTH: f32 = 40.0;
/// Its `minecraft:scale`. The client picks (aims at) a content mob by its template's box times
/// its scale and never asks `entity_size`: 2.3 makes the wolf's 0.6 x 0.85 a box of 1.4 x 2.0
/// around the hippogryph's 1.7 x 1.6. The server's box is the hook's, and the renderer draws
/// at Ice and Fire's size whatever the scale; the seat (`passenger_attachments`) is divided by
/// it, as the client scales it back up.
pub const PICK_SCALE: f64 = 2.3;
const EGG: &str = "iceandfire:hippogryph_egg";

/// What it wears, in [`CreatureData::gear`]: the saddle, the chest, and its armour (0 none, 1
/// iron, 2 gold, 3 diamond) in bits 2 and 3.
pub mod gear {
    pub const SADDLE: u8 = 1;
    pub const CHEST: u8 = 2;
    pub fn armor(gear: u8) -> u8 {
        (gear >> 2) & 3
    }
    pub fn with_armor(gear: u8, armor: u8) -> u8 {
        (gear & !12) | ((armor & 3) << 2)
    }
}
pub const ARMOR_ITEMS: [&str; 3] = ["iceandfire:iron_hippogryph_armor", "iceandfire:gold_hippogryph_armor", "iceandfire:diamond_hippogryph_armor"];
const ARMOR_TEXTURES: [&str; 3] = ["armor_iron", "armor_gold", "armor_diamond"];

/// Its animations (`getAnimations`), in [`CreatureData::anim`]'s low bits.
mod anim_id {
    pub const EAT: u8 = 1;
    pub const SPEAK: u8 = 2;
    pub const SCRATCH: u8 = 3;
    pub const BITE: u8 = 4;
}

/// Heart and enchantment particles, resolved at registration.
pub static PARTICLES: OnceLock<[ParticleKey; 2]> = OnceLock::new();

// ---- where it lives ---------------------------------------------------------------------------

/// `BiomeConfig.hippogryphBiomes` (`DefaultBiomes.HILLS`: badlands, mountains, hills).
pub const SPAWN_BIOMES: [&str; 13] = [
    "minecraft:badlands", "minecraft:eroded_badlands", "minecraft:wooded_badlands",
    "minecraft:meadow", "minecraft:grove", "minecraft:snowy_slopes", "minecraft:cherry_grove",
    "minecraft:jagged_peaks", "minecraft:frozen_peaks", "minecraft:stony_peaks",
    "minecraft:windswept_hills", "minecraft:windswept_forest", "minecraft:windswept_gravelly_hills",
];
/// Forge's `is_mountain` (its peaks and slopes).
const MOUNTAIN: [&str; 7] = [
    "minecraft:meadow", "minecraft:grove", "minecraft:snowy_slopes", "minecraft:cherry_grove",
    "minecraft:jagged_peaks", "minecraft:frozen_peaks", "minecraft:stony_peaks",
];
/// Vanilla's `is_hill`.
const HILL: [&str; 3] = ["minecraft:windswept_hills", "minecraft:windswept_forest", "minecraft:windswept_gravelly_hills"];
/// Forge's `is_snowy`.
const SNOWY: [&str; 8] = [
    "minecraft:snowy_plains", "minecraft:ice_spikes", "minecraft:snowy_taiga", "minecraft:snowy_beach",
    "minecraft:grove", "minecraft:snowy_slopes", "minecraft:jagged_peaks", "minecraft:frozen_peaks",
];

/// `EnumHippogryphTypes.getBiomeType`: the kinds whose lands `biome` is, one of them at random;
/// any of the seven where none fits. As in Ice and Fire, the gray kind's lands (windswept
/// forest and hills) give a brown one, and no vanilla land is both a mountain and badlands, so
/// gray and chestnut hippogryphs are only found at random.
fn kinds_of(biome: &str, forest: bool) -> Vec<u8> {
    let mut kinds = Vec::new();
    if biome == "minecraft:badlands" {
        kinds.push(BLACK);
    }
    if MOUNTAIN.contains(&biome) || HILL.contains(&biome) {
        kinds.push(BROWN);
    }
    if biome == "minecraft:windswept_forest" || biome == "minecraft:windswept_hills" {
        kinds.push(BROWN);
    }
    if biome == "minecraft:savanna_plateau" {
        kinds.push(CREAMY);
    }
    if forest && MOUNTAIN.contains(&biome) && SNOWY.contains(&biome) {
        kinds.push(DARK_BROWN);
    }
    // Sparse, snowy mountain peaks and slopes.
    if matches!(biome, "minecraft:jagged_peaks" | "minecraft:frozen_peaks" | "minecraft:snowy_slopes") {
        kinds.push(WHITE);
    }
    kinds
}

/// Animals a hippogryph hunts (`HippogryphAITarget`: any `Animal` no wider than itself, no horse
/// and no hippogryph), with their widths (a grown one is 1.7 wide, a foal half that).
const PREY: [(&str, f32); 21] = [
    ("minecraft:chicken", 0.4), ("minecraft:cow", 0.9), ("minecraft:mooshroom", 0.9), ("minecraft:pig", 0.9),
    ("minecraft:sheep", 0.9), ("minecraft:rabbit", 0.49), ("minecraft:goat", 0.9), ("minecraft:fox", 0.6),
    ("minecraft:turtle", 1.2), ("minecraft:ocelot", 0.6), ("minecraft:cat", 0.6), ("minecraft:wolf", 0.6),
    ("minecraft:parrot", 0.5), ("minecraft:panda", 1.3), ("minecraft:polar_bear", 1.4), ("minecraft:armadillo", 0.7),
    ("minecraft:frog", 0.5), ("minecraft:bee", 0.7), ("minecraft:axolotl", 0.75), ("minecraft:hoglin", 1.3965),
    ("minecraft:strider", 0.9),
];

/// Meat a hurt hippogryph eats from its owner's hand (`isMeat`).
const MEAT: [&str; 11] = [
    "minecraft:beef", "minecraft:cooked_beef", "minecraft:porkchop", "minecraft:cooked_porkchop",
    "minecraft:mutton", "minecraft:cooked_mutton", "minecraft:chicken", "minecraft:cooked_chicken",
    "minecraft:rabbit", "minecraft:cooked_rabbit", "minecraft:rotten_flesh",
];

// ---- the server -------------------------------------------------------------------------------

/// What the server keeps about a hippogryph between ticks, not saved.
#[derive(Default)]
struct Brain {
    started: bool,
    rng: u64,
    ticks: u64,
    /// Ticks in a row with air under it (`airBorneCounter`).
    airborne: u32,
    /// Its velocity while it flies or is ridden: Ice and Fire's travel adds to it each tick and
    /// slows it after the move.
    velocity: [f64; 3],
    ai_paused: bool,
    hover_ticks: i32,
    fly_ticks: i32,
    /// `spacebarTicks`: jump held on the ground lifts it off.
    spacebar: i32,
    /// Where a flight it chose itself is heading, and since when.
    waypoint: Option<[f64; 3]>,
    on_waypoint: i32,
    /// Ticks of love left (`inLove`), ticks spent courting, and ticks until it may breed again.
    love: i32,
    courting: i32,
    breed_cooldown: i32,
    /// The rabbit's foot it is walking to, for how long, and one it gave up on.
    food: Option<u32>,
    food_ticks: i32,
    food_skip: Option<u32>,
    /// Ticks into a strike its rider asked for, 0 for none.
    strike: i32,
    strike_length: i32,
    saved_health: f32,
    /// The rider last tick.
    rider: Option<u32>,
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Each ridden hippogryph's rider, for the hit check (a rider can't hurt their own mount).
static RIDERS: LazyLock<Mutex<HashMap<u32, u32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Hippogryphs that just struck something, for their next tick to play the strike.
static STRUCK: LazyLock<Mutex<Vec<u32>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn take_brain(id: u32) -> Brain {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id).unwrap_or_default()
}

fn put_brain(id: u32, brain: Brain) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
}

/// Forget every hippogryph: a world closed.
pub fn forget_all() {
    EGGS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    RIDERS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    STRUCK.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// Whether `causing` rides hippogryph `id` (`EntityHippogryph.hurt`: its rider can't hurt it).
pub fn ridden_by(id: u32, causing: i32) -> bool {
    causing > 0 && RIDERS.lock().unwrap_or_else(|p| p.into_inner()).get(&id) == Some(&(causing as u32))
}

/// A hippogryph `id` hurt something: it plays a strike.
pub fn struck(id: u32) {
    if BRAINS.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&id) {
        STRUCK.lock().unwrap_or_else(|p| p.into_inner()).push(id);
    }
}

fn tag_number(tags: &[String], prefix: &str) -> Option<i32> {
    tags.iter().find_map(|t| t.strip_prefix(prefix).and_then(|n| n.parse().ok()))
}

/// `merge_nbt` on a wolf-template mob re-runs the wolf's taming side effects, which set its
/// maximum health to the wolf's 8 or 40 and may heal it: merge, then put its health back.
fn merge(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, nbt: Compound) {
    let health = living.health(&*host);
    let _ = entity.merge_nbt(host, nbt);
    let _ = living.set_attribute_base(host, "minecraft:max_health", MAX_HEALTH as f64);
    if let Some(h) = health {
        let _ = living.set_health(host, h.min(MAX_HEALTH));
    }
}

/// Sets the animation `id` going, so clients play it.
fn start_anim(data: &mut CreatureData, id: u8) {
    data.anim = (data.anim.wrapping_add(16) & 0xF0) | id;
}

fn particles(host: &mut dyn ServerHost, entity: EntityRef, which: usize, count: i32) {
    let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) else { return };
    if let Some(keys) = PARTICLES.get() {
        let options = mod_api::ParticleOptions::simple(keys[which]);
        let _ = level.send_particles(host, &options, None, [at[0], at[1] + 1.0, at[2]], [0.8, 0.6, 0.8], 0.0, count);
    }
}

fn sound(host: &mut dyn ServerHost, entity: EntityRef, sound: &str, volume: f32, pitch: f32) {
    if let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) {
        let _ = level.play_sound(host, sound, at, SoundSource::Neutral, volume, pitch);
    }
}

/// A hippogryph joined its level. The first time it gets its kind by its biome (or the tag
/// `iaf_variant_<n>`); each time its goals become Ice and Fire's, keeping the wolf's sitting and
/// its owner's defence, and its health and armour come back.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(_)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 {
        let tags = entity.tags(&*host).unwrap_or_default();
        let pos = entity.block_position(&*host).unwrap_or([0, 64, 0]);
        let mut rng = (id as u64) << 32 ^ (pos[0] as i64 as u64).wrapping_mul(0x9E37_79B9) ^ pos[2] as i64 as u64 ^ 0x5EED;
        data.variant = match tag_number(&tags, "iaf_variant_") {
            Some(v) => v.clamp(0, 9) as u8,
            None => {
                let mut kinds = Vec::new();
                if let Some(level) = entity.level(&*host)
                    && let Some(biome) = level.biome_at(&*host, pos)
                {
                    let forest = level.biome_in_tag(&*host, &biome, "minecraft:is_forest") == Some(true);
                    kinds = kinds_of(&biome, forest);
                }
                if kinds.is_empty() {
                    (next(&mut rng) % 7) as u8
                } else {
                    kinds[(next(&mut rng) % kinds.len() as u64) as usize]
                }
            }
        };
        data.health = MAX_HEALTH;
        data.ready = 1;
    }
    // Its goals (`registerGoals`), the wolf's sitting and owner's defence kept: the wild
    // hunting is the tick's, which knows whether it is tame.
    let tempt_items = TEMPT.key(host)
        .and_then(|key| host.tags().items(key))
        .unwrap_or_default()
        .into_iter()
        .map(|item| item.id(&*host))
        .collect();
    let goals = vec![
        (1, GoalSpec::Float),
        (3, GoalSpec::MeleeAttack { speed: 1.2, follow_unseen: true }),
        (5, GoalSpec::Tempt { speed: 1.0, items: tempt_items, can_scare: false }),
        (7, GoalSpec::Stroll { speed: 1.0, interval: 120, water_avoiding: Some(0.001), swim: false, flying: false }),
        (8, GoalSpec::LookAtPlayer { range: 6.0, probability: 0.02, only_horizontal: false, mobs: true, only: None }),
        (8, GoalSpec::RandomLookAround),
    ];
    let targets = vec![(3, GoalSpec::HurtByTarget { alert: false })];
    super::goals::on_first_tick(id, super::goals::Plan::keeping(&KEPT_GOALS, goals, &KEPT_TARGETS, targets));
    // The wild wolf's health was cut to 8 as it loaded: its own comes back (not to one saved
    // while dying, which stays dead).
    let alive = living.health(&*host).is_some_and(|h| h > 0.0);
    let _ = living.set_attribute_base(host, "minecraft:max_health", MAX_HEALTH as f64);
    if data.health > 0.0 && alive {
        let _ = living.set_health(host, data.health.min(MAX_HEALTH));
    }
    let _ = living.set_attribute_base(host, "minecraft:scale", PICK_SCALE);
    apply_armor(host, living, data.gear);
    let _ = CREATURE.set(host, Holder::Entity(id), data);
}

/// The wolf's goals a hippogryph keeps, as the game names them: sitting on command
/// (`SitWhenOrderedToGoal`), and defending its owner (`OwnerHurtByTargetGoal`,
/// `OwnerHurtTargetGoal`).
const KEPT_GOALS: [&str; 1] = ["SitWhenOrdered"];
const KEPT_TARGETS: [&str; 2] = ["OwnerHurtBy", "OwnerHurt"];

/// `setArmor`: iron, gold and diamond armour are worth 10, 20 and 30.
pub(super) fn apply_armor(host: &mut dyn ServerHost, living: LivingRef, gear: u8) {
    let value = [0.0, 10.0, 20.0, 30.0][gear::armor(gear) as usize];
    let _ = living.set_attribute_base(host, "minecraft:armor", value);
}

fn pause_ai(host: &mut dyn ServerHost, mob: MobRef, brain: &mut Brain, paused: bool) {
    if brain.ai_paused != paused {
        let _ = mob.set_ai_paused(host, paused);
        brain.ai_paused = paused;
    }
}

fn set_air(host: &mut dyn ServerHost, entity: EntityRef, data: &mut CreatureData, flying: bool, hovering: bool) {
    let was = data.has(flag::FLYING) || data.has(flag::HOVERING);
    data.set(flag::FLYING, flying);
    data.set(flag::HOVERING, hovering);
    if was != (flying || hovering) {
        let _ = entity.set_no_gravity(host, flying || hovering);
    }
}

/// Takes off: it hovers, rising, until it flies (`setHovering(true)`).
fn take_off(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain) {
    set_air(host, entity, data, false, true);
    brain.hover_ticks = 0;
    brain.fly_ticks = 0;
    brain.waypoint = None;
    brain.velocity = entity.velocity(&*host).unwrap_or([0.0; 3]);
    pause_ai(host, mob, brain, true);
}

/// `onHearFlute`: its owner's flute brings it down from the air.
pub fn hear_flute(host: &mut dyn ServerHost, entity: EntityRef, player: u128) {
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    if living.owner(&*host) != Some(player) {
        return;
    }
    let id = entity.id();
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if !data.has(flag::FLYING) && !data.has(flag::HOVERING) {
        return;
    }
    let mut brain = take_brain(id);
    land(host, entity, mob, &mut data, &mut brain);
    put_brain(id, brain);
    let _ = CREATURE.set(host, Holder::Entity(id), data);
}

fn land(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain) {
    set_air(host, entity, data, false, false);
    brain.fly_ticks = 0;
    brain.hover_ticks = 0;
    brain.waypoint = None;
    pause_ai(host, mob, brain, false);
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

/// One server tick of a hippogryph, before its template's.
pub fn tick(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 || living.health(&*host).is_some_and(|h| h <= 0.0) {
        return;
    }
    let before = data.clone();
    let mut brain = take_brain(id);
    brain.ticks += 1;
    // `checkFallDamage` does nothing: it never gathers a fall, so it lands its rider unhurt too
    // (a vehicle's fall is its passengers').
    let _ = entity.reset_fall_distance(host);
    if !brain.started {
        brain.started = true;
        brain.rng = (id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        // A paused AI is saved with the entity, the flight or ride that paused it is not.
        brain.ai_paused = mob.ai_paused(&*host).unwrap_or(false);
        // `NoGravity` was saved, the flight that set it was not: they agree again.
        let air = data.has(flag::FLYING) || data.has(flag::HOVERING);
        let _ = entity.set_no_gravity(host, air);
        brain.velocity = entity.velocity(&*host).unwrap_or([0.0; 3]);
        brain.saved_health = data.health;
    }
    if STRUCK.lock().unwrap_or_else(|p| p.into_inner()).iter().any(|s| *s == id) {
        STRUCK.lock().unwrap_or_else(|p| p.into_inner()).retain(|s| *s != id);
        let id = if chance(&mut brain.rng, 2) { anim_id::BITE } else { anim_id::SCRATCH };
        start_anim(&mut data, id);
    }
    let baby = living.baby(&*host).unwrap_or(false);
    let rider = entity
        .passengers(&*host)
        .unwrap_or_default()
        .into_iter()
        .find(|p| p.kind(&*host).map(|k| k.id(&*host)).as_deref() == Some("minecraft:player"));
    {
        let mut riders = RIDERS.lock().unwrap_or_else(|p| p.into_inner());
        match rider {
            Some(r) => riders.insert(id, r.id()),
            None => riders.remove(&id),
        };
    }
    data.set(flag::RIDDEN, rider.is_some());
    // The wolf sits while ordered to, unless ridden (`aiStep`).
    let ridden_now = rider.map(|r| r.id());
    if ridden_now != brain.rider {
        if data.has(flag::SITTING) {
            let mut nbt = Compound::new();
            nbt.insert("Sitting".into(), Tag::Byte(ridden_now.is_none() as i8));
            merge(host, entity, living, nbt);
        }
        brain.rider = ridden_now;
    }
    // Hurt, its wolf stood up: the order holds (`aiStep` puts it back each tick).
    if data.has(flag::SITTING) && ridden_now.is_none() && brain.ticks % 20 == 0 && !super::template_sits(host, entity) {
        let mut nbt = Compound::new();
        nbt.insert("Sitting".into(), Tag::Byte(1));
        merge(host, entity, living, nbt);
    }
    match rider {
        Some(rider) => ridden(host, entity, living, mob, &mut data, &mut brain, rider, baby),
        None => {
            if brain.strike > 0 {
                brain.strike = 0;
            }
            wild(host, entity, living, mob, &mut data, &mut brain, baby);
        }
    }
    // What it wears, as its slots hold it (`refreshInventory`).
    if brain.ticks % 5 == 1 {
        super::hippogryph_menu::refresh(host, entity, living, &mut data);
    }
    // It heals a point now and then (`random.nextInt(900) == 0`).
    if chance(&mut brain.rng, 900) {
        let _ = living.heal(host, 1.0);
    }
    // Its health, kept for the next load.
    if let Some(h) = living.health(&*host)
        && h > 0.0
        && ((h - brain.saved_health).abs() >= 1.0 || (brain.ticks % 100 == 0 && h != brain.saved_health))
    {
        data.health = h;
        brain.saved_health = h;
    }
    // `airBorneCounter`: ticks with air under it (`isOverAirLogic`, the block below its feet);
    // past 50 its wings beat even when it neither flies nor hovers.
    let over_air = entity.position(&*host).zip(entity.level(&*host)).is_some_and(|(p, level)| {
        let below = [p[0].floor() as i32, (p[1] - 1.0).floor() as i32, p[2].floor() as i32];
        level
            .block_state(&*host, below)
            .and_then(|s| host.block_state_string(s))
            .is_some_and(|b| matches!(b.split('[').next(), Some("minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")))
    });
    brain.airborne = if over_air { brain.airborne.saturating_add(1) } else { 0 };
    data.set(flag::AIRBORNE, brain.airborne > 50);
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
    put_brain(id, brain);
}

/// Ridden (`tickRidden`, `travel`, `tick`): on the ground it walks where its rider steers
/// (`getRiddenInput`: strafe at half, backwards at a quarter) at three quarters of its speed;
/// jump held lifts it off. In the air each tick adds a tenth of the input and two tenths up on
/// jump or down on X, it moves, and keeps nine tenths. X on the ground lands it; V strikes.
#[allow(clippy::too_many_arguments)]
fn ridden(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain, rider: EntityRef, baby: bool) {
    let k = keys(rider.uuid(host).unwrap_or(0));
    let _ = rider.reset_fall_distance(host);
    let [yaw, pitch] = rider.rotation(&*host).unwrap_or([0.0, 0.0]);
    pause_ai(host, mob, brain, true);
    let _ = entity.set_rotation(host, yaw, pitch * 0.5);
    let _ = entity.set_head_yaw(host, yaw);
    let mut forward = if k & input::FORWARD != 0 { 0.98 } else if k & input::BACKWARD != 0 { -0.98 } else { 0.0 };
    if forward <= 0.0 {
        forward *= 0.25;
    }
    let strafe = 0.5 * if k & input::LEFT != 0 { 0.98 } else if k & input::RIGHT != 0 { -0.98 } else { 0.0 };
    let on_ground = entity.on_ground(&*host).unwrap_or(true);
    let flying = data.has(flag::FLYING);
    let hovering = data.has(flag::HOVERING);
    if k & input::JUMP != 0 && !flying && !hovering {
        brain.spacebar += 2;
    }
    if brain.spacebar > 0 {
        brain.spacebar -= 1;
    }
    if brain.spacebar > 10 && !flying && !hovering && !baby {
        take_off(host, entity, mob, data, brain);
    }
    let air = data.has(flag::FLYING) || data.has(flag::HOVERING);
    if air {
        if k & input::DOWN != 0 && on_ground {
            land(host, entity, mob, data, brain);
            pause_ai(host, mob, brain, true);
        } else {
            let vertical = if k & input::JUMP != 0 { 0.2 } else if k & input::DOWN != 0 { -0.2 } else { 0.0 };
            let [dx, dz] = move_relative(0.1, strafe, forward, yaw);
            let v = &mut brain.velocity;
            v[0] += dx;
            v[1] += vertical;
            v[2] += dz;
            let _ = entity.set_velocity(host, *v);
            for c in v.iter_mut() {
                *c *= 0.9;
            }
            // Hovering a while makes it fly; slow over the air it hovers, moving it flies.
            if data.has(flag::HOVERING) {
                brain.hover_ticks += 1;
                if brain.hover_ticks > 40 && !baby {
                    set_air(host, entity, data, true, false);
                }
            }
            let motion = v[0] * v[0] + v[2] * v[2];
            if !on_ground {
                if data.has(flag::FLYING) && motion < 0.01 {
                    set_air(host, entity, data, false, true);
                    brain.hover_ticks = 41;
                } else if data.has(flag::HOVERING) && brain.hover_ticks > 40 && motion > 0.01 {
                    set_air(host, entity, data, true, false);
                }
            }
        }
    }
    if !(data.has(flag::FLYING) || data.has(flag::HOVERING)) {
        // On the ground: vanilla's travel at its ridden speed, gravity the game's.
        let speed = living.attribute_value(&*host, "minecraft:movement_speed").unwrap_or(0.3) * 0.75;
        let friction = 0.6 * 0.91;
        let [dx, dz] = move_relative(speed * 0.216 / (friction * friction * friction), strafe, forward, yaw);
        let v = &mut brain.velocity;
        v[0] += dx;
        v[2] += dz;
        let fall = entity.velocity(&*host).map(|e| e[1]).unwrap_or(0.0);
        let _ = entity.set_velocity(host, [v[0], fall, v[2]]);
        v[0] *= friction;
        v[2] *= friction;
        v[1] = 0.0;
    }
    // V: a bite or a scratch at what its rider looks at, landing ten ticks in.
    if brain.strike > 0 {
        brain.strike += 1;
        if brain.strike == 10 {
            strike(host, entity, living, rider);
        }
        if brain.strike >= brain.strike_length {
            brain.strike = 0;
        }
    } else if k & input::BITE != 0 {
        let bite = chance(&mut brain.rng, 2);
        start_anim(data, if bite { anim_id::BITE } else { anim_id::SCRATCH });
        brain.strike = 1;
        brain.strike_length = if bite { 20 } else { 25 };
    }
}

/// `DragonUtils.riderLookingAtEntity` within 3 blocks of its rider's eyes, hurt for its attack
/// damage; never its owner's own.
fn strike(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, rider: EntityRef) {
    let (Some(level), Some(at), Some([yaw, pitch])) = (entity.level(&*host), entity.position(&*host), rider.rotation(&*host)) else { return };
    // The rider's eyes on its back (`positionRider`: feet at y + 1.05): the server seats a
    // passenger by the attachment unscaled, below where the client shows it.
    let eye = [at[0], at[1] + 1.05 + 1.62, at[2]];
    let (dir, _) = look(yaw, pitch);
    let reach = 3.0;
    let end = [eye[0] + dir[0] * reach, eye[1] + dir[1] * reach, eye[2] + dir[2] * reach];
    let lo = [eye[0].min(end[0]) - 1.5, eye[1].min(end[1]) - 1.5, eye[2].min(end[2]) - 1.5];
    let hi = [eye[0].max(end[0]) + 1.5, eye[1].max(end[1]) + 1.5, eye[2].max(end[2]) + 1.5];
    let owner = living.owner(&*host);
    let mut best: Option<(f64, EntityRef)> = None;
    for target in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if target.id() == entity.id() || target.id() == rider.id() {
            continue;
        }
        let Some(tl) = host.living(target) else { continue };
        if owner.is_some() && (tl.owner(&*host) == owner || target.uuid(host) == owner) {
            continue;
        }
        let Some(tp) = target.position(&*host) else { continue };
        let v = [tp[0] - eye[0], tp[1] + 0.5 - eye[1], tp[2] - eye[2]];
        let along = v[0] * dir[0] + v[1] * dir[1] + v[2] * dir[2];
        if !(0.0..=reach + 1.0).contains(&along) {
            continue;
        }
        let off = [v[0] - dir[0] * along, v[1] - dir[1] * along, v[2] - dir[2] * along];
        if (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt() > 1.2 {
            continue;
        }
        if best.as_ref().is_none_or(|(d, _)| along < *d) {
            best = Some((along, target));
        }
    }
    if let Some((_, target)) = best {
        let damage = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(5.0) as f32;
        let _ = target.hurt(host, "minecraft:mob_attack", damage.floor(), Some(entity), Some(entity));
    }
}

/// Unridden (`aiStep`): it hunts, eats rabbit's feet, courts, keeps to its home, and now and
/// then takes off, hovers up, flies about and lands.
fn wild(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain, baby: bool) {
    let Some(pos) = entity.position(&*host) else { return };
    let on_ground = entity.on_ground(&*host).unwrap_or(true);
    let in_water = entity.is_in_water(&*host).unwrap_or(false);
    let sitting = data.has(flag::SITTING);
    let tame = living.owner(&*host).is_some();
    if brain.breed_cooldown > 0 {
        brain.breed_cooldown -= 1;
    }
    let air = data.has(flag::FLYING) || data.has(flag::HOVERING);
    if air {
        if sitting {
            // Ordered to sit, it comes down (`isOrderedToSit` ends a flight).
            brain.fly_ticks = brain.fly_ticks.max(201);
        }
        fly(host, entity, mob, data, brain, pos, on_ground || in_water);
        return;
    }
    pause_ai(host, mob, brain, false);
    if sitting {
        return;
    }
    // Take off: one tick in 1200 (`FLIGHT_CHANCE_PER_TICK`), or after a target well above it.
    if !baby && (on_ground || in_water) {
        let target_above = mob
            .target(&*host)
            .and_then(|t| t.entity().position(&*host))
            .is_some_and(|t| t[1] - 3.0 > pos[1]);
        if chance(&mut brain.rng, 1200) || (target_above && chance(&mut brain.rng, 15)) {
            take_off(host, entity, mob, data, brain);
            return;
        }
    }
    // Love: two in love near each other court for three seconds, then lay an egg.
    if brain.love > 0 {
        brain.love -= 1;
        if brain.ticks % 10 == 0 {
            particles(host, entity, 0, 1);
        }
        court(host, entity, mob, data, brain, pos);
        return;
    }
    // A wild one goes for rabbit's feet on the ground (`HippogryphAITargetItems`).
    if !tame && seek_food(host, entity, living, mob, data, brain, pos) {
        return;
    }
    // Without AI (`Mob.isNoAi`) no goal runs: it keeps and takes nobody.
    if mob.no_ai(&*host) == Some(true) {
        if mob.target(&*host).is_some() {
            let _ = mob.set_target(host, None);
        }
    } else {
        hunt(host, entity, mob, tame, baby, brain, pos);
    }
    // Its home: it wanders back when it strays far.
    if data.has(flag::HOME) && brain.ticks % 40 == 0 {
        let h = data.home;
        let d2 = (h[0] as f64 + 0.5 - pos[0]).powi(2) + (h[2] as f64 + 0.5 - pos[2]).powi(2);
        if d2 > 32.0 * 32.0 {
            let _ = mob.move_to(host, [h[0] as f64 + 0.5, h[1] as f64, h[2] as f64 + 0.5], 1.0);
        }
    }
}

/// A flight it chose itself: it hovers up for two seconds, flies about for ten (to its target if
/// it has one), then wants to land and comes down (`doesWantToLand`).
fn fly(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain, pos: [f64; 3], grounded: bool) {
    pause_ai(host, mob, brain, true);
    brain.fly_ticks += 1;
    let landing = brain.fly_ticks > 200;
    if landing && grounded {
        land(host, entity, mob, data, brain);
        return;
    }
    let mut want = [0.0, 0.0, 0.0];
    if data.has(flag::HOVERING) {
        brain.hover_ticks += 1;
        want[1] = if landing { -0.25 } else { 0.25 };
        if brain.hover_ticks > 40 && !landing {
            set_air(host, entity, data, true, false);
            brain.waypoint = None;
        }
    } else {
        let target = mob.target(&*host).and_then(|t| t.entity().position(&*host));
        let goal = if landing {
            [pos[0] + brain.velocity[0] * 8.0, pos[1] - 6.0, pos[2] + brain.velocity[2] * 8.0]
        } else if let Some(t) = target {
            // Close over its prey, it drops onto it.
            if ((t[0] - pos[0]).powi(2) + (t[2] - pos[2]).powi(2)).sqrt() < 3.0 {
                brain.fly_ticks = 201;
            }
            [t[0], t[1] + 1.0, t[2]]
        } else {
            brain.on_waypoint += 1;
            let reached = brain
                .waypoint
                .is_none_or(|w| (w[0] - pos[0]).powi(2) + (w[1] - pos[1]).powi(2) + (w[2] - pos[2]).powi(2) < 9.0);
            if reached || brain.on_waypoint > 100 {
                brain.on_waypoint = 0;
                let home = data.has(flag::HOME).then(|| [data.home[0] as f64 + 0.5, data.home[1] as f64, data.home[2] as f64 + 0.5]);
                let centre = home.unwrap_or(pos);
                let angle = unit(&mut brain.rng) * std::f64::consts::TAU;
                let radius = 6.0 + unit(&mut brain.rng) * 18.0;
                let height = if home.is_some() { 6.0 + unit(&mut brain.rng) * 10.0 } else { -3.0 + unit(&mut brain.rng) * 8.0 };
                brain.waypoint = Some([centre[0] + angle.cos() * radius, centre[1] + height, centre[2] + angle.sin() * radius]);
            }
            brain.waypoint.unwrap_or(pos)
        };
        let d = [goal[0] - pos[0], goal[1] - pos[1], goal[2] - pos[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
        let speed = if landing { 0.35 } else { 0.55_f64.min(len * 0.2 + 0.1) };
        want = [d[0] / len * speed, d[1] / len * speed, d[2] / len * speed];
        if landing {
            want[1] = want[1].min(-0.25);
        }
    }
    let v = &mut brain.velocity;
    for i in 0..3 {
        v[i] += (want[i] - v[i]) * 0.1;
    }
    let _ = entity.set_velocity(host, *v);
    let horizontal = (v[0] * v[0] + v[2] * v[2]).sqrt();
    if horizontal > 0.03 {
        let yaw = (-v[0]).atan2(v[2]).to_degrees() as f32;
        let _ = entity.set_rotation(host, yaw, 0.0);
        let _ = entity.set_head_yaw(host, yaw);
    }
}

/// `HippogryphAIMate`: to the nearest other hippogryph in love within 8 blocks; after three
/// seconds close by, an egg of one parent's kind drops and both rest for five minutes.
fn court(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, data: &CreatureData, brain: &mut Brain, pos: [f64; 3]) {
    let Some(level) = entity.level(&*host) else { return };
    let lo = [pos[0] - 8.0, pos[1] - 8.0, pos[2] - 8.0];
    let hi = [pos[0] + 8.0, pos[1] + 8.0, pos[2] + 8.0];
    let mut mate: Option<(f64, EntityRef)> = None;
    for other in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if other.id() == entity.id() || other.kind(&*host).map(|k| k.id(&*host)).as_deref() != Some(TYPE) {
            continue;
        }
        let in_love = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get(&other.id()).is_some_and(|b| b.love > 0);
        if !in_love || host.living(other).and_then(|l| l.baby(&*host)).unwrap_or(true) {
            continue;
        }
        let Some(op) = other.position(&*host) else { continue };
        let d2 = (op[0] - pos[0]).powi(2) + (op[1] - pos[1]).powi(2) + (op[2] - pos[2]).powi(2);
        if mate.as_ref().is_none_or(|(d, _)| d2 < *d) {
            mate = Some((d2, other));
        }
    }
    let Some((d2, other)) = mate else {
        brain.courting = 0;
        return;
    };
    let op = other.position(&*host).unwrap_or(pos);
    let _ = mob.move_to(host, op, 1.0);
    brain.courting += 1;
    if brain.courting >= 60 && d2 < 9.0 {
        brain.courting = 0;
        brain.love = 0;
        brain.breed_cooldown = 6000;
        let other_variant = CREATURE.get(host, Holder::Entity(other.id())).map(|d| d.variant).unwrap_or(data.variant);
        if let Some(b) = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&other.id()) {
            b.love = 0;
            b.courting = 0;
            b.breed_cooldown = 6000;
        }
        let variant = if chance(&mut brain.rng, 2) { data.variant } else { other_variant };
        if let Some(egg) = egg_stack(&*host, variant) {
            let _ = level.spawn_item(host, pos[0], pos[1] + 0.5, pos[2], egg, 10);
        }
        particles(host, entity, 0, 7);
    }
}

/// `ItemHippogryphEgg.createEggStack`: an egg of `variant` (`EggOrdinal`).
fn egg_stack(host: &dyn ServerHost, variant: u8) -> Option<ItemStack> {
    let mut egg = stack(host, EGG, 1)?;
    let mut custom = Compound::new();
    custom.insert("EggOrdinal".into(), Tag::Int(variant as i32));
    let mut patch = Compound::new();
    patch.insert("minecraft:custom_data".into(), Tag::Compound(custom));
    let _ = egg.apply_components(&patch);
    Some(egg)
}

/// The kind an egg stack hatches (`EggOrdinal`, 0 when it has none).
fn egg_variant(host: &dyn ServerHost, stack: &ItemStack) -> u8 {
    let Some(nbt) = stack.to_nbt(host) else { return 0 };
    let Some(Tag::Compound(components)) = nbt.get(&"components".into()) else { return 0 };
    let Some(Tag::Compound(custom)) = components.get(&"minecraft:custom_data".into()) else { return 0 };
    match custom.get(&"EggOrdinal".into()) {
        Some(Tag::Int(v)) => (*v).clamp(0, 9) as u8,
        Some(Tag::Byte(v)) => (*v as i32).clamp(0, 9) as u8,
        _ => 0,
    }
}

/// `HippogryphAITargetItems`: one tick in forty (its 1 in 20, asked every other tick as goals
/// are) it looks for a rabbit's foot on the ground
/// within its follow range, walks to it, and eats it in reach: it heals 4, and after its fourth
/// (a third of the time; always after its eighth) the player who threw it owns it, and it sits.
#[allow(clippy::too_many_arguments)]
fn seek_food(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain, pos: [f64; 3]) -> bool {
    let Some(level) = entity.level(&*host) else { return false };
    let food = brain.food.and_then(|id| host.entity(id)).and_then(|e| host.item_entity(e).map(|ie| (e, ie)));
    let Some((item, ie)) = food else {
        brain.food = None;
        if !chance(&mut brain.rng, 40) {
            return false;
        }
        let lo = [pos[0] - 32.0, pos[1] - 4.0, pos[2] - 32.0];
        let hi = [pos[0] + 32.0, pos[1] + 4.0, pos[2] + 32.0];
        let mut best: Option<(f64, EntityRef)> = None;
        for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
            if brain.food_skip == Some(e.id()) {
                continue;
            }
            let Some(ie) = host.item_entity(e) else { continue };
            let can_tame = TAME.matches(host, ie.stack(&*host).as_ref());
            let Some(at) = e.position(&*host) else { continue };
            let d2 = (at[0] - pos[0]).powi(2) + (at[1] - pos[1]).powi(2) + (at[2] - pos[2]).powi(2);
            if can_tame && best.as_ref().is_none_or(|(d, _)| d2 < *d) {
                best = Some((d2, e));
            }
        }
        if let Some((_, e)) = best {
            brain.food = Some(e.id());
            brain.food_ticks = 0;
            let _ = mob.set_target(host, None);
            if let Some(at) = e.position(&*host) {
                let _ = mob.move_to(host, at, 1.0);
            }
            return true;
        }
        return false;
    };
    let Some(at) = item.position(&*host) else {
        brain.food = None;
        return false;
    };
    let d2 = (at[0] - pos[0]).powi(2) + (at[1] - pos[1]).powi(2) + (at[2] - pos[2]).powi(2);
    // `getAttackReachSqr`: twice its width, squared, and the item's width.
    if d2 > 1.7 * 2.0 * 1.7 * 2.0 + 0.25 {
        brain.food_ticks += 1;
        if brain.food_ticks > 300 {
            // Its path to it ended short: it leaves that one be.
            brain.food_skip = brain.food.take();
            return false;
        }
        if brain.ticks % 20 == 0 {
            let _ = mob.move_to(host, at, 1.0);
        }
        return true;
    }
    brain.food = None;
    // Capture the thrower before consuming the last item removes its entity.
    let owner = ie.owner(host);
    if !TAME.eat_one(host, ie) {
        return false;
    }
    sound(host, entity, "minecraft:entity.generic.eat", 1.0, 1.0);
    start_anim(data, anim_id::EAT);
    data.count = data.count.saturating_add(1);
    let _ = living.heal(host, 4.0);
    let feedings = data.count;
    if feedings > 3
        && (feedings > 7 || chance(&mut brain.rng, 3))
        && let Some(thrower) = owner
        && thrower.kind(&*host).map(|k| k.id(&*host)).as_deref() == Some("minecraft:player")
        && let Some(uuid) = thrower.uuid(host)
    {
        let mut nbt = Compound::new();
        nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(uuid).to_vec()));
        nbt.insert("Sitting".into(), Tag::Byte(1));
        merge(host, entity, living, nbt);
        super::award_taming(host, living, uuid, "hippogryph");
        let _ = mob.set_target(host, None);
        data.set(flag::SITTING, true);
        particles(host, entity, 0, 7);
    }
    true
}

/// Hunting (`HippogryphAITarget`): one tick in twenty it picks the nearest animal of its prey
/// within 32 blocks (a tame one leaves tamed pets alone), and a wild one now and then a player
/// who isn't in creative (one tick in 350): the goal's 1 in 10 and 1 in 175
/// (`reducedTickDelay`), asked every other tick.
fn hunt(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, tame: bool, baby: bool, brain: &mut Brain, pos: [f64; 3]) {
    if mob.target(&*host).is_some() {
        return;
    }
    let Some(level) = entity.level(&*host) else { return };
    let animals = chance(&mut brain.rng, 20);
    let players = !tame && chance(&mut brain.rng, 350);
    if !animals && !players {
        return;
    }
    let lo = [pos[0] - 32.0, pos[1] - 32.0, pos[2] - 32.0];
    let hi = [pos[0] + 32.0, pos[1] + 32.0, pos[2] + 32.0];
    let mut best: Option<(f64, LivingRef)> = None;
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        let kind = e.kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
        let fits = if kind == "minecraft:player" {
            let uuid = e.uuid(host).unwrap_or(0);
            players
                && !e.spectator(&*host).unwrap_or(false)
                && host.player(uuid).is_some_and(|p| !p.is_creative(&*host).unwrap_or(true))
        } else {
            let width = if baby { 0.85 } else { 1.7 };
            animals && PREY.iter().any(|(k, w)| *k == kind && *w <= width)
        };
        if !fits {
            continue;
        }
        let Some(l) = host.living(e) else { continue };
        if l.health(&*host).unwrap_or(0.0) <= 0.0 || (tame && l.owner(&*host).is_some()) {
            continue;
        }
        let Some(at) = e.position(&*host) else { continue };
        let d2 = (at[0] - pos[0]).powi(2) + (at[1] - pos[1]).powi(2) + (at[2] - pos[2]).powi(2);
        if d2 <= 32.0 * 32.0 && best.as_ref().is_none_or(|(d, _)| d2 < *d) {
            best = Some((d2, l));
        }
    }
    if let Some((_, target)) = best {
        let _ = mob.set_target(host, Some(target));
    }
}

/// The owner clicks their hippogryph (`mobInteract`): a stick orders it to sit or stand (with
/// sneak, sets or clears its home); rabbit stew puts it in love; a glistering melon slice makes
/// it a dodo; meat heals it; an empty hand rides it saddled, or with sneak opens its menu. A
/// lead or a name tag is the game's; nothing else does a thing, and a wild one takes nothing
/// from a hand: rabbit's feet are thrown to it.
pub fn interact(host: &mut dyn ServerHost, id: u32, stack_in_hand: Option<&ItemStack>, hand: Hand) -> Option<InteractionResult> {
    let entity = host.entity(id)?;
    let living = host.living(entity)?;
    let player = host.players().acting_player()?;
    let item = stack_in_hand.map(|s| s.item().id(&*host)).unwrap_or_default();
    if item == "minecraft:lead" || item == "minecraft:name_tag" {
        return None;
    }
    let mut data = CREATURE.get(host, Holder::Entity(id)).ok()?;
    if living.owner(&*host) != Some(player.uuid()) {
        return Some(InteractionResult::Success);
    }
    let pe = player.entity();
    let sneaking = pe.is_shift_key_down(&*host).unwrap_or(false);
    let creative = player.is_creative(&*host).unwrap_or(false);
    let use_one = |host: &mut dyn ServerHost| {
        if !creative
            && let (Some(s), Some(l)) = (stack_in_hand, host.living(pe))
        {
            let _ = l.set_hand_item(host, hand, s.clone().shrink(1));
        }
    };
    let baby = living.baby(&*host).unwrap_or(false);
    let max = living.max_health(&*host).unwrap_or(MAX_HEALTH);
    let hurt = living.health(&*host).unwrap_or(max) < max;
    let mut brain = take_brain(id);
    match item.as_str() {
        "minecraft:stick" if sneaking => {
            let line = if data.has(flag::HOME) {
                data.set(flag::HOME, false);
                Text::translate("hippogryph.command.remove_home", vec![])
            } else {
                let pos = entity.block_position(&*host).unwrap_or([0; 3]);
                data.home = pos;
                data.set(flag::HOME, true);
                let args = pos.iter().map(|v| Text::literal(v.to_string())).collect();
                Text::translate("hippogryph.command.new_home", args)
            };
            let _ = player.action_bar(host, line);
        }
        "minecraft:stick" => {
            let sit = !data.has(flag::SITTING);
            data.set(flag::SITTING, sit);
            let mut nbt = Compound::new();
            nbt.insert("Sitting".into(), Tag::Byte(sit as i8));
            merge(host, entity, living, nbt);
            let word = if sit { "sit" } else { "stand" };
            let _ = player.action_bar(host, Text::translate(format!("hippogryph.command.{word}"), vec![]));
        }
        _ if !baby && brain.breed_cooldown == 0 && brain.love == 0 && BREED.matches(host, stack_in_hand) => {
            brain.love = 600;
            sound(host, entity, "minecraft:entity.generic.eat", 1.0, 1.0);
            particles(host, entity, 0, 4);
            use_one(host);
        }
        "minecraft:glistering_melon_slice" if data.variant != DODO => {
            data.variant = DODO;
            sound(host, entity, "minecraft:entity.zombie.infect", 1.0, 1.0);
            particles(host, entity, 1, 20);
            use_one(host);
        }
        // Its saddle, chest and armour (`openGUI`).
        "" if sneaking => {
            put_brain(id, brain);
            let _ = CREATURE.set(host, Holder::Entity(id), data);
            super::hippogryph_menu::open(host, player, entity);
            return Some(InteractionResult::Success);
        }
        "" => {
            if data.gear & gear::SADDLE != 0 && !baby && pe.vehicle(&*host).is_none() {
                let _ = pe.start_riding(host, entity, true);
            }
        }
        other => {
            if MEAT.contains(&other) && hurt {
                let _ = living.heal(host, 5.0);
                sound(host, entity, "minecraft:entity.generic.eat", 1.0, 1.0);
                use_one(host);
            }
        }
    }
    put_brain(id, brain);
    let _ = CREATURE.set(host, Holder::Entity(id), data);
    Some(InteractionResult::Success)
}

/// A hippogryph died: its eighteen slots fall out with its loot (`die`).
pub fn on_death(host: &mut dyn ServerHost, id: u32) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    RIDERS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    let Some(entity) = host.entity(id) else { return };
    super::hippogryph_menu::drop_all(host, entity);
}

// ---- the egg ----------------------------------------------------------------------------------

/// `ItemHippogryphEgg.use`: thrown as an egg is (`EntityHippogryphEgg`). It flies as a vanilla
/// snowball carrying the egg's stack (so it looks like the egg, and its hit does nothing of its
/// own: a chicken's egg would hatch chickens); the server follows it each tick, and where it
/// ends a foal hatches ([`track_eggs`]). On a LAN or dedicated server the impact itself is heard
/// as well ([`hatch_on_impact`]), and hatches at the very point it hit.
pub struct EggPart;

/// What a thrown egg hatches: a hippogryph foal of a kind, or (a rotten egg, now and then)
/// cockatrice chicks.
#[derive(Clone, Copy)]
pub enum Egg {
    Hippogryph(u8),
    Rotten,
    /// A death worm's egg, a giant one or not (`EntityDeathWormEgg`).
    DeathWorm(bool),
}

/// An egg in flight.
struct Thrown {
    id: u32,
    kind: Egg,
    owner: u128,
    dimension: String,
    last: [f64; 3],
}

static EGGS: LazyLock<Mutex<Vec<Thrown>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// A death worm's egg or giant egg (`ItemDeathwormEgg.use`): thrown as an egg is.
pub struct WormEggPart(pub bool);

#[mod_api::horizon_part]
impl ItemPart for WormEggPart {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
        throw_egg(host, event.stack, event.hand, event.player, Egg::DeathWorm(self.0));
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl ItemPart for EggPart {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
        let variant = egg_variant(&*host, event.stack);
        throw_egg(host, event.stack, event.hand, event.player, Egg::Hippogryph(variant));
        Some(InteractionResult::Success)
    }
}

/// Throws one of `held` from `player`'s eyes as an egg is thrown (`ThrowableItemProjectile`,
/// speed 1.5), followed until it lands and hatches as `kind` says.
pub(crate) fn throw_egg(host: &mut dyn ServerHost, held: &ItemStack, hand: Hand, player: u128, kind: Egg) {
    let Some(p) = host.player(player) else { return };
    let pe = p.entity();
    let (Some(level), Some(eye), Some([yaw, pitch])) = (pe.level(&*host), pe.eye_position(&*host), pe.rotation(&*host)) else { return };
    let (dir, _) = look(yaw, pitch);
    let mut one = held.clone();
    let _ = one.set_count(1);
    let mut nbt = Compound::new();
    if let Some(item) = one.to_nbt(&*host) {
        nbt.insert("Item".into(), Tag::Compound(item));
    }
    nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(player).to_vec()));
    nbt.insert(
        "Motion".into(),
        Tag::List(vec![Tag::Double((dir[0] * 1.5).to_bits()), Tag::Double((dir[1] * 1.5).to_bits()), Tag::Double((dir[2] * 1.5).to_bits())]),
    );
    let tag = match kind {
        Egg::Hippogryph(_) => "iaf_hippogryph_egg",
        Egg::Rotten => "iaf_rotten_egg",
        Egg::DeathWorm(_) => "iaf_deathworm_egg",
    };
    nbt.insert("Tags".into(), Tag::List(vec![Tag::String(tag.into())]));
    let dimension = level.dimension_id().to_string();
    let from = [eye[0], eye[1] - 0.1, eye[2]];
    if let Some(id) = host.summon(&dimension, "minecraft:snowball", from, nbt) {
        EGGS.lock().unwrap_or_else(|p| p.into_inner()).push(Thrown { id, kind, owner: player, dimension, last: from });
    }
    // `0.4F / (random.nextFloat() * 0.4F + 0.8F)`: the middle of its range.
    let _ = level.play_sound(host, "minecraft:entity.egg.throw", eye, SoundSource::Players, 0.5, 0.4);
    if !p.is_creative(&*host).unwrap_or(false)
        && let Some(l) = host.living(pe)
    {
        let _ = l.set_hand_item(host, hand, held.clone().shrink(1));
    }
}

/// `EntityHippogryphEgg.onHit`: a foal of the egg's kind hatches at `at`, a baby, owned by the
/// player who threw it. A rotten egg is the cockatrice's (`EntityCockatriceEgg.onHit`).
fn hatch(host: &mut dyn ServerHost, egg: &Thrown, at: [f64; 3]) {
    let variant = match egg.kind {
        Egg::Hippogryph(v) => v,
        Egg::Rotten => {
            super::cockatrice::hatch_rotten(host, egg.id, egg.owner, &egg.dimension, at);
            return;
        }
        Egg::DeathWorm(giant) => {
            if let Some(level) = host.level(&egg.dimension) {
                super::deathworm::egg_crumbs(host, level, at, giant);
            }
            super::deathworm::hatch(host, egg.owner, &egg.dimension, at, giant);
            return;
        }
    };
    let mut nbt = Compound::new();
    nbt.insert("Age".into(), Tag::Int(-24000));
    nbt.insert("Tags".into(), Tag::List(vec![Tag::String(format!("iaf_variant_{variant}").as_str().into())]));
    if egg.owner != 0 {
        nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(egg.owner).to_vec()));
    }
    let _ = host.summon(&egg.dimension, TYPE, at, nbt);
}

/// Each server tick: every egg in flight is followed, and one that is gone (it hit something
/// and broke) hatches where it last was.
pub fn track_eggs(host: &mut dyn ServerHost) {
    let eggs = std::mem::take(&mut *EGGS.lock().unwrap_or_else(|p| p.into_inner()));
    if eggs.is_empty() {
        return;
    }
    let mut flying = Vec::with_capacity(eggs.len());
    for mut egg in eggs {
        match host.entity(egg.id).and_then(|e| e.position(&*host)) {
            Some(at) => {
                egg.last = at;
                flying.push(egg);
            }
            None => hatch(host, &egg, egg.last),
        }
    }
    EGGS.lock().unwrap_or_else(|p| p.into_inner()).extend(flying);
}

/// On a server that hears projectile impacts: a hippogryph egg hit something at `at`. True
/// when it was one (it hatched there, and its snowball is gone).
pub fn hatch_on_impact(host: &mut dyn ServerHost, projectile: u32, at: [f64; 3]) -> bool {
    let egg = {
        let mut eggs = EGGS.lock().unwrap_or_else(|p| p.into_inner());
        let Some(i) = eggs.iter().position(|e| e.id == projectile) else { return false };
        eggs.remove(i)
    };
    hatch(host, &egg, at);
    if let Some(e) = host.entity(projectile) {
        let _ = e.discard(host);
    }
    true
}

// ---- drawing ----------------------------------------------------------------------------------

/// What the client keeps of each hippogryph it draws: its eased sit and flight progress, and the
/// animation it plays.
#[derive(Default)]
struct Look {
    sit: f32,
    air: f32,
    at: f32,
    anim: u8,
    anim_start: f32,
    red: bool,
    speak_start: Option<f32>,
}

static LOOKS: LazyLock<Mutex<HashMap<u32, Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Each client tick: forget the hippogryphs the client no longer sees.
pub fn client_tick() {
    LOOKS.lock().unwrap_or_else(|p| p.into_inner()).retain(|id, _| super::seen(*id).is_some());
}

/// `RenderHippogryph`: its kind's skin (blinking), then its armour, saddle, bridle (ridden) and
/// chest drawn over the same model with their own textures (`LayerHippogriffSaddle`), at 1.2
/// times its model's size.
pub struct HippogryphRenderer {
    model: Mutex<ModelPart>,
}

impl HippogryphRenderer {
    pub fn new() -> Self {
        HippogryphRenderer { model: Mutex::new(tabula::build(&model::PARTS, &model::POSE, model::TEX[0], model::TEX[1])) }
    }
}

/// The parts a foal's head grows (`setupAnim` when `young`): its head half again as big, its
/// beak three quarters, its quills twice, each on its own (Citadel's scale doesn't reach a
/// part's children unless it says so).
const FOAL_SCALES: [(usize, f32); 4] = [(model::HEAD, 1.5), (model::BEAK, 0.75), (model::QUILL_L, 2.0), (model::QUILL_R, 2.0)];

fn own_scale(part: usize) -> f32 {
    FOAL_SCALES.iter().find(|(p, _)| *p == part).map(|(_, s)| *s).unwrap_or(1.0)
}

/// `ModelHippogryph.setupAnim`.
#[allow(clippy::too_many_arguments)]
fn pose(walk: f32, amount: f32, age: f32, yaw: f32, pitch: f32, sit: f32, air: f32, flapping: bool, baby: bool, dodo: bool, anim: Option<(u8, f32)>) -> Vec<tabula::Pose> {
    use model::*;
    let mut a = Anim::new(&POSE);
    if let Some((id, t)) = anim {
        match id {
            anim_id::EAT => a.keyframes(&tables::EAT, t),
            anim_id::SPEAK => a.keyframes(&tables::SPEAK, t),
            anim_id::SCRATCH => a.keyframes(&tables::SCRATCH, t),
            anim_id::BITE => a.keyframes(&tables::BITE, t),
            _ => {}
        }
    }
    // A foal's body sits lower and further back (`setupAnim` when `young`); the sitting below
    // still moves from the grown one's rest, as Ice and Fire's `progressPosition` does.
    if baby {
        a.pose[BODY][0] = 0.0;
        a.pose[BODY][1] = 18.0;
        a.pose[BODY][2] = 4.0;
    }
    a.progress_position(BODY, sit, 0.0, if baby { 16.0 } else { 18.0 }, 0.0);
    a.progress_rotations(&tables::AIR, air);
    a.progress_moves(&tables::AIR_MOVE, air);
    a.progress_rotations(&tables::SIT, sit);
    a.progress_moves(&tables::SIT_MOVE, sit);
    let (sw, si) = (0.4, 0.05);
    let sf = 0.35 + if dodo { 0.2 } else { 0.0 };
    let (dw, di) = (0.5, 0.5);
    let df = 0.5 + if dodo { 1.0 } else { 0.0 };
    a.bob(BODY, si, di, false, age, 1.0);
    a.bob(BACKLEGR1, -si, di, false, age, 1.0);
    a.bob(BACKLEGR1_1, -si, di, false, age, 1.0);
    a.bob(HINDTHIGHR, -si, di, false, age, 1.0);
    a.bob(HINDTHIGHL, -si, di, false, age, 1.0);
    let neck = [NECK, NECK2, HEAD];
    a.chain_wave(&neck, si, di * 0.15, -2.0, age, 1.0);
    if flapping {
        a.flap(WINGL, sf, df, false, 0.0, 0.0, age, 1.0);
        a.flap(WINGR, sf, -df, false, 0.0, 0.0, age, 1.0);
        a.flap(WINGL2, sf, df, false, 0.0, 0.0, age, 1.0);
        a.flap(WINGR2, sf, -df, false, 0.0, 0.0, age, 1.0);
    } else {
        a.face_target(yaw, pitch, 3.0, &neck);
        a.bob(BODY, sw, dw, false, walk, amount);
        a.bob(BACKLEGR1, -sw, dw, false, walk, amount);
        a.bob(BACKLEGR1_1, -sw, dw, false, walk, amount);
        a.bob(HINDTHIGHR, -sw, dw, false, walk, amount);
        a.bob(HINDTHIGHL, -sw, dw, false, walk, amount);
        a.chain_wave(&neck, sw, dw * 0.15, -2.0, walk, amount);
        a.walk(BACKLEGR1, sw, dw * -0.75, true, 0.0, 0.0, walk, amount);
        a.walk(BACKLEGR1_1, sw, dw * -0.75, false, 0.0, 0.0, walk, amount);
        a.walk(BACKLEGR2, sw, dw * 0.5, false, 0.0, 0.0, walk, amount);
        a.walk(BACKLEGR2_1, sw, dw * 0.5, true, 0.0, 0.0, walk, amount);
        a.walk(HINDTHIGHR, sw, dw * -0.75, false, 0.0, 0.0, walk, amount);
        a.walk(HINDTHIGHL, sw, dw * -0.75, true, 0.0, 0.0, walk, amount);
        a.walk(HINDLEGR, sw, dw * 0.5, true, 0.0, 0.0, walk, amount);
        a.walk(HINDLEGL, sw, dw * 0.5, false, 0.0, 0.0, walk, amount);
        a.walk(HINDFOOTR, -sw, dw, true, 2.75, 0.0, walk, amount);
        a.walk(HINDFOOTL, -sw, dw, false, 2.75, 0.0, walk, amount);
    }
    let tail = (-1.134_464_f32 + amount).clamp((-80.0f32).to_radians(), 0.0);
    a.pose[TAIL1][3] = tail;
    let mut pose = a.pose;
    if baby {
        // A child of a part grown on its own sits where it would unscaled.
        for (i, part) in PARTS.iter().enumerate() {
            if part.parent >= 0 {
                let s = own_scale(part.parent as usize);
                if s != 1.0 {
                    for c in &mut pose[i][0..3] {
                        *c /= s;
                    }
                }
            }
        }
    }
    pose
}

/// The part at pre-order `index` of a model `tabula::build` made.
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

/// A foal's sizes (`Body` half size with its children, the head's parts on their own), or all
/// back to 1 for a grown one: the model is shared.
fn scale_for(root: &mut ModelPart, baby: bool) {
    set_scale(root, model::BODY, if baby { 0.5 } else { 1.0 });
    for (i, part) in model::PARTS.iter().enumerate() {
        let own = own_scale(i);
        let parent = if part.parent >= 0 { own_scale(part.parent as usize) } else { 1.0 };
        if own != 1.0 || parent != 1.0 {
            set_scale(root, i, if baby { own / parent } else { 1.0 });
        }
    }
}

impl EntityRenderer for HippogryphRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let data = super::seen(entity.id).unwrap_or_default();
        let Some(living) = entity.living else { return Ok(()) };
        let variant = VARIANTS[(data.variant as usize).min(9)];
        let air_now = data.has(flag::FLYING) || data.has(flag::HOVERING);
        // A rider lifts the order to sit (`aiStep`: `setOrderedToSit(false)` with a controlling
        // passenger); the flag keeps the command.
        let sitting = data.has(flag::SITTING) && !data.has(flag::RIDDEN) && !air_now;
        let (sit, air, anim) = {
            let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
            // First seen: the animation it has now is no new one (it played while nobody watched).
            let look = looks.entry(entity.id).or_insert_with(|| Look { anim: data.anim, ..Default::default() });
            let dt = (entity.age - look.at).clamp(0.0, 5.0);
            look.at = entity.age;
            let ease = |v: f32, on: bool| if on { (v + 0.5 * dt).min(20.0) } else { (v - 0.5 * dt).max(0.0) };
            look.sit = ease(look.sit, sitting);
            look.air = ease(look.air, air_now);
            if data.anim != look.anim {
                look.anim = data.anim;
                look.anim_start = entity.age;
            }
            // Hurt, it cries out (`playHurtSound` sets `ANIMATION_SPEAK`).
            if (super::spoke(entity.id) || living.has_red_overlay && !look.red && living.death_time <= 0.0) && look.speak_start.is_none() {
                look.speak_start = Some(entity.age);
            }
            look.red = living.has_red_overlay;
            let mut anim = None;
            let id = data.anim & 15;
            let t = entity.age - look.anim_start;
            let len = match id {
                anim_id::EAT => anim::length(&tables::EAT),
                anim_id::SPEAK => anim::length(&tables::SPEAK),
                anim_id::SCRATCH => anim::length(&tables::SCRATCH),
                anim_id::BITE => anim::length(&tables::BITE),
                _ => 0,
            } as f32;
            if id != 0 && t >= 0.0 && t < len {
                anim = Some((id, t));
                // It speaks only when it plays nothing else (`NO_ANIMATION`).
                look.speak_start = None;
            } else if let Some(start) = look.speak_start {
                let t = entity.age - start;
                if t < anim::length(&tables::SPEAK) as f32 {
                    anim = Some((anim_id::SPEAK, t));
                } else {
                    look.speak_start = None;
                }
            }
            (look.sit, look.air, anim)
        };
        let blink = (entity.age.floor() as i64).rem_euclid(50) > 43;
        let skin = format!("iceandfire:entity/hippogryph/{variant}{}", if blink { "_blink" } else { "" });
        let baby = living.is_baby;
        let pose = pose(
            living.walk_animation_pos,
            living.walk_animation_speed,
            entity.age,
            living.y_rot,
            living.x_rot,
            sit,
            air,
            air_now || data.has(flag::AIRBORNE),
            baby,
            data.variant == DODO,
            anim,
        );
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if living.death_time > 0.0 {
            let f = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.scale([1.2, 1.2, 1.2]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "hippogryph model lock poisoned".to_string())?;
            tabula::apply(&mut model, &pose);
            scale_for(&mut model, baby);
            let body = draw.model_part(&model, &skin, tint);
            let armor = gear::armor(data.gear);
            if armor > 0 {
                draw.model_part(&model, &format!("iceandfire:entity/hippogryph/{}", ARMOR_TEXTURES[armor as usize - 1]), tint);
            }
            if data.gear & gear::SADDLE != 0 {
                draw.model_part(&model, "iceandfire:entity/hippogryph/saddle", tint);
                if data.has(flag::RIDDEN) {
                    draw.model_part(&model, "iceandfire:entity/hippogryph/bridle", tint);
                }
            }
            if data.gear & gear::CHEST != 0 {
                draw.model_part(&model, "iceandfire:entity/hippogryph/chest", tint);
            }
            body
        };
        draw.pop();
        if !drawn {
            return Err(format!("hippogryph texture {skin} is missing"));
        }
        Ok(())
    }
}
