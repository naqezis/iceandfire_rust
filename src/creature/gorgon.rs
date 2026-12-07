//! Gorgons (`EntityGorgon`, `GorgonAIStareAttack`, `ModelGorgon`, `RenderGorgon` with
//! `LayerGorgonEyes`): the snake-haired keeper of the beach temples. It stares down what it
//! hunts, and whatever meets its eyes turns to stone where it stands; a player dies of it and
//! leaves a statue. A blind gorgon, or one whose prey is blind or blindfolded or proof against
//! stone, closes in and strikes with a poisoned grasp instead.
//!
//! It copies the zombie, so it counts as a monster; its goals are Ice and Fire's, it is never a
//! baby, picks nothing up, never drowns into a drowned, and wears a stone button so the zombie's
//! sun never sets it alight (a gorgon only keeps out of the sun). The stare is the port's own
//! goal in its tick; which of it and the melee goal it has is chosen when it takes a target
//! (`setTarget`), and its goal selector is changed between ticks, as the game asks.
use super::cockatrice::looking_at;
use super::{set_goals, stack, statue, CreatureData, CREATURE};
use crate::anim::Anim;
use crate::models::{gorgon as model, gorgon_anim};
use crate::tabula;
use mod_api::{
    ActiveEffect, BlockEntityDrawContext, Compound, EntityRef, EntityRenderState, EntityRenderer, EquipmentSlot,
    GoalSpec, Holder, LivingRef, MobRef, ModelPart, ParticleKey, ServerHost, SoundSource, Tag,
};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, OnceLock};

/// Gorgon bodies lying through their death, for the damage hook (which can't read the world).
static BODIES: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// Whether `id` is a gorgon's body: it takes no harm but the void's.
pub fn is_body(id: u32) -> bool {
    BODIES.lock().unwrap_or_else(|p| p.into_inner()).contains(&id)
}

/// A gorgon died (`living_death`, not cancelled). Ice and Fire's gorgon takes 200 ticks to die
/// (`tickDeath`): it slumps over 40, bleeds all the while, gives its experience at the end and
/// goes in a cloud. The game removes the dying one after 20, so a body takes its place: a still,
/// silent, unhurtable copy that lies through the rest. Its loot and death message are the dying
/// one's, at once, as in the original.
pub fn lie_down(host: &mut dyn ServerHost, id: u32, by_player: bool) {
    let Some(entity) = host.entity(id) else { return };
    let Ok(data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.has(super::flag::DEAD_BODY) || data.ready == 0 {
        return;
    }
    let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let Some(mut nbt) = entity.nbt(host) else { return };
    for key in [
        "UUID", "Passengers", "Motion", "Fire", "DeathTime", "HurtTime", "HurtByTimestamp", "active_effects",
        "ActiveEffects", "equipment", "ArmorItems", "HandItems", "leash", "Leash", "horizon:attachments", "Tags",
        "DeathLootTable",
    ] {
        nbt.remove(&key.into());
    }
    let max = host.living(entity).and_then(|l| l.max_health(&*host)).unwrap_or(50.0);
    nbt.insert("Health".into(), Tag::Float(max.to_bits()));
    for flag in ["PersistenceRequired", "NoAI", "Invulnerable", "Silent"] {
        nbt.insert(flag.into(), Tag::Byte(1));
    }
    let now = level.game_time(&*host).unwrap_or(0);
    let dimension = level.dimension_id().to_string();
    let Some(body) = host.summon(&dimension, TYPE, pos, nbt) else { return };
    let mut dead = data.clone();
    dead.flags = super::flag::DEAD_BODY | if by_player { super::flag::BODY_XP } else { 0 };
    dead.anim = 0;
    dead.anim_at = now;
    BODIES.lock().unwrap_or_else(|p| p.into_inner()).insert(body);
    let _ = CREATURE.set(host, Holder::Entity(body), dead);
}

/// One tick of a gorgon's body: blood about its feet, and at 200 ticks its experience (if a
/// player killed it) and a cloud as it goes.
fn body_tick(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, data: &CreatureData, brain: &mut Brain, pos: [f64; 3], now: i64) {
    BODIES.lock().unwrap_or_else(|p| p.into_inner()).insert(entity.id());
    let Some(level) = entity.level(&*host) else { return };
    if mob.no_ai(&*host) != Some(true) {
        let _ = mob.set_no_ai(host, true);
    }
    let width = entity.dimensions(&*host).map(|d| d[0] as f64).unwrap_or(0.8);
    if let Some(&key) = PARTICLE.get() {
        let mut options = mod_api::ParticleOptions::simple(key);
        options.color = [0.55, 0.0, 0.0, 1.0];
        options.scale = 1.0;
        for _ in 0..5 {
            let at = [pos[0] + unit(&mut brain.rng) * width * 2.0 - width, pos[1], pos[2] + unit(&mut brain.rng) * width * 2.0 - width];
            let _ = level.send_particles(host, &options, None, at, [0.0, 0.0, 0.0], 0.0, 1);
        }
    }
    if now - data.anim_at < 200 {
        return;
    }
    if data.has(super::flag::BODY_XP) {
        let _ = level.award_experience(host, pos[0], pos[1], pos[2], 30);
    }
    if let Some(cloud) = CLOUD.get() {
        let height = entity.dimensions(&*host).map(|d| d[1] as f64).unwrap_or(1.99);
        for _ in 0..20 {
            let at = [pos[0] + unit(&mut brain.rng) * width * 2.0 - width, pos[1] + unit(&mut brain.rng) * height, pos[2] + unit(&mut brain.rng) * width * 2.0 - width];
            let _ = level.send_particles(host, &mod_api::ParticleOptions::simple(*cloud), None, at, [0.02, 0.02, 0.02], 0.0, 1);
        }
    }
    BODIES.lock().unwrap_or_else(|p| p.into_inner()).remove(&entity.id());
    let _ = entity.discard(host);
}

/// `minecraft:cloud`, for a body's going.
pub static CLOUD: OnceLock<ParticleKey> = OnceLock::new();

pub const TYPE: &str = "iceandfire:gorgon";
const BLINDFOLD: &str = "iceandfire:blindfold";
/// `GorgonAIStareAttack`'s `maxAttackDistance`: 15 blocks, squared.
const STARE_RANGE2: f64 = 15.0 * 15.0;
/// Its `follow_range` (`Mob.createMobAttributes`): how far it looks for prey and keeps it.
const FOLLOW: f64 = 16.0;

pub mod anim_id {
    /// `ANIMATION_SCARE`, 30 ticks: its eyes on its prey's.
    pub const SCARE: u8 = 1;
    /// `ANIMATION_HIT`, 10 ticks: the poisoned grasp.
    pub const HIT: u8 = 2;
}

fn anim_length(id: u8) -> u32 {
    match id {
        anim_id::SCARE => 30,
        anim_id::HIT => 10,
        _ => 0,
    }
}

/// Which goals it has: none to fight with, its stare, or the melee goal.
mod mode {
    pub const IDLE: u8 = 0;
    pub const STARE: u8 = 1;
    pub const MELEE: u8 = 2;
}

/// Its own fields (`EntityGorgon`, `GorgonAIStareAttack`, its target goals).
struct Brain {
    rng: u64,
    /// `playerStatueCooldown`.
    statue_cooldown: i32,
    /// The animation it plays and how far (`getAnimation`, `getAnimationTick`).
    anim: u8,
    anim_tick: u32,
    /// `seeTime`, `strafingTime`, `strafingClockwise`, `strafingBackwards`.
    see_time: i32,
    strafe_time: i32,
    clockwise: bool,
    backwards: bool,
    /// The goals it should have, and those it has.
    mode: u8,
    applied: u8,
    /// The target its goals were chosen for.
    chosen_for: Option<u32>,
    /// The target its own target goals took, and whether that one must stay in sight; how long
    /// it has been out of sight (`unseenTicks`).
    taken: Option<(u32, bool)>,
    unseen: i32,
}

impl Brain {
    fn new(id: u32) -> Self {
        Brain {
            rng: mix(id as u64 ^ 0x6067_0000) | 1,
            statue_cooldown: 0,
            anim: 0,
            anim_tick: 0,
            see_time: 0,
            strafe_time: -1,
            clockwise: false,
            backwards: false,
            mode: mode::IDLE,
            applied: mode::IDLE,
            chosen_for: None,
            taken: None,
            unseen: 0,
        }
    }
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Its strikes since its last tick (`doHurtTarget`): gorgon, struck.
static STRUCK: LazyLock<Mutex<Vec<(u32, u32)>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// `minecraft:dust`, for its blood as it dies.
pub static PARTICLE: OnceLock<ParticleKey> = OnceLock::new();

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn next(rng: &mut u64) -> u64 {
    *rng = mix(*rng);
    *rng
}

fn unit(rng: &mut u64) -> f64 {
    (next(rng) >> 11) as f64 / (1u64 << 53) as f64
}

fn kind_of(host: &dyn mod_api::Host, e: EntityRef) -> String {
    e.kind(host).map(|k| k.id(host)).unwrap_or_default()
}

fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

fn has_effect(host: &dyn ServerHost, living: LivingRef, id: &str) -> bool {
    host.effect_key(id).is_some_and(|key| living.potion_affected(host, key))
}

/// `EntityGorgon.isBlindfolded`: a blindfold on its head, blind, or of the kinds that can't see
/// (`ServerEvents.isBlindMob`, entity tag `iceandfire:blinded`).
fn blindfolded(host: &dyn ServerHost, living: LivingRef) -> bool {
    living.equipment(host, EquipmentSlot::Head).is_some_and(|s| s.item().id(host) == BLINDFOLD)
        || has_effect(host, living, "minecraft:blindness")
        || host.entity_type_in_tag(&kind_of(host, living.entity()), "iceandfire:blinded")
}

/// `IBlacklistedFromStatues` that can't be turned to stone.
fn proof(host: &dyn ServerHost, e: EntityRef) -> bool {
    let kind = kind_of(host, e);
    crate::scepter::STATUE_PROOF.contains(&kind.as_str()) || (kind == super::cyclops::TYPE && super::cyclops::is_blind(e.id()))
}

/// A creative player or a spectator: no prey.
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

/// The goals of `m` (`registerGoals`, with the stare or the melee goal in).
fn goals(m: u8) -> Vec<(i32, GoalSpec)> {
    let mut g = vec![(1, GoalSpec::Float), (2, GoalSpec::RestrictSun), (3, GoalSpec::FleeSun { speed: 1.0 })];
    if m == mode::MELEE {
        g.push((3, GoalSpec::MeleeAttack { speed: 1.0, follow_unseen: false }));
    }
    if m != mode::STARE {
        // The stare (MOVE and LOOK, priority 3) holds these off while it runs; the port's stare
        // is no goal, so they go while it stares.
        g.push((5, GoalSpec::Stroll { speed: 1.0, interval: 20, water_avoiding: Some(0.001), swim: false, flying: false }));
        g.push((6, GoalSpec::LookAtPlayer { range: 8.0, probability: 1.0, only_horizontal: false, mobs: false, only: None }));
        g.push((6, GoalSpec::RandomLookAround));
    }
    g
}

/// A gorgon joined its level: never a baby, picking nothing up, the stone button on its head,
/// kept for good; Ice and Fire's goals.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 {
        data.ready = 1;
        // A gorgon a temple's template places was set up as a zombie is (`finalizeSpawn` for the
        // structure, which no hook hears).
        super::undo_zombie_setup(host, living);
        // The stone button it wears against the sun never drops.
        let mut nbt = Compound::new();
        let mut chances = Compound::new();
        chances.insert("head".into(), Tag::Float(0f32.to_bits()));
        nbt.insert("drop_chances".into(), Tag::Compound(chances));
        let _ = entity.merge_nbt(host, nbt);
        let _ = CREATURE.set(host, Holder::Entity(id), data.clone());
    }
    let _ = mob.set_baby(host, false);
    let _ = mob.set_can_pick_up_loot(host, false);
    let _ = mob.set_persistence_required(host);
    if living.equipment(&*host, EquipmentSlot::Head).is_none()
        && let Some(button) = stack(&*host, "minecraft:stone_button", 1)
    {
        let _ = living.set_equipment(host, EquipmentSlot::Head, Some(button));
    }
    set_goals(host, mob, &goals(mode::IDLE), &[(1, GoalSpec::HurtByTarget { alert: false })]);
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, Brain::new(id));
}

/// A gorgon died or left: forget it.
pub fn forget(id: u32) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

/// When the server stops.
pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    STRUCK.lock().unwrap_or_else(|p| p.into_inner()).clear();
    BODIES.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// A hit landed (`living_damage_post`): if a gorgon struck it, its next tick plays the strike.
pub fn struck(causing: u32, victim: u32, damage_type: &str) {
    if !damage_type.ends_with("mob_attack") {
        return;
    }
    if BRAINS.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&causing) {
        STRUCK.lock().unwrap_or_else(|p| p.into_inner()).push((causing, victim));
    }
}

fn start_anim(data: &mut CreatureData, brain: &mut Brain, id: u8, now: i64) {
    let counter = (data.anim >> 4).wrapping_add(1) & 15;
    data.anim = (counter << 4) | id;
    data.anim_at = now - brain.anim_tick as i64;
    if brain.anim == 0 {
        brain.anim_tick = 0;
        data.anim_at = now;
    }
    brain.anim = id;
}

/// Between ticks: each gorgon whose goals should change gets them (`setTarget`'s
/// `addGoal`/`removeGoal`), which a mob's own tick can't do to itself.
pub fn apply_goals(host: &mut dyn ServerHost) {
    let changes: Vec<(u32, u8)> = {
        let mut brains = BRAINS.lock().unwrap_or_else(|p| p.into_inner());
        brains
            .iter_mut()
            .filter(|(_, b)| b.mode != b.applied)
            .map(|(&id, b)| {
                b.applied = b.mode;
                (id, b.mode)
            })
            .collect()
    };
    for (id, m) in changes {
        let Some(mob) = host.entity(id).and_then(|e| host.mob(e)) else { continue };
        let plan = super::goals::Plan { goals: super::goals::Side::Replace { keep: &[], add: goals(m) }, targets: super::goals::Side::Leave };
        super::goals::apply(host, mob, &plan);
    }
}

/// One tick of a gorgon, before its template's: its target goals, the goal its target asks
/// for, its stare, and `EntityGorgon.aiStep`. Its brain is out of the table meanwhile, as
/// what it does may call back into the mod.
pub fn tick(host: &mut dyn ServerHost, id: u32) {
    let taken = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    let mut brain = taken.unwrap_or_else(|| Brain::new(id));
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
    let now = level.game_time(&*host).unwrap_or(0);
    let before = data.clone();
    if data.has(super::flag::DEAD_BODY) {
        body_tick(host, entity, mob, &data, brain, pos, now);
        return;
    }
    let health = living.health(&*host).unwrap_or(1.0);
    if health <= 0.0 {
        // Dying: its body (`lie_down`) bleeds and is drawn in its place.
        return;
    }
    if brain.statue_cooldown > 0 {
        brain.statue_cooldown -= 1;
    }
    let self_blind = has_effect(&*host, living, "minecraft:blindness");
    let mut target = mob.target(&*host);
    // Its target goals (`NearestAttackableTargetGoal`s of priority 3): the nearest player in
    // reach, seen or not, or else the nearest living thing it sees; each kept while it may be.
    // Without AI (`Mob.isNoAi`) no goal runs: it takes nobody, and its stare (`aiStep`, on its
    // target) finds none.
    target = if mob.no_ai(&*host) == Some(true) {
        if target.is_some() {
            let _ = mob.set_target(host, None);
        }
        brain.taken = None;
        None
    } else {
        keep_or_take(host, entity, living, mob, brain, pos, target)
    };
    // `setTarget`: a blind gorgon, or one after the blind, the blindfolded or the stone-proof,
    // fights hand to hand; else it stares.
    let tid = target.map(|t| t.entity().id());
    if tid.is_none() {
        brain.mode = mode::IDLE;
    }
    if tid != brain.chosen_for {
        brain.chosen_for = tid;
        brain.see_time = 0;
        brain.strafe_time = -1;
        if let Some(t) = target {
            let te = t.entity();
            let blind = self_blind || has_effect(&*host, t, "minecraft:blindness") || proof(&*host, te) || blindfolded(&*host, t);
            brain.mode = if blind { mode::MELEE } else { mode::STARE };
        }
    }
    // Its strikes since the last tick (`doHurtTarget`): blind, or at one that is or is
    // stone-proof, it grasps and poisons.
    let strikes: Vec<u32> = {
        let mut s = STRUCK.lock().unwrap_or_else(|p| p.into_inner());
        let mine: Vec<u32> = s.iter().filter(|(g, _)| *g == id).map(|(_, v)| *v).collect();
        s.retain(|(g, _)| *g != id);
        mine
    };
    for victim in strikes {
        let blindness = self_blind
            || target.is_some_and(|t| has_effect(&*host, t, "minecraft:blindness") || proof(&*host, t.entity()));
        if blindness {
            if brain.anim != anim_id::HIT {
                start_anim(&mut data, brain, anim_id::HIT, now);
            }
            if let Some(v) = host.entity(victim).and_then(|e| host.living(e))
                && let Some(key) = host.effect_key("minecraft:poison")
            {
                let _ = v.add_effect(host, &ActiveEffect::new(key, 100, 2, false, true, true));
            }
        }
    }
    if let Some(t) = target
        && brain.mode == mode::STARE
    {
        stare(host, entity, living, mob, brain, t, pos);
    }
    // `aiStep`.
    let target = mob.target(&*host);
    if let Some(t) = target {
        let te = t.entity();
        let blindness = self_blind || has_effect(&*host, t, "minecraft:blindness");
        if !blindness && kind_of(&*host, te) != "minecraft:player" {
            force_look(host, entity, te);
        }
        if looking_at(&*host, te, entity, 0.4)
            && let Some(tp) = te.position(&*host)
        {
            let eye = te.eye_height(&*host).unwrap_or(1.0);
            let _ = mob.look_at(host, [tp[0], tp[1] + eye, tp[2]]);
        }
    }
    if let Some(t) = target
        && looking_at(&*host, entity, t.entity(), 0.4)
        && looking_at(&*host, t.entity(), entity, 0.4)
        && !blindfolded(&*host, t)
    {
        let te = t.entity();
        let blindness = self_blind || has_effect(&*host, t, "minecraft:blindness") || proof(&*host, te);
        if !blindness {
            if brain.anim != anim_id::SCARE {
                let _ = level.play_sound(host, "iceandfire:gorgon_attack", pos, SoundSource::Hostile, 1.0, 1.0);
                start_anim(&mut data, brain, anim_id::SCARE, now);
            }
            if brain.anim == anim_id::SCARE && brain.anim_tick > 10 && brain.statue_cooldown == 0 {
                let _ = statue::build(host, te);
                brain.statue_cooldown = 40;
                if kind_of(&*host, te) == "minecraft:player" {
                    let _ = te.hurt(host, "iceandfire:gorgon", i32::MAX as f32, Some(entity), Some(entity));
                } else {
                    let _ = te.discard(host);
                }
                let _ = mob.set_target(host, None);
                brain.taken = None;
            }
        }
    }
    // `AnimationHandler.updateAnimations`.
    if brain.anim != 0 {
        if brain.anim_tick < anim_length(brain.anim) {
            brain.anim_tick += 1;
        }
        if brain.anim_tick >= anim_length(brain.anim) {
            brain.anim = 0;
            brain.anim_tick = 0;
        }
    }
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
}

/// `forcePreyToLook`: a mob it stares at looks back at it.
fn force_look(host: &mut dyn ServerHost, entity: EntityRef, prey: EntityRef) {
    let (Some(p), Some(pos)) = (host.mob(prey), entity.position(&*host)) else { return };
    let eye = entity.eye_height(&*host).unwrap_or(1.7);
    let _ = p.look_at(host, [pos[0], pos[1] + eye, pos[2]]);
}

/// Its two `NearestAttackableTargetGoal`s and their `TargetGoal.canContinueToUse`: what it took
/// is let go once it is gone, dead, out of reach, or (the one it must see) unseen for three
/// seconds; with nothing to fight, each tries one tick in five (`reducedTickDelay(10)`), the
/// player first.
#[allow(clippy::too_many_arguments)]
fn keep_or_take(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    mob: MobRef,
    brain: &mut Brain,
    pos: [f64; 3],
    target: Option<LivingRef>,
) -> Option<LivingRef> {
    if let Some(t) = target {
        let te = t.entity();
        let Some((taken, must_see)) = brain.taken else { return Some(t) };
        if taken != te.id() {
            // The hurt-by-target goal took this one; it keeps it.
            brain.taken = None;
            return Some(t);
        }
        let alive = t.health(&*host).is_some_and(|h| h > 0.0) && !super::is_dead_mob(te.id());
        let near = te.position(&*host).is_some_and(|tp| dist2(tp, pos) <= FOLLOW * FOLLOW);
        let mut keep = alive && near && !untouchable(host, te);
        if keep && must_see {
            if living.has_line_of_sight(&*host, te).unwrap_or(false) {
                brain.unseen = 0;
            } else {
                brain.unseen += 1;
                keep = brain.unseen <= 60;
            }
        }
        if keep {
            return Some(t);
        }
        brain.taken = None;
        let _ = mob.set_target(host, None);
        return None;
    }
    brain.taken = None;
    for must_see in [false, true] {
        if next(&mut brain.rng) % 5 != 0 {
            continue;
        }
        if let Some(t) = nearest(host, entity, living, pos, must_see) {
            let _ = mob.set_target(host, Some(t));
            brain.taken = Some((t.entity().id(), must_see));
            brain.unseen = 0;
            return Some(t);
        }
    }
    None
}

/// The nearest player within its follow range (four blocks up or down), or with `living_prey`
/// the nearest living thing it sees there that is no statue.
fn nearest(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, pos: [f64; 3], living_prey: bool) -> Option<LivingRef> {
    let level = entity.level(&*host)?;
    let lo = [pos[0] - FOLLOW, pos[1] - 4.0, pos[2] - FOLLOW];
    let hi = [pos[0] + FOLLOW, pos[1] + 4.0, pos[2] + FOLLOW];
    let mut best: Option<(f64, LivingRef)> = None;
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if e.id() == entity.id() || super::is_dead_mob(e.id()) {
            continue;
        }
        let kind = kind_of(&*host, e);
        if !living_prey && kind != "minecraft:player" {
            continue;
        }
        if kind == "minecraft:armor_stand" || untouchable(host, e) {
            continue;
        }
        let Some(l) = host.living(e) else { continue };
        if l.health(&*host).is_none_or(|h| h <= 0.0) {
            continue;
        }
        let Some(at) = e.position(&*host) else { continue };
        let d = dist2(at, pos);
        if d > FOLLOW * FOLLOW {
            continue;
        }
        if living_prey && !living.has_line_of_sight(&*host, e).unwrap_or(false) {
            continue;
        }
        if best.as_ref().is_none_or(|(b, _)| d < *b) {
            best = Some((d, l));
        }
    }
    best.map(|(_, l)| l)
}

/// `GorgonAIStareAttack.tick`, as a bow-drawing skeleton keeps its range: it closes in until it
/// has seen its prey for a second within 15 blocks, then stands, sidestepping and backing off or
/// coming on to keep between a quarter and three quarters of that range, eyes on it.
#[allow(clippy::too_many_arguments)]
fn stare(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, brain: &mut Brain, t: LivingRef, pos: [f64; 3]) {
    let te = t.entity();
    if super::is_dead_mob(te.id()) {
        let _ = mob.set_target(host, None);
        brain.taken = None;
        let _ = mob.stop(host);
        return;
    }
    let Some(tp) = te.position(&*host) else { return };
    let eye = te.eye_height(&*host).unwrap_or(1.0);
    let look = [tp[0], tp[1] + eye, tp[2]];
    let _ = mob.look_at(host, look);
    let d0 = dist2(pos, tp);
    let sees = living.has_line_of_sight(&*host, te).unwrap_or(false);
    if sees != (brain.see_time > 0) {
        brain.see_time = 0;
    }
    if sees {
        brain.see_time += 1;
    } else {
        brain.see_time -= 1;
    }
    if d0 <= STARE_RANGE2 && brain.see_time >= 20 {
        let _ = mob.stop(host);
        brain.strafe_time += 1;
    } else {
        if mob.is_done(&*host).unwrap_or(true) || brain.strafe_time >= 0 || entity.tick_count(&*host).unwrap_or(0) % 5 == 0 {
            let _ = mob.move_to(host, tp, 1.0);
        }
        brain.strafe_time = -1;
    }
    if brain.strafe_time >= 20 {
        if unit(&mut brain.rng) < 0.3 {
            brain.clockwise = !brain.clockwise;
        }
        if unit(&mut brain.rng) < 0.3 {
            brain.backwards = !brain.backwards;
        }
        brain.strafe_time = 0;
    }
    if brain.strafe_time > -1 {
        if d0 > STARE_RANGE2 * 0.75 {
            brain.backwards = false;
        } else if d0 < STARE_RANGE2 * 0.25 {
            brain.backwards = true;
        }
        sidestep(host, entity, living, pos, tp, if brain.backwards { -0.5 } else { 0.5 }, if brain.clockwise { 0.5 } else { -0.5 });
    }
    if kind_of(&*host, te) != "minecraft:player" {
        force_look(host, entity, te);
    }
}

/// `MoveControl.strafe(forward, right)` (no such control is open to the port): facing its prey,
/// it pushes itself as its walk would, at a quarter of its speed, unless the step leads off
/// what it can walk on, when it goes straight ahead.
fn sidestep(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, pos: [f64; 3], tp: [f64; 3], forward: f32, right: f32) {
    let yaw = ((tp[2] - pos[2]).atan2(tp[0] - pos[0]).to_degrees() - 90.0) as f32;
    let pitch = entity.rotation(&*host).map(|r| r[1]).unwrap_or(0.0);
    let _ = entity.set_rotation(host, yaw, pitch);
    if !entity.on_ground(&*host).unwrap_or(true) {
        return;
    }
    let speed = 0.25 * living.attribute_value(&*host, "minecraft:movement_speed").unwrap_or(0.25) as f32;
    let (mut f, mut r) = (forward, right);
    let n = (f * f + r * r).sqrt().max(1.0);
    let k = speed / n;
    let (s, c) = (yaw.to_radians().sin(), yaw.to_radians().cos());
    let (fx, fz) = (f * k, r * k);
    let (dx, dz) = (fx * c - fz * s, fz * c + fx * s);
    if !walkable(host, entity, [pos[0] + dx as f64, pos[1], pos[2] + dz as f64]) {
        f = 1.0;
        r = 0.0;
    }
    // `moveRelative` of the input (right, forward) at the speed its ground allows
    // (`getFrictionInfluencedSpeed`: 0.216 / 0.546³ on ordinary ground).
    let accel = speed * 1.327;
    let len = (f * f + r * r).sqrt();
    let (ix, iz) = if len > 1.0 { (r / len, f / len) } else { (r, f) };
    let (ix, iz) = (ix * accel, iz * accel);
    let push = [(ix * c - iz * s) as f64, 0.0, (iz * c + ix * s) as f64];
    let _ = entity.push(host, push);
}

/// Whether the block at `at` is one to walk in: free, with something under it.
fn walkable(host: &mut dyn ServerHost, entity: EntityRef, at: [f64; 3]) -> bool {
    let Some(level) = entity.level(&*host) else { return true };
    let feet = [at[0].floor() as i32, at[1].floor() as i32, at[2].floor() as i32];
    let below = [feet[0], feet[1] - 1, feet[2]];
    let solid = |p: [i32; 3]| level.block_state(&*host, p).and_then(|s| host.block_state_string(s)).is_some_and(|s| {
        !s.contains(":air") && !s.contains("water") && !s.contains("lava")
    });
    solid(below) && !solid(feet)
}

// ---- drawing ----------------------------------------------------------------------------------

/// The client's memory of each gorgon's animation.
#[derive(Default)]
struct Look {
    anim: u8,
}

static LOOKS: LazyLock<Mutex<HashMap<u32, Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// `RenderGorgon`: its passive skin, the active one while it stares, the beheaded one dying;
/// its eyes alight while it stares or strikes (`LayerGorgonEyes`); at 0.85 its model's size.
pub struct GorgonRenderer {
    model: Mutex<ModelPart>,
}

impl GorgonRenderer {
    pub fn new() -> Self {
        GorgonRenderer { model: Mutex::new(tabula::build(&model::PARTS, &model::POSE, model::TEX[0], model::TEX[1])) }
    }
}

/// `ModelGorgon.setupAnim` (and `animate`).
#[allow(clippy::too_many_arguments)]
fn pose(walk: f32, amount: f32, age: f32, yaw: f32, pitch: f32, death: f32, anim: Option<(u8, f32)>) -> Vec<tabula::Pose> {
    use model::*;
    let mut a = Anim::new(&POSE);
    if let Some((id, t)) = anim {
        match id {
            anim_id::SCARE => a.keyframes(&gorgon_anim::SCARE, t),
            anim_id::HIT => a.keyframes(&gorgon_anim::HIT, t),
            _ => {}
        }
    }
    let (speed_walk, speed_idle, degree_walk, degree_idle) = (0.6, 0.05, 1.0, 0.5);
    let tail = [TAIL_4, TAIL_5, TAIL_6, TAIL_7, TAIL_8, TAIL_9];
    a.chain_flap(&tail, speed_walk, degree_walk * 0.75, -3.0, walk, amount);
    a.walk(RIGHT_ARM, speed_idle * 1.5, degree_idle * 0.4, false, 2.0, -0.3, age, 1.0);
    a.walk(LEFT_ARM, speed_idle * 1.5, degree_idle * 0.4, true, 2.0, 0.3, age, 1.0);
    a.flap(RIGHT_ARM, speed_idle * 1.5, degree_idle * 0.2, false, 2.0, 0.2, age, 1.0);
    a.flap(LEFT_ARM, speed_idle * 1.5, degree_idle * 0.2, true, 2.0, 0.2, age, 1.0);
    // The arms swing with its walk, set outright.
    a.pose[RIGHT_ARM][3] = (walk * 0.6662 + std::f32::consts::PI).cos() * 2.0 * amount * 0.5;
    a.pose[LEFT_ARM][3] = (walk * 0.6662).cos() * 2.0 * amount * 0.5;
    let f12 = (-1.29f32.to_radians() + amount).clamp(0.0, 20f32.to_radians());
    a.pose[TAIL_1][3] = f12;
    a.pose[TAIL_3][3] -= f12;
    a.pose[HEAD][3] -= f12;
    let snakes: [[usize; 3]; 14] = [
        [SNAKEBASEL1, SNAKEBODYL1, SNAKEHEADL1],
        [SNAKEBASEL2, SNAKEBODYL2, SNAKEHEADL2],
        [SNAKEBASEL3, SNAKEBODYL3, SNAKEHEADL3],
        [SNAKEBASEL4, SNAKEBASEL4, SNAKEBASEL4],
        [SNAKEBASER1, SNAKEBODYR1, SNAKEHEADR1],
        [SNAKEBASER2, SNAKEBODYR2, SNAKEHEADR2],
        [SNAKEBASER3, SNAKEBODYR3, SNAKEHEADR3],
        [SNAKEBASER4, SNAKEBODYR4, SNAKEHEADR4],
        [SNAKEBASER5, SNAKEBASER5, SNAKEBASER5],
        [SNAKEBASER6, SNAKEBASER6, SNAKEBASER6],
        [SNAKEBASER7, SNAKEBASER7, SNAKEBASER7],
        [SNAKEBASEL5, SNAKEBASEL5, SNAKEBASEL5],
        [SNAKEBASEL6, SNAKEBASEL6, SNAKEBASEL6],
        [SNAKEBASEL7, SNAKEBASEL7, SNAKEBASEL7],
    ];
    for chain in &snakes {
        a.chain_flap(chain, speed_idle, degree_idle * 0.75, -3.0, age, 1.0);
        a.chain_swing(chain, speed_idle, degree_idle * 0.75, -3.0, age, 1.0);
    }
    a.face_target(yaw, pitch, 1.0, &[HEAD]);
    // Dying: it slumps over its tail.
    let d = death;
    let r = f32::to_radians;
    a.progress_rotation(TAIL_1, d, r(5.0), r(57.0), 0.0);
    a.progress_position(TAIL_1, d, -5.0, 22.0, -4.0);
    a.progress_rotation(TAIL_2, d, r(18.0), r(-54.0), 0.0);
    a.progress_rotation(BODY, d, r(-9.0), r(36.0), 0.0);
    a.progress_rotation(RIGHT_ARM, d, 0.0, 0.0, r(20.0));
    a.progress_rotation(LEFT_ARM, d, 0.0, 0.0, r(-20.0));
    a.pose
}

/// Shows or hides the part named `name` under `root`.
fn show(root: &mut ModelPart, name: &str, visible: bool) -> bool {
    for (n, child) in root.children_mut() {
        if n == name {
            child.visible = visible;
            return true;
        }
        if show(child, name, visible) {
            return true;
        }
    }
    false
}

impl EntityRenderer for GorgonRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(living) = entity.living else { return Ok(()) };
        let data = super::seen(entity.id).unwrap_or_default();
        let game_time = draw.game_time();
        let anim = {
            let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
            let look = looks.entry(entity.id).or_default();
            if data.anim != look.anim {
                look.anim = data.anim;
            }
            let id = data.anim & 15;
            let t = crate::creature::elapsed(game_time, data.anim_at, entity.partial);
            (id != 0 && t >= 0.0 && t < anim_length(id) as f32).then_some((id, t))
        };
        let scaring = anim.is_some_and(|(id, _)| id == anim_id::SCARE);
        // The dying one is not drawn: its body (`lie_down`) lies in its place, dying over its
        // own 200 ticks, counted from when it fell.
        let body = data.has(super::flag::DEAD_BODY);
        if !body && living.death_time > 0.0 {
            return Ok(());
        }
        let death_ticks = if body { crate::creature::elapsed(game_time, data.anim_at, entity.partial).max(0.0) } else { 0.0 };
        let dying = body;
        let skin = if scaring {
            "iceandfire:entity/gorgon/gorgon_active"
        } else if dying {
            "iceandfire:entity/gorgon/gorgon_decapitated"
        } else {
            "iceandfire:entity/gorgon/gorgon_passive"
        };
        // `ModelGorgon`: it slumps over its first 40 ticks (`min(40, deathTime) / 2`).
        let death = death_ticks.min(40.0) / 2.0;
        let pose = pose(living.walk_animation_pos, living.walk_animation_speed, entity.age, living.y_rot, living.x_rot, death, anim);
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        let light = draw.light();
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if dying {
            let f = ((death_ticks - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.scale([0.85, 0.85, 0.85]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "gorgon model lock poisoned".to_string())?;
            tabula::apply(&mut model, &pose);
            show(&mut model, "Neck", !dying);
            let drawn = draw.model_part(&model, skin, tint);
            if anim.is_some() {
                draw.set_light(0xF0F0);
                draw.model_part(&model, "iceandfire:entity/gorgon/gorgon_eyes", 0xFFFFFF);
                draw.set_light(light);
            }
            drawn
        };
        draw.pop();
        if !drawn {
            return Err(format!("gorgon texture {skin} is missing"));
        }
        Ok(())
    }
}

/// The gorgon's size (`sized(0.8F, 1.99F)`), its eyes at 0.85 of its height.
pub const SIZE: [f32; 3] = [0.8, 1.99, 1.99 * 0.85];
