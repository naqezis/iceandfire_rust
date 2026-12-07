//! Hydras (`EntityHydra` with its heads `EntityHydraHead`, `EntityHydraBreath`, `ModelHydraBody`,
//! `ModelHydraHead`, `RenderHydra`, `LayerHydraHead`, `ParticleHydraBreath`, `ParticleBlood`): the
//! many-headed beasts of the swamp caves. Each head bites what comes within six blocks or spits
//! poison at what is farther; a head hurt enough is cut off and grows back as two, unless the
//! hydra burns; it cannot die while it has more than one head.
//!
//! It copies the wolf, whose goals give way to the vanilla goals Ice and Fire gives it
//! (`registerGoals`); its nearest-prey goal, which takes any living thing that is no monster, and
//! its heads run in its tick. Its heads are no entities: their places are worked out as
//! `EntityMutlipartPart` puts them, for the spit and for which head a blow lands on. What it keeps:
//! `variant` its colour, `count` its heads, `command` its cut-off head plus one (0 for none),
//! `level` the heads that strike and `parts` those that breathe (both for the client), `anim` the
//! head that last spoke.
use super::{CreatureData, CREATURE};
use crate::anim::Anim;
use crate::models::{hydra_body as body_model, hydra_head as head_model};
use crate::tabula;
use mod_api::{
    ActiveEffect, BlockEntityDrawContext, ClientHost, Compound, EntityRef, EntityRenderState, EntityRenderer, Hand, Holder,
    InteractionResult, ItemStack, LevelRef, LivingRef, ModelPart, ParticleKey, ParticleOptions, ServerHost,
    SoundSource, Tag,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};

pub const TYPE: &str = "iceandfire:hydra";
/// `sized(2.8F, 1.39F)`, its eyes at 0.85 of its height.
pub const SIZE: [f32; 3] = [2.8, 1.39, 1.39 * 0.85];
/// The wolf's 0.6 x 0.85 box to the client, times this: 2.8 x 3.97.
pub const PICK_SCALE: f64 = 2.8 / 0.6;
/// `hydraMaxHealth`.
pub const MAX_HEALTH: f32 = 250.0;
const FOLLOW: f64 = 16.0;
pub const HEADS: usize = 9;
/// `headDamageThreshold`: `max(5, hydraMaxHealth * 0.08)`.
const THRESHOLD: f32 = 20.0;
/// `ROTATE`: each head's angle in degrees, by the number of heads.
const ROTATE: [[f32; 9]; 9] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [10.0, -10.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [10.0, 0.0, -10.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [25.0, 10.0, -10.0, -25.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [30.0, 15.0, 0.0, -15.0, -30.0, 0.0, 0.0, 0.0, 0.0],
    [40.0, 25.0, 5.0, -5.0, -25.0, -40.0, 0.0, 0.0, 0.0],
    [40.0, 30.0, 15.0, 0.0, -15.0, -30.0, -40.0, 0.0, 0.0],
    [45.0, 30.0, 20.0, 5.0, -5.0, -20.0, -30.0, -45.0, 0.0],
    [50.0, 37.0, 25.0, 15.0, 0.0, -15.0, -25.0, -37.0, -50.0],
];
/// `LayerHydraHead.TRANSLATE`: each head drawn so far aside (times half a block).
const TRANSLATE: [[f32; 9]; 9] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-0.15, 0.15, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-0.3, 0.0, 0.3, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-0.4, -0.1, 0.1, 0.4, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-0.5, -0.2, 0.0, 0.2, 0.5, 0.0, 0.0, 0.0, 0.0],
    [-0.7, -0.4, -0.2, 0.2, 0.4, 0.7, 0.0, 0.0, 0.0],
    [-0.7, -0.4, -0.2, 0.0, 0.2, 0.4, 0.7, 0.0, 0.0],
    [-0.6, -0.4, -0.2, -0.1, 0.1, 0.2, 0.4, 0.6, 0.0],
    [-0.6, -0.4, -0.2, -0.1, 0.0, 0.1, 0.2, 0.4, 0.6],
];
const SKINS: [&str; 3] = ["iceandfire:entity/hydra/hydra_0", "iceandfire:entity/hydra/hydra_1", "iceandfire:entity/hydra/hydra_2"];
const EYES: &str = "iceandfire:entity/hydra/hydra_eyes";

/// `particle_key`s: `iceandfire:hydra_breath`, `iceandfire:blood`, `minecraft:bubble`.
pub static PARTICLES: OnceLock<[ParticleKey; 3]> = OnceLock::new();

/// Set while a hydra hurts with its own heads or spit, so that the template's strike, which it
/// never makes (`doHurtTarget` returns false), can be told from them.
static OWN_HIT: AtomicBool = AtomicBool::new(false);

#[derive(Default)]
struct Brain {
    started: bool,
    rng: u64,
    ticks: u64,
    striking: [bool; HEADS],
    strike_progress: [f32; HEADS],
    breathing: [bool; HEADS],
    breath_ticks: [i32; HEADS],
    strike_cooldown: i32,
    breath_cooldown: i32,
    prev_heads: usize,
    regrow: i32,
    /// `onlyRegrowOneHeadNotTwo`.
    only_one: bool,
    /// The target its nearest-prey goal took (the hurt-by goal's is the game's), and how long it
    /// has been out of sight.
    taken: Option<u32>,
    unseen: i32,
    saved_health: f32,
    /// `ambientSoundTime`.
    ambient: i32,
}

/// What a blow on a hydra needs before its next tick, kept apart from its brain (which a tick
/// holds): its health and heads (to keep it from dying while it has more than one), the head
/// last hit, each head's damage, and the blows since its last tick (who, how much).
#[derive(Default)]
struct Hits {
    health: f32,
    heads: usize,
    last_head: usize,
    damage: [f32; HEADS],
    blows: Vec<(i32, f32)>,
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static HITS: LazyLock<Mutex<HashMap<u32, Hits>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// The hydras whose cry was heard: one of their heads opens its jaws.
static SPEAKS: LazyLock<Mutex<Vec<u32>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// The poison spit in flight.
static BREATHS: LazyLock<Mutex<Vec<Breath>>> = LazyLock::new(|| Mutex::new(Vec::new()));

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

fn kind_of(host: &dyn ServerHost, e: EntityRef) -> String {
    e.kind(host).map(|k| k.id(host)).unwrap_or_default()
}

/// Whether `e` counts as alive to Ice and Fire (`DragonUtils.isAlive`): living, not a statue.
fn alive(host: &dyn ServerHost, e: EntityRef) -> bool {
    host.living(e).and_then(|l| l.health(host)).is_some_and(|h| h > 0.0) && !super::is_dead_mob(e.id())
}

/// A player in creative or spectator mode (`canBeSeenAsEnemy` false).
fn untouchable(host: &mut dyn ServerHost, e: EntityRef) -> bool {
    e.uuid(host)
        .and_then(|u| host.player(u))
        .is_some_and(|p| p.is_creative(&*host).unwrap_or(false) || p.is_spectator(&*host).unwrap_or(false))
}

/// Ice and Fire's creatures that are monsters (`Enemy`), though the port's copy a wolf or a zombie.
const MONSTERS: [&str; 14] = [
    "iceandfire:troll",
    "iceandfire:gorgon",
    "iceandfire:cyclops",
    "iceandfire:siren",
    "iceandfire:ghost",
    "iceandfire:stymphalian_bird",
    "iceandfire:hydra",
    "iceandfire:dread_lich",
    "iceandfire:dread_thrall",
    "iceandfire:dread_ghoul",
    "iceandfire:dread_beast",
    "iceandfire:dread_scuttler",
    "iceandfire:dread_knight",
    "iceandfire:dread_horse",
];

/// `entity instanceof Enemy`: a monster.
fn is_enemy(host: &dyn ServerHost, e: EntityRef, kind: &str) -> bool {
    MONSTERS.contains(&kind) || e.classification(host) == Some(mod_api::MobCategory::Monster)
}

fn heads_of(data: &CreatureData) -> usize {
    (data.count as usize).clamp(1, HEADS)
}

/// `getSeveredHead`: -1 for none.
fn severed_of(data: &CreatureData) -> i32 {
    data.command as i32 - 1
}

fn set_severed(data: &mut CreatureData, head: i32) {
    data.command = (head.clamp(-1, HEADS as i32) + 1) as u8;
}

fn sound(host: &mut dyn ServerHost, entity: EntityRef, id: &str, volume: f32, pitch: f32) {
    if let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) {
        let _ = level.play_sound(host, id, at, SoundSource::Hostile, volume, pitch);
    }
}

/// `getVoicePitch`.
fn voice(rng: &mut u64) -> f32 {
    ((unit(rng) - unit(rng)) * 0.2 + 1.0) as f32
}

/// The place of head `i`'s part (`EntityMutlipartPart.tick`): `radius` out from its middle at the
/// head's angle (`ROTATE` times 1.1) from its body's facing, a block up.
fn part_pos(pos: [f64; 3], body_yaw: f32, heads: usize, i: usize, radius: f64) -> [f64; 3] {
    let angle = ((ROTATE[heads.clamp(1, HEADS) - 1][i] * 1.1) as f64 + 90.0).to_radians();
    let a = (body_yaw as f64).to_radians() + angle;
    [pos[0] + radius * a.cos(), pos[1] + 1.0, pos[2] + radius * a.sin()]
}

/// The boxes blows can land on: each head's (3.2 out, 0.75 x 1.75) and, as `tick` only ever puts
/// the second neck into the world (`updatePart(headBoxes[HEADS + 1])`), that neck's (2.1 out,
/// 0.75 x 0.75), with the head each belongs to.
fn part_boxes(pos: [f64; 3], body_yaw: f32, heads: usize) -> Vec<(usize, [[f64; 3]; 2])> {
    let mut boxes = Vec::new();
    for i in 0..heads.clamp(1, HEADS) {
        let p = part_pos(pos, body_yaw, heads, i, 3.2);
        boxes.push((i, [[p[0] - 0.375, p[1], p[2] - 0.375], [p[0] + 0.375, p[1] + 1.75, p[2] + 0.375]]));
    }
    if heads > 1 {
        let p = part_pos(pos, body_yaw, heads, 1, 2.1);
        boxes.push((1, [[p[0] - 0.375, p[1], p[2] - 0.375], [p[0] + 0.375, p[1] + 0.75, p[2] + 0.375]]));
    }
    boxes
}

/// Where along `from` + t `d` (t from 0 to 1) the segment first enters box `b`, if it does.
fn clip_box(from: [f64; 3], d: [f64; 3], b: [[f64; 3]; 2]) -> Option<f64> {
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    for k in 0..3 {
        if d[k].abs() < 1.0e-12 {
            if from[k] < b[0][k] || from[k] > b[1][k] {
                return None;
            }
            continue;
        }
        let (t0, t1) = ((b[0][k] - from[k]) / d[k], (b[1][k] - from[k]) / d[k]);
        let (a, z) = if t0 < t1 { (t0, t1) } else { (t1, t0) };
        lo = lo.max(a);
        hi = hi.min(z);
        if lo > hi {
            return None;
        }
    }
    Some(lo)
}

fn look_vector(yaw: f32, pitch: f32) -> [f64; 3] {
    let (y, p) = ((yaw as f64).to_radians(), (pitch as f64).to_radians());
    [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()]
}

/// The head a blow by `attacker` lands on (`onHitHead`, `triggerHeadFlags`): the first part its
/// look meets within 64 blocks, if any.
fn head_hit(host: &mut dyn ServerHost, attacker: EntityRef, pos: [f64; 3], body_yaw: f32, heads: usize) -> Option<usize> {
    let eye = attacker.eye_position(&*host)?;
    let [yaw, pitch] = attacker.rotation(&*host)?;
    let v = look_vector(yaw, pitch);
    let d = [v[0] * 64.0, v[1] * 64.0, v[2] * 64.0];
    part_boxes(pos, body_yaw, heads)
        .into_iter()
        .filter_map(|(i, b)| clip_box(eye, d, b).map(|t| (t, i)))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, i)| i)
}

/// A hydra joined its level. The first time it draws its colour (`finalizeSpawn`, or the tag
/// `iaf_variant_<n>`), gets its three heads (`iaf_hydra_heads_<n>` for another number) and, from
/// a cave (`iaf_hydra_home`), the cave for its home within 15 (`restrictTo`, not kept over a
/// reload, as the game keeps none); each time it gets Ice and Fire's goals and values.
pub fn join(host: &mut dyn ServerHost, id: u32, loaded: bool) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    let fresh = data.ready == 0;
    if fresh {
        let tags = entity.tags(&*host).unwrap_or_default();
        let mut rng = mix(id as u64 ^ 0x4D1A_0000) | 1;
        data.variant = tags
            .iter()
            .find_map(|t| t.strip_prefix("iaf_variant_").and_then(|n| n.parse::<u8>().ok()))
            .unwrap_or(int(&mut rng, 3) as u8)
            .min(2);
        data.count = tags
            .iter()
            .find_map(|t| t.strip_prefix("iaf_hydra_heads_").and_then(|n| n.parse::<u8>().ok()))
            .unwrap_or(3)
            .clamp(1, HEADS as u8);
        set_severed(&mut data, -1);
        if tags.iter().any(|t| t == "iaf_hydra_home")
            && let Some(p) = entity.position(&*host)
        {
            let home = [p[0].floor() as i32, p[1].floor() as i32 - 1, p[2].floor() as i32];
            let _ = mob.restrict_to(host, home, 15);
        }
        for t in tags.iter().filter(|t| t.starts_with("iaf_variant_") || t.starts_with("iaf_hydra_")) {
            let _ = entity.remove_tag(host, t);
        }
        data.ready = 1;
        data.health = MAX_HEALTH;
        let mut nbt = Compound::new();
        nbt.insert("DeathLootTable".into(), Tag::String("iceandfire:entities/hydra".into()));
        let health = living.health(&*host);
        let _ = entity.merge_nbt(host, nbt);
        if let Some(h) = health {
            let _ = living.set_health(host, h);
        }
    }
    use mod_api::GoalSpec;
    super::set_goals(
        host,
        mob,
        &[
            (1, GoalSpec::Float),
            (2, GoalSpec::MeleeAttack { speed: 1.0, follow_unseen: true }),
            (5, GoalSpec::Stroll { speed: 1.0, interval: 120, water_avoiding: Some(0.001), swim: false, flying: false }),
            (6, GoalSpec::LookAtPlayer { range: 8.0, probability: 0.02, only_horizontal: false, mobs: false, only: None }),
            (7, GoalSpec::RandomLookAround),
        ],
        &[(1, GoalSpec::HurtByTarget { alert: false })],
    );
    let _ = mob.set_persistence_required(host);
    let _ = living.set_attribute_base(host, "minecraft:max_health", MAX_HEALTH as f64);
    let _ = living.set_attribute_base(host, "minecraft:movement_speed", 0.3);
    let _ = living.set_attribute_base(host, "minecraft:attack_damage", 3.0);
    let _ = living.set_attribute_base(host, "minecraft:armor", 1.0);
    let _ = living.set_attribute_base(host, "minecraft:follow_range", FOLLOW);
    let _ = living.set_attribute_base(host, "minecraft:scale", PICK_SCALE);
    // A new hydra has its full health; a wolf-template creature's health is cut to the wild
    // wolf's when it loads: put it back.
    let now_health = living.health(&*host).unwrap_or(0.0);
    if now_health > 0.0 {
        let had = if (fresh || loaded) && data.health > 0.0 { data.health } else { now_health };
        let _ = living.set_health(host, had.min(MAX_HEALTH));
        data.health = had.min(MAX_HEALTH);
    }
    let _ = CREATURE.set(host, Holder::Entity(id), data.clone());
    HITS.lock().unwrap_or_else(|p| p.into_inner()).entry(id).or_default().heads = heads_of(&data);
}

pub fn forget(id: u32) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    HITS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    HITS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    SPEAKS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    BREATHS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    LOOKS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// A blow on a hydra (`hurt`), as it comes in: it is counted on its head at the hydra's next tick,
/// and while the hydra has more than one head a blow that would leave it 5 or less does nothing
/// (unless it goes past invulnerability, as `/kill` does). The damage to use instead, if any.
pub fn incoming(hydra: u32, damage_type: &str, causing: i32, amount: f32) -> Option<f32> {
    let mut map = HITS.lock().unwrap_or_else(|p| p.into_inner());
    let h = map.get_mut(&hydra)?;
    h.blows.push((causing, amount));
    let bypasses = matches!(damage_type, "minecraft:generic_kill" | "minecraft:out_of_world");
    if h.health <= amount + 5.0 && h.heads > 1 && !bypasses {
        return Some(0.0);
    }
    h.health -= amount;
    None
}

/// Whether a hit is a hydra template's own strike, which it never makes: its heads hurt instead.
pub fn template_strike(damage_type: &str, causing: i32) -> bool {
    causing > 0
        && damage_type == "minecraft:mob_attack"
        && !OWN_HIT.load(Ordering::SeqCst)
        && HITS.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&(causing as u32))
}

/// Its cry was heard (`playHurtSound`): one of its heads speaks.
pub fn heard(id: u32) {
    SPEAKS.lock().unwrap_or_else(|p| p.into_inner()).push(id);
}

/// `canBeAffected`: no poison.
pub fn refuses_effect(effect: &str) -> bool {
    effect == "minecraft:poison"
}

/// Whether a hydra stands where a sound plays: the wolf template's shake after a swim is none of
/// its own.
pub fn stands_at(host: &dyn ServerHost, level: LevelRef, at: [f64; 3]) -> bool {
    let r = 0.5;
    level
        .entities_in(host, [at[0] - r, at[1] - r, at[2] - r], [at[0] + r, at[1] + r, at[2] + r])
        .unwrap_or_default()
        .into_iter()
        .any(|e| kind_of(host, e) == TYPE && e.position(host).is_some_and(|p| dist2(p, at) < r * r))
}

/// Ice and Fire's hydra answers no click of its own: a name tag names it; no lead takes a monster
/// (`canBeLeashed`), and the wolf's bones and meat do nothing.
pub fn interact(host: &mut dyn ServerHost, _id: u32, stack_in_hand: Option<&ItemStack>, _hand: Hand) -> Option<InteractionResult> {
    let item = stack_in_hand.map(|s| s.item().id(&*host)).unwrap_or_default();
    if item == "minecraft:name_tag" {
        return None;
    }
    Some(InteractionResult::Consume)
}

fn own_hit(host: &mut dyn ServerHost, by: EntityRef, t: EntityRef, damage: f32) -> bool {
    OWN_HIT.store(true, Ordering::SeqCst);
    let hurt = t.hurt(host, "minecraft:mob_attack", damage, Some(by), Some(by));
    OWN_HIT.store(false, Ordering::SeqCst);
    hurt.unwrap_or(false)
}

fn add_effect(host: &mut dyn ServerHost, living: LivingRef, id: &str, duration: i32, amplifier: i32, visible: bool) {
    if let Some(key) = host.effect_key(id) {
        let _ = living.add_effect(host, &ActiveEffect::new(key, duration, amplifier, false, visible, visible));
    }
}

/// `LivingEntity.knockback(strength, x, z)` away from (x, z), sent to a player's client.
fn knockback(host: &mut dyn ServerHost, t: EntityRef, strength: f64, x: f64, z: f64) {
    let Some(tl) = host.living(t) else { return };
    let resist = tl.attribute_value(&*host, "minecraft:knockback_resistance").unwrap_or(0.0);
    let strength = strength * (1.0 - resist);
    let len = (x * x + z * z).sqrt();
    if strength <= 0.0 || len < 1.0e-5 {
        return;
    }
    let v = t.velocity(&*host).unwrap_or([0.0; 3]);
    let (dx, dz) = (x / len * strength, z / len * strength);
    let on_ground = t.on_ground(&*host).unwrap_or(false);
    let nv = [v[0] / 2.0 - dx, if on_ground { (v[1] / 2.0 + strength).min(0.4) } else { v[1] }, v[2] / 2.0 - dz];
    match t.uuid(host).and_then(|u| host.player(u)) {
        Some(p) => {
            let _ = p.set_velocity(host, nv);
        }
        None => {
            let _ = t.set_velocity(host, nv);
        }
    }
}

/// One server tick of a hydra, before its template's.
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
    // A monster: gone in peaceful (`Monster.checkDespawn`).
    if level.difficulty(&*host) == Some("peaceful") {
        let _ = entity.discard(host);
        return;
    }
    let before = data.clone();
    if !brain.started {
        brain.started = true;
        brain.rng = mix(id as u64 ^ 0x4D1A_7A11) | 1;
        brain.saved_health = data.health;
        brain.prev_heads = heads_of(&data);
    }
    super::keep_max_health(host, living, MAX_HEALTH, brain.saved_health);
    brain.ticks += 1;
    let now = level.game_time(&*host).unwrap_or(0);
    let body_yaw = entity.body_yaw(&*host).or_else(|| entity.rotation(&*host).map(|r| r[0])).unwrap_or(0.0);
    let on_fire = entity.fire_ticks(&*host).is_some_and(|t| t > 0);

    // The blows since its last tick (`hurt`): each counted on the head it landed on, and a head
    // hurt past the threshold is cut off, if none is.
    let blows = {
        let mut map = HITS.lock().unwrap_or_else(|p| p.into_inner());
        map.get_mut(&id).map(|h| std::mem::take(&mut h.blows)).unwrap_or_default()
    };
    for (attacker, amount) in blows {
        let heads = heads_of(&data);
        let hit = (attacker > 0)
            .then(|| host.entity(attacker as u32))
            .flatten()
            .and_then(|a| head_hit(host, a, pos, body_yaw, heads));
        let mut map = HITS.lock().unwrap_or_else(|p| p.into_inner());
        let Some(h) = map.get_mut(&id) else { break };
        if let Some(i) = hit {
            h.last_head = i;
        }
        if h.last_head > heads {
            h.last_head = heads - 1;
        }
        let head = h.last_head.min(HEADS - 1);
        h.damage[head] += amount;
        let severed = severed_of(&data);
        if h.damage[head] > THRESHOLD && (severed == -1 || severed >= heads as i32) {
            h.damage[head] = 0.0;
            drop(map);
            brain.regrow = 0;
            set_severed(&mut data, head as i32);
            let pitch = voice(&mut brain.rng);
            sound(host, entity, "minecraft:entity.guardian.flop", 1.0, pitch);
        }
    }

    // Its nearest-prey goal (`NearestAttackableTargetGoal(LivingEntity, 10, true, false, ...)`):
    // what it took is let go when dead, gone, out of its follow range or unseen for 60 ticks; with
    // nothing to fight it looks, every other tick, one time in five.
    let mut target = mob.target(&*host);
    // Without AI (`Mob.isNoAi`) no goal runs: it takes nobody, and its heads (`aiStep`, on its
    // target) find none.
    if mob.no_ai(&*host) == Some(true) {
        if target.is_some() {
            let _ = mob.set_target(host, None);
        }
        brain.taken = None;
        target = None;
    } else if let Some(t) = target {
        let te = t.entity();
        if brain.taken == Some(te.id()) {
            let near = te.position(&*host).is_some_and(|tp| dist2(tp, pos) <= FOLLOW * FOLLOW);
            let mut keep = alive(&*host, te) && near && !untouchable(host, te);
            if keep {
                if living.has_line_of_sight(&*host, te).unwrap_or(false) {
                    brain.unseen = 0;
                } else {
                    brain.unseen += 1;
                    keep = brain.unseen <= 60;
                }
            }
            if !keep {
                brain.taken = None;
                let _ = mob.set_target(host, None);
                target = None;
            }
        } else {
            brain.taken = None;
        }
    } else {
        brain.taken = None;
        if brain.ticks % 2 == 0
            && int(&mut brain.rng, 5) == 0
            && let Some(t) = nearest_prey(host, entity, living, level, pos)
        {
            let _ = mob.set_target(host, Some(t));
            brain.taken = Some(t.entity().id());
            brain.unseen = 0;
            target = Some(t);
        }
    }
    let target = target.filter(|t| alive(&*host, t.entity()));

    // Its heads (`aiStep`): with a target in sight one at random bites within six blocks or
    // breathes beyond them.
    let heads = heads_of(&data);
    if let Some(t) = target
        && living.has_line_of_sight(&*host, t.entity()).unwrap_or(false)
    {
        let i = int(&mut brain.rng, heads as i64) as usize;
        if !brain.breathing[i] && !brain.striking[i] {
            let close = t.entity().position(&*host).is_some_and(|tp| dist2(tp, pos) < 36.0);
            if close {
                if brain.strike_cooldown == 0 && brain.strike_progress[i] == 0.0 {
                    brain.breathing[i] = false;
                    brain.striking[i] = true;
                    brain.strike_cooldown = 3;
                }
            } else if next(&mut brain.rng) & 1 == 0 && brain.breath_cooldown == 0 {
                brain.breathing[i] = true;
                brain.striking[i] = false;
                brain.breath_cooldown = 15;
            }
        }
    }
    let view = entity.rotation(&*host).map(|r| look_vector(r[0], r[1])).unwrap_or([0.0; 3]);
    for i in 0..HEADS {
        let striking = brain.striking[i];
        let breathing = brain.breathing[i];
        if striking && brain.strike_progress[i] > 9.0 {
            brain.striking[i] = false;
            if let Some(t) = target {
                let te = t.entity();
                if let Some(tp) = te.position(&*host)
                    && dist2(tp, pos) < 36.0
                {
                    let damage = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(3.0) as f32;
                    own_hit(host, entity, te, damage);
                    add_effect(host, t, "minecraft:poison", 100, 3, false);
                    knockback(host, te, 0.25, pos[0] - tp[0], pos[2] - tp[2]);
                }
            }
        }
        if breathing {
            if brain.ticks % 7 == 0
                && i < heads
                && let Some(t) = target
            {
                if unit(&mut brain.rng) < 0.2 {
                    let pitch = voice(&mut brain.rng);
                    sound(host, entity, "iceandfire:hydra_spit", 1.0, pitch);
                }
                let head = part_pos(pos, body_yaw, heads, i, 3.2);
                let from = [head[0] + view[0], head[1] + 1.3, head[2] + view[2]];
                let te = t.entity();
                let tp = te.position(&*host).unwrap_or(pos);
                let eye = te.eye_height(&*host).unwrap_or(1.0);
                let d = [
                    tp[0] - from[0] + gaussian(&mut brain.rng) * 0.4,
                    tp[1] + eye - from[1] + gaussian(&mut brain.rng) * 0.4,
                    tp[2] - from[2] + gaussian(&mut brain.rng) * 0.4,
                ];
                let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                if n > 1.0e-9 {
                    BREATHS.lock().unwrap_or_else(|p| p.into_inner()).push(Breath {
                        owner: id,
                        dimension: level.dimension_id().to_string(),
                        pos: from,
                        dm: [0.0; 3],
                        power: [d[0] / n * 0.02, d[1] / n * 0.02, d[2] / n * 0.02],
                        age: 0,
                    });
                }
            }
            if brain.breathing[i] && (target.is_none() || brain.breath_ticks[i] > 60) {
                brain.breathing[i] = false;
                brain.breath_ticks[i] = 0;
                brain.breath_cooldown = 15;
            }
            brain.breath_ticks[i] += 1;
        } else {
            brain.breath_ticks[i] = 0;
        }
        if striking && brain.strike_progress[i] < 10.0 {
            brain.strike_progress[i] += 2.5;
        } else if !striking && brain.strike_progress[i] > 0.0 {
            brain.strike_progress[i] -= 2.5;
        }
    }
    if brain.strike_cooldown > 0 {
        brain.strike_cooldown -= 1;
    }
    if brain.breath_cooldown > 0 {
        brain.breath_cooldown -= 1;
    }

    // Its heads' number: never fewer than two without fire; a cut-off head grows back after 100
    // ticks as two (as one when it was the second of a single), or is gone if it burns.
    if heads_of(&data) == 1 && severed_of(&data) != -1 {
        set_severed(&mut data, -1);
    }
    if heads_of(&data) == 1 && !on_fire {
        data.count = 2;
        set_severed(&mut data, 1);
        brain.only_one = true;
    }
    let severed = severed_of(&data);
    if severed != -1 && severed < heads_of(&data) as i32 {
        brain.regrow += 1;
        if brain.regrow >= 100 {
            if let Some(h) = HITS.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&id) {
                h.damage[severed as usize] = 0.0;
            }
            set_severed(&mut data, -1);
            if on_fire {
                data.count = (heads_of(&data) - 1).max(1) as u8;
            } else {
                let pitch = voice(&mut brain.rng);
                sound(host, entity, "iceandfire:hydra_regen_head", 1.0, pitch);
                if !brain.only_one {
                    data.count = (heads_of(&data) + 1).min(HEADS) as u8;
                }
            }
            brain.only_one = false;
            brain.regrow = 0;
        }
    } else {
        brain.regrow = 0;
    }

    // `tick`: hurt and not burning, it heals (regeneration of its heads' number less one, one
    // less with a head cut off), renewed every 30 ticks; burning, it heals not.
    let heads = heads_of(&data);
    if heads > 1 && !on_fire {
        let h = living.health(&*host).unwrap_or(MAX_HEALTH);
        if h < MAX_HEALTH && brain.ticks % 30 == 0 {
            let level_ = heads as i32 - 1 - if severed_of(&data) != -1 { 1 } else { 0 };
            add_effect(host, living, "minecraft:regeneration", 30, level_.max(0), false);
        }
    }
    if on_fire && let Some(key) = host.effect_key("minecraft:regeneration") {
        let _ = living.remove_effect(host, key);
    }
    brain.prev_heads = heads;

    // Its voice (`playAmbientSound`, every `100 / heads` ticks or so) and a cry heard: a head at
    // random opens its jaws.
    brain.ambient += 1;
    let mut speak = false;
    if int(&mut brain.rng, 1000) < brain.ambient as i64 {
        brain.ambient = -(100 / heads as i32);
        let pitch = voice(&mut brain.rng);
        sound(host, entity, "iceandfire:hydra_idle", 1.0, pitch);
        speak = true;
    }
    {
        let mut speaks = SPEAKS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(k) = speaks.iter().position(|s| *s == id) {
            speaks.swap_remove(k);
            speak = true;
        }
    }
    if speak {
        let head = int(&mut brain.rng, heads as i64) as u8;
        let counter = (data.anim >> 4).wrapping_add(1) & 15;
        data.anim = (counter << 4) | head;
        data.anim_at = now;
    }

    // What the client draws: the heads that strike and that breathe.
    data.level = (0..HEADS).filter(|i| brain.striking[*i]).fold(0u16, |b, i| b | (1 << i));
    data.parts = (0..HEADS).filter(|i| brain.breathing[*i]).fold(0u32, |b, i| b | (1 << i));
    if let Some(h) = living.health(&*host)
        && h > 0.0
    {
        if (h - brain.saved_health).abs() >= 1.0 || (brain.ticks % 100 == 0 && h != brain.saved_health) {
            data.health = h;
            brain.saved_health = h;
        }
        if let Some(hits) = HITS.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&id) {
            hits.health = h;
            hits.heads = heads_of(&data);
        }
    }
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
}

/// The nearest living thing within its follow range (4 up or down) that it sees and that is no
/// monster, no statue, no part of another and no player it may not fight.
fn nearest_prey(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, level: LevelRef, pos: [f64; 3]) -> Option<LivingRef> {
    let eye = [pos[0], pos[1] + SIZE[2] as f64, pos[2]];
    let half = SIZE[0] as f64 / 2.0;
    let lo = [pos[0] - half - FOLLOW, pos[1] - 4.0, pos[2] - half - FOLLOW];
    let hi = [pos[0] + half + FOLLOW, pos[1] + SIZE[1] as f64 + 4.0, pos[2] + half + FOLLOW];
    let mut best: Option<(f64, LivingRef)> = None;
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if e.id() == entity.id() || super::is_dead_mob(e.id()) {
            continue;
        }
        let kind = kind_of(&*host, e);
        if kind == "minecraft:armor_stand" || is_enemy(&*host, e, &kind) || untouchable(host, e) {
            continue;
        }
        let Some(l) = host.living(e) else { continue };
        if l.health(&*host).is_none_or(|h| h <= 0.0) {
            continue;
        }
        let Some(at) = e.position(&*host) else { continue };
        if dist2(at, pos) > FOLLOW * FOLLOW {
            continue;
        }
        if !living.has_line_of_sight(&*host, e).unwrap_or(false) {
            continue;
        }
        let d = dist2(at, eye);
        if best.as_ref().is_none_or(|(b, _)| d < *b) {
            best = Some((d, l));
        }
    }
    best.map(|(_, l)| l)
}

// ---- the poison spit ----------------------------------------------------------------------------

/// A poison ball (`EntityHydraBreath`): where it is, its speed, its power, its age.
struct Breath {
    owner: u32,
    dimension: String,
    pos: [f64; 3],
    dm: [f64; 3],
    power: [f64; 3],
    age: u32,
}

/// Each server tick's end: the poison in flight (`EntityHydraBreath.tick`). It lives 30 ticks,
/// goes through blocks, hurts the first living thing along its way this tick (not its hydra) for
/// 2 with poison for 3 seconds and flies on; the clients see 15 green motes a tick. A ball whose
/// hydra is gone is gone too (Ice and Fire's stands still unseen).
pub fn tick_end(host: &mut dyn ServerHost) {
    let mut breaths = std::mem::take(&mut *BREATHS.lock().unwrap_or_else(|p| p.into_inner()));
    let Some(keys) = PARTICLES.get().copied() else { return };
    breaths.retain_mut(|b| {
        if b.age > 30 {
            return false;
        }
        let Some(owner) = host.entity(b.owner).filter(|o| alive(&*host, *o)) else { return false };
        let Some(level) = host.level(&b.dimension) else { return false };
        let _ = level.send_particles(host, &ParticleOptions::simple(keys[0]), None, [b.pos[0], b.pos[1] - 0.5, b.pos[2]], [0.225, 0.0, 0.225], 0.0, 15);
        // `ProjectileUtil.getHitResultOnMoveVector`: blocks stop the look, not the ball.
        let mut to = [b.pos[0] + b.dm[0], b.pos[1] + b.dm[1], b.pos[2] + b.dm[2]];
        if let Some(hit) = level.clip(&*host, b.pos, to, mod_api::ClipBlock::Collider, mod_api::ClipFluid::None)
            && !hit.miss
        {
            to = hit.location;
        }
        let d = [to[0] - b.pos[0], to[1] - b.pos[1], to[2] - b.pos[2]];
        let lo = [b.pos[0].min(to[0]) - 1.45, b.pos[1].min(to[1]) - 1.45, b.pos[2].min(to[2]) - 1.45];
        let hi = [b.pos[0].max(to[0]) + 1.45, b.pos[1].max(to[1]) + 1.45, b.pos[2].max(to[2]) + 1.45];
        let mut first: Option<(f64, EntityRef)> = None;
        for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
            if e.id() == b.owner || host.living(e).is_none() || !alive(&*host, e) {
                continue;
            }
            if e.uuid(host).and_then(|u| host.player(u)).is_some_and(|p| p.is_spectator(&*host).unwrap_or(false)) {
                continue;
            }
            let Some(bb) = e.bounding_box(&*host) else { continue };
            let grown = [[bb[0][0] - 0.3, bb[0][1] - 0.3, bb[0][2] - 0.3], [bb[1][0] + 0.3, bb[1][1] + 0.3, bb[1][2] + 0.3]];
            if let Some(t) = clip_box(b.pos, d, grown)
                && first.as_ref().is_none_or(|(f, _)| t < *f)
            {
                first = Some((t, e));
            }
        }
        if let Some((_, e)) = first
            && own_hit(host, owner, e, 2.0)
            && let Some(l) = host.living(e)
        {
            add_effect(host, l, "minecraft:poison", 60, 0, true);
        }
        // `setDeltaMovement((v + power) * 0.95)`, the power fading by 0.95 and pushing once more;
        // the ball moves by the speed it had.
        let old = b.dm;
        for k in 0..3 {
            b.dm[k] = (b.dm[k] + b.power[k]) * 0.95;
            b.power[k] *= 0.95;
            b.dm[k] += b.power[k];
            b.pos[k] += old[k];
        }
        let bp = [b.pos[0].floor() as i32, b.pos[1].floor() as i32, b.pos[2].floor() as i32];
        if level.fluid_state(&*host, bp).is_some_and(|f| !f.is_empty()) {
            let at = [b.pos[0] - b.dm[0] * 0.25, b.pos[1] - b.dm[1] * 0.25, b.pos[2] - b.dm[2] * 0.25];
            let _ = level.send_particles(host, &ParticleOptions::simple(keys[2]), None, at, [0.0; 3], 0.0, 4);
        }
        b.age += 1;
        true
    });
    BREATHS.lock().unwrap_or_else(|p| p.into_inner()).extend(breaths);
}

/// `ParticleHydraBreath`: a green mote (`hydra_poison`, coloured 0.1, 1, 0.1 times 0.8 to 1 and
/// 0.6 to 1), 4 to 20 ticks, all but still.
pub struct BreathProvider;

impl mod_api::ParticleProvider for BreathProvider {
    fn tick(&self, particle: &mut mod_api::ModParticle) {
        if particle.age <= 1 {
            let mut rng = mix(particle.position[0].to_bits() ^ particle.position[1].to_bits().rotate_left(21) ^ particle.position[2].to_bits().rotate_left(42)) | 1;
            let f = unit(&mut rng) as f32 * 0.4 + 0.6;
            let c = |rng: &mut u64, base: f32| ((unit(rng) as f32 * 0.2 + 0.8) * base * f).clamp(0.0, 1.0);
            particle.rgba = [c(&mut rng, 0.1), c(&mut rng, 1.0), c(&mut rng, 0.1), 1.0];
            particle.lifetime = (4.0 / (unit(&mut rng) * 0.8 + 0.2)) as i32;
            particle.size = (0.1 * (unit(&mut rng) * 0.5 + 0.5) * 2.0) as f32;
            let v = [unit(&mut rng) * 2.0 - 1.0, unit(&mut rng) * 2.0 - 1.0, unit(&mut rng) * 2.0 - 1.0];
            let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1.0e-6);
            let s = (unit(&mut rng) + unit(&mut rng) + 1.0) * 0.15 * 0.4;
            particle.state = [v[0] / n * s * 0.1, (v[1] / n * s + 0.1) * 0.1, v[2] / n * s * 0.1, 0.0];
        }
        for k in 0..3 {
            particle.position[k] += particle.state[k];
            particle.state[k] *= 0.98;
        }
    }
}

/// `ParticleBlood`: a red drop that rises a little and shrinks away (`quadSize` from its life
/// left), 4 to 40 ticks.
pub struct BloodProvider;

impl mod_api::ParticleProvider for BloodProvider {
    fn tick(&self, particle: &mut mod_api::ModParticle) {
        if particle.age <= 1 {
            let mut rng = mix(particle.position[0].to_bits() ^ particle.position[1].to_bits().rotate_left(17) ^ particle.position[2].to_bits().rotate_left(39)) | 1;
            particle.lifetime = (4.0 / (unit(&mut rng) * 0.9 + 0.1)) as i32;
            let v = [unit(&mut rng) * 2.0 - 1.0, unit(&mut rng) * 2.0 - 1.0 + unit(&mut rng) * 0.2 + 0.1, unit(&mut rng) * 2.0 - 1.0];
            let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1.0e-6);
            let s = (unit(&mut rng) + unit(&mut rng) + 1.0) * 0.15 * 0.4;
            particle.state = [v[0] / n * s, v[1] / n * s + 0.1 + 0.01, v[2] / n * s, 0.0];
            particle.rgba = [1.0, 1.0, 1.0, 1.0];
        }
        particle.size = (0.125 * (particle.lifetime - particle.age).max(0) as f32 * 0.09).min(0.5);
        for k in 0..3 {
            particle.position[k] += particle.state[k];
            particle.state[k] *= 0.75;
        }
    }
}

// ---- the client --------------------------------------------------------------------------------

/// What the client keeps of each hydra: each head's strike (`strikingProgress`, which it runs
/// itself from the server's word of a strike's start), breath and speech, and what it last saw.
#[derive(Default, Clone)]
struct Look {
    striking: [bool; HEADS],
    strike: [f32; HEADS],
    prev_strike: [f32; HEADS],
    breath: [f32; HEADS],
    prev_breath: [f32; HEADS],
    speak: [f32; HEADS],
    prev_speak: [f32; HEADS],
    strikes_seen: u16,
    anim: u8,
    known: bool,
}

static LOOKS: LazyLock<Mutex<HashMap<u32, Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static CLIENT_RNG: LazyLock<Mutex<u64>> = LazyLock::new(|| Mutex::new(0x4D1A_C11E_0000_0001));

/// Each client tick: the heads' progress (`aiStep` on the client), and the blood from a cut-off
/// head's neck (`EntityHydraHead.tick`, five drops a tick).
pub fn client_tick(host: &mut dyn ClientHost) {
    let ids: Vec<u32> = LOOKS.lock().unwrap_or_else(|p| p.into_inner()).keys().copied().collect();
    let blood = PARTICLES.get().map(|k| k[1]);
    for id in ids {
        let Some(entity) = host.entity(id) else {
            LOOKS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            continue;
        };
        let data = super::seen(id).unwrap_or_default();
        let heads = heads_of(&data);
        {
            let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
            let Some(look) = looks.get_mut(&id) else { continue };
            if !look.known {
                look.known = true;
                look.strikes_seen = data.level;
                look.anim = data.anim;
            }
            let started = data.level & !look.strikes_seen;
            look.strikes_seen = data.level;
            let speaking = (data.anim != look.anim).then_some((data.anim & 15) as usize);
            look.anim = data.anim;
            for i in 0..HEADS {
                if started & (1 << i) != 0 {
                    look.striking[i] = true;
                }
                let striking = look.striking[i];
                look.prev_strike[i] = look.strike[i];
                if striking && look.strike[i] > 9.0 {
                    look.striking[i] = false;
                }
                if striking && look.strike[i] < 10.0 {
                    look.strike[i] += 2.5;
                } else if !striking && look.strike[i] > 0.0 {
                    look.strike[i] -= 2.5;
                }
                look.prev_speak[i] = look.speak[i];
                if look.speak[i] > 0.0 {
                    look.speak[i] = (look.speak[i] - 0.1).max(0.0);
                }
                let breathing = data.parts & (1 << i) != 0;
                look.prev_breath[i] = look.breath[i];
                if breathing && look.breath[i] < 10.0 {
                    look.breath[i] += 1.0;
                } else if !breathing && look.breath[i] > 0.0 {
                    look.breath[i] -= 1.0;
                }
            }
            if let Some(h) = speaking
                && h < HEADS
            {
                look.speak[h] = 1.0;
            }
        }
        let severed = severed_of(&data);
        if let Some(key) = blood
            && severed >= 0
            && (severed as usize) < heads
            && !super::is_dead_mob(id)
            && let Some(pos) = entity.position(&*host)
        {
            // The client has no body yaw for this mob: its yaw stands in.
            let body_yaw = entity.body_yaw(&*host).or_else(|| entity.rotation(&*host).map(|r| r[0])).unwrap_or(0.0);
            let neck = part_pos(pos, body_yaw, heads, severed as usize, 2.1);
            let mut rng = CLIENT_RNG.lock().unwrap_or_else(|p| p.into_inner());
            for _ in 0..5 {
                let at = [neck[0] + unit(&mut rng) * 0.75 - 0.375, neck[1] - 0.5, neck[2] + unit(&mut rng) * 0.75 - 0.375];
                let _ = host.add_particle(&ParticleOptions::simple(key), at, [0.0, 0.0, 0.0]);
            }
        }
    }
}

pub struct HydraRenderer {
    body: Mutex<ModelPart>,
    head: Mutex<ModelPart>,
}

impl HydraRenderer {
    pub fn new() -> Self {
        HydraRenderer {
            body: Mutex::new(tabula::build(&body_model::PARTS, &body_model::POSE, body_model::TEX[0], body_model::TEX[1])),
            head: Mutex::new(tabula::build(&head_model::PARTS, &head_model::POSE, head_model::TEX[0], head_model::TEX[1])),
        }
    }
}

impl Default for HydraRenderer {
    fn default() -> Self {
        Self::new()
    }
}

/// `ModelHydraBody.setupAnim`.
fn body_pose(f: f32, f1: f32, f2: f32) -> Vec<tabula::Pose> {
    use body_model::*;
    let mut a = Anim::new(&POSE);
    let (speed_walk, speed_idle, degree_walk, degree_idle) = (0.6f32, 0.05f32, 1.0f32, 0.25f32);
    a.chain_swing(&[BODYLOWER, TAIL1, TAIL2, TAIL3, TAIL4, TAIL5], speed_walk, degree_walk * 0.75, -3.0, f, f1);
    a.swing(BODYUPPER, speed_walk * 1.5, degree_walk * 0.12, true, 3.0, 0.0, f, f1);
    a.swing(TAIL5, speed_idle * 1.5, degree_idle * 0.2, false, 3.0, 0.0, f2, 1.0);
    a.swing(TAIL4, speed_idle * 1.5, degree_idle * 0.2, false, 2.0, 0.0, f2, 1.0);
    for (part, offset) in [(BODYSPIKE1, 2.0), (BODYSPIKE2, 3.0), (BODYSPIKE3, 4.0), (TAILSPIKE1, 2.0), (TAILSPIKE2, 3.0), (TAILSPIKE3, 4.0)] {
        a.walk(part, speed_idle * 1.5, degree_idle * 0.4, false, offset, -0.2, f2, 1.0);
    }
    a.pose
}

/// `ModelHydraHead.setupAnim` for head `index`: its neck sways, its head looks, its jaw speaks, and
/// it strikes and breathes (`progressRotationInterp` and `progressPositionInterp` over 10).
#[allow(clippy::too_many_arguments)]
fn head_pose(index: usize, f: f32, f1: f32, f2: f32, yaw: f32, pitch: f32, speak: f32, strike: f32, breath: f32) -> Vec<tabula::Pose> {
    use head_model::*;
    let mut a = Anim::new(&POSE);
    let (speed_walk, speed_idle, degree_walk, degree_idle) = (0.6f32, 0.05f32, 0.2f32, 0.5f32);
    let neck = [NECK1, NECK2, NECK3, NECK4];
    a.chain_flap(&neck, speed_idle, degree_idle * 0.15, -3.0 + (index % 4) as f64, f2, 1.0);
    a.chain_swing(&neck, speed_idle, degree_idle * 0.05, -3.0 + (index % 3) as f64, f2, 1.0);
    a.chain_wave(&neck, speed_idle * 1.5, degree_idle * 0.05, -2.0 + (index % 3) as f64, f2, 1.0);
    a.face_target(yaw, pitch, 1.0, &[HEAD1]);
    a.walk(NECKSPIKE1, speed_idle * 1.5, degree_idle * 0.4, false, 2.0, -0.1, f2, 1.0);
    a.walk(NECKSPIKE2, speed_idle * 1.5, degree_idle * 0.4, false, 3.0, -0.1, f2, 1.0);
    a.chain_swing(&neck, speed_walk, degree_walk * 0.75, -3.0, f, f1);
    // `progressRotationInterp(part, p, rot, ..., 10)` is `progressRotation` at twice p.
    let r = |a: &mut Anim, part: usize, p: f32, x: f32| a.progress_rotation(part, p * 2.0, x, 0.0, 0.0);
    r(&mut a, LOWERJAW1, (speak * std::f32::consts::PI).sin() * 10.0, 25f32.to_radians());
    r(&mut a, NECK2, strike, 5f32.to_radians());
    r(&mut a, NECK3, strike, 5f32.to_radians());
    r(&mut a, NECK4, strike, 5f32.to_radians());
    r(&mut a, HEAD1, strike, (-15f32).to_radians());
    r(&mut a, LOWERJAW1, strike, 45f32.to_radians());
    a.progress_position_prev(TEETHTR1, strike * 2.0, 0.5, 0.0, 0.0);
    r(&mut a, NECK4, breath, 15f32.to_radians());
    r(&mut a, NECK3, breath, 15f32.to_radians());
    a.progress_position_prev(TEETHTR1, breath * 2.0, 0.5, 0.0, 0.0);
    r(&mut a, HEAD1, breath, 15f32.to_radians());
    r(&mut a, UPPERJAW1, breath, (-10f32).to_radians());
    r(&mut a, LOWERJAW1, breath, 50f32.to_radians());
    a.pose
}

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

impl EntityRenderer for HydraRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(living) = entity.living else { return Ok(()) };
        let data = super::seen(entity.id).unwrap_or_default();
        let heads = heads_of(&data);
        let severed = severed_of(&data);
        let look = LOOKS.lock().unwrap_or_else(|p| p.into_inner()).entry(entity.id).or_default().clone();
        let p = entity.partial;
        let lerp = |a: f32, b: f32| a + (b - a) * p;
        let skin = SKINS[(data.variant as usize).min(2)];
        let dying = living.death_time > 0.0;
        let (f, f1, f2) = (living.walk_animation_pos, living.walk_animation_speed, entity.age);
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        let body = body_pose(f, f1, f2);
        let light = draw.light();
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if dying {
            let t = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], t * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.scale([1.75, 1.75, 1.75]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = {
            let mut model = self.body.lock().map_err(|_| "hydra body lock poisoned".to_string())?;
            tabula::apply(&mut model, &body);
            let drawn = draw.model_part(&model, skin, tint);
            // `LayerGenericGlowing`: the body again in its eyes' skin, unlit.
            draw.set_light(0xF0F0);
            draw.model_part(&model, EYES, 0xFFFFFF);
            draw.set_light(light);
            drawn
        };
        // `LayerHydraHead`: the heads from the body's upper part (`postRender`, which moves along
        // z by the part's z rotation, not its pivot), each aside and turned by its tables.
        let upper = body[body_model::BODYUPPER];
        draw.push();
        draw.translate([upper[0] / 16.0, upper[1] / 16.0, upper[5] / 16.0]);
        if upper[3] != 0.0 || upper[4] != 0.0 || upper[5] != 0.0 {
            draw.rotate_about([0.0, 0.0, 1.0], upper[5].to_degrees(), [0.0; 3]);
            draw.rotate_about([0.0, 1.0, 0.0], upper[4].to_degrees(), [0.0; 3]);
            draw.rotate_about([1.0, 0.0, 0.0], upper[3].to_degrees(), [0.0; 3]);
        }
        {
            let mut model = self.head.lock().map_err(|_| "hydra head lock poisoned".to_string())?;
            for i in 0..heads {
                let pose = head_pose(
                    i,
                    f,
                    f1,
                    f2,
                    living.y_rot,
                    living.x_rot,
                    lerp(look.prev_speak[i], look.speak[i]),
                    lerp(look.prev_strike[i], look.strike[i]),
                    lerp(look.prev_breath[i], look.breath[i]),
                );
                draw.push();
                draw.translate([TRANSLATE[heads - 1][i] * 0.5, 0.0, 0.0]);
                draw.rotate_about([0.0, 1.0, 0.0], ROTATE[heads - 1][i], [0.0; 3]);
                tabula::apply(&mut model, &pose);
                show(&mut model, "Neck2", severed != i as i32 && !dying);
                draw.model_part(&model, skin, tint);
                draw.pop();
            }
            show(&mut model, "Neck2", true);
        }
        draw.pop();
        draw.pop();
        if !drawn {
            return Err(format!("hydra texture {skin} is missing"));
        }
        Ok(())
    }
}
