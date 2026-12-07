//! Amphitheres (`EntityAmphithere`, `ModelAmphithere`, `RenderAmphithere`, the `AmphithereAI*`
//! goals): feathered, winged serpents of the jungle in five colours, gliding over the canopy and
//! hardly ever coming down. Passive, they flee players on the ground and fight back only when
//! hurt, or when someone hurts a villager near them. An arrow can bring one down out of the sky
//! (it can't fly again for ten minutes); whoever mounts a wild one is bitten until, after twenty
//! seconds of riding, it gives in and is theirs. Tame, it is flown like an elytra (looking up
//! climbs, looking down dives), sits or circles over its owner as sneaking with an empty hand
//! tells it, keeps to a home set with a dragon staff, heals on cocoa beans and breeds on cookies.
//!
//! It copies the wolf (tameable, sitting on command). On the ground the wolf's sitting and its
//! owner's defence stay, and the rest is driven from its tick as Ice and Fire's goals drive it;
//! in the air (and ridden by its owner) its template's AI is paused and the tick flies it, as
//! Ice and Fire's `FlyMoveHelper` and `travel` do.
use super::{flag, stack, CreatureData, CREATURE};
use crate::anim::Anim;
use crate::models::{amphithere as model, amphithere_anim as tables};
use crate::ride::{chance, input, keys, look, next, unit};
use crate::tabula;
use mod_api::{
    BlockEntityDrawContext, ClientHost, Compound, EntityRef, EntityRenderState, EntityRenderer, GoalSpec, Hand, Holder,
    InteractionResult, ItemStack, LevelRef, LivingRef, MobRef, ModelPart, ParticleKey, ServerHost, SoundSource, Tag,
    Text,
};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, OnceLock};

pub const TYPE: &str = "iceandfire:amphithere";
/// `amphithereMaxHealth`.
pub const MAX_HEALTH: f32 = 50.0;
/// Its `minecraft:scale`, for the client's aim only: the wolf's 0.6 x 0.85 becomes 1.5 x 2.1
/// about Ice and Fire's 2.5 x 1.25 (the server's box is the size hook's, the renderer draws at
/// its own size); the seat is divided by it.
pub const PICK_SCALE: f64 = 2.5;
/// `getVariant`, by number.
pub const VARIANTS: [&str; 5] = ["blue", "green", "olive", "red", "yellow"];
/// `IafItemTags.BREED_AMPITHERE` and `HEAL_AMPITHERE`.
const BREED_ITEM: &str = "minecraft:cookie";
const HEAL_ITEM: &str = "minecraft:cocoa_beans";
const STAFF: &str = "iceandfire:dragon_stick";
/// `amphithereTameTime`: ticks a wild one must be ridden.
const TAME_TIME: i32 = 400;
/// `amphithereVillagerSearchLength`.
const VILLAGER_SEARCH: f64 = 48.0;
/// `IafTagRegistry.VILLAGERS`.
pub const VILLAGERS: [&str; 2] = ["minecraft:villager", "minecraft:wandering_trader"];

/// Its animations (`getAnimations`), in [`CreatureData::anim`]'s low bits.
mod anim_id {
    pub const BITE: u8 = 1;
    pub const BITE_RIDER: u8 = 2;
    pub const WING_BLAST: u8 = 3;
    pub const TAIL_WHIP: u8 = 4;
    pub const SPEAK: u8 = 5;
}

fn anim_length(id: u8) -> i32 {
    match id {
        anim_id::BITE | anim_id::BITE_RIDER => 15,
        anim_id::WING_BLAST | anim_id::TAIL_WHIP => 30,
        anim_id::SPEAK => 10,
        _ => 0,
    }
}

/// Heart particles (`playEffect`), resolved at registration.
pub static PARTICLES: OnceLock<[ParticleKey; 1]> = OnceLock::new();

/// Its box (`sized(2.5F, 1.25F)`, a baby half of it) and eyes at 0.85 of its height.
pub fn size(baby: bool) -> [f32; 3] {
    let s = if baby { 0.5 } else { 1.0 };
    [2.5 * s, 1.25 * s, 1.25 * 0.85 * s]
}

// ---- the server -------------------------------------------------------------------------------

/// `FlightBehavior`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Flight {
    #[default]
    Wander,
    Circle,
    /// Shot down: it stays so until told to follow, or the world reopens.
    Fallen,
}

/// What moves it on the ground, as the goal holding its MOVE flag would.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Ground {
    #[default]
    Idle,
    Wander,
    Flee,
    Follow,
    Food,
    Court,
}

/// What the server keeps about an amphithere between ticks, not saved.
#[derive(Default)]
struct Brain {
    started: bool,
    rng: u64,
    ticks: u64,
    anim: u8,
    anim_tick: i32,
    ai_paused: bool,
    /// Its velocity while the tick flies it (after the last tick's drag).
    velocity: [f64; 3],
    /// Where it was, and the motion it was given, last tick: a move that fell short was a wall.
    last_pos: [f64; 3],
    pushed: [f64; 3],
    flight: Flight,
    ticks_circling: i32,
    ticks_still: i32,
    ticks_flying: i32,
    /// `FlyMoveHelper`'s wanted position (`MOVE_TO`) and speed modifier.
    wanted: Option<[f64; 3]>,
    speed: f64,
    /// `orbitPos` and `orbitRadius` (an angle, in degrees, despite its name).
    orbit: Option<[i32; 3]>,
    orbit_angle: f32,
    ground: Ground,
    path_recalc: i32,
    follow_recalc: i32,
    follow_target: Option<[f64; 3]>,
    flee_from: Option<u32>,
    food: Option<u32>,
    /// Ticks of love left (`inLove`), ticks spent courting, ticks until it may breed again.
    love: i32,
    courting: i32,
    breed_cooldown: i32,
    riding_time: i32,
    /// `sitProgress`, kept by the server too (it can't move until it has stood up).
    sit_progress: f32,
    saved_health: f32,
    rider: Option<u32>,
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Amphitheres hurt, with the damage's type and who dealt it, for their next tick: a projectile
/// brings a flying one down, and whoever hurt it becomes its target, also while its AI is paused.
static HITS: LazyLock<Mutex<Vec<(u32, String, i32)>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// Villagers attacked or targeted, with who did it.
static ALARMS: LazyLock<Mutex<Vec<(u32, u32)>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// Each ridden amphithere's rider, for the hit check.
static RIDERS: LazyLock<Mutex<HashMap<u32, u32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn take_brain(id: u32) -> Brain {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id).unwrap_or_default()
}

fn put_brain(id: u32, brain: Brain) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
}

/// Forget every amphithere: a world closed.
pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    HITS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    ALARMS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    RIDERS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// An amphithere `id` was hurt by `damage_type`, by `causing` (0 for nothing): told by the damage
/// hook, which has no server to act on it, and handled on its next tick.
pub fn hurt(id: u32, damage_type: &str, causing: i32) {
    HITS.lock().unwrap_or_else(|p| p.into_inner()).push((id, damage_type.to_string(), causing));
}

/// `onHearFlute`: a tame one in the air falls, whoever plays.
pub fn hear_flute(host: &mut dyn ServerHost, entity: EntityRef) {
    let Some(living) = host.living(entity) else { return };
    if living.owner(&*host).is_none() || entity.on_ground(&*host).unwrap_or(true) {
        return;
    }
    let id = entity.id();
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    data.set(flag::FALLEN, true);
    let _ = CREATURE.set(host, Holder::Entity(id), data);
}

/// Whether `damage_type` is in `#minecraft:is_projectile`.
fn is_projectile(host: &dyn ServerHost, damage_type: &str) -> bool {
    host.registry_entry("minecraft:damage_type", damage_type)
        .and_then(|e| host.registry_entry_in_tag(&e, "minecraft:is_projectile"))
        .unwrap_or(false)
}

/// Whether `causing` rides amphithere `id` as its owner (`hurt`: its owner can't hurt it from
/// its back).
pub fn ridden_by(id: u32, causing: i32) -> bool {
    causing > 0 && RIDERS.lock().unwrap_or_else(|p| p.into_inner()).get(&id) == Some(&(causing as u32))
}

fn kind_of(host: &dyn mod_api::Host, e: EntityRef) -> String {
    e.kind(host).map(|k| k.id(host)).unwrap_or_default()
}

fn tag_number(tags: &[String], prefix: &str) -> Option<i32> {
    tags.iter().find_map(|t| t.strip_prefix(prefix).and_then(|n| n.parse().ok()))
}

fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// `merge_nbt` on a wolf-template mob re-runs the wolf's taming side effects (its maximum health
/// to the wolf's 8 or 40): merge, then put its own 50 and its health back.
fn merge(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, nbt: Compound) {
    let health = living.health(&*host);
    let _ = entity.merge_nbt(host, nbt);
    let _ = living.set_attribute_base(host, "minecraft:max_health", MAX_HEALTH as f64);
    if let Some(h) = health {
        let _ = living.set_health(host, h.min(MAX_HEALTH));
    }
}

fn start_anim(data: &mut CreatureData, brain: &mut Brain, id: u8) {
    brain.anim = id;
    brain.anim_tick = 0;
    data.anim = (data.anim.wrapping_add(16) & 0xF0) | id;
}

fn sound(host: &mut dyn ServerHost, entity: EntityRef, sound: &str, volume: f32, pitch: f32) {
    if let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) {
        let _ = level.play_sound(host, sound, at, SoundSource::Neutral, volume, pitch);
    }
}

fn hearts(host: &mut dyn ServerHost, entity: EntityRef) {
    let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) else { return };
    if let Some(keys) = PARTICLES.get() {
        let options = mod_api::ParticleOptions::simple(keys[0]);
        let _ = level.send_particles(host, &options, None, [at[0], at[1] + 1.0, at[2]], [1.2, 0.6, 1.2], 0.0, 7);
    }
}

/// `Level.isEmptyBlock`: air.
fn is_air(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level
        .block_state(host, pos)
        .and_then(|s| host.block_state_string(s))
        .is_some_and(|s| s == "minecraft:air" || s == "minecraft:cave_air" || s == "minecraft:void_air")
}

fn block_of(p: [f64; 3]) -> [i32; 3] {
    [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32]
}

/// An amphithere joined its level. The first time it gets one of the five colours (or what the
/// tag `iaf_variant_<n>` says); each time its goals become Ice and Fire's, the wolf's sitting and
/// its owner's defence kept, and its health comes back.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(_)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 {
        let tags = entity.tags(&*host).unwrap_or_default();
        let pos = entity.block_position(&*host).unwrap_or([0, 64, 0]);
        let mut rng = (id as u64) << 32 ^ (pos[0] as i64 as u64).wrapping_mul(0x9E37_79B9) ^ pos[2] as i64 as u64 ^ 0xA3F1;
        // `finalizeSpawn`: `setVariant(random.nextInt(5))`.
        data.variant = match tag_number(&tags, "iaf_variant_") {
            Some(v) => v.clamp(0, 4) as u8,
            None => (next(&mut rng) % 5) as u8,
        };
        data.health = MAX_HEALTH;
        data.ready = 1;
        let mut nbt = Compound::new();
        nbt.insert("DeathLootTable".into(), Tag::String("iceandfire:entities/amphithere".into()));
        merge(host, entity, living, nbt);
    }
    let goals = vec![
        (1, GoalSpec::Float),
        (4, GoalSpec::LookAtPlayer { range: 6.0, probability: 0.02, only_horizontal: false, mobs: true, only: None }),
    ];
    let plan = super::goals::Plan::keeping(&["SitWhenOrdered"], goals, &["OwnerHurtBy", "OwnerHurt"], Vec::new());
    super::goals::on_first_tick(id, plan);
    let alive = living.health(&*host).is_some_and(|h| h > 0.0);
    let _ = living.set_attribute_base(host, "minecraft:max_health", MAX_HEALTH as f64);
    if data.health > 0.0 && alive {
        let _ = living.set_health(host, data.health.min(MAX_HEALTH));
    }
    let _ = living.set_attribute_base(host, "minecraft:scale", PICK_SCALE);
    let _ = CREATURE.set(host, Holder::Entity(id), data);
}

fn pause_ai(host: &mut dyn ServerHost, mob: MobRef, brain: &mut Brain, paused: bool) {
    if brain.ai_paused != paused {
        let _ = mob.set_ai_paused(host, paused);
        brain.ai_paused = paused;
    }
}

/// `setFlying`: in the air it has no gravity (its `travel` gives it none).
fn set_flying(host: &mut dyn ServerHost, entity: EntityRef, data: &mut CreatureData, brain: &mut Brain, flying: bool) {
    if data.has(flag::FLYING) != flying {
        data.set(flag::FLYING, flying);
        let _ = entity.set_no_gravity(host, flying);
        brain.velocity = entity.velocity(&*host).unwrap_or([0.0; 3]);
        brain.wanted = None;
    }
}

/// Ridden by its owner, or flying, the tick moves it: its velocity this tick (Ice and Fire moves
/// by it, then keeps nine tenths).
fn push(host: &mut dyn ServerHost, entity: EntityRef, brain: &mut Brain, v: [f64; 3]) {
    let _ = entity.set_velocity(host, v);
    brain.pushed = v;
    brain.velocity = [v[0] * 0.9, v[1] * 0.9, v[2] * 0.9];
}

/// One server tick of an amphithere, before its template's: Ice and Fire's `aiStep`, `tick`,
/// `positionRider` and the goal that moves it.
pub fn tick(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 || living.health(&*host).is_none_or(|h| h <= 0.0) {
        return;
    }
    let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let before = data.clone();
    let mut brain = take_brain(id);
    brain.ticks += 1;
    if !brain.started {
        brain.started = true;
        brain.rng = (id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        // A paused AI is saved with the entity, the flight that paused it is not.
        brain.ai_paused = mob.ai_paused(&*host).unwrap_or(false);
        brain.saved_health = data.health;
        brain.velocity = entity.velocity(&*host).unwrap_or([0.0; 3]);
        brain.last_pos = pos;
        let _ = entity.set_no_gravity(host, data.has(flag::FLYING));
        brain.sit_progress = if data.command == 1 { 20.0 } else { 0.0 };
    }
    // `checkFallDamage` does nothing: it never gathers a fall, nor lands one on its rider.
    let _ = entity.reset_fall_distance(host);
    let now = level.game_time(&*host).unwrap_or(0);
    let baby = living.baby(&*host).unwrap_or(false);
    let owner = living.owner(&*host);
    let tame = owner.is_some();
    let on_ground = entity.on_ground(&*host).unwrap_or(false);
    let over_air = is_air(&*host, level, [pos[0].floor() as i32, pos[1].floor() as i32 - 1, pos[2].floor() as i32]);
    data.set(flag::OVER_AIR, over_air);
    // The client draws its roll and tail swing only off the ground (`!onGround()`), but Horizon's
    // client keeps `on_ground` true for this mob even in flight: the server's goes to it here.
    data.set(flag::AIRBORNE, !on_ground);
    let player_rider = entity
        .passengers(&*host)
        .unwrap_or_default()
        .into_iter()
        .find(|p| kind_of(&*host, *p) == "minecraft:player");
    // `getControllingPassenger`: its owner on its back; anyone else is only carried.
    let controller = match (player_rider, owner) {
        (Some(r), Some(o)) if r.uuid(host) == Some(o) => Some(r),
        _ => None,
    };
    {
        let mut riders = RIDERS.lock().unwrap_or_else(|p| p.into_inner());
        match controller {
            Some(r) => riders.insert(id, r.id()),
            None => riders.remove(&id),
        };
    }
    data.set(flag::RIDDEN, player_rider.is_some());
    let mut target = mob.target(&*host);

    // Shot out of the sky: an untamed one in the air falls (`hurt`). Hurt by something, it
    // fights back (`AmphithereAIHurtByTarget`), its AI paused or not.
    let hits: Vec<(String, i32)> = {
        let mut h = HITS.lock().unwrap_or_else(|p| p.into_inner());
        let mine = h.iter().filter(|(v, _, _)| *v == id).map(|(_, t, c)| (t.clone(), *c)).collect();
        h.retain(|(v, _, _)| *v != id);
        mine
    };
    let mut attackers = Vec::new();
    for (damage_type, causing) in hits {
        if !tame && data.has(flag::FLYING) && !on_ground && is_projectile(&*host, &damage_type) {
            data.set(flag::FALLEN, true);
        }
        if causing > 0 {
            attackers.push(causing as u32);
        }
    }
    for a in attackers {
        if let Some(ae) = host.entity(a)
            && let Some(al) = host.living(ae)
            && Some(ae.id()) != controller.map(|c| c.id())
            && !(owner.is_some() && (ae.uuid(host) == owner || al.owner(&*host) == owner))
            && al.health(&*host).is_some_and(|h| h > 0.0)
            && !untouchable(host, ae)
        {
            let _ = mob.set_target(host, Some(al));
            target = Some(al);
        }
    }

    // ---- `aiStep` ----
    if let Some(t) = target {
        let te = t.entity();
        let player = kind_of(&*host, te) == "minecraft:player";
        let gone = t.health(&*host).is_none_or(|h| h <= 0.0)
            || te.position(&*host).is_none_or(|tp| dist2(tp, pos) > 48.0 * 48.0)
            || untouchable(host, te)
            || (player && level.difficulty(&*host) == Some("peaceful"))
            || baby
            || data.command == 1 && controller.is_none()
            || (owner.is_some() && te.uuid(host) == owner);
        if gone {
            let _ = mob.set_target(host, None);
            target = None;
        }
    }
    if brain.love > 0 {
        set_flying(host, entity, &mut data, &mut brain, false);
    }
    // Sitting follows the command, unless its owner rides it.
    let want_sit = data.command == 1 && controller.is_none();
    if data.has(flag::SITTING) != want_sit {
        data.set(flag::SITTING, want_sit);
        let mut nbt = Compound::new();
        nbt.insert("Sitting".into(), Tag::Byte(want_sit as i8));
        merge(host, entity, living, nbt);
    }
    if want_sit {
        let _ = mob.stop(host);
        // Hurt, its wolf stood up: the order holds (`aiStep` puts it back each tick).
        if brain.ticks % 20 == 0 && !super::template_sits(host, entity) {
            let mut nbt = Compound::new();
            nbt.insert("Sitting".into(), Tag::Byte(1));
            merge(host, entity, living, nbt);
        }
    }
    brain.ticks_flying = if over_air { brain.ticks_flying + 1 } else { 0 };
    if data.has(flag::FLYING) && on_ground {
        set_flying(host, entity, &mut data, &mut brain, false);
    }
    let sitting_pose = want_sit && !data.has(flag::FLYING);
    brain.sit_progress = if sitting_pose { (brain.sit_progress + 0.5).min(20.0) } else { (brain.sit_progress - 0.5).max(0.0) };
    brain.ticks_circling = if brain.flight == Flight::Circle { brain.ticks_circling + 1 } else { 0 };
    // A wild one ridden long enough gives in (`ridingTime`).
    match player_rider {
        Some(r) if !tame => {
            brain.riding_time += 1;
            if brain.riding_time > TAME_TIME
                && let Some(uuid) = r.uuid(host)
            {
                let mut nbt = Compound::new();
                nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(uuid).to_vec()));
                merge(host, entity, living, nbt);
                hearts(host, entity);
                if target.is_some_and(|t| t.entity().id() == r.id()) {
                    let _ = mob.set_target(host, None);
                    target = None;
                }
            }
        }
        Some(_) => {}
        None => brain.riding_time = 0,
    }
    let still = entity.velocity(&*host).is_none_or(|v| v[0].abs() < 0.05 && v[2].abs() < 0.05);
    brain.ticks_still = if still { brain.ticks_still + 1 } else { 0 };
    let can_move = controller.is_none() && brain.sit_progress == 0.0 && !want_sit;
    // Now and then on the ground it takes off (`random.nextInt(200) == 0`), never while carrying
    // anyone, nor before a fall's cooldown runs out; under the world it always does.
    if !data.has(flag::FLYING)
        && !baby
        && ((on_ground
            && chance(&mut brain.rng, 200)
            && now >= data.until
            && player_rider.is_none()
            && !mob.no_ai(&*host).unwrap_or(false)
            && can_move)
            || pos[1] < -1.0)
    {
        set_flying(host, entity, &mut data, &mut brain, true);
        brain.velocity[1] += 0.5;
    }
    if data.has(flag::FALLEN) && brain.flight != Flight::Fallen {
        brain.flight = Flight::Fallen;
    }
    if data.has(flag::FALLEN) && on_ground {
        set_flying(host, entity, &mut data, &mut brain, false);
        data.until = now + if tame { 50 } else { 12000 };
        data.set(flag::FALLEN, false);
    }
    if (data.has(flag::HOME) || data.command == 2) && brain.flight == Flight::Wander {
        brain.flight = Flight::Circle;
    }

    // ---- `tick` ----
    attacks(host, entity, living, mob, &mut data, &mut brain, target, pos, on_ground);
    if let Some(c) = controller {
        ridden(host, entity, living, mob, &mut data, &mut brain, c, on_ground, baby);
    } else {
        if let Some(r) = player_rider {
            // A wild one bites whoever rides it (`positionRider`); sneaking gets them off.
            if brain.anim == 0 && chance(&mut brain.rng, 15) {
                start_anim(&mut data, &mut brain, anim_id::BITE_RIDER);
            }
            if brain.anim == anim_id::BITE_RIDER && brain.anim_tick == 6 {
                let _ = r.hurt(host, "minecraft:mob_attack", 1.0, Some(entity), Some(entity));
            }
            let _ = r.reset_fall_distance(host);
        }
        if data.has(flag::FLYING) {
            pause_ai(host, mob, &mut brain, true);
            fly(host, entity, living, mob, &mut data, &mut brain, target, pos, owner, can_move);
        } else {
            pause_ai(host, mob, &mut brain, false);
            walk(host, entity, living, mob, &mut data, &mut brain, target, pos, owner, can_move, tame, baby, player_rider);
        }
    }
    brain.rider = player_rider.map(|r| r.id());
    brain.last_pos = pos;
    if brain.breed_cooldown > 0 {
        brain.breed_cooldown -= 1;
    }
    if brain.anim != 0 {
        brain.anim_tick += 1;
        if brain.anim_tick >= anim_length(brain.anim) {
            brain.anim = 0;
            brain.anim_tick = 0;
        }
    }
    if let Some(h) = living.health(&*host)
        && h > 0.0
        && ((h - brain.saved_health).abs() >= 1.0 || (brain.ticks % 100 == 0 && h != brain.saved_health))
    {
        data.health = h;
        brain.saved_health = h;
    }
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
    put_brain(id, brain);
}

/// A creative player or a spectator.
fn untouchable(host: &mut dyn ServerHost, e: EntityRef) -> bool {
    if kind_of(&*host, e) != "minecraft:player" {
        return false;
    }
    if e.spectator(&*host).unwrap_or(false) {
        return true;
    }
    let uuid = e.uuid(host).unwrap_or(0);
    host.player(uuid).is_some_and(|p| p.is_creative(&*host).unwrap_or(false))
}

/// Its strikes land as their animations run (`tick`): the bite seven ticks in, close by, with a
/// knock back; the wing blast from tick 6 to 21 within five blocks, at half its damage; the tail
/// whip seven ticks in. The blast and the whip throw the amphithere itself back, along the
/// target's offset with its x and z swapped, as Ice and Fire's code does.
#[allow(clippy::too_many_arguments)]
fn attacks(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, _mob: MobRef, data: &mut CreatureData, brain: &mut Brain, target: Option<LivingRef>, pos: [f64; 3], on_ground: bool) {
    if (brain.anim == anim_id::BITE || brain.anim == anim_id::BITE_RIDER) && brain.anim_tick == 1 {
        sound(host, entity, "iceandfire:amphithere_bite", 1.0, 1.0);
    }
    if brain.anim == anim_id::WING_BLAST && brain.anim_tick == 5 {
        sound(host, entity, "iceandfire:amphithere_gust", 1.0, 1.0);
    }
    let Some(t) = target else { return };
    let te = t.entity();
    let Some(tp) = te.position(&*host) else { return };
    let d2 = dist2(tp, pos);
    let damage = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(7.0) as i32;
    let recoil = |host: &mut dyn ServerHost, brain: &mut Brain| {
        let (mut d0, mut d1) = (tp[2] - pos[2], tp[0] - pos[0]);
        let mut r = brain.rng;
        while d1 * d1 + d0 * d0 < 1.0e-4 {
            d1 = (unit(&mut r) - unit(&mut r)) * 0.01;
            d0 = (unit(&mut r) - unit(&mut r)) * 0.01;
        }
        brain.rng = r;
        let len = (d0 * d0 + d1 * d1).sqrt();
        let (nx, nz) = (d0 / len * 0.5, d1 / len * 0.5);
        let v = entity.velocity(&*host).unwrap_or([0.0; 3]);
        let vy = if on_ground { (v[1] / 2.0 + 0.5).min(0.4) } else { v[1] };
        let nv = [v[0] / 2.0 - nx, vy, v[2] / 2.0 - nz];
        let _ = entity.set_velocity(host, nv);
        brain.velocity = nv;
    };
    if brain.anim == anim_id::BITE && brain.anim_tick == 7 && d2 < 10.0 {
        let yaw = entity.rotation(&*host).map(|r| r[0]).unwrap_or(0.0).to_radians() as f64;
        knockback(host, t, 0.6, yaw.sin(), -yaw.cos());
        let _ = te.hurt(host, "minecraft:mob_attack", damage as f32, Some(entity), Some(entity));
    }
    if brain.anim == anim_id::WING_BLAST && brain.anim_tick > 5 && brain.anim_tick < 22 && d2 < 25.0 {
        let _ = te.hurt(host, "minecraft:mob_attack", (damage / 2) as f32, Some(entity), Some(entity));
        recoil(host, brain);
    }
    if brain.anim == anim_id::TAIL_WHIP && brain.anim_tick == 7 && d2 < 10.0 {
        let _ = te.hurt(host, "minecraft:mob_attack", damage as f32, Some(entity), Some(entity));
        recoil(host, brain);
    }
    let _ = data;
}

/// `LivingEntity.knockback`: pushed by `strength` (less its resistance) away along (x, z).
fn knockback(host: &mut dyn ServerHost, t: LivingRef, strength: f64, x: f64, z: f64) {
    let strength = strength * (1.0 - t.attribute_value(&*host, "minecraft:knockback_resistance").unwrap_or(0.0));
    let len = (x * x + z * z).sqrt();
    if strength <= 0.0 || len < 1.0e-7 {
        return;
    }
    let te = t.entity();
    let v = te.velocity(&*host).unwrap_or([0.0; 3]);
    let (kx, kz) = (x / len * strength, z / len * strength);
    let vy = if te.on_ground(&*host).unwrap_or(false) { (v[1] / 2.0 + strength).min(0.4) } else { v[1] };
    let _ = te.set_velocity(host, [v[0] / 2.0 - kx, vy, v[2] / 2.0 - kz]);
}

/// `doHurtTarget`: in reach (its width doubled, squared, and its target's width: five blocks and
/// more) and with no strike running, it bites, or else blasts with its wings (always in the air)
/// or whips its tail.
fn strike(host: &mut dyn ServerHost, data: &mut CreatureData, brain: &mut Brain, t: LivingRef, pos: [f64; 3], baby: bool, flying: bool) {
    let Some(tp) = t.entity().position(&*host) else { return };
    let width = size(baby)[0] as f64;
    let tw = t.entity().dimensions(&*host).map(|d| d[0]).unwrap_or(0.6);
    let reach = (width * 2.0) * (width * 2.0) + tw;
    // Its own goal measures to the target's feet.
    if dist2(tp, pos) > reach {
        return;
    }
    if matches!(brain.anim, anim_id::BITE | anim_id::TAIL_WHIP | anim_id::WING_BLAST) {
        return;
    }
    let id = if chance(&mut brain.rng, 2) {
        anim_id::BITE
    } else if chance(&mut brain.rng, 2) || flying {
        anim_id::WING_BLAST
    } else {
        anim_id::TAIL_WHIP
    };
    start_anim(data, brain, id);
}

/// In the air, its own (`FlyMoveHelper` and the flight goals): a fight first, then its owner's
/// side when told to follow, then a wander to a spot no lower than it is, or circling a spot
/// near it (over its owner, over its home). Shot down, it drops.
#[allow(clippy::too_many_arguments)]
fn fly(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    mob: MobRef,
    data: &mut CreatureData,
    brain: &mut Brain,
    target: Option<LivingRef>,
    pos: [f64; 3],
    owner: Option<u128>,
    can_move: bool,
) {
    let Some(level) = entity.level(&*host) else { return };
    let baby = living.baby(&*host).unwrap_or(false);
    let mut v = brain.velocity;
    // Fallen or ordered down: it sinks (`FlightBehavior.NONE`), nose down when shot.
    if brain.flight == Flight::Fallen {
        v[1] -= 0.3;
        if data.has(flag::FALLEN) {
            v[1] -= 0.2;
        }
    }
    let owner_entity = owner.and_then(|o| host.player(o)).map(|p| p.entity());
    let owner_pos = owner_entity.and_then(|e| e.position(&*host));
    if can_move {
        // The goals that set where it flies, the higher first.
        if let Some(t) = target {
            // `AmphithereAIAttackMelee` in the air: at its target's eyes, slowly.
            if let Some(tp) = t.entity().position(&*host) {
                let eye = t.entity().eye_height(&*host).unwrap_or(1.6);
                brain.wanted = Some([tp[0], tp[1] + eye, tp[2]]);
                brain.speed = 0.1;
                let _ = mob.look_at(host, [tp[0], tp[1] + eye, tp[2]]);
                strike(host, data, brain, t, pos, baby, true);
            }
        } else if data.command == 2
            && let Some(op) = owner_pos
            && follow_owner(host, entity, mob, data, brain, pos, op, true)
        {
            // Following: `follow_owner` set where.
        } else if brain.flight != Flight::Fallen
            && let Some(at) = fly_food(host, entity, living, brain, pos)
        {
            // `AmphithereAITargetItems` is a target goal: it runs in the air too, and the flying
            // navigator takes it to the cocoa beans.
            brain.wanted = Some(at);
            brain.speed = 0.25;
        } else if brain.ticks % 2 == 0 {
            match brain.flight {
                Flight::Wander => {
                    // `AIFlyWander`: a new spot only once it has none (or has been still a while).
                    if brain.wanted.is_none() || brain.ticks_still >= 50 {
                        let p = block_of(pos);
                        let mut t = relative_to_ground(&*host, level, p[1], p[0] + rand_range(brain, 30) - 15, p[2] + rand_range(brain, 30) - 15, &mut brain.rng);
                        brain.orbit = None;
                        if !sees(&*host, level, entity, pos, t) {
                            t = relative_to_ground(&*host, level, p[1], p[0] + rand_range(brain, 30) - 15, p[2] + rand_range(brain, 30) - 15, &mut brain.rng);
                        }
                        if is_air(&*host, level, t) {
                            brain.wanted = Some([t[0] as f64 + 0.5, t[1] as f64 + 0.5, t[2] as f64 + 0.5]);
                            brain.speed = 0.25;
                        }
                    }
                }
                Flight::Circle => {
                    // `AIFlyCircle`: every other tick a new spot near it to circle, and the next
                    // point ten degrees on around it (over its owner when following, high over
                    // its home).
                    let p = block_of(pos);
                    let o = relative_to_ground(&*host, level, p[1], p[0] + rand_range(brain, 30) - 15, p[2] + rand_range(brain, 30) - 15, &mut brain.rng);
                    brain.orbit = Some(o);
                    let mut t = in_orbit(data, brain, owner_pos, o);
                    if !sees(&*host, level, entity, pos, t) {
                        t = in_orbit(data, brain, owner_pos, o);
                    }
                    if is_air(&*host, level, t) {
                        brain.wanted = Some([t[0] as f64 + 0.5, t[1] as f64 + 0.5, t[2] as f64 + 0.5]);
                        brain.speed = 0.25;
                    }
                }
                Flight::Fallen => {}
            }
        }
        // `FlyMoveHelper.tick`.
        let moved = [pos[0] - brain.last_pos[0], pos[2] - brain.last_pos[2]];
        let pushed = (brain.pushed[0].powi(2) + brain.pushed[2].powi(2)).sqrt();
        let went = (moved[0] * moved[0] + moved[1] * moved[1]).sqrt();
        if pushed > 0.15 && went < pushed * 0.3 {
            // It flew into a wall: it turns about and makes for a spot close by, slowly.
            if let Some([yaw, pitch]) = entity.rotation(&*host) {
                let _ = entity.set_rotation(host, yaw + 180.0, pitch);
            }
            brain.speed = 0.1;
            let p = block_of(pos);
            let t = relative_to_ground(&*host, level, p[1], p[0] + rand_range(brain, 15) - 7, p[2] + rand_range(brain, 15) - 7, &mut brain.rng);
            brain.wanted = Some([t[0] as f64, t[1] as f64, t[2] as f64]);
        }
        if let Some(w) = brain.wanted {
            let d = [w[0] - pos[0], w[1] - pos[1], w[2] - pos[2]];
            let d3 = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1.0e-6);
            if d3 < 6.0 && target.is_none() {
                if brain.flight == Flight::Wander && chance(&mut brain.rng, 30) {
                    brain.flight = Flight::Circle;
                } else if brain.flight == Flight::Circle && chance(&mut brain.rng, 5) && brain.ticks_circling > 150 {
                    brain.flight = Flight::Wander;
                }
                if data.has(flag::HOME) && brain.flight != Flight::Fallen || data.command == 2 {
                    brain.flight = Flight::Circle;
                }
            }
            if d3 < 1.0 && target.is_none() {
                brain.wanted = None;
                for c in v.iter_mut() {
                    *c *= 0.5;
                }
            } else {
                let k = 0.5 * brain.speed / d3;
                v[0] += d[0] * k;
                v[1] += d[1] * k;
                v[2] += d[2] * k;
                let horizontal = (d[0] * d[0] + d[2] * d[2]).sqrt();
                let pitch = -(d[1].atan2(horizontal).to_degrees()) as f32;
                let yaw = match target.and_then(|t| t.entity().position(&*host)) {
                    Some(tp) => (-(tp[0] - pos[0]).atan2(tp[2] - pos[2]).to_degrees()) as f32,
                    None => (-v[0].atan2(v[2]).to_degrees()) as f32,
                };
                let _ = entity.set_rotation(host, yaw, pitch);
                let _ = entity.set_head_yaw(host, yaw);
            }
        }
    }
    push(host, entity, brain, v);
}

fn rand_range(brain: &mut Brain, n: u64) -> i32 {
    (next(&mut brain.rng) % n) as i32
}

/// `getPositionRelativetoGround`: from its height down 6 to 11 blocks at (x, z); the first block
/// there that isn't air puts the spot as far ABOVE its height (Ice and Fire's `pos.above(yDown)`),
/// and none leaves it level with it.
fn relative_to_ground(host: &dyn ServerHost, level: LevelRef, y: i32, x: i32, z: i32, rng: &mut u64) -> [i32; 3] {
    let n = 6 + (next(rng) % 6) as i32;
    for d in 0..n {
        if !is_air(host, level, [x, y - d, z]) {
            return [x, y + d, z];
        }
    }
    [x, y, z]
}

/// `getPositionInOrbit`: ten degrees further round `orbit` (radius 10), or round its owner seven
/// blocks up (radius 5) when following, or its home thirty up (radius 30).
fn in_orbit(data: &CreatureData, brain: &mut Brain, owner_pos: Option<[f64; 3]>, orbit: [i32; 3]) -> [i32; 3] {
    let possible = brain.orbit_angle + 10.0;
    let (mut centre, mut radius) = ([orbit[0] as f64, orbit[1] as f64, orbit[2] as f64], 10.0f64);
    if data.command == 2 {
        if let Some(o) = owner_pos {
            let b = block_of(o);
            centre = [b[0] as f64, b[1] as f64 + 7.0, b[2] as f64];
            radius = 5.0;
        }
    } else if data.has(flag::HOME) {
        centre = [data.home[0] as f64, data.home[1] as f64 + 30.0, data.home[2] as f64];
        radius = 30.0;
    }
    let angle = (0.017_453_292_51 * possible) as f64;
    brain.orbit_angle = possible;
    block_of([centre[0] + radius * (std::f64::consts::PI + angle).sin(), centre[1], centre[2] + radius * angle.cos()])
}

/// `canBlockPosBeSeen`: nothing stands between its eyes and the spot's middle.
fn sees(host: &dyn ServerHost, level: LevelRef, entity: EntityRef, pos: [f64; 3], spot: [i32; 3]) -> bool {
    let eye = [pos[0], pos[1] + entity.eye_height(host).unwrap_or(1.0), pos[2]];
    let to = [spot[0] as f64 + 0.5, spot[1] as f64 + 0.5, spot[2] as f64 + 0.5];
    level.clip(host, eye, to, mod_api::ClipBlock::Collider, mod_api::ClipFluid::None).is_none_or(|h| h.miss)
}

/// `AmphithereAIFollowOwner` (minimum 10 blocks, maximum 2): every half second it heads for its
/// owner, or in the air five to twelve blocks over their eyes. Twelve blocks off it would come to
/// them, but Ice and Fire's check reads its owner's z as a height (`new BlockPos(i, j, k)` with
/// `j` the z), so it almost never does; ported as written. True while it follows.
#[allow(clippy::too_many_arguments)]
fn follow_owner(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, data: &CreatureData, brain: &mut Brain, pos: [f64; 3], op: [f64; 3], flying: bool) -> bool {
    if data.command != 2 || data.command == 1 {
        return false;
    }
    let d2 = dist2(op, pos);
    let following = brain.ground == Ground::Follow || brain.follow_target.is_some();
    if !following && d2 < 100.0 {
        return false;
    }
    if following && (d2 <= 4.0 || (!flying && mob.is_done(&*host).unwrap_or(true) && brain.follow_recalc < 9)) {
        brain.follow_target = None;
        return false;
    }
    let _ = mob.look_at(host, [op[0], op[1] + 1.62, op[2]]);
    brain.follow_recalc -= 1;
    if brain.follow_recalc <= 0 {
        brain.follow_recalc = 10;
        if flying {
            let up = 5.0 + rand_range(brain, 8) as f64;
            let w = [op[0], op[1] + 1.62 + up, op[2]];
            brain.wanted = Some(w);
            brain.speed = 0.25;
            brain.follow_target = Some(w);
        } else {
            let _ = mob.move_to(host, op, 1.0);
            brain.follow_target = Some(op);
        }
        if d2 >= 144.0 {
            teleport_as_written(host, entity, mob, op);
        }
    }
    true
}

/// The follow goal's teleport, with its swapped coordinates: the block at (x - 2, z - 2, y) is
/// tested for every one of the 25 cells.
fn teleport_as_written(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, op: [f64; 3]) {
    let Some(level) = entity.level(&*host) else { return };
    let (i, j, k) = (op[0].floor() as i32 - 2, op[2].floor() as i32 - 2, op[1].floor() as i32);
    let (min_y, max_y) = level.height(&*host).unwrap_or((-64, 320));
    let tested = [i, j, k];
    let solid_top = j >= min_y
        && j < max_y
        && level.has_collisions(&*host, [i as f64 + 0.2, j as f64 + 0.8, k as f64 + 0.2, i as f64 + 0.8, j as f64 + 0.99, k as f64 + 0.8]) == Some(true);
    let free = solid_top && is_air(&*host, level, [tested[0], tested[1] + 1, tested[2]]) && is_air(&*host, level, [tested[0], tested[1] + 2, tested[2]]);
    if !free {
        return;
    }
    for l in 0..=4 {
        for i1 in 0..=4 {
            if l < 1 || i1 < 1 || l > 3 || i1 > 3 {
                let _ = entity.teleport_to(host, [i as f64 + l as f64 + 0.5, k as f64, j as f64 + i1 as f64 + 0.5], None);
                let _ = mob.stop(host);
                return;
            }
        }
    }
}

/// On the ground (its template's AI running): its attack, following its owner, fleeing players
/// while wild, cocoa beans, courting, and a wander now and then.
#[allow(clippy::too_many_arguments)]
fn walk(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    mob: MobRef,
    data: &mut CreatureData,
    brain: &mut Brain,
    target: Option<LivingRef>,
    pos: [f64; 3],
    owner: Option<u128>,
    can_move: bool,
    tame: bool,
    baby: bool,
    player_rider: Option<EntityRef>,
) {
    brain.velocity = entity.velocity(&*host).unwrap_or([0.0; 3]);
    if !can_move {
        brain.ground = Ground::Idle;
        return;
    }
    // `AmphithereAIAttackMelee` on foot.
    if let Some(t) = target {
        brain.ground = Ground::Idle;
        let Some(tp) = t.entity().position(&*host) else { return };
        let d2 = dist2(tp, pos);
        let eye = t.entity().eye_height(&*host).unwrap_or(1.6);
        let _ = mob.look_at(host, [tp[0], tp[1] + eye, tp[2]]);
        brain.path_recalc -= 1;
        if brain.path_recalc <= 0 {
            brain.path_recalc = 4 + rand_range(brain, 7);
            if d2 > 1024.0 {
                brain.path_recalc += 10;
            } else if d2 > 256.0 {
                brain.path_recalc += 5;
            }
            if !mob.move_to(host, tp, 1.0) {
                brain.path_recalc += 15;
            }
        }
        strike(host, data, brain, t, pos, baby, false);
        return;
    }
    let done = mob.is_done(&*host).unwrap_or(true);
    // Its owner's side, when told to follow.
    let owner_pos = owner.and_then(|o| host.player(o)).and_then(|p| p.entity().position(&*host));
    if data.command == 2 && let Some(op) = owner_pos {
        if follow_owner(host, entity, mob, data, brain, pos, op, false) {
            brain.ground = Ground::Follow;
            return;
        }
    }
    if brain.ground == Ground::Follow {
        brain.ground = Ground::Idle;
    }
    // Love: to the nearest other in love within 8 blocks; three seconds close by and a baby of
    // its colour is born.
    if brain.love > 0 {
        brain.love -= 1;
        if court(host, entity, mob, data, brain, pos) {
            brain.ground = Ground::Court;
            return;
        }
    }
    match brain.ground {
        Ground::Flee | Ground::Wander | Ground::Food if !done => {
            if brain.ground == Ground::Flee
                && let Some(pe) = brain.flee_from.and_then(|f| host.entity(f))
                && let Some(pp) = pe.position(&*host)
            {
                let _ = mob.set_navigation_speed(host, if dist2(pp, pos) < 49.0 { 1.8 } else { 0.8 });
            }
            if brain.ground == Ground::Food && food(host, entity, living, mob, brain, pos, true) {
                return;
            }
            if brain.ground != Ground::Food {
                return;
            }
        }
        _ => brain.ground = Ground::Idle,
    }
    // `AmphithereAIFleePlayer` (wild, on foot): a player within 32 blocks, its own rider too.
    if !tame && brain.ticks % 2 == 0 && flee(host, entity, mob, brain, pos) {
        brain.ground = Ground::Flee;
        return;
    }
    let _ = player_rider;
    if brain.ticks % 2 == 0 && food(host, entity, living, mob, brain, pos, false) {
        brain.ground = Ground::Food;
        return;
    }
    // `AILandWander`: one tick in ten it strolls up to ten blocks.
    if chance(&mut brain.rng, 10) {
        for _ in 0..10 {
            let dx = rand_range(brain, 21) as f64 - 10.0;
            let dy = rand_range(brain, 15) as f64 - 7.0;
            let dz = rand_range(brain, 21) as f64 - 10.0;
            if mob.move_to(host, [pos[0].floor() + dx + 0.5, pos[1].floor() + dy, pos[2].floor() + dz + 0.5], 1.0) {
                brain.ground = Ground::Wander;
                break;
            }
        }
    }
}

/// `AmphithereAIFleePlayer`: the first player Ice and Fire's list gives within 32 blocks (6 up
/// or down) who isn't in creative sends it up to 20 blocks away.
fn flee(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, brain: &mut Brain, pos: [f64; 3]) -> bool {
    let Some(level) = entity.level(&*host) else { return false };
    let mut from = None;
    for p in level.online_players(&*host).unwrap_or_default() {
        let pe = p.entity();
        let Some(pp) = pe.position(&*host) else { continue };
        if (pp[0] - pos[0]).abs() > 32.0 + 1.25 || (pp[2] - pos[2]).abs() > 32.0 + 1.25 || (pp[1] - pos[1]).abs() > 6.0 + 1.25 {
            continue;
        }
        if untouchable(host, pe) {
            continue;
        }
        from = Some((pe.id(), pp));
        break;
    }
    let Some((pid, pp)) = from else { return false };
    let d = dist2(pp, pos);
    let away = [pos[0] - pp[0], pos[2] - pp[2]];
    let len = (away[0] * away[0] + away[1] * away[1]).sqrt().max(1.0e-3);
    for _ in 0..5 {
        let turn = (unit(&mut brain.rng) * 2.0 - 1.0) * 0.9;
        let (s, c) = turn.sin_cos();
        let dir = [(away[0] * c - away[1] * s) / len, (away[0] * s + away[1] * c) / len];
        let r = 10.0 + unit(&mut brain.rng) * 10.0;
        let spot = [pos[0] + dir[0] * r, pos[1], pos[2] + dir[1] * r];
        if dist2(spot, pp) > d && mob.move_to(host, spot, 0.8) {
            brain.flee_from = Some(pid);
            return true;
        }
    }
    false
}

/// [`food`] in the air: the cocoa beans it makes for (one try in twenty every other tick, as on
/// foot), eaten within a block (it heals 5); `None` while it has none to fly to.
fn fly_food(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, brain: &mut Brain, pos: [f64; 3]) -> Option<[f64; 3]> {
    if let Some(item) = brain.food.and_then(|id| host.entity(id)) {
        let at = item.position(&*host)?;
        if dist2(at, pos) >= 1.0 {
            return Some(at);
        }
        if let Some(ie) = host.item_entity(item)
            && let Some(s) = ie.stack(&*host)
        {
            match s.clone().shrink(1) {
                Some(rest) => {
                    let _ = ie.set_stack(host, rest);
                }
                None => {
                    let _ = item.discard(host);
                }
            }
        }
        sound(host, entity, "minecraft:entity.generic.eat", 1.0, 1.0);
        let _ = living.heal(host, 5.0);
        brain.food = None;
        return None;
    }
    brain.food = None;
    if brain.ticks % 2 != 0 || !chance(&mut brain.rng, 20) {
        return None;
    }
    let level = entity.level(&*host)?;
    let lo = [pos[0] - 32.0, pos[1] - 4.0, pos[2] - 32.0];
    let hi = [pos[0] + 32.0, pos[1] + 4.0, pos[2] + 32.0];
    let mut best: Option<(f64, EntityRef, [f64; 3])> = None;
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        let Some(ie) = host.item_entity(e) else { continue };
        if !ie.stack(&*host).is_some_and(|s| s.item().id(&*host) == HEAL_ITEM) {
            continue;
        }
        let Some(at) = e.position(&*host) else { continue };
        let d = dist2(at, pos);
        if best.as_ref().is_none_or(|(b, _, _)| d < *b) {
            best = Some((d, e, at));
        }
    }
    let (_, e, at) = best?;
    brain.food = Some(e.id());
    Some(at)
}

/// `AmphithereAITargetItems`: one tick in forty it walks to the nearest cocoa beans within 32
/// blocks (4 up or down), and eats them within a block: it heals 5.
#[allow(clippy::too_many_arguments)]
fn food(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, brain: &mut Brain, pos: [f64; 3], going: bool) -> bool {
    if going {
        let Some(item) = brain.food.and_then(|id| host.entity(id)) else { return false };
        let Some(ie) = host.item_entity(item) else { return false };
        let Some(at) = item.position(&*host) else { return false };
        if dist2(at, pos) < 1.0 {
            if let Some(s) = ie.stack(&*host) {
                match s.clone().shrink(1) {
                    Some(rest) => {
                        let _ = ie.set_stack(host, rest);
                    }
                    None => {
                        let _ = item.discard(host);
                    }
                }
            }
            sound(host, entity, "minecraft:entity.generic.eat", 1.0, 1.0);
            let _ = living.heal(host, 5.0);
            brain.food = None;
            return false;
        }
        return true;
    }
    if !chance(&mut brain.rng, 20) {
        return false;
    }
    let Some(level) = entity.level(&*host) else { return false };
    let lo = [pos[0] - 32.0, pos[1] - 4.0, pos[2] - 32.0];
    let hi = [pos[0] + 32.0, pos[1] + 4.0, pos[2] + 32.0];
    let mut best: Option<(f64, EntityRef)> = None;
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        let Some(ie) = host.item_entity(e) else { continue };
        if !ie.stack(&*host).is_some_and(|s| s.item().id(&*host) == HEAL_ITEM) {
            continue;
        }
        let Some(at) = e.position(&*host) else { continue };
        let d = dist2(at, pos);
        if best.as_ref().is_none_or(|(b, _)| d < *b) {
            best = Some((d, e));
        }
    }
    let Some((_, e)) = best else { return false };
    let Some(at) = e.position(&*host) else { return false };
    brain.food = Some(e.id());
    mob.move_to(host, at, 1.0)
}

/// `BreedGoal`: to the nearest other grown amphithere in love within 8 blocks; after three
/// seconds close by, a baby of this one's colour is born (`getBreedOffspring`), wild, and both
/// rest five minutes. True while it courts.
fn court(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, data: &CreatureData, brain: &mut Brain, pos: [f64; 3]) -> bool {
    let Some(level) = entity.level(&*host) else { return false };
    let lo = [pos[0] - 8.0, pos[1] - 8.0, pos[2] - 8.0];
    let hi = [pos[0] + 8.0, pos[1] + 8.0, pos[2] + 8.0];
    let mut mate: Option<(f64, EntityRef)> = None;
    for other in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if other.id() == entity.id() || kind_of(&*host, other) != TYPE {
            continue;
        }
        let in_love = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get(&other.id()).is_some_and(|b| b.love > 0);
        if !in_love || host.living(other).and_then(|l| l.baby(&*host)).unwrap_or(true) {
            continue;
        }
        let Some(op) = other.position(&*host) else { continue };
        let d2 = dist2(op, pos);
        if mate.as_ref().is_none_or(|(d, _)| d2 < *d) {
            mate = Some((d2, other));
        }
    }
    let Some((d2, other)) = mate else {
        brain.courting = 0;
        return false;
    };
    let op = other.position(&*host).unwrap_or(pos);
    let _ = mob.move_to(host, op, 1.0);
    brain.courting += 1;
    if brain.courting >= 60 && d2 < 9.0 {
        brain.courting = 0;
        brain.love = 0;
        brain.breed_cooldown = 6000;
        if let Some(b) = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&other.id()) {
            b.love = 0;
            b.courting = 0;
            b.breed_cooldown = 6000;
        }
        let mut nbt = Compound::new();
        nbt.insert("Age".into(), Tag::Int(-24000));
        nbt.insert("Tags".into(), Tag::List(vec![Tag::String(format!("iaf_variant_{}", data.variant).as_str().into())]));
        if let Some(dimension) = entity.level(&*host).map(|l| l.dimension_id().to_string()) {
            let _ = host.summon(&dimension, TYPE, pos, nbt);
        }
        hearts(host, entity);
    }
    true
}

/// Ridden by its owner (`tickRidden`, `travel`, `aiStep`): on foot it walks at half its speed;
/// jump lifts it off with a leap; in the air each tick adds a tenth of the input, two tenths up
/// on jump or down on X, and a tenth up or down as its rider looks up or down past 25 degrees,
/// and it keeps nine tenths of its speed. V bites what its rider looks at, every tick it is held.
#[allow(clippy::too_many_arguments)]
fn ridden(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain, rider: EntityRef, on_ground: bool, baby: bool) {
    let k = keys(rider.uuid(host).unwrap_or(0));
    let _ = rider.reset_fall_distance(host);
    pause_ai(host, mob, brain, true);
    let [yaw, pitch] = rider.rotation(&*host).unwrap_or([0.0, 0.0]);
    let _ = entity.set_rotation(host, yaw, pitch * 0.5);
    let _ = entity.set_head_yaw(host, yaw);
    let mut forward = if k & input::FORWARD != 0 { 0.98 } else if k & input::BACKWARD != 0 { -0.98 } else { 0.0 };
    if forward <= 0.0 {
        forward *= 0.25;
    }
    let strafe = 0.5 * if k & input::LEFT != 0 { 0.98 } else if k & input::RIGHT != 0 { -0.98 } else { 0.0 };
    // `isGoingUp` on the ground: it leaps into the air.
    if k & input::JUMP != 0 && !data.has(flag::FLYING) && !baby {
        set_flying(host, entity, data, brain, true);
        brain.velocity[1] += 1.0;
    }
    if data.has(flag::FLYING) {
        let mut v = brain.velocity;
        let [dx, dz] = crate::ride::move_relative(0.1, strafe, forward, yaw);
        v[0] += dx;
        v[2] += dz;
        v[1] += if k & input::JUMP != 0 { 0.2 } else if k & input::DOWN != 0 { -0.2 } else { 0.0 };
        if !on_ground {
            if pitch > 25.0 && v[1] > -1.0 {
                v[1] -= 0.1;
            }
            if pitch < -25.0 && v[1] < 1.0 {
                v[1] += 0.1;
            }
        }
        push(host, entity, brain, v);
    } else {
        let speed = living.attribute_value(&*host, "minecraft:movement_speed").unwrap_or(0.4) * 0.5;
        let friction = 0.6 * 0.91;
        let [dx, dz] = crate::ride::move_relative(speed * 0.216 / (friction * friction * friction), strafe, forward, yaw);
        let v = &mut brain.velocity;
        v[0] += dx;
        v[2] += dz;
        let fall = entity.velocity(&*host).map(|e| e[1]).unwrap_or(0.0);
        let _ = entity.set_velocity(host, [v[0], fall, v[2]]);
        v[0] *= friction;
        v[2] *= friction;
        v[1] = 0.0;
    }
    // V: `attack()` with its owner riding.
    if k & input::BITE != 0 {
        if brain.anim != anim_id::BITE {
            start_anim(data, brain, anim_id::BITE);
        }
        bite_ahead(host, entity, living, rider);
    }
}

/// `DragonUtils.riderLookingAtEntity` within 2.5 blocks of its rider's eyes (boxes widened by
/// two blocks, as Ice and Fire's are), hurt for its attack damage.
fn bite_ahead(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, rider: EntityRef) {
    let (Some(level), Some(eye), Some([yaw, pitch])) = (entity.level(&*host), rider.eye_position(&*host), rider.rotation(&*host)) else { return };
    let (dir, _) = look(yaw, pitch);
    let reach = 2.5;
    let lo = [eye[0] - 5.0, eye[1] - 5.0, eye[2] - 5.0];
    let hi = [eye[0] + 5.0, eye[1] + 5.0, eye[2] + 5.0];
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
        if !(-2.0..=reach + 2.0).contains(&along) {
            continue;
        }
        let off = [v[0] - dir[0] * along, v[1] - dir[1] * along, v[2] - dir[2] * along];
        if (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt() > 2.5 {
            continue;
        }
        if best.as_ref().is_none_or(|(d, _)| along < *d) {
            best = Some((along, target));
        }
    }
    if let Some((_, target)) = best {
        let damage = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(7.0) as i32;
        let _ = target.hurt(host, "minecraft:mob_attack", damage as f32, Some(entity), Some(entity));
    }
}

/// A click on an amphithere (`mobInteract`): cookies put a grown one in love and cocoa beans
/// heal a hurt one, for anyone; its owner sets its home with a dragon staff while sneaking, and
/// with an empty hand while sneaking tells it to wander, sit or follow; an empty hand mounts a
/// wild grown one, or its owner's. A lead and a name tag are the game's.
pub fn interact(host: &mut dyn ServerHost, id: u32, stack_in_hand: Option<&ItemStack>, hand: Hand) -> Option<InteractionResult> {
    let entity = host.entity(id)?;
    let living = host.living(entity)?;
    let player = host.players().acting_player()?;
    let item = stack_in_hand.map(|s| s.item().id(&*host)).unwrap_or_default();
    if matches!(item.as_str(), "minecraft:lead" | "minecraft:name_tag") {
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
    let mut brain = take_brain(id);
    let result = if item == BREED_ITEM {
        if !baby && brain.love == 0 && brain.breed_cooldown == 0 {
            brain.love = 600;
            sound(host, entity, "minecraft:entity.generic.eat", 1.0, 1.0);
            hearts(host, entity);
            use_one(host);
        }
        InteractionResult::Success
    } else if item == HEAL_ITEM && living.health(&*host).unwrap_or(0.0) < living.max_health(&*host).unwrap_or(MAX_HEALTH) {
        let _ = living.heal(host, 5.0);
        sound(host, entity, "minecraft:entity.generic.eat", 1.0, 1.0);
        use_one(host);
        InteractionResult::Success
    } else {
        let owned = living.owner(&*host) == Some(player.uuid());
        let sneaking = pe.is_shift_key_down(&*host).unwrap_or(false);
        if item == STAFF && owned {
            if sneaking {
                let pos = entity.block_position(&*host).unwrap_or([0; 3]);
                data.home = pos;
                data.set(flag::HOME, true);
                let args = pos.iter().map(|v| Text::literal(v.to_string())).collect();
                let _ = player.action_bar(host, Text::translate("amphithere.command.new_home", args));
            }
            InteractionResult::Success
        } else if sneaking && owned {
            if item.is_empty() {
                data.command = (data.command + 1) % 3;
                let _ = player.action_bar(host, Text::translate(format!("amphithere.command.{}", data.command), vec![]));
                sound(host, entity, "minecraft:entity.zombie.infect", 1.0, 1.0);
            }
            InteractionResult::Success
        } else if (living.owner(&*host).is_none() || owned) && !baby && item.is_empty() {
            if pe.vehicle(&*host).is_none() {
                let _ = pe.start_riding(host, entity, true);
            }
            InteractionResult::Success
        } else {
            InteractionResult::Fail
        }
    };
    put_brain(id, brain);
    let _ = CREATURE.set(host, Holder::Entity(id), data);
    Some(result)
}

/// An amphithere died.
pub fn on_death(id: u32) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    RIDERS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

// ---- villagers --------------------------------------------------------------------------------

/// A villager `victim` was attacked or targeted by `attacker`.
pub fn alarm(victim: u32, attacker: u32) {
    if victim != attacker && attacker != 0 {
        ALARMS.lock().unwrap_or_else(|p| p.into_inner()).push((victim, attacker));
    }
}

/// `ServerEvents.signalAmphithereAlarm`, each server tick for the villagers told: every amphithere
/// within 48 blocks of the villager turns on whoever went for it, unless that is an amphithere,
/// shares its owner, is its owner, or is a player in creative.
pub fn sound_alarms(host: &mut dyn ServerHost) {
    let alarms = std::mem::take(&mut *ALARMS.lock().unwrap_or_else(|p| p.into_inner()));
    for (victim, attacker) in alarms {
        let (Some(ve), Some(ae)) = (host.entity(victim), host.entity(attacker)) else { continue };
        let Some(al) = host.living(ae) else { continue };
        if kind_of(&*host, ae) == TYPE {
            continue;
        }
        let (Some(level), Some(vp)) = (ve.level(&*host), ve.position(&*host)) else { continue };
        let r = VILLAGER_SEARCH + 1.0;
        let lo = [vp[0] - r, vp[1] - r, vp[2] - r];
        let hi = [vp[0] + r, vp[1] + r, vp[2] + r];
        let player = kind_of(&*host, ae) == "minecraft:player";
        let attacker_owner = al.owner(&*host);
        let attacker_uuid = ae.uuid(host);
        let creative = player && untouchable(host, ae);
        for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
            if kind_of(&*host, e) != TYPE {
                continue;
            }
            let (Some(cl), Some(cm)) = (host.living(e), host.mob(e)) else { continue };
            let owner = cl.owner(&*host);
            if owner.is_some() && attacker_owner == owner {
                continue;
            }
            if player && (creative || attacker_uuid == owner) {
                continue;
            }
            let _ = cm.set_target(host, Some(al));
        }
    }
}

// ---- drawing ----------------------------------------------------------------------------------

/// `IFChainBuffer`'s yaw half: a variation that builds as the body turns and dies back after a
/// while, read with the partial tick.
#[derive(Clone, Copy, Default)]
struct Buffer {
    timer: i32,
    var: f32,
    prev: f32,
}

impl Buffer {
    /// `calculateChainFlapBuffer` (`head`: `calculateChainFlapBufferHead`, the head's turn with
    /// the other sign) and `calculateChainSwingBuffer` (`swing`: it settles at `decrement`, not
    /// 0, as Ice and Fire's does). True when the turn was sharp enough to flap the wings.
    fn step(&mut self, delta: f32, max: f32, buffer_time: i32, decrement: f32, divisor: f32, swing: bool) -> bool {
        self.prev = self.var;
        let mut flap = false;
        if (delta.abs() - 1.0).abs() > 0.01 && self.var.abs() < max {
            self.var += (delta / divisor).clamp(-max, max);
            flap = delta.abs() > 15.0;
        }
        let settle = if swing { decrement } else { 0.0 };
        if self.var > decrement || self.var < -decrement {
            if self.timer > buffer_time {
                self.var -= decrement * self.var.signum();
                if self.var.abs() < decrement {
                    self.var = settle;
                    self.timer = 0;
                }
            } else {
                self.timer += 1;
            }
        }
        flap
    }

    fn at(&self, partial: f32) -> f32 {
        (self.prev + (self.var - self.prev) * partial).to_radians()
    }
}

/// What the client keeps of each amphithere it draws: its eased poses (`groundProgress`,
/// `diveProgress`, `sitProgress`, `flapProgress`), its wings' flapping, the body's roll and the
/// tail's swing as it turns, and the animation it plays.
#[derive(Default)]
struct Look {
    ground: f32,
    dive: f32,
    sit: f32,
    flap: f32,
    flap_ticks: i32,
    roll: Buffer,
    tail: Buffer,
    last_y: Option<f64>,
    last_yaw: Option<f32>,
    last_head: Option<f32>,
    anim: u8,
    anim_start: f32,
    red: bool,
    speak_start: Option<f32>,
    on_ground: bool,
    /// Client ticks since first seen (`tickCount` for the flap every 200 ticks).
    ticks: u32,
    /// Its yaw this tick and the last: in flight without a rider its body is turned with it.
    yaw: f32,
    prev_yaw: f32,
    /// The animation the client tick last saw, and the ticks since it began: a wing blast holds
    /// it off the ground only while it plays.
    latch_anim: u8,
    latch_ticks: i32,
}

static LOOKS: LazyLock<Mutex<HashMap<u32, Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Each client tick: the poses of the amphitheres the client draws (`aiStep` on the client).
pub fn client_tick(host: &mut dyn ClientHost) {
    let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
    looks.retain(|id, _| super::seen(*id).is_some());
    for (id, look) in looks.iter_mut() {
        let data = super::seen(*id).unwrap_or_default();
        let Some(e) = host.entity(*id) else { continue };
        let (Some(pos), Some([yaw, _])) = (e.position(host), e.rotation(host)) else { continue };
        let head = e.head_yaw(host).unwrap_or(yaw);
        // The server's `onGround` (its own client copy stays true in flight).
        let on_ground = !data.has(flag::AIRBORNE);
        let vy = look.last_y.map_or(0.0, |y| pos[1] - y);
        look.last_y = Some(pos[1]);
        look.on_ground = on_ground;
        let over_air = data.has(flag::OVER_AIR);
        if data.anim != look.latch_anim {
            look.latch_anim = data.anim;
            look.latch_ticks = 0;
        } else {
            look.latch_ticks = look.latch_ticks.saturating_add(1);
        }
        let wing_blast = data.anim & 15 == anim_id::WING_BLAST && look.latch_ticks < anim_length(anim_id::WING_BLAST);
        let not_grounded = over_air || wing_blast;
        look.ground = if not_grounded { (look.ground - 2.0).max(0.0) } else { (look.ground + 2.0).min(20.0) };
        // `isFallen` is the server's alone: its client dives only when it sinks.
        let diving = over_air && vy <= -0.1;
        look.dive = if diving { (look.dive + 1.0).min(20.0) } else { (look.dive - 1.0).max(0.0) };
        let sitting = data.has(flag::SITTING) && !data.has(flag::FLYING);
        look.sit = if sitting { (look.sit + 0.5).min(20.0) } else { (look.sit - 0.5).max(0.0) };
        // The wings beat for a second when it climbs, now and then while it rises, or turns hard.
        let flapping = look.flap_ticks > 0;
        look.ticks = look.ticks.wrapping_add(1);
        if !flapping && (vy > 0.15 || vy > 0.0 && look.ticks % 200 == 0) && over_air {
            look.flap_ticks = 20;
        }
        look.prev_yaw = if look.last_yaw.is_some() { look.yaw } else { yaw };
        look.yaw = yaw;
        if !on_ground {
            let turned = if data.has(flag::RIDDEN) {
                let d = look.last_head.map_or(0.0, |h| head - h);
                look.roll.step(d, 40.0, 1, 2.0, 0.5, false)
            } else {
                let d = look.last_yaw.map_or(0.0, |y| y - yaw);
                look.roll.step(d, 70.0, 1, 2.0, 0.5, false)
            };
            if turned {
                look.flap_ticks = 20;
            }
        }
        let d = look.last_yaw.map_or(0.0, |y| y - yaw);
        look.tail.step(d, 70.0, 20, 5.0, 1.0, true);
        look.last_yaw = Some(yaw);
        look.last_head = Some(head);
        look.flap = if look.flap_ticks > 0 { (look.flap + 1.0).min(10.0) } else { (look.flap - 1.0).max(0.0) };
        if look.flap_ticks > 0 {
            look.flap_ticks -= 1;
        }
    }
}

/// `RenderAmphithere`: its colour's skin (blinking), at twice its model's size; a baby's body is
/// half that and its head half again as big.
pub struct AmphithereRenderer {
    model: Mutex<ModelPart>,
}

impl AmphithereRenderer {
    pub fn new() -> Self {
        AmphithereRenderer { model: Mutex::new(tabula::build(&model::PARTS, &model::POSE, model::TEX[0], model::TEX[1])) }
    }
}

/// `ModelAmphithere.setupAnim`.
#[allow(clippy::too_many_arguments)]
fn pose(walk: f32, amount: f32, age: f32, look: &Look, partial: f32, buffers: bool, anim: Option<(u8, f32)>) -> Vec<tabula::Pose> {
    use model::*;
    let mut a = Anim::new(&POSE);
    if let Some((id, t)) = anim {
        match id {
            anim_id::BITE => a.keyframes(&tables::BITE, t),
            anim_id::BITE_RIDER => a.keyframes(&tables::BITE_RIDER, t),
            anim_id::WING_BLAST => a.keyframes(&tables::WING_BLAST, t),
            anim_id::TAIL_WHIP => a.keyframes(&tables::TAIL_WHIP, t),
            anim_id::SPEAK => a.keyframes(&tables::SPEAK, t),
            _ => {}
        }
    }
    let (sw, si, sf, dw, di) = (0.4, 0.05, 0.2, 0.5, 0.5);
    let df = 0.5 * (look.flap / 10.0);
    let tail = [TAIL1, TAIL2, TAIL3, TAIL4];
    let body = [BODYUPPER, BODYLOWER, TAIL1, TAIL2, TAIL3, TAIL4];
    let neck = [NECK1, NECK2, NECK3];
    if look.ground >= 10.0 {
        a.chain_swing(&body, sw, 0.125, 2.0, walk, amount);
        a.chain_swing(&neck, sw, -dw, 4.0, walk, amount);
    }
    a.chain_wave(&neck, si, di * 0.15, 4.0, age, 1.0);
    a.chain_swing(&tail, si, di * 0.1, 2.0, age, 1.0);
    a.flap(WINGL, sf, df, false, 0.0, 0.0, age, 1.0);
    a.flap(WINGR, sf, -df, false, 0.0, 0.0, age, 1.0);
    a.flap(WINGL2, sf, df, false, 0.0, 0.0, age, 1.0);
    a.flap(WINGR2, sf, -df, false, 0.0, 0.0, age, 1.0);
    a.progress_rotations(&tables::DIVE, look.dive);
    a.progress_rotations(&tables::GROUND, look.ground);
    a.progress_position(BODYUPPER, look.ground, 0.0, 18.0, 0.0);
    a.progress_rotations(&tables::SIT, look.sit);
    if buffers {
        // The body rolls into a turn; its tail swings out of it.
        a.pose[BODYUPPER][5] += look.roll.at(partial);
        let swing = look.tail.at(partial) / 4.0;
        for t in tail {
            a.pose[t][4] += swing;
        }
    }
    a.pose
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

/// A baby's sizes: `BodyUpper` half size with its children, `Head` half again as big on its own
/// (its children unscaled by it); a grown one's all 1, the model being shared.
fn scale_for(root: &mut ModelPart, pose: &mut [tabula::Pose], baby: bool) {
    set_scale(root, model::BODYUPPER, if baby { 0.5 } else { 1.0 });
    set_scale(root, model::HEAD, if baby { 1.5 } else { 1.0 });
    for (i, part) in model::PARTS.iter().enumerate() {
        if part.parent == model::HEAD as i16 {
            set_scale(root, i, if baby { 1.0 / 1.5 } else { 1.0 });
            if baby {
                for c in &mut pose[i][0..3] {
                    *c /= 1.5;
                }
            }
        }
    }
}

impl EntityRenderer for AmphithereRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let data = super::seen(entity.id).unwrap_or_default();
        let Some(living) = entity.living else { return Ok(()) };
        let baby = living.is_baby;
        let (pose, buffers_on) = {
            let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
            // First seen: the animation it has now is no new one (it played while nobody watched).
            let look = looks.entry(entity.id).or_insert_with(|| Look { anim: data.anim, latch_anim: data.anim, latch_ticks: i32::MAX, ..Default::default() });
            if data.anim != look.anim {
                look.anim = data.anim;
                look.anim_start = entity.age;
            }
            if (super::spoke(entity.id) || living.has_red_overlay && !look.red && living.death_time <= 0.0) && look.speak_start.is_none() {
                look.speak_start = Some(entity.age);
            }
            look.red = living.has_red_overlay;
            let id = data.anim & 15;
            let t = entity.age - look.anim_start;
            let mut anim = None;
            if id != 0 && t >= 0.0 && t < anim_length(id) as f32 {
                anim = Some((id, t));
                // It speaks only when it plays nothing else (`NO_ANIMATION`).
                look.speak_start = None;
            } else if let Some(start) = look.speak_start {
                let t = entity.age - start;
                if t < anim_length(anim_id::SPEAK) as f32 {
                    anim = Some((anim_id::SPEAK, t));
                } else {
                    look.speak_start = None;
                }
            }
            let buffers = look.ground <= 0.0 && anim.map(|(i, _)| i) != Some(anim_id::WING_BLAST) && !look.on_ground;
            (pose(living.walk_animation_pos, living.walk_animation_speed, entity.age, look, entity.partial, buffers, anim), buffers)
        };
        let _ = buffers_on;
        let blink = (entity.age.floor() as i64).rem_euclid(50) > 40;
        let skin = format!("iceandfire:entity/amphithere/amphithere_{}{}", VARIANTS[(data.variant as usize).min(4)], if blink { "_blink" } else { "" });
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        // Off the ground with nobody on it, its body turns with its heading (`yBodyRot = getYRot()`
        // on the client).
        let body = LOOKS
            .lock()
            .ok()
            .and_then(|l| {
                l.get(&entity.id).filter(|k| k.last_yaw.is_some() && !k.on_ground && !data.has(flag::RIDDEN)).map(|k| {
                    let mut d = (k.yaw - k.prev_yaw) % 360.0;
                    if d >= 180.0 {
                        d -= 360.0;
                    }
                    if d < -180.0 {
                        d += 360.0;
                    }
                    k.prev_yaw + d * entity.partial
                })
            })
            .unwrap_or(living.body_rot);
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - body, [0.0; 3]);
        if living.death_time > 0.0 {
            let f = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.scale([2.0, 2.0, 2.0]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "amphithere model lock poisoned".to_string())?;
            let mut pose = pose;
            scale_for(&mut model, &mut pose, baby);
            tabula::apply(&mut model, &pose);
            draw.model_part(&model, &skin, tint)
        };
        draw.pop();
        if !drawn {
            return Err(format!("amphithere texture {skin} is missing"));
        }
        Ok(())
    }
}

/// A stack of an item, for the egg-free spawns.
#[allow(dead_code)]
fn item(host: &dyn ServerHost, id: &str) -> Option<ItemStack> {
    stack(host, id, 1)
}
