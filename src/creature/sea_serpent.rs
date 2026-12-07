//! Sea serpents (`EntitySeaSerpent` with its `SwimmingMoveHelper`, `SeaSerpentAIGetInWater`,
//! `SeaSerpentAIMeleeJump`, `SeaSerpentAIAttackMelee`, `SeaSerpentAIRandomSwimming`,
//! `SeaSerpentAIJump`, `FlyingAITarget`, `EntitySeaSerpentBubbles`, `SeaSerpentTabulaModelAnimator`,
//! `RenderSeaSerpent`, `LayerSeaSerpentAncient`): the great serpents of the oceans. They hunt what
//! swims and every player near, bite, leap out of the water and come down on boats, roar at the
//! surface and break the plants they swim through. One in sixteen is ancient: bigger, harder.
//!
//! It copies the wolf, whose goals are all taken away: Ice and Fire's run in its tick. It moves
//! with the game's physics: the template's water travel (0.8 kept, 0.005 down, a 0.3 leap at a
//! wall) is turned into its own (0.9 kept, 0.005 down only without a target) at its next tick, as
//! the hippocampus's is. On land the template's move control walks it.
//!
//! Its nine body parts (`EntitySlowPart`) are no entities here: their places are worked out each
//! tick, each a tick behind the one before it, for its bite's reach and its head. What it keeps:
//! `size` its scale, `variant` its colour, `level` its `JumpCooldown`, `until` the game time it last
//! roared (`TicksSinceRoar` is the time since), the flags `ANCIENT`, `BREATHING`, `JUMPING` (out of
//! the water) and `AIRBORNE` (its leaping pose, for the client).
use super::{flag, CreatureData, CREATURE};
use crate::anim::{Anim, Keyframe};
use crate::models::sea_serpent as model;
use crate::tabula::{self, Pose};
use mod_api::{
    BlockEntityDrawContext, BlockKey, BlockShapeKind, ClientHost, Compound, EntityRef, EntityRenderState, EntityRenderer,
    Hand, Holder, InteractionResult, ItemDrop, ItemStack, LevelRef, LivingRef, MobRef, ModelPart, ParticleKey,
    ParticleOptions, ServerHost, SoundSource, Tag,
};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, OnceLock};

pub const TYPE: &str = "iceandfire:sea_serpent";
/// `sized(0.5F, 0.5F)`, times its scale.
const BASE: f64 = 0.5;
/// The wolf's 0.6-wide box to the client, times this times its scale: its own width.
const PICK: f64 = 0.5 / 0.6;
/// `seaSerpentBaseHealth`, `seaSerpentAttackStrength`.
const BASE_HEALTH: f64 = 20.0;
const BASE_ATTACK: f64 = 4.0;
/// `min(2048, dragonTargetSearchLength)`.
const FOLLOW: f64 = 128.0;
/// `TIME_BETWEEN_ROARS`.
const ROAR_EVERY: i64 = 300;
/// `seaSerpentGriefing`.
const GRIEFING: bool = true;
/// The skins by colour (`RenderSeaSerpent`: the deep blue one's is `darkblue`).
const SKINS: [&str; 7] = ["blue", "bronze", "darkblue", "green", "purple", "red", "teal"];
/// The scales by colour (`EnumSeaSerpent.resourceName`).
const COLOURS: [&str; 7] = ["blue", "bronze", "deepblue", "green", "purple", "red", "teal"];
const BLUE_SCALES: &str = "iceandfire:sea_serpent_scales_blue";
const FANG: &str = "iceandfire:sea_serpent_fang";

/// Its animations (`ANIMATION_BITE` 15, `ANIMATION_SPEAK` 15, `ANIMATION_ROAR` 40), in
/// [`CreatureData::anim`]'s low bits.
mod anim_id {
    pub const BITE: u8 = 1;
    pub const SPEAK: u8 = 2;
    pub const ROAR: u8 = 3;
    pub fn length(id: u8) -> u32 {
        if id == ROAR { 40 } else { 15 }
    }
}

/// Its goals (`registerGoals`) in the order they were added, with their priorities, flags
/// (`MOVE` 1, `LOOK` 2, `JUMP` 4) and whether another may take their place.
mod goal {
    pub const GET_IN_WATER: usize = 0;
    pub const MELEE_JUMP: usize = 1;
    pub const MELEE: usize = 2;
    pub const SWIM: usize = 3;
    pub const JUMP: usize = 4;
    pub const LOOK_AROUND: usize = 5;
    pub const LOOK_AT_PLAYER: usize = 6;
    pub const COUNT: usize = 7;
    pub const PRIORITY: [u8; COUNT] = [0, 1, 1, 2, 3, 4, 5];
    pub const FLAGS: [u8; COUNT] = [1 | 2, 1 | 4, 1, 1, 1 | 4, 1 | 2, 2];
    pub const INTERRUPTABLE: [bool; COUNT] = [true, false, true, true, false, true, true];
}

/// Who it fights, as the target goal that found it: `HurtByTargetGoal` (1), the nearest wet
/// living thing (2) or the nearest player (3), or one given it straight (an alarm of another
/// serpent), which no goal holds.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Found {
    #[default]
    None,
    HurtBy,
    Wet,
    Player,
    External,
}

impl Found {
    /// Whether a target goal of `priority` may take over from this one.
    fn yields_to(self, priority: u8) -> bool {
        match self {
            Found::None | Found::External => true,
            Found::HurtBy => priority < 1,
            Found::Wet => priority < 2,
            Found::Player => priority < 3,
        }
    }
}

/// `particle_key`s: `minecraft:bubble`, `iceandfire:serpent_bubble`, `minecraft:heart`.
pub static PARTICLES: OnceLock<[ParticleKey; 3]> = OnceLock::new();

#[derive(Default)]
struct Brain {
    started: bool,
    rng: u64,
    ticks: u64,
    running: u8,
    owners: [Option<usize>; 3],
    /// A navigation's destination, its speed, and its stuck check.
    nav: Option<[f64; 3]>,
    nav_speed: f64,
    nav_ticks: u32,
    nav_check: [f64; 3],
    /// Its target and the goal that found it, and how long a `HurtByTargetGoal` has not seen it.
    target: Option<u32>,
    found: Found,
    unseen: i32,
    /// Who last hurt it and when, and the time its `HurtByTargetGoal` last took.
    hurt_by: Option<(u32, u64)>,
    hurt_taken: u64,
    /// `attackDecision`: true for its bite, false for its bubbles.
    attack_decision: bool,
    jump_progress: f32,
    anim: u8,
    anim_tick: u32,
    /// `SeaSerpentAIGetInWater.targetPos`.
    water_target: Option<[i32; 3]>,
    /// `SeaSerpentAIAttackMelee`: ticks to the next way, and where its target was then.
    melee_delay: i32,
    melee_at: Option<[f64; 3]>,
    /// `SeaSerpentAIMeleeJump.attackCooldown`.
    jump_hit_cooldown: i32,
    /// The jump goals' `inWater`, which they never reset: their splash is heard once.
    jump_heard: bool,
    melee_jump_heard: bool,
    look_rel: [f64; 2],
    look_time: i32,
    look_player: Option<u32>,
    /// `inLove` ticks left.
    love: i32,
    /// Its parts' places (`segments`): four along its neck, five along its tail.
    segs: [[f64; 3]; 9],
    saved_health: f32,
    was_in_water: bool,
    last_vy: f64,
    had_target: bool,
    /// Its pitch as Ice and Fire's `aiStep` left it (`clamp(vy x 20)`, or its look at its
    /// target): the template's look control puts the entity's own back to 0 each tick.
    pitch: f32,
}

impl Brain {
    fn runs(&self, g: usize) -> bool {
        self.running & (1 << g) != 0
    }
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Each serpent's size and whether it is ancient, for its box (`entity_size` reads no attachment)
/// and its experience (which comes after it is otherwise forgotten).
static SIZES: LazyLock<Mutex<HashMap<u32, (f32, bool)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// The serpents hurt since their last tick, by whom.
static HURT: LazyLock<Mutex<HashMap<u32, u32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// The serpents whose voice or cry was heard: they open their jaws (`ANIMATION_SPEAK`).
static SPEAKS: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
/// The bubbles in flight.
static BUBBLES: LazyLock<Mutex<Vec<Bubble>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// Which blocks it breaks as plants (`IPlantable` or leaves), as they come up.
static PLANTS: LazyLock<Mutex<HashMap<BlockKey, bool>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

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

fn rotlerp(from: f32, to: f32, max: f32) -> f32 {
    from + wrap(to - from).clamp(-max, max)
}

fn kind_of(host: &dyn ServerHost, e: EntityRef) -> String {
    e.kind(host).map(|k| k.id(host)).unwrap_or_default()
}

fn block_id(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> String {
    level
        .block_state(host, pos)
        .and_then(|s| host.block_state_string(s))
        .map(|s| s.split('[').next().unwrap_or_default().to_string())
        .unwrap_or_default()
}

/// The water fluids' keys, still and flowing, once the registry holds them.
static WATER: Mutex<Option<[mod_api::FluidKey; 2]>> = Mutex::new(None);

/// `getFluidState(pos).is(FluidTags.WATER)`: water, still or flowing, waterlogged blocks too.
fn is_water(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    let keys = {
        let mut known = WATER.lock().unwrap_or_else(|p| p.into_inner());
        if known.is_none()
            && let (Some(w), Some(f)) = (host.fluid_key("minecraft:water"), host.fluid_key("minecraft:flowing_water"))
        {
            *known = Some([w, f]);
        }
        *known
    };
    let Some(keys) = keys else { return false };
    level.fluid_state(host, pos).is_some_and(|f| !f.is_empty() && keys.contains(&f.fluid))
}

fn has_fluid(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level.fluid_state(host, pos).is_some_and(|f| !f.is_empty())
}

fn is_air(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    matches!(block_id(host, level, pos).as_str(), "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
}

/// `BlockState.blocksMotion`: something solid to stop it.
fn blocks_motion(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    let Some(state) = level.block_state(host, pos) else { return false };
    if matches!(block_id(host, level, pos).as_str(), "minecraft:cobweb" | "minecraft:bamboo_sapling") {
        return false;
    }
    level.block_shape(host, state, pos, BlockShapeKind::Collision).is_some_and(|b| !b.is_empty())
}

fn sound(host: &mut dyn ServerHost, entity: EntityRef, id: &str, volume: f32, pitch: f32) {
    if let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) {
        let _ = level.play_sound(host, id, at, SoundSource::Hostile, volume, pitch);
    }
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

/// The scale (`getSeaSerpentScale`) and whether it is ancient.
fn scale_of(data: &CreatureData) -> f64 {
    if data.size > 0.0 { data.size as f64 } else { 1.5 }
}

fn ancient_factor(data: &CreatureData) -> f64 {
    if data.has(flag::ANCIENT) { 1.5 } else { 1.0 }
}

/// `updateAttributes`: its most health, bite and speed by its size; its follow range, armour and
/// the client's aim. Its most health.
fn apply_size(host: &mut dyn ServerHost, living: LivingRef, data: &CreatureData) -> f32 {
    let (s, u) = (scale_of(data), ancient_factor(data));
    let max = (BASE_HEALTH * s * u).max(10.0);
    let _ = living.set_attribute_base(host, "minecraft:max_health", max);
    let _ = living.set_attribute_base(host, "minecraft:attack_damage", (BASE_ATTACK * s * u).max(4.0));
    let _ = living.set_attribute_base(host, "minecraft:movement_speed", (0.15 * s * u).min(0.25));
    let _ = living.set_attribute_base(host, "minecraft:follow_range", FOLLOW);
    let _ = living.set_attribute_base(host, "minecraft:armor", 3.0);
    let _ = living.set_attribute_base(host, "minecraft:scale", (PICK * s).clamp(0.0625, 16.0));
    max as f32
}

fn max_health(data: &CreatureData) -> f32 {
    (BASE_HEALTH * scale_of(data) * ancient_factor(data)).max(10.0) as f32
}

/// The box of serpent `id` (`getDimensions` scaled by its size), eyes at 0.85 of its height;
/// None before it is known.
pub fn size(id: u32) -> Option<[f32; 3]> {
    let (s, _) = SIZES.lock().unwrap_or_else(|p| p.into_inner()).get(&id).copied()?;
    let w = (BASE * s as f64) as f32;
    Some([w, w, w * 0.85])
}

/// `getExperienceReward`: 30 for an ancient one, else 15. It comes at the end of its dying, after
/// it was otherwise forgotten: its size goes with it.
pub fn experience(id: u32) -> i32 {
    let ancient = SIZES.lock().unwrap_or_else(|p| p.into_inner()).remove(&id).is_some_and(|(_, a)| a);
    if ancient { 30 } else { 15 }
}

/// `merge_nbt` on a wolf-template mob re-runs the wolf's taming side effects: merge, then put its
/// most health and its health back.
fn merge(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, data: &CreatureData, nbt: Compound) {
    let health = living.health(&*host);
    let _ = entity.merge_nbt(host, nbt);
    let max = apply_size(host, living, data);
    if let Some(h) = health {
        let _ = living.set_health(host, h.min(max));
    }
}

/// A serpent joined its level. The first time it draws its colour, size and age (`finalizeSpawn`:
/// ancient one time in 16; a world's serpent, tagged `iaf_serpent_world`, one in 15; or the tags
/// `iaf_variant_<n>`, `iaf_serpent_size_<s>`, `iaf_serpent_ancient` / `_young`); each time the
/// wolf's goals go and its values come back, and it heals 30 times its size (`updateAttributes`
/// from `finalizeSpawn` and from `readAdditionalSaveData`).
pub fn join(host: &mut dyn ServerHost, id: u32, loaded: bool) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    let now = entity.level(&*host).and_then(|l| l.game_time(&*host)).unwrap_or(0);
    let fresh = data.ready == 0;
    if fresh {
        let tags = entity.tags(&*host).unwrap_or_default();
        let has = |t: &str| tags.iter().any(|x| x == t);
        let mut rng = mix(id as u64 ^ 0x5E45_E9A7) | 1;
        let world = has("iaf_serpent_world");
        data.variant = tags
            .iter()
            .find_map(|t| t.strip_prefix("iaf_variant_").and_then(|n| n.parse::<u8>().ok()))
            .unwrap_or(int(&mut rng, 7) as u8)
            .min(6);
        let ancient = if has("iaf_serpent_ancient") {
            true
        } else if has("iaf_serpent_young") {
            false
        } else {
            int(&mut rng, if world { 15 } else { 16 }) == 1
        };
        let r = unit(&mut rng) as f32;
        let drawn = if ancient { 6.0 + r * 3.0 } else { 1.5 + r * 4.0 };
        data.size = tags
            .iter()
            .find_map(|t| t.strip_prefix("iaf_serpent_size_").and_then(|n| n.parse::<f32>().ok()))
            .unwrap_or(drawn)
            .clamp(0.25, 20.0);
        data.set(flag::ANCIENT, ancient);
        data.until = now;
        for t in tags.iter().filter(|t| t.starts_with("iaf_variant_") || t.starts_with("iaf_serpent_")) {
            let _ = entity.remove_tag(host, t);
        }
        data.ready = 1;
        let mut nbt = Compound::new();
        nbt.insert("DeathLootTable".into(), Tag::String("iceandfire:entities/sea_serpent".into()));
        merge(host, entity, living, &data, nbt);
    }
    super::goals::on_first_tick(id, super::goals::Plan::replace(Vec::new(), Vec::new()));
    let _ = mob.set_persistence_required(host);
    SIZES.lock().unwrap_or_else(|p| p.into_inner()).insert(id, (scale_of(&data) as f32, data.has(flag::ANCIENT)));
    let max = apply_size(host, living, &data);
    let now_health = living.health(&*host).unwrap_or(0.0);
    if now_health > 0.0 {
        let had = if !fresh && loaded && data.health > 0.0 { data.health } else { now_health };
        let healed = (had + 30.0 * scale_of(&data) as f32).min(max);
        let _ = living.set_health(host, healed);
        data.health = healed;
    }
    // The game asks its box again as it grows up.
    let _ = mob.set_baby(host, true);
    let _ = mob.set_baby(host, false);
    let _ = CREATURE.set(host, Holder::Entity(id), data);
}

pub fn forget(id: u32) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    HURT.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    SPEAKS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    SIZES.lock().unwrap_or_else(|p| p.into_inner()).clear();
    HURT.lock().unwrap_or_else(|p| p.into_inner()).clear();
    SPEAKS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    BUBBLES.lock().unwrap_or_else(|p| p.into_inner()).clear();
    LOOKS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// `isInvulnerableTo`: falls, drowning, walls, lava and fire's flames hurt it not (a falling
/// block's damage is compared with a new source and never matches). True to cancel.
pub fn immune(damage_type: &str) -> bool {
    matches!(damage_type, "minecraft:fall" | "minecraft:drown" | "minecraft:in_wall" | "minecraft:lava" | "minecraft:in_fire")
}

/// Hurt by `attacker`: its `HurtByTargetGoal` hears it at its next tick, and it is no longer in
/// love (`Animal.hurt`).
pub fn hurt_by(serpent: u32, attacker: i32) {
    if !SIZES.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&serpent) {
        return;
    }
    if let Some(b) = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&serpent) {
        b.love = 0;
    }
    if attacker > 0 {
        HURT.lock().unwrap_or_else(|p| p.into_inner()).insert(serpent, attacker as u32);
    }
}

/// Its voice or cry was heard (`playAmbientSound`, `playHurtSound`): it speaks if it plays nothing.
pub fn heard(id: u32) {
    SPEAKS.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
}

/// `killedEntity`: after a kill it chooses its bite or its bubbles at random.
pub fn killed(serpent: u32) {
    if let Some(b) = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&serpent) {
        b.attack_decision = next(&mut b.rng) & 1 == 0;
    }
}

/// Whether a serpent stands where a sound plays: the wolf template's shake after a swim is none
/// of its own.
pub fn stands_at(host: &dyn ServerHost, level: LevelRef, at: [f64; 3]) -> bool {
    let r = 0.5;
    level
        .entities_in(host, [at[0] - r, at[1] - r, at[2] - r], [at[0] + r, at[1] + r, at[2] + r])
        .unwrap_or_default()
        .into_iter()
        .any(|e| kind_of(host, e) == TYPE && e.position(host).is_some_and(|p| dist2(p, at) < r * r))
}

/// `provoke` by another serpent's alarm (`HurtByTargetGoal.alertOthers`): its target, which no
/// goal of its own holds.
fn provoke(id: u32, target: u32) {
    if let Some(b) = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&id)
        && b.target.is_none()
    {
        b.target = Some(target);
        b.found = Found::External;
    }
}

fn start_anim(data: &mut CreatureData, brain: &mut Brain, id: u8, now: i64) {
    let counter = (data.anim >> 4).wrapping_add(1) & 15;
    data.anim = (counter << 4) | id;
    data.anim_at = now;
    brain.anim = id;
    brain.anim_tick = 0;
}

/// What a tick reads once.
#[derive(Clone, Copy)]
struct Cx {
    entity: EntityRef,
    living: LivingRef,
    mob: MobRef,
    level: LevelRef,
    pos: [f64; 3],
    in_water: bool,
    on_ground: bool,
    now: i64,
    scale: f64,
    pitch: f32,
}

/// One server tick of a serpent, before its template's.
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
    // `tick`: gone in peaceful.
    if level.difficulty(&*host) == Some("peaceful") {
        let _ = entity.discard(host);
        return;
    }
    let before = data.clone();
    let scale = scale_of(&data);
    if !brain.started {
        brain.started = true;
        brain.rng = mix(id as u64 ^ 0x5E45_7A11) | 1;
        brain.saved_health = data.health;
        brain.segs = [pos; 9];
    }
    super::keep_max_health(host, living, max_health(&data), brain.saved_health);
    brain.ticks += 1;
    let now = level.game_time(&*host).unwrap_or(0);
    let in_water = entity.is_in_water(&*host).unwrap_or(false);
    let on_ground = entity.on_ground(&*host).unwrap_or(false);
    let [mut yaw, _] = entity.rotation(&*host).unwrap_or([0.0, 0.0]);
    let cx = Cx { entity, living, mob, level, pos, in_water, on_ground, now, scale, pitch: brain.pitch };
    let mut v = entity.velocity(&*host).unwrap_or([0.0; 3]);
    // The template dragged it as water does (0.8, 0.005 down): its own `travel` keeps nine tenths
    // and sinks it 0.005 only without a target. The template's leap up a wall it swims against
    // (0.3 up) is not Ice and Fire's.
    if brain.was_in_water {
        v[0] = v[0] / 0.8 * 0.9;
        v[1] = if (v[1] - 0.3f32 as f64).abs() < 1.0e-6 { brain.last_vy * 0.9 } else { (v[1] + 0.005) / 0.8 * 0.9 };
        v[2] = v[2] / 0.8 * 0.9;
        if !brain.had_target {
            v[1] -= 0.005;
        }
    }
    let hurt = HURT.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    if let Some(attacker) = hurt
        && host.entity(attacker).and_then(|a| host.living(a)).is_some()
    {
        brain.hurt_by = Some((attacker, now as u64));
    }
    let prev_jumping = data.has(flag::JUMPING);

    // `super.aiStep`: the love it was given runs out, then its goals (every other tick their
    // choice, the running ones' ticks), its way and its move control.
    if brain.love > 0 {
        brain.love -= 1;
        if brain.love % 10 == 0 {
            love_heart(host, &cx, 1);
        }
    }
    if (brain.ticks + id as u64) % 2 == 0 || brain.ticks <= 1 {
        targets(host, &cx, &data, brain);
        goals(host, &cx, &mut data, brain, &mut v, &mut yaw);
    }
    looks(host, &cx, brain);
    navigate(&cx, brain, v);
    steer(host, &cx, brain, &mut v, &mut yaw);
    let has_target = brain.target.is_some();

    // Ice and Fire's own part of `aiStep`.
    let since_roar = now - data.until;
    if since_roar > ROAR_EVERY
        && at_surface(&*host, level, pos)
        && brain.anim != anim_id::BITE
        && brain.jump_progress == 0.0
        && !data.has(flag::JUMPING)
    {
        start_anim(&mut data, brain, anim_id::ROAR, now);
        data.until = now;
    }
    if brain.anim == anim_id::ROAR && brain.anim_tick == 1 {
        sound(host, entity, "iceandfire:sea_serpent_roar", 2.0, 1.0);
    }
    if brain.anim == anim_id::BITE && brain.anim_tick == 5 {
        sound(host, entity, "iceandfire:sea_serpent_bite", 1.0, 1.0);
    }
    if data.has(flag::JUMPING) && is_water(&*host, level, [block_pos(pos)[0], block_pos(pos)[1] + 2, block_pos(pos)[2]]) {
        data.set(flag::JUMPING, false);
    }
    let airborne = !in_water && !on_ground && v[1] >= 0.0;
    data.set(flag::AIRBORNE, airborne);
    if airborne && brain.jump_progress < 10.0 {
        brain.jump_progress += 0.5;
    } else if !airborne && brain.jump_progress > 0.0 {
        brain.jump_progress -= 0.5;
    }
    // Down again from a leap: the splash, which hurts and throws what is near.
    if prev_jumping && !data.has(flag::JUMPING) {
        sound(host, entity, "iceandfire:sea_serpent_splash", 5.0, 0.75);
        slam_bubbles(host, &cx, &mut brain.rng);
        splash(host, &cx, &mut brain.rng);
    }
    // Its pitch follows its rise and fall (`setXRot(clamp(vy * 20))`), as the move will leave it.
    let vy_after = if in_water { v[1] * 0.9 - if has_target { 0.0 } else { 0.005 } } else { (v[1] - 0.08) * 0.98 };
    let mut pitch = (vy_after as f32 * 20.0).clamp(-90.0, 90.0);
    // The bite or the bubbles (`attackDecision`).
    if brain.attack_decision {
        data.set(flag::BREATHING, false);
    }
    let target = brain.target.and_then(|t| host.entity(t)).filter(|t| alive(&*host, *t));
    match target {
        Some(t) if brain.anim != anim_id::ROAR => {
            let tp = t.position(&*host).unwrap_or(pos);
            if !brain.attack_decision {
                let wet = t.is_in_water(&*host).unwrap_or(false);
                let sees = living.has_line_of_sight(&*host, t).unwrap_or(false);
                if !wet || !sees || dist2(pos, tp).sqrt() < 30.0 * scale {
                    brain.attack_decision = true;
                }
                if !brain.attack_decision {
                    shoot(host, &cx, &mut data, brain, t, &mut yaw, &mut pitch);
                }
            } else if dist2(pos, tp) > 200.0 * scale {
                brain.attack_decision = false;
            }
        }
        _ => data.set(flag::BREATHING, false),
    }
    // The bite lands on its animation's sixth tick, on a target it touches or is near.
    if brain.anim == anim_id::BITE
        && brain.anim_tick == 6
        && let Some(t) = target
        && (touching(&*host, &cx, brain, t) || t.position(&*host).is_some_and(|tp| dist2(pos, tp) < 50.0))
    {
        let damage = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(BASE_ATTACK).floor() as f32;
        let _ = t.hurt(host, "minecraft:mob_attack", damage, Some(entity), Some(entity));
        brain.attack_decision = next(&mut brain.rng) & 1 == 0;
    }
    if GRIEFING {
        break_plants(host, &cx);
    }
    // In a boat: the boat is gone and it swims free.
    if let Some(boat) = entity.vehicle(&*host).map(|b| b.root_vehicle(&*host).unwrap_or(b))
        && is_boat(&kind_of(&*host, boat))
    {
        let _ = boat.remove(host, mod_api::RemovalReason::Killed);
        let _ = entity.stop_riding(host);
    }
    // `tick`: `jumpCooldown` counts down after `aiStep` counted it up: what a goal set stays.
    let jc = data.level as i32 + 1;
    data.level = (if jc > 0 { jc - 1 } else { jc }).clamp(0, u16::MAX as i32) as u16;
    // Its parts follow, each a tick behind the one before.
    follow_parts(brain, pos, yaw, scale);
    if let Some(t) = brain.target
        && !host.entity(t).is_some_and(|e| alive(&*host, e))
    {
        brain.target = None;
        brain.found = Found::None;
    }
    // A cry heard: it speaks, if it plays nothing else.
    if SPEAKS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id) && brain.anim == 0 {
        start_anim(&mut data, brain, anim_id::SPEAK, now);
    }
    if brain.anim != 0 {
        brain.anim_tick += 1;
        if brain.anim_tick >= anim_id::length(brain.anim) {
            brain.anim = 0;
            brain.anim_tick = 0;
        }
    }
    let _ = entity.set_rotation(host, yaw, pitch);
    let _ = entity.set_head_yaw(host, yaw);
    let _ = entity.set_velocity(host, v);
    brain.pitch = pitch;
    brain.was_in_water = in_water;
    brain.last_vy = v[1];
    brain.had_target = brain.target.is_some();
    if let Some(h) = living.health(&*host)
        && h > 0.0
        && ((h - brain.saved_health).abs() >= 1.0 || (brain.ticks % 100 == 0 && h != brain.saved_health))
    {
        data.health = h;
        brain.saved_health = h;
    }
    // Its target, running goals and the goal that found its target, for `data get` (the client
    // draws none of them).
    data.target = brain.target.map_or(0, |t| t as i32);
    data.count = brain.running;
    data.command = match brain.found {
        Found::None => 0,
        Found::HurtBy => 1,
        Found::Wet => 2,
        Found::Player => 3,
        Found::External => 4,
    };
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
}

/// `isAtSurface`: water under its feet and none over them.
fn at_surface(host: &dyn ServerHost, level: LevelRef, pos: [f64; 3]) -> bool {
    let b = block_pos(pos);
    is_water(host, level, [b[0], b[1] - 1, b[2]]) && !is_water(host, level, [b[0], b[1] + 1, b[2]])
}

/// The serpent's box, `[min, max]`.
fn own_box(pos: [f64; 3], scale: f64) -> [[f64; 3]; 2] {
    let h = BASE * scale / 2.0;
    [[pos[0] - h, pos[1], pos[2] - h], [pos[0] + h, pos[1] + BASE * scale, pos[2] + h]]
}

/// `segments`: the four of its neck (`-0.4 x` its size ahead, 0.45 x 0.4 big) and the five of its
/// tail (0.5 x behind, 0.5 x 0.5 big), each where the one before it was a tick ago, turned as its
/// body is (`EntityMutlipartPart.tick` with `isSlowFollow`).
fn follow_parts(brain: &mut Brain, pos: [f64; 3], yaw: f32, scale: f64) {
    let (s, c) = ((yaw as f64).to_radians().sin(), (yaw as f64).to_radians().cos());
    let off = |r: f64| [r * s, 0.0, -r * c];
    let old = brain.segs;
    for i in 0..9 {
        let (from, r) = match i {
            0 => (pos, -0.4 * scale),
            1..=3 => (old[i - 1], -0.4 * scale),
            4 => (pos, 0.5 * scale),
            _ => (old[i - 1], 0.5 * scale),
        };
        let o = off(r);
        brain.segs[i] = [from[0] + o[0], from[1] + o[1], from[2] + o[2]];
    }
}

fn part_box(brain: &Brain, i: usize, scale: f64) -> [[f64; 3]; 2] {
    let (w, h) = if i <= 3 { (0.45 * scale, 0.4 * scale) } else { (0.5 * scale, 0.5 * scale) };
    let p = brain.segs[i];
    [[p[0] - w / 2.0, p[1], p[2] - w / 2.0], [p[0] + w / 2.0, p[1] + h, p[2] + w / 2.0]]
}

fn intersects(a: [[f64; 3]; 2], b: [[f64; 3]; 2]) -> bool {
    (0..3).all(|k| a[0][k] < b[1][k] && a[1][k] > b[0][k])
}

/// `expandTowards(1, 1, 1)`: one more block towards +x, +y and +z.
fn grown(b: [[f64; 3]; 2]) -> [[f64; 3]; 2] {
    [b[0], [b[1][0] + 1.0, b[1][1] + 1.0, b[1][2] + 1.0]]
}

/// `isTouchingMob`: its box or one of its parts', one block bigger towards +x, +y, +z, meets `t`'s.
fn touching(host: &dyn ServerHost, cx: &Cx, brain: &Brain, t: EntityRef) -> bool {
    let Some(tb) = t.bounding_box(host) else { return false };
    if intersects(grown(own_box(cx.pos, cx.scale)), tb) {
        return true;
    }
    (0..9).any(|i| intersects(grown(part_box(brain, i, cx.scale)), tb))
}

/// `shouldUseJumpAttack`: the target is not in water, or the water ends over its head
/// (`isPreyAtSurface`).
fn should_jump(host: &dyn ServerHost, level: LevelRef, t: EntityRef) -> bool {
    if !t.is_in_water(host).unwrap_or(false) {
        return true;
    }
    let Some(tp) = t.position(host) else { return false };
    let h = t.dimensions(host).map(|d| d[1]).unwrap_or(1.8).ceil() as i32;
    let b = block_pos(tp);
    !is_water(host, level, [b[0], b[1] + h, b[2]])
}

/// The target goals, every other tick: a running one may stop (`TargetGoal.canContinueToUse`);
/// then `HurtByTargetGoal` (1, and it alarms the serpents round it), the nearest wet living thing
/// (2, one try in 75) and the nearest player (3), both only while it is in water and not leaping
/// (`FlyingAITarget`), each if no goal of a smaller number holds its target.
fn targets(host: &mut dyn ServerHost, cx: &Cx, data: &CreatureData, brain: &mut Brain) {
    if let Some(t) = brain.target
        && matches!(brain.found, Found::HurtBy | Found::Wet | Found::Player)
    {
        let te = host.entity(t);
        let keep = te.is_some_and(|e| alive(&*host, e))
            && !te.is_some_and(|e| untouchable(host, e))
            && te.and_then(|e| e.position(&*host)).is_some_and(|tp| dist2(cx.pos, tp) <= FOLLOW * FOLLOW);
        let mut keep = keep;
        if keep && brain.found == Found::HurtBy {
            let seen = te.is_some_and(|e| cx.living.has_line_of_sight(&*host, e).unwrap_or(false));
            brain.unseen = if seen { 0 } else { brain.unseen + 1 };
            if brain.unseen > 150 {
                keep = false;
            }
        }
        if !keep {
            brain.target = None;
            brain.found = Found::None;
        }
    }
    if let Some((attacker, at)) = brain.hurt_by
        && at != brain.hurt_taken
        && brain.found.yields_to(1)
        && let Some(a) = host.entity(attacker)
        && alive(&*host, a)
        && !untouchable(host, a)
    {
        brain.hurt_taken = at;
        brain.target = Some(attacker);
        brain.found = Found::HurtBy;
        brain.unseen = 0;
        alarm(host, cx, attacker);
    }
    let free = cx.in_water && !data.has(flag::JUMPING);
    if free && brain.found.yields_to(2) && int(&mut brain.rng, 75) == 0
        && let Some(e) = nearest_wet(host, cx)
    {
        brain.target = Some(e);
        brain.found = Found::Wet;
    }
    if free && brain.found.yields_to(3)
        && let Some(e) = nearest_player(host, cx, FOLLOW, true)
    {
        brain.target = Some(e);
        brain.found = Found::Player;
    }
}

/// `alertOthers`: the serpents within its follow range (10 up or down) that fight nothing take
/// `attacker` for their target.
fn alarm(host: &mut dyn ServerHost, cx: &Cx, attacker: u32) {
    let p = cx.pos;
    let (min, max) = ([p[0] - FOLLOW, p[1] - 10.0, p[2] - FOLLOW], [p[0] + 1.0 + FOLLOW, p[1] + 11.0, p[2] + 1.0 + FOLLOW]);
    for other in cx.level.entities_in(&*host, min, max).unwrap_or_default() {
        if other.id() != cx.entity.id() && kind_of(&*host, other) == TYPE {
            provoke(other.id(), attacker);
        }
    }
}

/// The search box of `FlyingAITarget`: its own box grown by the range every way.
fn in_search_box(cx: &Cx, p: [f64; 3], range: f64) -> bool {
    let b = own_box(cx.pos, cx.scale);
    (0..3).all(|k| p[k] >= b[0][k] - range && p[k] <= b[1][k] + range)
}

/// The nearest living thing in water within its follow range (`NOT_SEA_SERPENT_IN_WATER`), not a
/// serpent, not a statue, not a player in creative.
fn nearest_wet(host: &mut dyn ServerHost, cx: &Cx) -> Option<u32> {
    let b = own_box(cx.pos, cx.scale);
    let r = FOLLOW;
    let eye = [cx.pos[0], cx.pos[1] + BASE * cx.scale * 0.85, cx.pos[2]];
    let mut best: Option<(f64, u32)> = None;
    let found = cx
        .level
        .entities_in(&*host, [b[0][0] - r, b[0][1] - r, b[0][2] - r], [b[1][0] + r, b[1][1] + r, b[1][2] + r])
        .unwrap_or_default();
    for e in found {
        if e.id() == cx.entity.id() || kind_of(&*host, e) == TYPE || !alive(&*host, e) {
            continue;
        }
        if !e.is_in_water(&*host).unwrap_or(false) || untouchable(host, e) {
            continue;
        }
        let Some(p) = e.position(&*host) else { continue };
        if dist2(cx.pos, p) > r * r {
            continue;
        }
        let d = dist2(eye, p);
        if best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, e.id()));
        }
    }
    best.map(|(_, id)| id)
}

/// The nearest player within `range` that can be fought (not creative, not a spectator), in the
/// search box when `boxed` (a crouching one is seen at four fifths of the range).
fn nearest_player(host: &mut dyn ServerHost, cx: &Cx, range: f64, boxed: bool) -> Option<u32> {
    let eye = [cx.pos[0], cx.pos[1] + BASE * cx.scale * 0.85, cx.pos[2]];
    let mut best: Option<(f64, u32)> = None;
    for p in cx.level.online_players(&*host).unwrap_or_default() {
        let pe = p.entity();
        if p.is_creative(&*host).unwrap_or(false) || p.is_spectator(&*host).unwrap_or(false) || !alive(&*host, pe) {
            continue;
        }
        let Some(pp) = pe.position(&*host) else { continue };
        if boxed && !in_search_box(cx, pp, range) {
            continue;
        }
        let seen = if pe.is_crouching(&*host).unwrap_or(false) { range * 0.8 } else { range };
        if dist2(cx.pos, pp) > seen * seen {
            continue;
        }
        let d = dist2(eye, pp);
        if best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, pe.id()));
        }
    }
    best.map(|(_, id)| id)
}

/// The goal selector, every other tick: a running goal that may not go on stops; then each goal
/// whose flags are free, or held by one that may be interrupted and has a larger priority number,
/// and that can be used starts, in the order they were added; then the running ones tick.
fn goals(host: &mut dyn ServerHost, cx: &Cx, data: &mut CreatureData, brain: &mut Brain, v: &mut [f64; 3], yaw: &mut f32) {
    let jc = data.level as i32;
    let target = brain.target.and_then(|t| host.entity(t)).filter(|t| alive(&*host, *t));
    let leaping = |v: &[f64; 3]| v[1] * v[1] >= 0.03 || cx.pitch == 0.0 || cx.pitch.abs() >= 10.0 || !cx.in_water;
    for g in 0..goal::COUNT {
        if !brain.runs(g) {
            continue;
        }
        let keep = match g {
            goal::GET_IN_WATER => {
                brain.nav.is_some() && brain.water_target.is_some() && !is_water(&*host, cx.level, block_pos(cx.pos))
            }
            goal::MELEE_JUMP => target.is_some() && jc > 0 && leaping(v) && !cx.on_ground,
            goal::MELEE => target.is_some_and(|t| !untouchable(host, t)),
            goal::SWIM => brain.nav.is_some() && !cx.entity.is_vehicle(&*host).unwrap_or(false),
            goal::JUMP => jc > 0 && leaping(v) && !cx.on_ground,
            goal::LOOK_AROUND => brain.look_time >= 0,
            goal::LOOK_AT_PLAYER => {
                brain.look_time > 0
                    && brain
                        .look_player
                        .and_then(|p| host.entity(p))
                        .filter(|e| alive(&*host, *e))
                        .and_then(|e| e.position(&*host))
                        .is_some_and(|p| dist2(cx.pos, p) <= 36.0)
            }
            _ => false,
        };
        if !keep {
            stop(host, data, brain, g);
        }
    }
    for g in 0..goal::COUNT {
        if brain.runs(g) {
            continue;
        }
        let flags = goal::FLAGS[g];
        let free = (0..3).all(|f| {
            flags & (1 << f) == 0
                || brain.owners[f].is_none_or(|o| goal::INTERRUPTABLE[o] && goal::PRIORITY[g] < goal::PRIORITY[o])
        });
        if !free {
            continue;
        }
        let jc = data.level as i32;
        let usable = match g {
            goal::GET_IN_WATER => {
                if (jc == 0 || cx.on_ground) && !is_water(&*host, cx.level, block_pos(cx.pos)) {
                    brain.water_target = water_nearby(&*host, cx, &mut brain.rng);
                    brain.water_target.is_some()
                } else {
                    false
                }
            }
            goal::MELEE_JUMP => target.is_some_and(|t| should_jump(&*host, cx.level, t)) && !cx.on_ground,
            goal::MELEE => target.is_some_and(|t| !(should_jump(&*host, cx.level, t) && jc <= 0)),
            goal::SWIM => {
                if cx.entity.is_vehicle(&*host).unwrap_or(false) || target.is_some() || int(&mut brain.rng, 2) != 0 {
                    false
                } else {
                    match swim_target(&*host, cx, jc, &mut brain.rng) {
                        Some(p) => {
                            brain.nav = Some(p);
                            true
                        }
                        None => false,
                    }
                }
            }
            goal::JUMP => int(&mut brain.rng, 4) == 0 && target.is_none() && jc == 0 && room_to_leap(&*host, cx, *yaw),
            goal::LOOK_AROUND => unit(&mut brain.rng) < 0.02,
            goal::LOOK_AT_PLAYER => {
                if unit(&mut brain.rng) >= 0.02 {
                    false
                } else {
                    brain.look_player = nearest_any_player(&*host, cx, 6.0);
                    brain.look_player.is_some()
                }
            }
            _ => false,
        };
        if !usable {
            continue;
        }
        for f in 0..3 {
            if flags & (1 << f) != 0 {
                if let Some(o) = brain.owners[f] {
                    stop(host, data, brain, o);
                }
                brain.owners[f] = Some(g);
            }
        }
        brain.running |= 1 << g;
        start(host, cx, data, brain, g, target, v, yaw);
    }
    for g in [goal::MELEE_JUMP, goal::MELEE, goal::JUMP] {
        if brain.runs(g) {
            tick_goal(host, cx, data, brain, g, target);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn start(host: &mut dyn ServerHost, cx: &Cx, data: &mut CreatureData, brain: &mut Brain, g: usize, target: Option<EntityRef>, v: &mut [f64; 3], yaw: &mut f32) {
    match g {
        goal::GET_IN_WATER => {
            if let Some(p) = brain.water_target {
                move_to(brain, [p[0] as f64, p[1] as f64, p[2] as f64], 1.5);
            }
        }
        goal::MELEE_JUMP => {
            let Some(t) = target else { return };
            let Some(tp) = t.position(&*host) else { return };
            let (dx, dz) = (tp[0] - cx.pos[0], tp[2] - cx.pos[2]);
            if dx * dx + dz * dz < 300.0 {
                *yaw = (dz.atan2(dx).to_degrees() - 90.0) as f32;
                let (sx, sz) = (dx.abs().clamp(0.0, 1.0), dz.abs().clamp(0.0, 1.0));
                let up = 1.0 + unit(&mut brain.rng) as f32 * 0.8;
                v[0] += dx * 0.3 * sx * 0.3;
                v[1] += up as f64;
                v[2] += dz * 0.3 * sz * 0.3;
                brain.nav = None;
                data.level = (32 + int(&mut brain.rng, 32)) as u16;
            } else {
                move_to(brain, tp, 1.0);
            }
        }
        goal::MELEE => {
            if !cx.in_water
                && let Some(tp) = target.and_then(|t| t.position(&*host))
            {
                move_to(brain, tp, 1.0);
            }
            brain.melee_delay = 0;
        }
        goal::SWIM => {
            if let Some(p) = brain.nav {
                move_to(brain, p, 1.0);
            }
        }
        goal::JUMP => {
            let (dx, dz) = facing(*yaw);
            let up = 1.0 + unit(&mut brain.rng) * 0.8;
            v[0] += dx as f64 * 0.6;
            v[1] += up;
            v[2] += dz as f64 * 0.6;
            data.set(flag::JUMPING, true);
            brain.nav = None;
            data.level = (100 + int(&mut brain.rng, 100)) as u16;
        }
        goal::LOOK_AROUND => {
            let a = std::f64::consts::TAU * unit(&mut brain.rng);
            brain.look_rel = [a.cos(), a.sin()];
            brain.look_time = 20 + int(&mut brain.rng, 20) as i32;
        }
        goal::LOOK_AT_PLAYER => {
            brain.look_time = 40 + int(&mut brain.rng, 40) as i32;
        }
        _ => {}
    }
}

fn stop(host: &mut dyn ServerHost, data: &mut CreatureData, brain: &mut Brain, g: usize) {
    brain.running &= !(1 << g);
    for f in 0..3 {
        if brain.owners[f] == Some(g) {
            brain.owners[f] = None;
        }
    }
    match g {
        goal::MELEE_JUMP => brain.jump_hit_cooldown = 0,
        // `SeaSerpentAIAttackMelee.stop`: a creative player is let go; the way stops.
        goal::MELEE => {
            if let Some(t) = brain.target.and_then(|t| host.entity(t))
                && untouchable(host, t)
            {
                brain.target = None;
                brain.found = Found::None;
            }
            brain.nav = None;
        }
        goal::SWIM => brain.nav = None,
        goal::JUMP => data.set(flag::JUMPING, false),
        goal::LOOK_AT_PLAYER => brain.look_player = None,
        _ => {}
    }
}

/// The running goals' ticks (`requiresUpdateEveryTick` is false for them: every other tick).
fn tick_goal(host: &mut dyn ServerHost, cx: &Cx, data: &mut CreatureData, brain: &mut Brain, g: usize, target: Option<EntityRef>) {
    match g {
        goal::MELEE_JUMP | goal::JUMP => {
            let heard = if g == goal::JUMP { &mut brain.jump_heard } else { &mut brain.melee_jump_heard };
            if !*heard && is_water(&*host, cx.level, block_pos(cx.pos)) {
                *heard = true;
                sound(host, cx.entity, "minecraft:entity.dolphin.jump", 1.0, 1.0);
            }
            if g == goal::MELEE_JUMP {
                if brain.jump_hit_cooldown > 0 {
                    brain.jump_hit_cooldown -= 1;
                }
                if let Some(tp) = target.and_then(|t| t.position(&*host)) {
                    let d = dist2(cx.pos, tp).sqrt();
                    if d < 3.0 && brain.jump_hit_cooldown <= 0 {
                        // `onJumpHit` does nothing.
                        brain.jump_hit_cooldown = 20;
                    } else if d < 5.0 && brain.anim != anim_id::BITE {
                        start_anim(data, brain, anim_id::BITE, cx.now);
                    }
                }
            }
        }
        goal::MELEE => {
            let Some(t) = target else { return };
            let Some(tp) = t.position(&*host) else { return };
            if let Some(eye) = t.eye_position(&*host) {
                let _ = cx.mob.look_at(host, eye);
            }
            brain.melee_delay -= 1;
            let moved = brain.melee_at.is_none_or(|at| dist2(at, tp) >= 1.0);
            if brain.melee_delay <= 0 && (moved || unit(&mut brain.rng) < 0.05) {
                let min_y = t.bounding_box(&*host).map(|b| b[0][1]).unwrap_or(tp[1]);
                let d = dist2(cx.pos, [tp[0], min_y, tp[2]]);
                brain.melee_at = Some([tp[0], min_y, tp[2]]);
                brain.melee_delay = 4 + int(&mut brain.rng, 7) as i32;
                if d > 1024.0 {
                    brain.melee_delay += 10;
                } else if d > 256.0 {
                    brain.melee_delay += 5;
                }
                move_to(brain, tp, 1.0);
            }
            // `checkAndPerformAttack`: touching it, a swing and `doHurtTarget` (its bite).
            if touching(&*host, cx, brain, t) {
                let _ = cx.living.swing(host, Hand::Main, false);
                if brain.anim != anim_id::BITE {
                    start_anim(data, brain, anim_id::BITE, cx.now);
                }
            }
        }
        _ => {}
    }
}

/// `RandomLookAroundGoal` and `LookAtPlayerGoal` tick every tick: where its eyes go.
fn looks(host: &mut dyn ServerHost, cx: &Cx, brain: &mut Brain) {
    let eye = BASE * cx.scale * 0.85;
    if brain.runs(goal::LOOK_AROUND) {
        brain.look_time -= 1;
        let _ = cx.mob.look_at(host, [cx.pos[0] + brain.look_rel[0], cx.pos[1] + eye, cx.pos[2] + brain.look_rel[1]]);
    } else if brain.runs(goal::LOOK_AT_PLAYER) {
        brain.look_time -= 1;
        if let Some(e) = brain.look_player.and_then(|p| host.entity(p)).and_then(|e| e.eye_position(&*host)) {
            let _ = cx.mob.look_at(host, e);
        }
    }
}

fn nearest_any_player(host: &dyn ServerHost, cx: &Cx, r: f64) -> Option<u32> {
    let eye = [cx.pos[0], cx.pos[1] + BASE * cx.scale * 0.85, cx.pos[2]];
    let mut best: Option<(f64, u32)> = None;
    for p in cx.level.online_players(host).unwrap_or_default() {
        let Some(pp) = p.entity().position(host) else { continue };
        let d = dist2(eye, pp);
        if d <= r * r && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, p.entity().id()));
        }
    }
    best.map(|(_, id)| id)
}

/// `Direction.fromYRot`: the step of the way it faces.
fn facing(yaw: f32) -> (i32, i32) {
    match (((yaw as f64 / 90.0) + 0.5).floor() as i64).rem_euclid(4) {
        0 => (0, 1),
        1 => (-1, 0),
        2 => (0, -1),
        _ => (1, 0),
    }
}

/// `SeaSerpentAIJump.canUse`'s look ahead: water it can swim through, with two blocks of air over
/// it, along the way it faces at 0, 2, 4, 5, 6 and 7 blocks.
fn room_to_leap(host: &dyn ServerHost, cx: &Cx, yaw: f32) -> bool {
    let (dx, dz) = facing(yaw);
    let b = block_pos(cx.pos);
    [0, 2, 4, 5, 6, 7].iter().all(|k| {
        let p = [b[0] + dx * k, b[1], b[2] + dz * k];
        is_water(host, cx.level, p)
            && !blocks_motion(host, cx.level, p)
            && is_air(host, cx.level, [p[0], p[1] + 1, p[2]])
            && is_air(host, cx.level, [p[0], p[1] + 2, p[2]])
    })
}

/// `SeaSerpentAIGetInWater.generateTarget`: 15 tries within ±8 across, 3 up then down through the
/// empty blocks; the last that holds water.
fn water_nearby(host: &dyn ServerHost, cx: &Cx, rng: &mut u64) -> Option<[i32; 3]> {
    let b = block_pos(cx.pos);
    let mut found = None;
    for _ in 0..15 {
        let mut p = [b[0] + int(rng, 16) as i32 - 8, b[1] + 3, b[2] + int(rng, 16) as i32 - 8];
        while is_air(host, cx.level, p) && p[1] > 1 {
            p[1] -= 1;
        }
        if is_water(host, cx.level, p) {
            found = Some(p);
        }
    }
    found
}

/// `SeaSerpentAIRandomSwimming.getPosition`: with no jump on it yet, straight up to 4.5 blocks over
/// the water (where two blocks of air are over it); else 15 tries for water within ±8 every way
/// (down through air), the last one's middle.
fn swim_target(host: &dyn ServerHost, cx: &Cx, jc: i32, rng: &mut u64) -> Option<[f64; 3]> {
    let b = block_pos(cx.pos);
    if jc <= 0 {
        let mut up = b;
        while is_water(host, cx.level, up) && up[1] < 320 {
            up[1] += 1;
        }
        let below = [up[0], up[1] - 1, up[2]];
        let air_above = is_air(host, cx.level, up) && is_air(host, cx.level, [up[0], up[1] + 1, up[2]]);
        if air_above && is_water(host, cx.level, below) && !blocks_motion(host, cx.level, below) {
            return Some([up[0] as f64 + 0.5, up[1] as f64 + 4.5, up[2] as f64 + 0.5]);
        }
        return None;
    }
    let mut found = None;
    for _ in 0..15 {
        let mut p = [b[0] + int(rng, 16) as i32 - 8, b[1] + int(rng, 16) as i32 - 8, b[2] + int(rng, 16) as i32 - 8];
        while is_air(host, cx.level, p) && !has_fluid(host, cx.level, p) && p[1] > 1 {
            p[1] -= 1;
        }
        if is_water(host, cx.level, p) {
            found = Some(p);
        }
    }
    found.map(|p| [p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5])
}

fn move_to(brain: &mut Brain, at: [f64; 3], speed: f64) {
    brain.nav = Some(at);
    brain.nav_speed = speed;
    brain.nav_ticks = 0;
}

/// The next point of its way (`Path.getEntityPosAtNode`: the block's corner plus half its width
/// rounded up), straight to the destination.
fn way_point(dest: [f64; 3], scale: f64) -> [f64; 3] {
    let off = ((BASE * scale + 1.0).floor()) * 0.5;
    [dest[0].floor() + off, dest[1].floor(), dest[2].floor() + off]
}

/// The navigation: straight for its destination; done within reach of the block's middle (in
/// water `SeaSerpentPathNavigator`: twice the reach up or down; on land within a block), or stuck
/// (it moved less than 1.5 blocks in 100 ticks).
fn navigate(cx: &Cx, brain: &mut Brain, v: [f64; 3]) {
    let Some(dest) = brain.nav else {
        brain.nav_ticks = 0;
        return;
    };
    let node = [dest[0].floor() + 0.5, dest[1].floor() + 0.5, dest[2].floor() + 0.5];
    let w = BASE * cx.scale;
    let mut reach = if w > 0.75 { w / 2.0 } else { 0.75 - w / 2.0 };
    if v[0].abs() > 0.2 || v[2].abs() > 0.2 {
        reach *= (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() * 6.0;
    }
    let p = cx.pos;
    let up_down = if cx.in_water { (p[1] - node[1]).abs() < reach * 2.0 } else { (p[1] - dest[1].floor()).abs() < 1.0 };
    if (p[0] - node[0]).abs() < reach && (p[2] - node[2]).abs() < reach && up_down {
        brain.nav = None;
        brain.nav_ticks = 0;
        return;
    }
    if brain.nav_ticks == 0 {
        brain.nav_check = p;
    }
    brain.nav_ticks += 1;
    if brain.nav_ticks % 100 == 0 {
        if dist2(p, brain.nav_check) < 2.25 {
            brain.nav = None;
            brain.nav_ticks = 0;
            return;
        }
        brain.nav_check = p;
    }
}

/// The move control. In water (`SwimmingMoveHelper` and `travel`): 0.005 up; along its way it
/// turns at most 10 degrees a tick, its speed is the way's x 3 x 0.02, it rises or sinks by that
/// speed x the height to go x 0.6, and swims along its pitch (turned at most a degree towards the
/// way). On land the template's move control walks it.
fn steer(host: &mut dyn ServerHost, cx: &Cx, brain: &mut Brain, v: &mut [f64; 3], yaw: &mut f32) {
    if cx.in_water {
        v[1] += 0.005;
    }
    let Some(dest) = brain.nav else { return };
    let w = way_point(dest, cx.scale);
    if !cx.in_water {
        let _ = cx.mob.set_wanted_position(host, w, brain.nav_speed);
        return;
    }
    let d = [w[0] - cx.pos[0], w[1] - cx.pos[1], w[2] - cx.pos[2]];
    if d[0] * d[0] + d[1] * d[1] + d[2] * d[2] < 2.5000003e-7 {
        return;
    }
    *yaw = rotlerp(*yaw, (d[2].atan2(d[0]).to_degrees() - 90.0) as f32, 10.0);
    let f1 = brain.nav_speed * 3.0;
    let speed = f1 * 0.02;
    let horizontal = (d[0] * d[0] + d[2] * d[2]).sqrt();
    let f2 = (-(d[1].atan2(horizontal).to_degrees()) as f32).clamp(-85.0, 85.0);
    v[1] += speed * d[1] * 0.6;
    let pitch = rotlerp(cx.pitch, f2, 1.0) as f64;
    let zza = pitch.to_radians().cos() * f1 * 0.98;
    let yya = -pitch.to_radians().sin() * f1;
    // `moveRelative(speed, (0, yya, zza))`: the input, at most of length 1, times the speed.
    let len = (yya * yya + zza * zza).sqrt();
    let n = if len > 1.0 { len } else { 1.0 };
    let (iy, iz) = (yya / n * speed, zza / n * speed);
    let (s, c) = ((*yaw as f64).to_radians().sin(), (*yaw as f64).to_radians().cos());
    v[0] += -iz * s;
    v[1] += iy;
    v[2] += iz * c;
}

/// `shoot`: out of the water it bites instead. Breathing, it is heard every 40 ticks (4) and every
/// tenth tick blows a bubble from its head (its first part plus 1.3 x its size ahead, 0.2 x up) at
/// its target; else it starts breathing. It looks at its target.
#[allow(clippy::too_many_arguments)]
fn shoot(host: &mut dyn ServerHost, cx: &Cx, data: &mut CreatureData, brain: &mut Brain, t: EntityRef, yaw: &mut f32, pitch: &mut f32) {
    if !cx.in_water {
        data.set(flag::BREATHING, false);
        brain.attack_decision = true;
    }
    if data.has(flag::BREATHING) {
        if brain.ticks % 40 == 0 {
            sound(host, cx.entity, "iceandfire:sea_serpent_breath", 4.0, 1.0);
        }
        if brain.ticks % 10 == 0 {
            *yaw = cx.entity.body_yaw(&*host).unwrap_or(*yaw);
            let s = cx.scale;
            let head0 = brain.segs[0];
            let r = (*yaw as f64 + 90.0).to_radians();
            let head = [head0[0] + 1.3 * s * r.cos(), head0[1] + 0.2 * s, head0[2] + 1.3 * s * r.sin()];
            let tp = t.position(&*host).unwrap_or(cx.pos);
            let d = [
                tp[0] - head[0] + gaussian(&mut brain.rng) * 0.0075,
                tp[1] - head[1] + gaussian(&mut brain.rng) * 0.0075,
                tp[2] - head[2] + gaussian(&mut brain.rng) * 0.0075,
            ];
            let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1.0e-9);
            BUBBLES.lock().unwrap_or_else(|p| p.into_inner()).push(Bubble {
                owner: cx.entity.id(),
                dimension: cx.level.dimension_id().to_string(),
                pos: head,
                seen: head,
                dm: [0.0; 3],
                power: [d[0] / n * 0.1, d[1] / n * 0.1, d[2] / n * 0.1],
                age: 0,
                rng: mix(brain.rng ^ brain.ticks),
            });
            if !alive(&*host, t) {
                data.set(flag::BREATHING, false);
                brain.attack_decision = next(&mut brain.rng) & 1 == 0;
            }
        }
    } else {
        data.set(flag::BREATHING, true);
    }
    // `lookAt(entity, 360, 360)`: eye to eye.
    if let Some(te) = t.eye_position(&*host) {
        let eye = [cx.pos[0], cx.pos[1] + BASE * cx.scale * 0.85, cx.pos[2]];
        let (dx, dy, dz) = (te[0] - eye[0], te[1] - eye[1], te[2] - eye[2]);
        *yaw = (dz.atan2(dx).to_degrees() - 90.0) as f32;
        *pitch = (-(dy.atan2((dx * dx + dz * dz).sqrt()).to_degrees())) as f32;
    }
}

/// `doSplashDamage`: what lives in its box grown by twice its size across and its size up and
/// down (no serpent, no statue) takes its bite's damage, loses its boat, and is thrown up and
/// towards it (Ice and Fire adds the way to the serpent where a knockback takes it away).
fn splash(host: &mut dyn ServerHost, cx: &Cx, rng: &mut u64) {
    let _ = rng;
    let w = 2.0 * cx.scale;
    let b = own_box(cx.pos, cx.scale);
    let damage = cx.living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(BASE_ATTACK).floor() as f32;
    let strength = 0.3 * cx.scale;
    let around = cx
        .level
        .entities_in(&*host, [b[0][0] - w, b[0][1] - w * 0.5, b[0][2] - w], [b[1][0] + w, b[1][1] + w * 0.5, b[1][2] + w])
        .unwrap_or_default();
    for e in around {
        if e.id() == cx.entity.id() || kind_of(&*host, e) == TYPE || !alive(&*host, e) {
            continue;
        }
        let _ = e.hurt(host, "minecraft:mob_attack", damage, Some(cx.entity), Some(cx.entity));
        destroy_boat(host, e);
        let Some(ep) = e.position(&*host) else { continue };
        let (xr, zr) = (cx.pos[0] - ep[0], cx.pos[2] - ep[2]);
        let f = (xr * xr + zr * zr).sqrt();
        let (ax, az) = if f > 1.0e-9 { (xr / f * strength, zr / f * strength) } else { (0.0, 0.0) };
        let ev = e.velocity(&*host).unwrap_or([0.0; 3]);
        let nv = [ev[0] * 0.5 + ax, ev[1] + strength, ev[2] * 0.5 + az];
        match e.uuid(host).and_then(|u| host.player(u)) {
            Some(p) => {
                let _ = p.set_velocity(host, nv);
            }
            None => {
                let _ = e.set_velocity(host, nv);
            }
        }
    }
}

/// A boat of the game (`Boat`): boats, chest boats and bamboo rafts.
fn is_boat(kind: &str) -> bool {
    kind.starts_with("minecraft:") && (kind.ends_with("_boat") || kind.ends_with("_raft"))
}

/// `destroyBoat`: the boat `sailor` sits in breaks, three of its planks and two sticks falling
/// when entities drop their things.
fn destroy_boat(host: &mut dyn ServerHost, sailor: EntityRef) {
    let Some(boat) = sailor.vehicle(&*host) else { return };
    let kind = kind_of(&*host, boat);
    if !is_boat(&kind) {
        return;
    }
    let wood = kind
        .trim_start_matches("minecraft:")
        .trim_end_matches("_chest_boat")
        .trim_end_matches("_boat")
        .trim_end_matches("_chest_raft")
        .trim_end_matches("_raft")
        .to_string();
    let drops = !matches!(
        boat.level(&*host).map(|l| l.game_rule(&*host, "minecraft:entity_drops")),
        Some(Ok(Some(mod_api::GameRuleValue::Bool(false))))
    );
    if drops {
        for _ in 0..3 {
            if let Some(s) = super::stack(&*host, &format!("minecraft:{wood}_planks"), 1) {
                let _ = boat.spawn_at_location(host, s, 0.0);
            }
        }
        for _ in 0..2 {
            if let Some(s) = super::stack(&*host, "minecraft:stick", 1) {
                let _ = boat.spawn_at_location(host, s, 0.0);
            }
        }
    }
    let _ = boat.remove(host, mod_api::RemovalReason::Killed);
}

/// `spawnSlamParticles` (the client's, sent): bubbles in a ring 1.25 x its size about it, five
/// round for each third of its size.
fn slam_bubbles(host: &mut dyn ServerHost, cx: &Cx, rng: &mut u64) {
    let Some(keys) = PARTICLES.get() else { return };
    let body = cx.entity.body_yaw(&*host).unwrap_or(0.0) as f64;
    let radius = 1.25 * cx.scale;
    let rounds = (cx.scale * 3.0).ceil() as i32;
    for _ in 0..rounds {
        for i in 0..5 {
            let angle = body.to_radians() + i as f64;
            let at = [cx.pos[0] + radius * (std::f64::consts::PI + angle).sin(), cx.pos[1] + 0.8, cx.pos[2] + radius * angle.cos()];
            let m = [gaussian(rng) * 0.07, gaussian(rng) * 0.07, gaussian(rng) * 0.07];
            let _ = cx.level.send_particles(host, &ParticleOptions::simple(keys[0]), None, at, m, 1.0, 0);
        }
    }
}

fn love_heart(host: &mut dyn ServerHost, cx: &Cx, count: i32) {
    let Some(keys) = PARTICLES.get() else { return };
    let s = BASE * cx.scale;
    let _ = cx.level.send_particles(host, &ParticleOptions::simple(keys[2]), None, [cx.pos[0], cx.pos[1] + s * 0.5 + 0.5, cx.pos[2]], [s * 0.5, s * 0.5, s * 0.5], 0.02, count);
}

/// Whether `id`'s block is one a serpent breaks (`IPlantable` or `LeavesBlock`): the game's
/// plants (bushes, flowers, saplings, crops, mushrooms, cane, cacti, lily pads and the like) and
/// leaves.
fn is_plant(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3], key: BlockKey) -> bool {
    if let Some(&known) = PLANTS.lock().unwrap_or_else(|p| p.into_inner()).get(&key) {
        return known;
    }
    let id = block_id(host, level, pos);
    let tagged = ["minecraft:leaves", "minecraft:flowers", "minecraft:saplings", "minecraft:crops"]
        .iter()
        .any(|t| host.block_in_tag(key, t) == Some(true));
    let named = matches!(
        id.as_str(),
        "minecraft:short_grass"
            | "minecraft:tall_grass"
            | "minecraft:fern"
            | "minecraft:large_fern"
            | "minecraft:dead_bush"
            | "minecraft:bush"
            | "minecraft:firefly_bush"
            | "minecraft:short_dry_grass"
            | "minecraft:tall_dry_grass"
            | "minecraft:sugar_cane"
            | "minecraft:cactus"
            | "minecraft:lily_pad"
            | "minecraft:sweet_berry_bush"
            | "minecraft:brown_mushroom"
            | "minecraft:red_mushroom"
            | "minecraft:crimson_fungus"
            | "minecraft:warped_fungus"
            | "minecraft:crimson_roots"
            | "minecraft:warped_roots"
            | "minecraft:nether_sprouts"
            | "minecraft:nether_wart"
            | "minecraft:melon_stem"
            | "minecraft:pumpkin_stem"
            | "minecraft:attached_melon_stem"
            | "minecraft:attached_pumpkin_stem"
            | "minecraft:azalea"
            | "minecraft:flowering_azalea"
            | "minecraft:seagrass"
            | "minecraft:tall_seagrass"
    ) || id.starts_with("iceandfire:") && id.ends_with("_lily");
    let plant = tagged || named;
    PLANTS.lock().unwrap_or_else(|p| p.into_inner()).insert(key, plant);
    plant
}

/// `breakBlock`: every plant or leaf block with a shape and no fluid in its box (rounded) grown by
/// two across, one down and two up (not above y 127) breaks, dropping what it drops.
fn break_plants(host: &mut dyn ServerHost, cx: &Cx) {
    let b = own_box(cx.pos, cx.scale);
    let round = |x: f64| (x + 0.5).floor() as i32;
    let (x0, x1) = (round(b[0][0]) - 2, round(b[1][0]) + 2);
    let (y0, y1) = (round(b[0][1]) - 1, (round(b[1][1]) + 2).min(127));
    let (z0, z1) = (round(b[0][2]) - 2, round(b[1][2]) + 2);
    let mut broken = Vec::new();
    for x in x0..=x1 {
        for y in y0..=y1 {
            for z in z0..=z1 {
                let p = [x, y, z];
                let Some(key) = cx.level.block(&*host, p) else { continue };
                if !is_plant(&*host, cx.level, p, key) || has_fluid(&*host, cx.level, p) {
                    continue;
                }
                let Some(state) = cx.level.block_state(&*host, p) else { continue };
                if cx.level.block_shape(&*host, state, p, BlockShapeKind::Outline).is_some_and(|s| !s.is_empty()) {
                    broken.push(p);
                }
            }
        }
    }
    for p in broken {
        let _ = cx.level.destroy_block(host, p, true, None, false);
    }
}

/// `mobInteract` (`Animal`'s): wheat makes a grown one fall in love (600 ticks, hearts; one wheat
/// used outside creative); a lead and a name tag are the game's; nothing else takes (the wolf's
/// own clicks are kept away).
pub fn interact(host: &mut dyn ServerHost, id: u32, stack_in_hand: Option<&ItemStack>, hand: Hand) -> Option<InteractionResult> {
    let item = stack_in_hand.map(|s| s.item().id(&*host)).unwrap_or_default();
    if item == "minecraft:lead" || item == "minecraft:name_tag" {
        return None;
    }
    if item != "minecraft:wheat" {
        return Some(InteractionResult::Consume);
    }
    let entity = host.entity(id)?;
    let player = host.players().acting_player()?;
    let mut brains = BRAINS.lock().unwrap_or_else(|p| p.into_inner());
    let Some(brain) = brains.get_mut(&id) else { return Some(InteractionResult::Consume) };
    if brain.love > 0 {
        return Some(InteractionResult::Consume);
    }
    brain.love = 600;
    drop(brains);
    if !player.is_creative(&*host).unwrap_or(false)
        && let (Some(s), Some(l)) = (stack_in_hand, host.living(player.entity()))
    {
        let _ = l.set_hand_item(host, hand, s.clone().shrink(1));
    }
    if let (Some(living), Some(mob), Some(level), Some(pos)) =
        (host.living(entity), host.mob(entity), entity.level(&*host), entity.position(&*host))
    {
        let scale = CREATURE.get(host, Holder::Entity(id)).map(|d| scale_of(&d)).unwrap_or(1.5);
        let cx = Cx { entity, living, mob, level, pos, in_water: false, on_ground: false, now: 0, scale, pitch: 0.0 };
        love_heart(host, &cx, 7);
    }
    Some(InteractionResult::Success)
}

/// Its loot (`CustomizeToSeaSerpent`): the blue scales become its colour's, 1 + `nextInt(1 +
/// ceil(size x 3 x 2 for an ancient one))` of them; its fangs 1 + `nextInt(1 + ceil(size x 2 x 2
/// for an ancient one))`.
pub fn drops(host: &mut dyn ServerHost, id: u32, drops: &mut [ItemDrop]) {
    let Ok(data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    let s = scale_of(&data);
    let a = if data.has(flag::ANCIENT) { 2.0 } else { 1.0 };
    let mut rng = mix(id as u64 ^ 0xD20F_5EED ^ data.anim_at as u64) | 1;
    for d in drops.iter_mut() {
        let item = d.stack.item().id(&*host);
        if item == BLUE_SCALES {
            let n = 1 + int(&mut rng, 1 + (s * 3.0 * a).ceil() as i64) as u32;
            let colour = COLOURS[data.variant.min(6) as usize];
            if let Some(stack) = super::stack(&*host, &format!("iceandfire:sea_serpent_scales_{colour}"), n) {
                d.stack = stack;
            }
        } else if item == FANG {
            let n = 1 + int(&mut rng, 1 + (s * 2.0 * a).ceil() as i64) as u32;
            if let Some(stack) = super::stack(&*host, FANG, n) {
                d.stack = stack;
            }
        }
    }
}

// ---- its bubbles ------------------------------------------------------------------------------

/// A bubble (`EntitySeaSerpentBubbles`). Ice and Fire moves it and lets it hit only on the client,
/// or on the server once its serpent is dead (its check is the other way round from vanilla's):
/// while its serpent lives it stands still on the server, gathering speed, and is gone after 20
/// ticks out of water (it never learns it is in water there). The clients see it fly with that
/// speed for 20 ticks (they know no target and drop it then), three serpent bubbles a tick.
struct Bubble {
    owner: u32,
    dimension: String,
    /// The server's: where it stands, its gathered speed (`push`), its power (`xPower`...).
    pos: [f64; 3],
    dm: [f64; 3],
    power: [f64; 3],
    /// Where the clients see it.
    seen: [f64; 3],
    age: u32,
    rng: u64,
}

/// Each server tick's end: the bubbles in flight.
pub fn tick_end(host: &mut dyn ServerHost) {
    let mut list = std::mem::take(&mut *BUBBLES.lock().unwrap_or_else(|p| p.into_inner()));
    if list.is_empty() {
        return;
    }
    let keys = PARTICLES.get().copied();
    list.retain_mut(|b| {
        let Some(level) = host.level(&b.dimension) else { return false };
        b.age += 1;
        if b.age > 400 {
            return false;
        }
        for k in 0..3 {
            b.power[k] *= 0.95;
            b.dm[k] += b.power[k];
        }
        let owner = host.entity(b.owner);
        let owner_alive = owner.is_some_and(|o| host.living(o).and_then(|l| l.health(&*host)).is_some_and(|h| h > 0.0));
        let mut wet = false;
        if !owner_alive {
            // It flies, through blocks, and hurts what it meets (6, as its serpent's bite).
            let end = [b.pos[0] + b.dm[0], b.pos[1] + b.dm[1], b.pos[2] + b.dm[2]];
            if let Some(o) = owner {
                let lo = [b.pos[0].min(end[0]) - 0.45, b.pos[1].min(end[1]) - 0.45, b.pos[2].min(end[2]) - 0.45];
                let hi = [b.pos[0].max(end[0]) + 0.45, b.pos[1].max(end[1]) + 0.9, b.pos[2].max(end[2]) + 0.45];
                for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
                    if e.id() == o.id() || host.living(e).is_none() || !alive(&*host, e) {
                        continue;
                    }
                    let _ = e.hurt(host, "minecraft:mob_attack", 6.0, Some(o), Some(o));
                    break;
                }
            }
            b.pos = end;
            for k in 0..3 {
                b.dm[k] = (b.dm[k] + b.power[k]) * 0.95;
            }
            wet = is_water(&*host, level, block_pos(b.pos));
        }
        // The clients' copy: on with the server's speed, three bubbles a tick, gone after 20.
        if b.age <= 20 {
            for k in 0..3 {
                b.seen[k] += b.dm[k];
            }
            if let Some(keys) = keys {
                for _ in 0..3 {
                    let at = [b.seen[0] + unit(&mut b.rng) * 0.9 - 0.45, b.seen[1] - 0.5, b.seen[2] + unit(&mut b.rng) * 0.9 - 0.45];
                    let _ = level.send_particles(host, &ParticleOptions::simple(keys[1]), None, at, [0.0; 3], 0.0, 1);
                }
            }
        }
        let rain = level.is_raining_at(&*host, block_pos(b.pos)).unwrap_or(false);
        !(b.age > 20 && !wet && !rain)
    });
    let mut kept = BUBBLES.lock().unwrap_or_else(|p| p.into_inner());
    list.append(&mut kept);
    *kept = list;
}

/// The serpent bubble's drift (`ParticleSerpentBubble`, a `TextureSheetParticle` sent with no
/// motion: vanilla's random start, 0.98 kept each tick, no gravity, 4 to 40 ticks).
pub struct BubbleProvider;

impl mod_api::ParticleProvider for BubbleProvider {
    fn tick(&self, particle: &mut mod_api::ModParticle) {
        if particle.age <= 1 {
            let mut rng = mix(particle.position[0].to_bits() ^ particle.position[1].to_bits().rotate_left(21) ^ particle.position[2].to_bits().rotate_left(42)) | 1;
            let mut v = [unit(&mut rng) * 2.0 - 1.0, unit(&mut rng) * 2.0 - 1.0, unit(&mut rng) * 2.0 - 1.0];
            let speed = (unit(&mut rng) + unit(&mut rng) + 1.0) * 0.15;
            let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1.0e-6);
            for k in 0..3 {
                v[k] = v[k] / n * speed * 0.4;
            }
            v[1] += 0.1;
            particle.state = [v[0], v[1], v[2], 0.0];
            particle.lifetime = (4.0 / (unit(&mut rng) * 0.9 + 0.1)) as i32;
            particle.size = 0.3;
        }
        for k in 0..3 {
            particle.position[k] += particle.state[k];
            particle.state[k] *= 0.98;
        }
    }
}

// ---- the client --------------------------------------------------------------------------------

/// What the client keeps of each serpent: `jumpProgress`, `breathProgress`, `jumpRot`, the yaws
/// and pitches of the last five ticks (`tailYaw`, `tailPitch`), its rise, and the animation.
#[derive(Default)]
struct Look {
    jump: f32,
    prev_jump: f32,
    breath: f32,
    prev_breath: f32,
    jump_rot: f32,
    prev_jump_rot: f32,
    tail_yaw: [f32; 5],
    prev_tail_yaw: [f32; 5],
    tail_pitch: [f32; 5],
    prev_tail_pitch: [f32; 5],
    last_pos: Option<[f64; 3]>,
    vy: f64,
    /// Its pitch, as each side's `aiStep` sets it from its rise (`clamp(vy x 20)`).
    pitch: f32,
    prev_pitch: f32,
    in_water: bool,
    anim: u8,
    anim_start: f32,
    ready: bool,
    /// The body's turn as last drawn (`yBodyRot`): Horizon's client keeps none for this mob
    /// (`body_yaw` is None), and the tail trails the body it is drawn against.
    drawn_body: Option<f32>,
    /// Client ticks since it was last drawn: a serpent out of view has no fresh `drawn_body`,
    /// and its tail starts again behind it when it is drawn again.
    undrawn: u32,
}

static LOOKS: LazyLock<Mutex<HashMap<u32, Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

static CLIENT_RNG: LazyLock<Mutex<u64>> = LazyLock::new(|| Mutex::new(0x5E45_C11E_9E37_79B9));

/// Each client tick: its poses' progress, its tail's memory, and the bubbles about it in water
/// (as many as its size, on whole blocks of water about its box).
pub fn client_tick(host: &mut dyn ClientHost) {
    let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
    looks.retain(|id, _| super::seen(*id).is_some());
    let mut bubbles = Vec::new();
    let mut guard = CLIENT_RNG.lock().unwrap_or_else(|p| p.into_inner());
    let rng: &mut u64 = &mut guard;
    for (id, look) in looks.iter_mut() {
        let data = super::seen(*id).unwrap_or_default();
        let Some(e) = host.entity(*id) else { continue };
        let in_water = e.is_in_water(host).unwrap_or(false);
        look.in_water = in_water;
        let pos = e.position(host);
        // Its vertical speed (`getDeltaMovement().y`, which the client has from the server),
        // or else how far it rose since the last tick.
        if let Some(v) = e.velocity(host) {
            look.vy = v[1];
        } else if let (Some(p), Some(last)) = (pos, look.last_pos) {
            look.vy = p[1] - last[1];
        }
        look.last_pos = pos;
        look.prev_jump = look.jump;
        let airborne = data.has(flag::AIRBORNE);
        if airborne && look.jump < 10.0 {
            look.jump += 0.5;
        } else if !airborne && look.jump > 0.0 {
            look.jump -= 0.5;
        }
        let playing = look.anim & 15;
        let breathing = data.has(flag::BREATHING) && playing != anim_id::BITE && playing != anim_id::ROAR;
        look.prev_breath = look.breath;
        if breathing && look.breath < 20.0 {
            look.breath += 0.5;
        } else if !breathing && look.breath > 0.0 {
            look.breath -= 0.5;
        }
        look.prev_jump_rot = look.jump_rot;
        if data.has(flag::JUMPING) && look.jump_rot < 1.0 {
            look.jump_rot = (look.jump_rot + 0.1).min(1.0);
        } else if !data.has(flag::JUMPING) && look.jump_rot > 0.0 {
            look.jump_rot = (look.jump_rot - 0.1).max(0.0);
        }
        look.prev_pitch = look.pitch;
        look.pitch = (look.vy as f32 * 20.0).clamp(-90.0, 90.0);
        let pitch = look.pitch;
        look.undrawn = look.undrawn.saturating_add(1);
        if look.undrawn > 5 {
            look.ready = false;
        }
        if let Some(body) = e.body_yaw(host).or(look.drawn_body)
            && look.undrawn <= 5
        {
            if !look.ready {
                look.tail_yaw = [body; 5];
                look.tail_pitch = [pitch; 5];
                look.ready = true;
            }
            look.prev_tail_yaw = look.tail_yaw;
            look.prev_tail_pitch = look.tail_pitch;
            look.tail_yaw[0] = body;
            look.tail_pitch[0] = pitch;
            for i in 1..5 {
                look.tail_yaw[i] = look.prev_tail_yaw[i - 1];
                look.tail_pitch[i] = look.prev_tail_pitch[i - 1];
            }
        }
        if in_water
            && let Some(p) = pos
        {
            let s = if data.size > 0.0 { data.size as f64 } else { 1.5 };
            let w = BASE * s;
            for _ in 0..(s as i32) {
                let x = (p[0] + unit(rng) * w * 2.0 - w + 0.5).floor();
                let y = (p[1] + 0.5 + unit(rng) * w + 0.5).floor();
                let z = (p[2] + unit(rng) * w * 2.0 - w + 0.5).floor();
                bubbles.push([x, y, z]);
            }
        }
    }
    drop(guard);
    drop(looks);
    if let Some(keys) = PARTICLES.get() {
        for at in bubbles {
            let _ = host.add_particle(&ParticleOptions::simple(keys[0]), at, [0.0, 0.0, 0.0]);
        }
    }
}

/// `IceAndFireTabulaModelAnimator.distance`: the turn from one angle to another, the short way.
fn distance(from: f32, to: f32) -> f32 {
    (to - from).sin().atan2((to - from).cos())
}

/// A pose's turns away from the rest pose, for the parts it turns (`moveToPose`).
fn pose_delta(pose: usize) -> &'static [(usize, f32, f32, f32)] {
    let base = &model::POSES[model::BASE];
    let to = &model::POSES[pose];
    let rows: Vec<(usize, f32, f32, f32)> = (0..model::PARTS.len())
        .filter(|&i| !(to[i][3] == base[i][3] && to[i][4] == base[i][4] && to[i][5] == base[i][5]))
        .map(|i| (i, distance(base[i][3], to[i][3]), distance(base[i][4], to[i][4]), distance(base[i][5], to[i][5])))
        .collect();
    Box::leak(rows.into_boxed_slice())
}

fn part(name: &str) -> usize {
    model::PARTS.iter().position(|p| p.name == name).unwrap_or(0)
}

struct Parts {
    body_upper: usize,
    head: usize,
    head_front: usize,
    jaw: usize,
    tails: [usize; 4],
}

static PARTS: LazyLock<Parts> = LazyLock::new(|| Parts {
    body_upper: part("BodyUpper"),
    head: part("Head"),
    head_front: part("HeadFront"),
    jaw: part("Jaw"),
    tails: [part("Tail1"), part("Tail2"), part("Tail3"), part("Tail4")],
});

/// The animations (`SeaSerpentTabulaModelAnimator.animate`): speaking (the jaw 25 degrees over
/// 5 ticks, held 5, back in 5), biting (`bite1`, `bite2`, 5 each, held 2, back in 3) and roaring
/// (`roar1`, `roar2`, `roar3`, 10 each, back in 10).
struct Frames {
    speak: Vec<Keyframe>,
    bite: Vec<Keyframe>,
    roar: Vec<Keyframe>,
}

static FRAMES: LazyLock<Frames> = LazyLock::new(|| {
    let jaw: &'static [(usize, f32, f32, f32)] = Box::leak(vec![(part("Jaw"), 25f32.to_radians(), 0.0, 0.0)].into_boxed_slice());
    let key = |ticks: u8, rotate: &'static [(usize, f32, f32, f32)]| Keyframe { ticks, stationary: false, rotate, moves: &[] };
    let still = |ticks: u8| Keyframe { ticks, stationary: true, rotate: &[], moves: &[] };
    Frames {
        speak: vec![key(5, jaw), still(5), key(5, &[])],
        bite: vec![key(5, pose_delta(model::BITE1)), key(5, pose_delta(model::BITE2)), still(2), key(3, &[])],
        roar: vec![key(10, pose_delta(model::ROAR1)), key(10, pose_delta(model::ROAR2)), key(10, pose_delta(model::ROAR3)), key(10, &[])],
    }
});

/// The four swimming poses it cycles through (`swimPose`).
const SWIM: [usize; 4] = [model::SWIM1, model::SWIM3, model::SWIM4, model::SWIM6];

/// What a frame of a serpent needs from its look and its state.
struct Frame {
    age: f32,
    partial: f32,
    amount: f32,
    jump: f32,
    breath: f32,
    jump_rot: f32,
    vy: f32,
    body: f32,
    pitch: f32,
    tail_yaw: [f32; 5],
    tail_pitch: [f32; 5],
    leaping: bool,
    in_water: bool,
    anim: Option<(u8, f32)>,
}

/// `SeaSerpentTabulaModelAnimator.setRotationAngles`.
fn pose(f: &Frame) -> Vec<Pose> {
    let base = &model::POSES[model::BASE];
    let p = &*PARTS;
    let mut rest: Vec<Pose> = base.to_vec();
    // "model was made too high"
    rest[p.body_upper][1] += 9.0;
    let mut a = Anim::new(&rest);
    match f.anim {
        Some((anim_id::SPEAK, t)) => a.keyframes(&FRAMES.speak, t),
        Some((anim_id::BITE, t)) => a.keyframes(&FRAMES.bite, t),
        Some((anim_id::ROAR, t)) => a.keyframes(&FRAMES.roar, t),
        _ => {}
    }
    let mut pose = a.pose;
    let cycle = 2 * ((f.age.floor() as i64).rem_euclid(20) as i32);
    let current = (cycle / 10) as usize;
    let previous = if current == 0 { 3 } else { current - 1 };
    let delta = (cycle as f32 / 10.0) % 1.0 + f.partial / 10.0;
    let jumping2 = &model::POSES[model::JUMPING2];
    let (prev_pose, cur_pose) = (&model::POSES[SWIM[previous]], &model::POSES[SWIM[current]]);
    let swim = (f.amount * 2.0).min(1.0);
    for i in 0..pose.len() {
        if f.jump > 0.0 {
            let to = jumping2[i];
            let equal = to[3] == base[i][3] && to[4] == base[i][4] && to[5] == base[i][5];
            if !equal {
                for k in 3..6 {
                    pose[i][k] += distance(pose[i][k], to[k]) / 5.0 * f.jump;
                }
                for k in 0..3 {
                    pose[i][k] += (to[k] - pose[i][k]) / 5.0 * f.jump;
                }
            }
        }
        for k in 3..6 {
            let target = prev_pose[i][k] + delta * distance(prev_pose[i][k], cur_pose[i][k]);
            pose[i][k] += swim * distance(base[i][k], target);
        }
    }
    if f.breath > 0.0 {
        for (part, angle) in [(p.head, -15f32), (p.head_front, -20.0), (p.jaw, 60.0)] {
            pose[part][3] += f.breath * (angle.to_radians() - base[part][3]) / 20.0;
            pose[part][4] += f.breath * (0.0 - base[part][4]) / 20.0;
            pose[part][5] += f.breath * (0.0 - base[part][5]) / 20.0;
        }
    }
    if f.jump_rot > 0.0 {
        let turn = f.vy * -4.0;
        pose[p.body_upper][3] += (22.5 * turn).to_radians() * f.jump_rot;
        for t in p.tails {
            pose[t][3] -= turn.to_radians() * f.jump_rot;
        }
    }
    for (i, t) in p.tails.iter().enumerate() {
        pose[*t][4] += wrap(f.tail_yaw[i + 1] - f.body).to_radians();
    }
    pose[p.body_upper][3] -= f.pitch.to_radians();
    if !f.leaping || f.in_water {
        for (i, t) in p.tails.iter().enumerate() {
            pose[*t][3] -= f.tail_pitch[i + 1].to_radians();
        }
    }
    pose
}

/// `RenderSeaSerpent`: its colour's skin (blinking a moment in every 50 ticks), at its size, and
/// for an ancient one its overlay (`LayerSeaSerpentAncient`).
pub struct SeaSerpentRenderer {
    model: Mutex<ModelPart>,
}

impl SeaSerpentRenderer {
    pub fn new() -> Self {
        SeaSerpentRenderer { model: Mutex::new(tabula::build(&model::PARTS, &model::POSES[model::BASE], model::TEX_W, model::TEX_H)) }
    }
}

impl Default for SeaSerpentRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl EntityRenderer for SeaSerpentRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(living) = entity.living else { return Ok(()) };
        let data = super::seen(entity.id).unwrap_or_default();
        let p = entity.partial;
        let frame = {
            let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
            // First seen: the animation it has now is no new one (it played while nobody watched).
            let look = looks.entry(entity.id).or_insert_with(|| Look { anim: data.anim, ..Default::default() });
            if !look.ready {
                // First seen: its tail lies behind it, as it is turned now.
                look.tail_yaw = [living.body_rot; 5];
                look.prev_tail_yaw = look.tail_yaw;
                look.tail_pitch = [look.pitch; 5];
                look.prev_tail_pitch = look.tail_pitch;
                look.ready = true;
            }
            look.drawn_body = Some(living.body_rot);
            look.undrawn = 0;
            if data.anim != look.anim {
                look.anim = data.anim;
                look.anim_start = entity.age;
            }
            let id = look.anim & 15;
            let t = entity.age - look.anim_start;
            let anim = (id != 0 && t < anim_id::length(id) as f32).then_some((id, t));
            let lerp = |a: f32, b: f32| a + (b - a) * p;
            let mut tail_yaw = [0.0; 5];
            let mut tail_pitch = [0.0; 5];
            for i in 0..5 {
                tail_yaw[i] = look.prev_tail_yaw[i] + wrap(look.tail_yaw[i] - look.prev_tail_yaw[i]) * p;
                tail_pitch[i] = lerp(look.prev_tail_pitch[i], look.tail_pitch[i]);
            }
            Frame {
                age: entity.age,
                partial: p,
                amount: living.walk_animation_speed,
                // `jumpProgress` as it is, not eased between ticks (`SeaSerpentTabulaModelAnimator`).
                jump: look.jump,
                breath: lerp(look.prev_breath, look.breath),
                jump_rot: lerp(look.prev_jump_rot, look.jump_rot),
                vy: look.vy as f32,
                body: living.body_rot,
                pitch: lerp(look.prev_pitch, look.pitch),
                tail_yaw,
                tail_pitch,
                leaping: data.has(flag::JUMPING),
                in_water: look.in_water,
                anim,
            }
        };
        let pose = pose(&frame);
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        let blink = (entity.age.floor() as i64).rem_euclid(50) > 43;
        let colour = SKINS[data.variant.min(6) as usize];
        let skin = format!("iceandfire:entity/seaserpent/seaserpent_{colour}{}", if blink { "_blink" } else { "" });
        let s = if data.size > 0.0 { data.size } else { 1.5 };
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if living.death_time > 0.0 {
            let f = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.scale([s, s, s]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "sea serpent model lock poisoned".to_string())?;
            tabula::apply(&mut model, &pose);
            let body = draw.model_part(&model, &skin, tint);
            if data.has(flag::ANCIENT) {
                let over = if blink { "ancient_overlay_blink" } else { "ancient_overlay" };
                draw.model_part(&model, &format!("iceandfire:entity/seaserpent/{over}"), tint);
            }
            body
        };
        draw.pop();
        if !drawn {
            return Err(format!("sea serpent texture {skin} is missing"));
        }
        Ok(())
    }
}

/// A world's serpent (`SpawnSeaSerpent`, `onWorldSpawn`): its colour, size and age as the world's
/// random drew them.
pub fn world_nbt(at: [f64; 3], variant: u8, ancient: bool, size: f32) -> Compound {
    let mut nbt = Compound::new();
    nbt.insert("id".into(), Tag::String(TYPE.into()));
    nbt.insert("Pos".into(), Tag::List(at.iter().map(|v| Tag::Double(v.to_bits())).collect()));
    nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(0f32.to_bits()), Tag::Float(0f32.to_bits())]));
    nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
    nbt.insert(
        "Tags".into(),
        Tag::List(vec![
            Tag::String(format!("iaf_variant_{variant}").as_str().into()),
            Tag::String("iaf_serpent_world".into()),
            Tag::String(if ancient { "iaf_serpent_ancient" } else { "iaf_serpent_young" }.into()),
            Tag::String(format!("iaf_serpent_size_{size:.4}").as_str().into()),
        ]),
    );
    nbt
}
