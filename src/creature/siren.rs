//! Sirens (`EntitySiren` with its `SwimmingMoveHelper`, `SirenAIFindWaterTarget`,
//! `AquaticAIGetInWater`, `AquaticAIGetOutOfWater`, `SirenAIWander`, `ModelSiren`, `RenderSiren`):
//! mermaids of the siren islands. A calm one sings on its rocks and lures the players and
//! villagers around it (`siren_charm`); one that is hurt, or that a lured one comes near, turns
//! naga: it bites and pulls, and the sirens near it turn with it.
//!
//! It copies the wolf, whose goals are all taken away: its own run in its tick. It moves with the
//! game's physics, as Ice and Fire's (which leaves `travel` to vanilla): its move control in water
//! is the port's, on land the template's walks it.
use super::siren_charm;
use super::{flag, CreatureData, CREATURE};
use crate::anim::Anim;
use crate::models::{siren as model, siren_anim as tables};
use crate::tabula;
use mod_api::{
    BlockEntityDrawContext, ClientHost, Compound, EntityRef, HostBlockStates, EntityRenderState, EntityRenderer, Hand, Holder,
    InteractionResult, ItemStack, LevelRef, LivingRef, MobRef, ModelPart, ParticleKey, ParticleOptions, ServerHost,
    SoundSource, Tag,
};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, OnceLock};

pub const TYPE: &str = "iceandfire:siren";
/// `sized(1.6F, 0.9F)`, its eyes at 0.85 of its height.
pub const SIZE: [f32; 3] = [1.6, 0.9, 0.9 * 0.85];
/// `sirenMaxHealth`.
pub const MAX_HEALTH: f32 = 50.0;
/// The wolf's box (0.6 x 0.85) to the client, times this: 0.9 x 1.28 about its 1.6 x 0.9.
pub const PICK_SCALE: f64 = 1.5;
const SPEED: f64 = 0.25;
/// `SEARCH_RANGE`: a lured one goes free beyond twice this.
pub const SEARCH_RANGE: f64 = 32.0;
/// `sirenTimeBetweenSongs`: its rest after a song ends.
pub const TIME_BETWEEN_SONGS: i32 = 2000;
const NAGA_ATTACK: &str = "iceandfire:naga_attack";
const SONG: &str = "iceandfire:siren_song";

/// Its animations (`ANIMATION_BITE`, `ANIMATION_PULL`), 20 ticks each, in [`CreatureData::anim`].
mod anim_id {
    pub const BITE: u8 = 1;
    pub const PULL: u8 = 2;
    pub const LENGTH: u32 = 20;
}

/// Its goals (`registerGoals`) with their priorities and flags (`MOVE` 1, `LOOK` 2).
mod goal {
    pub const FIND_WATER: usize = 0;
    pub const GET_IN_WATER: usize = 1;
    pub const GET_OUT: usize = 2;
    pub const WANDER: usize = 3;
    pub const LOOK_AROUND: usize = 4;
    pub const MELEE: usize = 5;
    pub const LOOK_AT_PLAYER: usize = 6;
    pub const COUNT: usize = 7;
    pub const PRIORITY: [u8; COUNT] = [0, 1, 1, 2, 3, 3, 6];
    pub const FLAGS: [u8; COUNT] = [1, 1, 1, 1, 1 | 2, 1 | 2, 2];
}

/// Who it fights, as the target goal that found it: none, `HurtByTargetGoal`, one of its two
/// `NearestAttackableTargetGoal`s (players, villagers), or one given it straight (`setTarget`
/// by a sister or the one it lured), which no target goal holds and none lets go of, but a
/// nearer prey may take its place.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Found {
    #[default]
    None,
    HurtBy,
    Player,
    Villager,
    External,
}

/// `particle_key`s: `minecraft:splash`, `minecraft:bubble`, the music note `iceandfire:siren_music`.
pub static PARTICLES: OnceLock<[ParticleKey; 3]> = OnceLock::new();

#[derive(Default)]
struct Brain {
    started: bool,
    rng: u64,
    ticks: u64,
    running: u8,
    owners: [Option<usize>; 2],
    /// A navigation's destination, its speed, and its stuck check.
    nav: Option<[f64; 3]>,
    nav_speed: f64,
    nav_ticks: u32,
    nav_check: [f64; 3],
    /// The move control's speed (`setSpeed`).
    speed: f64,
    /// Its target and the goal that found it, and how long it has not seen it.
    target: Option<u32>,
    found: Found,
    unseen: i32,
    /// Who last hurt it and when (`getLastHurtByMob`, its timestamp), and the timestamp its
    /// `HurtByTargetGoal` last took.
    hurt_by: Option<(u32, u64)>,
    hurt_taken: u64,
    /// `singCooldown`, `ticksAgressive`.
    sing_cooldown: i32,
    ticks_aggressive: i32,
    /// The animation running and its tick (`getAnimationTick`).
    anim: u8,
    anim_tick: u32,
    /// `MeleeAttackGoal`: ticks to the next path and to the next attack.
    path_recalc: i32,
    attack_cooldown: i32,
    /// `RandomLookAroundGoal`: the way it looks and for how long; `LookAtPlayerGoal`: whom.
    look_rel: [f64; 2],
    look_time: i32,
    look_player: Option<u32>,
    saved_health: f32,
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

fn is_water(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    block_id(host, level, pos) == "minecraft:water"
}

fn is_empty(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    matches!(block_id(host, level, pos).as_str(), "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")
}

/// `BlockState.isSolid()`: something with a collision box there.
fn is_solid(host: &dyn ServerHost, level: LevelRef, p: [i32; 3]) -> bool {
    let b = [p[0] as f64, p[1] as f64, p[2] as f64];
    level.has_collisions(host, [b[0] + 0.01, b[1] + 0.01, b[2] + 0.01, b[0] + 0.99, b[1] + 0.99, b[2] + 0.99]) == Some(true)
}

fn is_solid_render(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level.block_state(host, pos).and_then(|s| host.block_states().is_solid_render(s)).unwrap_or(false)
}

/// `isDirectPathBetweenPoints`: no block's collision between its position and the middle of `pos`.
fn direct_path(host: &dyn ServerHost, level: LevelRef, from: [f64; 3], pos: [f64; 3]) -> bool {
    let to = [pos[0] + 0.5, pos[1] + 0.5, pos[2] + 0.5];
    level.clip(host, from, to, mod_api::ClipBlock::Collider, mod_api::ClipFluid::None).is_none_or(|h| h.miss)
}

fn sound(host: &mut dyn ServerHost, entity: EntityRef, id: &str, volume: f32, pitch: f32) {
    if let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) {
        let _ = level.play_sound(host, id, at, SoundSource::Hostile, volume, pitch);
    }
}

/// `merge_nbt` on a wolf-template mob re-runs the wolf's taming side effects: merge, then put its
/// health back.
fn merge(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, nbt: Compound) {
    let health = living.health(&*host);
    let _ = entity.merge_nbt(host, nbt);
    let _ = living.set_attribute_base(host, "minecraft:max_health", MAX_HEALTH as f64);
    if let Some(h) = health {
        let _ = living.set_health(host, h.min(MAX_HEALTH));
    }
}

/// "Sings on its rock" (`isActuallySinging`): singing, and not in water unless angered
/// (`wantsToSing` is singing in water while calm).
pub fn actually_singing(data: &CreatureData, in_water: bool) -> bool {
    data.has(flag::SINGING) && !(in_water && !data.has(flag::AGGRESSIVE))
}

/// A siren joined its level. The first time it draws its hair and pose (`finalizeSpawn`: 0 to 2
/// each, or the tags `iaf_variant_<n>`, `iaf_siren_pose_<n>` and `iaf_siren_singing` an island
/// gives); each time the wolf's goals go and its values come back.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 {
        let tags = entity.tags(&*host).unwrap_or_default();
        let mut rng = mix(id as u64 ^ 0x5172_E11A) | 1;
        let tagged = |prefix: &str| tags.iter().find_map(|t| t.strip_prefix(prefix).and_then(|n| n.parse::<u8>().ok()));
        data.variant = tagged("iaf_variant_").unwrap_or(int(&mut rng, 3) as u8).min(2);
        data.count = tagged("iaf_siren_pose_").unwrap_or(int(&mut rng, 3) as u8).min(2);
        if tags.iter().any(|t| t == "iaf_siren_singing") {
            data.set(flag::SINGING, true);
        }
        for t in tags.iter().filter(|t| t.starts_with("iaf_variant_") || t.starts_with("iaf_siren_")) {
            let _ = entity.remove_tag(host, t);
        }
        data.health = MAX_HEALTH;
        data.ready = 1;
        let mut nbt = Compound::new();
        nbt.insert("DeathLootTable".into(), Tag::String("iceandfire:entities/siren".into()));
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
    let _ = living.set_attribute_base(host, "minecraft:attack_damage", 6.0);
    let _ = living.set_attribute_base(host, "minecraft:step_height", 1.0);
    let _ = living.set_attribute_base(host, "minecraft:scale", PICK_SCALE);
    let _ = CREATURE.set(host, Holder::Entity(id), data);
}

pub fn forget(id: u32) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    HURT.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    HURT.lock().unwrap_or_else(|p| p.into_inner()).clear();
    LOOKS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// The sirens hurt since their last tick, by whom.
static HURT: LazyLock<Mutex<HashMap<u32, u32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Hurt by `attacker` (`hurt`): at its next tick it remembers who (`HurtByTargetGoal`), and every
/// siren within 12 takes it for its target, angered and silent (`triggerOtherSirens`).
pub fn hurt_by(siren: u32, attacker: i32) {
    if attacker > 0 && BRAINS.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&siren) {
        HURT.lock().unwrap_or_else(|p| p.into_inner()).insert(siren, attacker as u32);
    }
}

/// `triggerOtherSirens`: the sirens within 12 of this one (not itself) go for `aggressor`.
pub fn trigger_others(host: &mut dyn ServerHost, id: u32, aggressor: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let [w, h] = [SIZE[0] as f64 / 2.0 + 12.0, SIZE[1] as f64 + 12.0];
    for other in level.entities_in(&*host, [at[0] - w, at[1] - 12.0, at[2] - w], [at[0] + w, at[1] + h, at[2] + w]).unwrap_or_default() {
        if other.id() == id || kind_of(&*host, other) != TYPE {
            continue;
        }
        provoke(host, other.id(), aggressor);
    }
}

/// A siren turns on `target`: it is its target, it is angered and stops singing. A target goal
/// that runs goes on with it and may let it go (`TargetGoal.canContinueToUse` reads the mob's
/// target); with none running nothing does.
pub fn provoke(host: &mut dyn ServerHost, id: u32, target: u32) {
    if let Some(b) = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&id) {
        b.target = Some(target);
        if b.found == Found::None {
            b.found = Found::External;
        }
        b.unseen = 0;
    }
    if let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) {
        data.set(flag::AGGRESSIVE, true);
        data.set(flag::SINGING, false);
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
}

/// A song ends on its own (the one it lured wore earplugs or listened its full time): it rests
/// (`singCooldown`) before it sings again.
pub fn rest(id: u32) {
    if let Some(b) = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&id) {
        b.sing_cooldown = TIME_BETWEEN_SONGS;
    }
}

/// On the client: whether this siren is angered, as the server last told it.
pub fn client_angered(id: u32) -> bool {
    super::seen(id).is_some_and(|d| d.has(flag::AGGRESSIVE))
}

/// On the client: whether an angered siren stands where a sound plays, drawn or not.
pub fn client_angered_at(host: &dyn ClientHost, at: [f64; 3]) -> bool {
    super::seen_ids().into_iter().any(|id| client_angered(id) && super::client_at(host, id, at))
}

/// Whether this siren is angered (its voice a naga's).
pub fn angered(host: &mut dyn ServerHost, id: u32) -> bool {
    CREATURE.get(host, Holder::Entity(id)).is_ok_and(|d| d.has(flag::AGGRESSIVE))
}

/// Whether the siren standing where a sound plays is angered: its calm voice is a mermaid's, its
/// angered one a naga's (`getAmbientSound`, `getHurtSound`, `getDeathSound`).
pub fn angered_at(host: &mut dyn ServerHost, level: LevelRef, at: [f64; 3]) -> Option<bool> {
    let r = 0.5;
    let siren = level
        .entities_in(&*host, [at[0] - r, at[1] - r, at[2] - r], [at[0] + r, at[1] + r, at[2] + r])
        .unwrap_or_default()
        .into_iter()
        .find(|e| kind_of(&*host, *e) == TYPE && e.position(&*host).is_some_and(|p| dist2(p, at) < r * r))?;
    CREATURE.get(host, Holder::Entity(siren.id())).ok().map(|d| d.has(flag::AGGRESSIVE))
}

/// Sounds to play at the server tick's end: (dimension, place, sound, source, volume, pitch).
static SOUNDS: LazyLock<Mutex<Vec<(String, [f64; 3], String, SoundSource, f32, f32)>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// A naga's cry to play in place of a mermaid's, at the tick's end.
pub fn queue_sound(dimension: String, at: [f64; 3], sound: String, source: SoundSource, volume: f32, pitch: f32) {
    SOUNDS.lock().unwrap_or_else(|p| p.into_inner()).push((dimension, at, sound, source, volume, pitch));
}

/// Each server tick's end: the cries queued.
pub fn play_queued_sounds(host: &mut dyn ServerHost) {
    let queued = std::mem::take(&mut *SOUNDS.lock().unwrap_or_else(|p| p.into_inner()));
    for (dimension, at, sound, source, volume, pitch) in queued {
        if let Some(level) = host.level(&dimension) {
            let _ = level.play_sound(host, &sound, at, source, volume, pitch);
        }
    }
}

/// One server tick of a siren, before its template's.
pub fn tick(host: &mut dyn ServerHost, id: u32) {
    let taken = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    let mut brain = taken.unwrap_or_default();
    tick_with(host, id, &mut brain);
    if host.entity(id).is_some() {
        BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
    }
}

fn start_anim(data: &mut CreatureData, brain: &mut Brain, id: u8, now: i64) {
    let counter = (data.anim >> 4).wrapping_add(1) & 15;
    data.anim = (counter << 4) | id;
    data.anim_at = now;
    brain.anim = id;
    brain.anim_tick = 0;
}

fn tick_with(host: &mut dyn ServerHost, id: u32, brain: &mut Brain) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 || living.health(&*host).is_none_or(|h| h <= 0.0) {
        return;
    }
    // `Monster.shouldDespawnInPeaceful`.
    if level.difficulty(&*host) == Some("peaceful") {
        let _ = entity.discard(host);
        return;
    }
    let before = data.clone();
    if !brain.started {
        brain.started = true;
        brain.rng = mix(id as u64 ^ 0x51DE_0A55) | 1;
        brain.saved_health = data.health;
    }
    super::keep_max_health(host, living, MAX_HEALTH, brain.saved_health);
    brain.ticks += 1;
    let now = level.game_time(&*host).unwrap_or(0);
    let in_water = entity.is_in_water(&*host).unwrap_or(false);
    let hurt = HURT.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    if let Some(attacker) = hurt
        && host.entity(attacker).and_then(|a| host.living(a)).is_some()
    {
        brain.hurt_by = Some((attacker, now as u64));
        trigger_others(host, id, attacker);
    }
    let mut v = entity.velocity(&*host).unwrap_or([0.0; 3]);
    // In love (`MiscData.tickMisc`, before the tick): who hurt it forgotten, no target, calm
    // (`setAggressive` is the siren's own anger).
    if siren_charm::in_love(id) {
        brain.hurt_by = None;
        brain.target = None;
        brain.found = Found::None;
        data.set(flag::AGGRESSIVE, false);
    }

    // Its goals first (`super.aiStep`: the goal selectors, the navigation), then Ice and Fire's
    // own part of `aiStep`, so that an angered siren whose melee goal just stopped
    // (`setAggressive(false)`) is angered again before the tick ends.
    if (brain.ticks + id as u64) % 2 == 0 || brain.ticks <= 1 {
        targets(host, entity, living, level, &mut data, brain, pos);
        goals(host, entity, living, mob, level, &mut data, brain, pos, in_water);
    }
    if brain.runs(goal::MELEE) {
        melee_tick(host, entity, living, mob, &mut data, brain, pos, now);
    }
    looks(host, mob, brain, pos);
    navigate(&*host, entity, brain, pos, v);

    // The animation runs its 20 ticks (`AnimationHandler.updateAnimations`, after `aiStep`'s use
    // of the tick).
    let anim_tick = brain.anim_tick;
    // `singCooldown` and the song it allows.
    if brain.sing_cooldown > 0 {
        brain.sing_cooldown -= 1;
        data.set(flag::SINGING, false);
    }
    // The target goes when it died, left or turned creative.
    if let Some(t) = brain.target {
        let gone = host.entity(t).and_then(|e| host.living(e)).is_none_or(|l| l.health(&*host).is_none_or(|h| h <= 0.0));
        let creative = host.entity(t).and_then(|e| e.uuid(host)).and_then(|u| host.player(u)).is_some_and(|p| {
            p.is_creative(&*host).unwrap_or(false) || p.is_spectator(&*host).unwrap_or(false)
        });
        if gone || creative {
            brain.target = None;
            brain.found = Found::None;
            if creative {
                data.set(flag::AGGRESSIVE, false);
            }
        }
    }
    if brain.target.is_none() && !data.has(flag::AGGRESSIVE) && brain.sing_cooldown <= 0 {
        data.set(flag::SINGING, true);
    }
    // The bite and the pull land on the animation's fifth tick.
    if anim_tick == 5
        && let Some(t) = brain.target.and_then(|t| host.entity(t))
        && let Some(tp) = t.position(&*host)
    {
        let d2 = dist2(pos, tp);
        let damage = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(6.0) as f32;
        if brain.anim == anim_id::BITE && d2 < 7.0 {
            let _ = t.hurt(host, "minecraft:mob_attack", damage, Some(entity), Some(entity));
        }
        if brain.anim == anim_id::PULL && d2 < 16.0 {
            let _ = t.hurt(host, "minecraft:mob_attack", damage, Some(entity), Some(entity));
            pull(host, entity, t, pos, tp);
        }
    }
    // Angered, and calm again 300 ticks after it lost its target.
    if data.has(flag::AGGRESSIVE) {
        brain.ticks_aggressive += 1;
    } else {
        brain.ticks_aggressive = 0;
    }
    if brain.ticks_aggressive > 300 && data.has(flag::AGGRESSIVE) && brain.target.is_none() {
        data.set(flag::AGGRESSIVE, false);
        brain.ticks_aggressive = 0;
        data.set(flag::SINGING, false);
    }
    if brain.target.is_some() && !data.has(flag::AGGRESSIVE) {
        data.set(flag::AGGRESSIVE, true);
    }


    // Out of the water when its way ends higher or its target stands on land
    // (`isPathOnHighGround`, `jumpFromGround`, `doWaterSplashEffect`).
    let target_dry = brain.target.and_then(|t| host.entity(t)).is_some_and(|t| !t.is_in_water(&*host).unwrap_or(false));
    let high_ground = path_on_high_ground(&*host, level, brain, pos) || target_dry;
    let target_wet = brain.target.and_then(|t| host.entity(t)).is_some_and(|t| t.is_in_water(&*host).unwrap_or(false));
    if !target_wet && high_ground && in_water {
        v[1] = 0.42;
        splash(host, entity, v);
    }
    let land_navigator = !in_water || high_ground;
    steer(host, entity, mob, brain, pos, land_navigator, &mut v);
    let _ = entity.set_velocity(host, v);

    // The song: it lures every twentieth tick, and is heard every 200th out of the water.
    let singing_now = actually_singing(&data, in_water);
    if singing_now {
        data.set(flag::SINGING, brain.sing_cooldown <= 0);
        if brain.ticks % 20 == 0 {
            siren_charm::lure(host, entity, &data, pos);
        }
        if !in_water && brain.ticks % 200 == 0 {
            sound(host, entity, SONG, 2.0, 1.0);
        }
    }
    if brain.anim != 0 {
        brain.anim_tick += 1;
        if brain.anim_tick >= anim_id::LENGTH {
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
    // Its target, for `data get` (the client draws none).
    data.target = brain.target.map_or(0, |t| t as i32);
    // The client draws the sitting and singing poses only on the ground (`onGround()`), and
    // Horizon's client keeps no reliable `on_ground` for this mob: the server's goes to it.
    data.set(flag::AIRBORNE, !entity.on_ground(&*host).unwrap_or(false));
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
}

/// `ANIMATION_PULL` on its fifth tick: the target is drawn towards it, ((sign x 0.5 - speed) x
/// 0.5 each way, upwards to a block above its feet), and a mob's eyes turned to it (30 degrees at
/// most; a player's view is the client's own, which the server's turn never reaches).
fn pull(host: &mut dyn ServerHost, siren: EntityRef, t: EntityRef, pos: [f64; 3], tp: [f64; 3]) {
    let tv = t.velocity(&*host).unwrap_or([0.0; 3]);
    let k = 0.100000000372529 * 5.0;
    let add = [
        ((pos[0] - tp[0]).signum() * 0.5 - tv[2]) * k,
        ((pos[1] - tp[1] + 1.0).signum() * 0.5 - tv[1]) * k,
        ((pos[2] - tp[2]).signum() * 0.5 - tv[2]) * k,
    ];
    let nv = [tv[0] + add[0], tv[1] + add[1], tv[2] + add[2]];
    let player = t.uuid(host).and_then(|u| host.player(u));
    match player {
        Some(p) => {
            let _ = p.set_velocity(host, nv);
        }
        None => {
            let _ = t.set_velocity(host, nv);
            let (dx, dz, dy) = (pos[0] - tp[0], pos[2] - tp[2], pos[1] - 1.0 - tp[1]);
            let horizontal = (dx * dx + dz * dz).sqrt();
            let yaw = (dz.atan2(dx).to_degrees() - 90.0) as f32;
            let pitch = (-(dy.atan2(horizontal).to_degrees())) as f32;
            if let Some([ty, tpitch]) = t.rotation(&*host) {
                let _ = t.set_rotation(host, rotlerp(ty, yaw, 30.0), rotlerp(tpitch, pitch, 30.0));
            }
        }
    }
    let _ = siren;
}

/// `doWaterSplashEffect`: the splash it makes leaping out.
fn splash(host: &mut dyn ServerHost, entity: EntityRef, v: [f64; 3]) {
    let (Some(level), Some(at), Some(keys)) = (entity.level(&*host), entity.position(&*host), PARTICLES.get()) else { return };
    let volume = ((v[0] * v[0] * 0.2 + v[1] * v[1] + v[2] * v[2] * 0.2).sqrt() * 0.2).min(1.0) as f32;
    // `getSwimSplashSound` and `getSwimHighSpeedSplashSound` are both the generic splash for a mob.
    let _ = level.play_sound(host, "minecraft:entity.generic.splash", at, SoundSource::Hostile, volume, 1.0);
    let n = (1.0 + SIZE[0] * 20.0) as i32;
    let spread = [SIZE[0] as f64 / 2.0, 0.0, SIZE[0] as f64 / 2.0];
    for key in [keys[1], keys[0]] {
        let _ = level.send_particles(host, &ParticleOptions::simple(key), None, [at[0], at[1] + 1.0, at[2]], spread, 0.0, n);
    }
}

/// `isPathOnHighGround`: its way ends at its height or above, with room over both.
fn path_on_high_ground(host: &dyn ServerHost, level: LevelRef, brain: &Brain, pos: [f64; 3]) -> bool {
    let Some(end) = brain.nav else { return false };
    let e = block_pos(end);
    let s = block_pos(pos);
    is_empty(host, level, [s[0], s[1] + 1, s[2]]) && is_empty(host, level, [e[0], e[1] + 1, e[2]]) && e[1] >= s[1]
}

/// The target goals, every other tick: `HurtByTargetGoal` (1) and, angered, the nearest player
/// and the nearest villager it sees within its follow range (4, a try every tenth tick).
fn targets(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, level: LevelRef, data: &mut CreatureData, brain: &mut Brain, pos: [f64; 3]) {
    let follow = living.attribute_value(&*host, "minecraft:follow_range").unwrap_or(16.0);
    // Keeping one a target goal found: alive, within its follow range, seen within the last 60
    // ticks (`TargetGoal.canContinueToUse`).
    if let Some(t) = brain.target.filter(|_| brain.found != Found::External) {
        let keep = host.entity(t).and_then(|e| e.position(&*host)).is_some_and(|tp| dist2(pos, tp) <= follow * follow);
        let seen = host.entity(t).is_some_and(|e| living.has_line_of_sight(&*host, e).unwrap_or(false));
        brain.unseen = if seen { 0 } else { brain.unseen + 2 };
        if !keep || brain.unseen > 60 {
            brain.target = None;
            brain.found = Found::None;
        }
    }
    if siren_charm::in_love(entity.id()) {
        return;
    }
    if let Some((attacker, at)) = brain.hurt_by
        && at != brain.hurt_taken
        && host.entity(attacker).and_then(|a| host.living(a)).is_some()
    {
        brain.hurt_taken = at;
        if brain.found != Found::HurtBy || brain.target != Some(attacker) {
            brain.target = Some(attacker);
            brain.found = Found::HurtBy;
            brain.unseen = 0;
        }
        return;
    }
    if brain.found == Found::HurtBy || !data.has(flag::AGGRESSIVE) {
        return;
    }
    for wanted in [Found::Player, Found::Villager] {
        if brain.found == wanted || int(&mut brain.rng, 5) != 0 {
            continue;
        }
        let mut best: Option<(f64, EntityRef)> = None;
        let r = follow;
        for e in level.entities_in(&*host, [pos[0] - r, pos[1] - 4.0, pos[2] - r], [pos[0] + r, pos[1] + 4.0, pos[2] + r]).unwrap_or_default() {
            let kind = kind_of(&*host, e);
            let fits = match wanted {
                Found::Player => {
                    kind == "minecraft:player"
                        && e.uuid(host).and_then(|u| host.player(u)).is_some_and(|p| {
                            !p.is_creative(&*host).unwrap_or(false) && !p.is_spectator(&*host).unwrap_or(false)
                        })
                }
                _ => host.entity_type_in_tag(&kind, "iceandfire:villagers") || kind == "minecraft:wandering_trader",
            };
            if !fits || host.living(e).and_then(|l| l.health(&*host)).is_none_or(|h| h <= 0.0) {
                continue;
            }
            let Some(p) = e.position(&*host) else { continue };
            let d = dist2(pos, p);
            if d <= r * r && best.as_ref().is_none_or(|(bd, _)| d < *bd) && living.has_line_of_sight(&*host, e).unwrap_or(false) {
                best = Some((d, e));
            }
        }
        if let Some((_, e)) = best
            && (brain.target.is_none() || brain.found == Found::External)
        {
            brain.target = Some(e.id());
            brain.found = wanted;
            brain.unseen = 0;
        }
    }
}

/// The goal selector, every other tick: a running goal that may not go on stops; then each goal
/// whose flags are free, or held by a goal of a larger priority number, and that can be used
/// starts, in the order they were added.
#[allow(clippy::too_many_arguments)]
fn goals(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, level: LevelRef, data: &mut CreatureData, brain: &mut Brain, pos: [f64; 3], in_water: bool) {
    let singing = data.has(flag::SINGING);
    let wants_to_sing = singing && in_water && !data.has(flag::AGGRESSIVE);
    let target_alive = brain.target.and_then(|t| host.entity(t)).is_some();
    for g in 0..goal::COUNT {
        if brain.runs(g) {
            let keep = match g {
                goal::FIND_WATER => false,
                goal::GET_IN_WATER | goal::GET_OUT => brain.nav.is_some(),
                goal::WANDER => brain.nav.is_some() && !in_water && !singing,
                goal::LOOK_AROUND => brain.look_time >= 0,
                goal::MELEE => target_alive && brain.nav.is_some(),
                goal::LOOK_AT_PLAYER => {
                    brain.look_time > 0
                        && brain.look_player.and_then(|p| host.entity(p)).and_then(|e| e.position(&*host)).is_some_and(|p| dist2(pos, p) <= 64.0)
                }
                _ => false,
            };
            if !keep {
                stop(mob, host, data, brain, g);
            }
        }
    }
    for g in 0..goal::COUNT {
        if brain.runs(g) {
            continue;
        }
        let flags = goal::FLAGS[g];
        let free = (0..2).all(|f| {
            flags & (1 << f) == 0 || brain.owners[f].is_none_or(|o| goal::PRIORITY[o] > goal::PRIORITY[g])
        });
        if !free {
            continue;
        }
        let usable = match g {
            goal::FIND_WATER => {
                if !in_water || unit(&mut brain.rng) >= 0.5 {
                    false
                } else {
                    brain.nav = None;
                    match water_target(host, level, brain, pos, wants_to_sing) {
                        Some(p) => {
                            move_to(brain, p, 1.0);
                            true
                        }
                        None => false,
                    }
                }
            }
            goal::GET_IN_WATER => {
                let target_dry = brain.target.and_then(|t| host.entity(t)).is_some_and(|t| !t.is_in_water(&*host).unwrap_or(false));
                if in_water || target_dry || singing || wants_to_sing {
                    false
                } else {
                    match shelter(host, level, brain, pos, |h, l, p| is_water(h, l, p)) {
                        Some(p) => {
                            move_to(brain, p, 1.0);
                            true
                        }
                        None => false,
                    }
                }
            }
            goal::GET_OUT => {
                if !in_water || !wants_to_sing {
                    false
                } else {
                    match shelter(host, level, brain, pos, is_solid_render) {
                        Some(p) => {
                            move_to(brain, p, 1.0);
                            true
                        }
                        None => false,
                    }
                }
            }
            goal::WANDER => {
                if in_water || singing || int(&mut brain.rng, 60) != 0 {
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
            goal::LOOK_AROUND => {
                if unit(&mut brain.rng) < 0.02 {
                    let a = std::f64::consts::TAU * unit(&mut brain.rng);
                    brain.look_rel = [a.cos(), a.sin()];
                    brain.look_time = 20 + int(&mut brain.rng, 20) as i32;
                    true
                } else {
                    false
                }
            }
            goal::MELEE => {
                if let Some(tp) = brain.target.and_then(|t| host.entity(t)).and_then(|e| e.position(&*host)) {
                    move_to(brain, tp, 1.0);
                    let _ = mob.set_aggressive(host, true);
                    data.set(flag::AGGRESSIVE, true);
                    brain.path_recalc = 0;
                    brain.attack_cooldown = 0;
                    true
                } else {
                    false
                }
            }
            goal::LOOK_AT_PLAYER => {
                if unit(&mut brain.rng) >= 0.02 {
                    false
                } else {
                    let near = nearest_player(host, entity, pos, 8.0);
                    match near {
                        Some(p) => {
                            brain.look_player = Some(p.id());
                            brain.look_time = 40 + int(&mut brain.rng, 40) as i32;
                            true
                        }
                        None => false,
                    }
                }
            }
            _ => false,
        };
        if !usable {
            continue;
        }
        for f in 0..2 {
            if flags & (1 << f) != 0 {
                if let Some(o) = brain.owners[f] {
                    stop(mob, host, data, brain, o);
                }
                brain.owners[f] = Some(g);
            }
        }
        brain.running |= 1 << g;
    }
    let _ = living;
}

fn stop(mob: MobRef, host: &mut dyn ServerHost, data: &mut CreatureData, brain: &mut Brain, g: usize) {
    brain.running &= !(1 << g);
    for f in 0..2 {
        if brain.owners[f] == Some(g) {
            brain.owners[f] = None;
        }
    }
    match g {
        // `MeleeAttackGoal.stop`: `setAggressive(false)`, which a siren's own aggression is;
        // its tick angers it again while it has a target.
        goal::MELEE => {
            let _ = mob.set_aggressive(host, false);
            data.set(flag::AGGRESSIVE, false);
            brain.nav = None;
        }
        goal::LOOK_AT_PLAYER => brain.look_player = None,
        _ => {}
    }
}

fn nearest_player(host: &dyn ServerHost, entity: EntityRef, pos: [f64; 3], r: f64) -> Option<EntityRef> {
    let level = entity.level(host)?;
    let mut best: Option<(f64, EntityRef)> = None;
    for e in level.entities_in(host, [pos[0] - r, pos[1] - r, pos[2] - r], [pos[0] + r, pos[1] + r, pos[2] + r]).unwrap_or_default() {
        if kind_of(host, e) != "minecraft:player" {
            continue;
        }
        let Some(p) = e.position(host) else { continue };
        let d = dist2(pos, p);
        if d <= r * r && best.as_ref().is_none_or(|(bd, _)| d < *bd) {
            best = Some((d, e));
        }
    }
    best.map(|(_, e)| e)
}

fn move_to(brain: &mut Brain, at: [f64; 3], speed: f64) {
    brain.nav = Some(at);
    brain.nav_speed = speed;
    brain.nav_ticks = 0;
}

/// `SirenAIFindWaterTarget.findWaterTarget`: with a target, the target's block; else in the box
/// of ±5 about it, a solid top with air over it and a clear line (to sing on) when it wants to
/// sing, or else a water block with a clear line, one of them at random.
fn water_target(host: &dyn ServerHost, level: LevelRef, brain: &mut Brain, pos: [f64; 3], wants_to_sing: bool) -> Option<[f64; 3]> {
    if let Some(tp) = brain.target.and_then(|t| host.entity(t)).and_then(|e| e.position(host)) {
        let b = block_pos(tp);
        return Some([b[0] as f64, b[1] as f64, b[2] as f64]);
    }
    let (x0, y0, z0) = (pos[0] as i32, pos[1] as i32, pos[2] as i32);
    let mut water = Vec::new();
    let mut sing = Vec::new();
    for x in x0 - 5..x0 + 5 {
        for y in y0 - 5..y0 + 5 {
            for z in z0 - 5..z0 + 5 {
                let p = [x as f64, y as f64, z as f64];
                if wants_to_sing
                    && is_solid(host, level, [x, y, z])
                    && is_empty(host, level, [x, y + 1, z])
                    && direct_path(host, level, pos, [p[0], p[1] + 1.0, p[2]])
                {
                    sing.push([p[0], p[1] + 1.0, p[2]]);
                }
                if is_water(host, level, [x, y, z]) && direct_path(host, level, pos, p) {
                    water.push(p);
                }
            }
        }
    }
    if !sing.is_empty() {
        return Some(sing[int(&mut brain.rng, sing.len() as i64) as usize]);
    }
    if !water.is_empty() {
        return Some(water[int(&mut brain.rng, water.len() as i64) as usize]);
    }
    None
}

/// `findPossibleShelter(10, 3)`: ten tries within ±10 across and -3..+2 up for a block `fits`.
fn shelter(host: &dyn ServerHost, level: LevelRef, brain: &mut Brain, pos: [f64; 3], fits: impl Fn(&dyn ServerHost, LevelRef, [i32; 3]) -> bool) -> Option<[f64; 3]> {
    let base = block_pos(pos);
    for _ in 0..10 {
        let p = [
            base[0] + (int(&mut brain.rng, 20) - 10) as i32,
            base[1] + (int(&mut brain.rng, 6) - 3) as i32,
            base[2] + (int(&mut brain.rng, 20) - 10) as i32,
        ];
        if fits(host, level, p) {
            return Some([p[0] as f64, p[1] as f64, p[2] as f64]);
        }
    }
    None
}

/// `MeleeAttackGoal.tick`: it looks at its target, takes a new way to it every 4 to 11 ticks it
/// sees it, and attacks within reach (its width x 2, squared, plus the target's width) once its
/// 20 ticks are up: `doHurtTarget`, half the time a pull and half a bite, with the naga's cry.
#[allow(clippy::too_many_arguments)]
fn melee_tick(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain, pos: [f64; 3], now: i64) {
    let Some(t) = brain.target.and_then(|t| host.entity(t)) else { return };
    let Some(tp) = t.position(&*host) else { return };
    let eye = t.eye_position(&*host).unwrap_or(tp);
    let _ = mob.look_at(host, eye);
    brain.path_recalc -= 1;
    let sees = living.has_line_of_sight(&*host, t).unwrap_or(false);
    if sees && brain.path_recalc <= 0 {
        brain.path_recalc = 4 + int(&mut brain.rng, 7) as i32;
        move_to(brain, tp, 1.0);
    }
    brain.attack_cooldown = (brain.attack_cooldown - 1).max(0);
    let tw = t.dimensions(&*host).map(|d| d[0]).unwrap_or(0.6);
    let reach = (SIZE[0] as f64 * 2.0).powi(2) + tw;
    if dist2(pos, tp) <= reach && brain.attack_cooldown <= 0 {
        brain.attack_cooldown = 20;
        let _ = living.swing(host, Hand::Main, false);
        let id = if int(&mut brain.rng, 2) == 0 { anim_id::PULL } else { anim_id::BITE };
        if brain.anim != id {
            start_anim(data, brain, id, now);
            sound(host, entity, NAGA_ATTACK, 1.0, 1.0);
        }
    }
}

/// `RandomLookAroundGoal` and `LookAtPlayerGoal`: where its eyes go.
fn looks(host: &mut dyn ServerHost, mob: MobRef, brain: &mut Brain, pos: [f64; 3]) {
    if brain.runs(goal::LOOK_AROUND) {
        brain.look_time -= 1;
        let _ = mob.look_at(host, [pos[0] + brain.look_rel[0], pos[1] + SIZE[2] as f64, pos[2] + brain.look_rel[1]]);
    } else if brain.runs(goal::LOOK_AT_PLAYER) {
        brain.look_time -= 1;
        if let Some(eye) = brain.look_player.and_then(|p| host.entity(p)).and_then(|e| e.eye_position(&*host)) {
            let _ = mob.look_at(host, eye);
        }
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
    let w = entity.dimensions(host).map(|d| d[0]).unwrap_or(SIZE[0] as f64);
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

/// The move control. In water (`SwimmingMoveHelper`): turned at most 30 degrees a tick towards
/// the place, its speed 1 (a push of 0.02 through the water), up or down by a tenth of the way
/// there, and 0.35 forward once the place is nearer than max(1, its width) across (Ice and
/// Fire compares the squared distance). On land, or with high ground ahead, the template walks it.
fn steer(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, brain: &mut Brain, pos: [f64; 3], land: bool, v: &mut [f64; 3]) {
    let Some(dest) = brain.nav else {
        brain.speed = 0.0;
        return;
    };
    let w = [dest[0].floor() + 0.5, dest[1].floor(), dest[2].floor() + 0.5];
    if land {
        brain.speed = brain.nav_speed * SPEED;
        let _ = mob.set_wanted_position(host, w, brain.nav_speed);
        return;
    }
    let d = [w[0] - pos[0], w[1] - pos[1], w[2] - pos[2]];
    let across = d[0] * d[0] + d[2] * d[2];
    let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if dist < 1.0e-9 {
        return;
    }
    let [yaw, pitch] = entity.rotation(&*host).unwrap_or([0.0, 0.0]);
    let to = (d[2].atan2(d[0]).to_degrees() - 90.0) as f32;
    let yaw = rotlerp(yaw, to, 30.0);
    let _ = entity.set_rotation(host, yaw, pitch);
    brain.speed = 1.0;
    let (s, c) = ((yaw as f64).to_radians().sin(), (yaw as f64).to_radians().cos());
    // `travel` in water: `moveRelative(0.02, (0, 0, 0.98))` with the speed as `zza`.
    v[0] += -s * 0.02 * 0.98;
    v[2] += c * 0.02 * 0.98;
    if across < 1.0_f64.max(SIZE[0] as f64) {
        v[0] -= s * 0.35;
        v[2] += c * 0.35;
    }
    v[1] += brain.speed * (d[1] / dist) * 0.1;
}

/// `mobInteract`: a siren takes nothing (Ice and Fire leaves it to `Mob`); the wolf's own clicks
/// (bones, meat) are kept away.
pub fn interact(host: &mut dyn ServerHost, _id: u32, stack_in_hand: Option<&ItemStack>, _hand: Hand) -> Option<InteractionResult> {
    let item = stack_in_hand.map(|s| s.item().id(&*host)).unwrap_or_default();
    if item == "minecraft:lead" || item == "minecraft:name_tag" {
        return None;
    }
    Some(InteractionResult::Consume)
}

// ---- the client --------------------------------------------------------------------------------

/// What the client keeps of each siren: `singProgress`, `swimProgress`, its tail's swing
/// (`calculateChainSwingBuffer(40, 10, 2.5)`) and the animation it plays.
#[derive(Default)]
struct Look {
    sing: f32,
    prev_sing: f32,
    swim: f32,
    prev_swim: f32,
    var: f32,
    prev_var: f32,
    timer: i32,
    last_body: Option<f32>,
    on_ground: bool,
    in_water: bool,
    anim: u8,
    anim_start: f32,
}

static LOOKS: LazyLock<Mutex<HashMap<u32, Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

static CLIENT_RNG: LazyLock<Mutex<u64>> = LazyLock::new(|| Mutex::new(0x9E37_79B9_7F4A_7C15));

/// Each client tick: its sing and swim poses, its tail's swing, and the notes of its song
/// (`Siren_Music`, one tick in three by its head while it sings out of the water).
pub fn client_tick(host: &mut dyn ClientHost) {
    let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
    looks.retain(|id, _| super::seen(*id).is_some());
    let mut notes = Vec::new();
    for (id, look) in looks.iter_mut() {
        let data = super::seen(*id).unwrap_or_default();
        let Some(e) = host.entity(*id) else { continue };
        let in_water = e.is_in_water(host).unwrap_or(false);
        let on_ground = !data.has(flag::AIRBORNE);
        look.in_water = in_water;
        look.on_ground = on_ground;
        let singing_now = actually_singing(&data, in_water);
        let sing = singing_now && !data.has(flag::AGGRESSIVE) && !in_water && on_ground;
        look.prev_sing = look.sing;
        if sing && look.sing < 20.0 {
            look.sing += 1.0;
        } else if !sing && look.sing > 0.0 {
            look.sing -= 1.0;
        }
        look.prev_swim = look.swim;
        if in_water && look.swim < 20.0 {
            look.swim += 1.0;
        } else if !in_water && look.swim > 0.0 {
            look.swim -= 0.5;
        }
        // Horizon's client has no body yaw for this mob: its yaw stands in (as for the
        // hippocampus), for the notes' place and the tail buffer, which, being Ice and Fire's
        // `ChainBuffer`, counts only turns of under 0.1 of a degree a tick.
        let body = e.body_yaw(host).or_else(|| e.rotation(host).map(|[y, _]| y)).unwrap_or(0.0);
        look.prev_var = look.var;
        if let Some(last) = look.last_body
            && last != body
            && (last - body).abs() < 0.1
            && look.var.abs() < 40.0
        {
            look.var += last - body;
        }
        look.last_body = Some(body);
        let dec = 2.5;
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
        if singing_now
            && !in_water
            && let Some(at) = e.position(host)
        {
            let mut guard = CLIENT_RNG.lock().unwrap_or_else(|p| p.into_inner());
            let rng: &mut u64 = &mut guard;
            if int(rng, 3) == 0 {
                let radius = -0.9f64;
                let angle = 0.01745329251 * body as f64 - 3.0;
                let ex = radius * (std::f64::consts::PI + angle).sin();
                let ez = radius * angle.cos();
                let x = at[0] + ex + unit(rng) - 0.5;
                let y = at[1] + 1.2 + unit(rng) - 0.5;
                let z = at[2] + ez + unit(rng) - 0.5;
                notes.push([x, y, z]);
            }
        }
    }
    drop(looks);
    if let Some(keys) = PARTICLES.get() {
        for at in notes {
            let _ = host.add_particle(&ParticleOptions::simple(keys[2]), at, [0.0, 0.0, 0.0]);
        }
    }
}

/// The music note's colour as it ages (`ParticleSirenMusic.tick`: the note particle's rainbow,
/// moved on 0.015 a tick from 1).
pub struct MusicProvider;

impl mod_api::ParticleProvider for MusicProvider {
    fn tick(&self, particle: &mut mod_api::ModParticle) {
        let c = 1.0 + 0.015 * particle.age as f32;
        let tau = std::f32::consts::TAU;
        particle.rgba[0] = ((c * tau).sin() * 0.65 + 0.35).max(0.0);
        particle.rgba[1] = (((c + 1.0 / 3.0) * tau).sin() * 0.65 + 0.35).max(0.0);
        particle.rgba[2] = (((c + 2.0 / 3.0) * tau).sin() * 0.65 + 0.35).max(0.0);
    }
}

/// `ModelSiren.setupAnim`.
#[allow(clippy::too_many_arguments)]
fn pose(walk: f32, amount: f32, age: f32, yaw: f32, pitch: f32, sing: f32, swim: f32, swimming: bool, singing: bool, sing_pose: u8, grounded: bool, swing: f32, anim: Option<(u8, f32)>) -> Vec<tabula::Pose> {
    use model::*;
    let mut a = Anim::new(&POSE);
    match anim {
        Some((anim_id::BITE, t)) => a.keyframes(&tables::BITE, t),
        Some((anim_id::PULL, t)) => a.keyframes(&tables::PULL, t),
        _ => {}
    }
    let (speed_walk, speed_idle, degree_walk, degree_idle) = (0.6, 0.05, 1.0, 0.5);
    let tail = [TAIL_2, TAIL_3];
    a.walk(HAIR1, speed_idle, degree_idle * 0.3, false, 2.0, 0.0, age, 1.0);
    a.walk(HAIR2, speed_idle, degree_idle * 0.2, false, 2.0, 0.0, age, 1.0);
    a.swing(HAIRL, speed_idle, degree_idle * 0.4, true, 0.0, -0.4, age, 1.0);
    a.swing(HAIRR, speed_idle, degree_idle * 0.4, false, 0.0, -0.4, age, 1.0);
    a.walk(BODY, speed_idle, degree_idle * 0.3, false, 2.0, 0.0, age, 1.0);
    a.walk(RIGHT_ARM, speed_idle, degree_idle * 0.2, true, 0.0, 0.1, age, 1.0);
    a.walk(LEFT_ARM, speed_idle, degree_idle * 0.2, true, 0.0, 0.1, age, 1.0);
    a.walk(BODY, speed_idle, degree_idle * 0.2, false, 0.0, -0.1, age, 1.0);
    a.progress_rotations(&tables::SWIM, swim);
    if swimming {
        a.flap(RIGHT_ARM, speed_walk, degree_walk * 1.2, false, 0.0, 1.2, walk, amount);
        a.flap(LEFT_ARM, speed_walk, degree_walk * 1.2, true, 0.0, 1.2, walk, amount);
        a.chain_wave(&tail, speed_walk, degree_walk * 0.4, 0.0, walk, amount);
        a.walk(TAIL_1, speed_walk, degree_walk * 0.2, true, 0.0, 0.0, walk, amount);
    } else {
        a.walk(RIGHT_ARM, speed_walk, degree_walk * 0.4, false, 0.0, 0.0, walk, amount);
        a.walk(LEFT_ARM, speed_walk, degree_walk * 0.4, true, 0.0, 0.0, walk, amount);
        a.chain_flap(&tail, speed_walk, degree_walk * 0.6, 1.0, walk, amount);
        a.swing(TAIL_1, speed_walk, degree_walk * 0.2, true, 0.0, 0.0, walk, amount);
    }
    if singing {
        match sing_pose {
            2 => {
                a.progress_rotations(&tables::SING_2, sing);
                a.progress_position(HEAD, sing, 0.0, -12.0, -0.5);
                a.walk(RIGHT_ARM, speed_idle * 1.5, degree_idle * 0.6, false, 2.0, 0.0, age, 1.0);
                a.flap(RIGHT_ARM, speed_idle * 1.5, degree_idle * 0.6, false, 2.0, 0.0, age, 1.0);
                if grounded {
                    a.chain_flap(&tail, speed_idle, degree_idle, 0.0, age, 1.0);
                    a.swing(TAIL_2, speed_idle, degree_idle * 0.4, false, 0.0, -0.4, age, 1.0);
                    a.swing(TAIL_3, speed_idle, degree_idle * 0.4, false, 0.0, 0.6, age, 1.0);
                }
            }
            1 => {
                a.progress_rotations(&tables::SING_1, sing);
                a.progress_position(TAIL_1, sing, 0.0, 18.9, -0.2);
                a.walk(RIGHT_ARM, speed_idle * 1.5, degree_idle * 0.6, false, 2.0, 0.0, age, 1.0);
                a.walk(LEFT_ARM, speed_idle * 1.5, degree_idle * 0.6, true, 2.0, 0.0, age, 1.0);
                if grounded {
                    a.chain_flap(&tail, speed_idle, degree_idle, 0.0, age, 1.0);
                }
            }
            _ => {
                a.progress_rotations(&tables::SING_0, sing);
                a.progress_position(HEAD, sing, 0.0, -12.0, -0.5);
                a.walk(RIGHT_ARM, speed_idle * 1.5, degree_idle * 0.6, false, 2.0, 0.0, age, 1.0);
                a.walk(LEFT_ARM, speed_idle * 1.5, degree_idle * 0.6, true, 2.0, 0.0, age, 1.0);
                a.flap(RIGHT_ARM, speed_idle * 1.5, degree_idle * 0.6, false, 2.0, 0.0, age, 1.0);
                a.flap(LEFT_ARM, speed_idle * 1.5, degree_idle * 0.6, true, 2.0, 0.0, age, 1.0);
                if grounded {
                    a.chain_flap(&tail, speed_idle, degree_idle * 0.5, -1.0, age, 1.0);
                }
            }
        }
    } else {
        a.face_target(yaw, pitch, 2.0, &[NECK, HEAD]);
    }
    let each = swing.to_radians() / tail.len() as f32;
    for p in tail {
        a.pose[p][4] += each;
    }
    a.pose
}

/// `RenderSiren`: its hair's skin, calm or angered (`siren_N` / `siren_N_aggressive`), moved half a
/// block back along its length.
pub struct SirenRenderer {
    model: Mutex<ModelPart>,
}

impl SirenRenderer {
    pub fn new() -> Self {
        SirenRenderer { model: Mutex::new(tabula::build(&model::PARTS, &model::POSE, model::TEX[0], model::TEX[1])) }
    }
}

impl Default for SirenRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl EntityRenderer for SirenRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(living) = entity.living else { return Ok(()) };
        let data = super::seen(entity.id).unwrap_or_default();
        let (sing, swim, swing, grounded, swimming, anim) = {
            let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
            // First seen: the animation it has now is no new one (it played while nobody watched).
            let look = looks.entry(entity.id).or_insert_with(|| Look { anim: data.anim, ..Default::default() });
            if data.anim != look.anim {
                look.anim = data.anim;
                look.anim_start = entity.age;
            }
            let p = entity.partial;
            let id = look.anim & 15;
            let t = entity.age - look.anim_start;
            let anim = (id != 0 && t < anim_id::LENGTH as f32).then_some((id, t));
            (
                look.prev_sing + (look.sing - look.prev_sing) * p,
                look.prev_swim + (look.swim - look.prev_swim) * p,
                look.prev_var + (look.var - look.prev_var) * p,
                look.on_ground,
                look.in_water,
                anim,
            )
        };
        let pose = pose(
            living.walk_animation_pos,
            living.walk_animation_speed,
            entity.age,
            living.y_rot,
            living.x_rot,
            sing,
            swim,
            swimming,
            data.has(flag::SINGING),
            data.count,
            grounded,
            swing,
            anim,
        );
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        let hair = data.variant.min(2);
        let angered = if data.has(flag::AGGRESSIVE) { "_aggressive" } else { "" };
        let skin = format!("iceandfire:entity/siren/siren_{hair}{angered}");
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if living.death_time > 0.0 {
            let f = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.translate([0.0, 0.0, -0.5]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "siren model lock poisoned".to_string())?;
            tabula::apply(&mut model, &pose);
            draw.model_part(&model, &skin, tint)
        };
        draw.pop();
        if !drawn {
            return Err(format!("siren texture {skin} is missing"));
        }
        Ok(())
    }
}

/// An island's siren: a fresh one there, singing, with hair and pose 0 or 1 (`spawnSiren`).
pub fn island_nbt(rng_hair: u8, rng_pose: u8, at: [f64; 3], yaw: f32) -> Compound {
    let mut nbt = Compound::new();
    nbt.insert("id".into(), Tag::String(TYPE.into()));
    nbt.insert("Pos".into(), Tag::List(at.iter().map(|v| Tag::Double(v.to_bits())).collect()));
    nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(yaw.to_bits()), Tag::Float(0f32.to_bits())]));
    nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
    nbt.insert(
        "Tags".into(),
        Tag::List(vec![
            Tag::String(format!("iaf_variant_{rng_hair}").as_str().into()),
            Tag::String(format!("iaf_siren_pose_{rng_pose}").as_str().into()),
            Tag::String("iaf_siren_singing".into()),
        ]),
    );
    nbt
}
