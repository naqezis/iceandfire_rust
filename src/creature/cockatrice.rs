//! Cockatrices (`EntityCockatrice`, `ModelCockatrice`, `ModelCockatriceChick`, `RenderCockatrice`,
//! `CockatriceBeamRender`, `EntityCockatriceEgg`, the `CockatriceAI*` goals): half lizard, half
//! fowl, of the savannas. Its gaze withers whatever meets its eyes: while it and its prey look
//! each other in the eye a beam joins them, and the prey withers, slows and reels. Close up it
//! bites and leaps at its prey; blind, or facing a blindfold, it can only fight so. A player who
//! stares a wild one down long enough (a thousand ticks of its gaze, in as many sittings as it
//! takes) tames it, and the rotten egg a chicken now and then lays may hatch a tame chick where
//! it is thrown. Tame, it wanders, sits, follows or patrols its home as its owner's empty hand
//! tells it, heals on seeds and rotten flesh, fights monsters, and stands by any chicken attacked
//! near it.
//!
//! It copies the wolf (a tameable creature that sits on command); of the wolf's goals it keeps
//! the sitting and its owner's defence. The rest of what it does is driven from its tick, as
//! Ice and Fire's `aiStep` and goals drive it: one movement at a time, a higher one (the stare or
//! the melee, then following or fleeing, then a wander) taking over from a lower.
use super::{flag, stack, CreatureData, CREATURE};
use crate::anim::Anim;
use crate::models::{cockatrice as adult, cockatrice_anim as adult_anim, cockatrice_chick as chick, cockatrice_chick_anim as chick_anim};
use crate::ride::{chance, look, next, unit};
use crate::tabula;
use mod_api::{
    ActiveEffect, AttachmentCodec, AttachmentError, AttachmentType, BlockEntityDrawContext, ClientHost, ClipBlock,
    ClipFluid, Compound, EntityRef, EntityRenderState, EntityRenderer, EquipmentSlot, GoalSpec, Hand, Holder, HostSide,
    InteractionResult, InventoryTickEvent, ItemPart, ItemStack, LivingRef, MobCategory, MobRef, ModelPart,
    ParticleKey, ServerHost, SoundSource, Tag, Text, UseItemEvent,
};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, OnceLock};

pub const TYPE: &str = "iceandfire:cockatrice";
/// `cockatriceMaxHealth`.
pub const MAX_HEALTH: f32 = 40.0;
/// Its `minecraft:scale`, for the client's aim only (the client picks a content mob by its
/// template's box times its scale): the wolf's 0.6 x 0.85 becomes 0.9 x 1.3 about Ice and
/// Fire's 1.1 x 1.0. The server's box is the size hook's; the renderer draws at its own size.
pub const PICK_SCALE: f64 = 1.5;
/// `VIEW_RADIUS`.
const VIEW_RADIUS: f64 = 0.6;
const LOOT: &str = "iceandfire:entities/cockatrice";
/// `cockatriceChickenSearchLength`.
const CHICKEN_SEARCH: f64 = 32.0;
/// `IafItemTags.HEAL_COCKATRICE`: seeds and rotten flesh.
const HEAL_ITEMS: [&str; 7] = [
    "minecraft:wheat_seeds", "minecraft:melon_seeds", "minecraft:pumpkin_seeds", "minecraft:beetroot_seeds",
    "minecraft:torchflower_seeds", "minecraft:pitcher_pod", "minecraft:rotten_flesh",
];
/// The monsters a tame one leaves be (`registerGoals`' target predicate).
const SPARED: [&str; 3] = ["minecraft:creeper", "minecraft:zombified_piglin", "minecraft:enderman"];
pub const ROTTEN_EGG: &str = "iceandfire:rotten_egg";
pub const BLINDFOLD: &str = "iceandfire:blindfold";

/// Its animations (`getAnimations`), in [`CreatureData::anim`]'s low bits.
mod anim_id {
    pub const JUMPAT: u8 = 1;
    pub const WATTLESHAKE: u8 = 2;
    pub const BITE: u8 = 3;
    pub const SPEAK: u8 = 4;
    pub const EAT: u8 = 5;
}

/// `Animation.create`: how long each lasts.
fn anim_length(id: u8) -> i32 {
    match id {
        anim_id::JUMPAT => 30,
        anim_id::WATTLESHAKE => 20,
        anim_id::BITE => 15,
        anim_id::SPEAK => 10,
        anim_id::EAT => 20,
        _ => 0,
    }
}

/// Heart and damage-indicator particles (`playEffect`), resolved at registration.
pub static PARTICLES: OnceLock<[ParticleKey; 2]> = OnceLock::new();

/// Its box (`sized(1.1F, 1F)`, a chick half of it) and eyes, at 0.85 of its height.
pub fn size(baby: bool) -> [f32; 3] {
    let s = if baby { 0.5 } else { 1.0 };
    [1.1 * s, 1.0 * s, 0.85 * s]
}

// ---- the server -------------------------------------------------------------------------------

/// The one movement it is making, as the goal holding its MOVE flag would be.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Activity {
    #[default]
    Idle,
    /// `CockatriceAIWander`.
    Wander,
    /// The `AvoidEntityGoal` from players.
    Flee,
    /// `CockatriceAIFollowOwner`.
    Follow,
    /// `CockatriceAITargetItems`.
    Food,
    /// `CockatriceAIStareAttack`.
    Stare,
    /// `EntityAIAttackMeleeNoCooldown`.
    Melee,
}

/// What the server keeps about a cockatrice between ticks, not saved.
#[derive(Default)]
struct Brain {
    started: bool,
    rng: u64,
    ticks: u64,
    /// The animation it plays and how far in (`getAnimation`, `getAnimationTick`).
    anim: u8,
    anim_tick: i32,
    /// `isMeleeMode`, and whether its stare or melee goal has joined its goals (Ice and Fire adds
    /// them at its first switch, which is to melee: until then it has neither).
    melee: bool,
    engaged: bool,
    activity: Activity,
    /// The melee goal's path and attack timers.
    path_recalc: i32,
    attack_cooldown: i32,
    /// The stare goal's spot in its target's view.
    view_spot: Option<[f64; 3]>,
    /// The follow goal's path timer.
    follow_recalc: i32,
    /// The food it walks to.
    food: Option<u32>,
    /// `TamingLevel`, exact (the attachment keeps it by hundreds), and who stared last.
    taming: i32,
    taming_player: Option<u128>,
    /// A target the look of a player gave (`CockatriceAIAggroLook`), dropped when they look away.
    aggro: Option<u32>,
    /// Ticks its target has been out of its sight.
    unseen: i32,
    saved_health: f32,
    /// The restriction it keeps (its home and radius, when patrolling).
    restricted: Option<[i32; 3]>,
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Chickens attacked or targeted, with who did it, for [`sound_alarms`].
static ALARMS: LazyLock<Mutex<Vec<(u32, u32)>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn take_brain(id: u32) -> Brain {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id).unwrap_or_default()
}

fn put_brain(id: u32, brain: Brain) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
}

/// Forget every cockatrice: a world closed.
pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    ALARMS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    SCARERS.lock().unwrap_or_else(|p| p.into_inner()).clear();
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

/// `merge_nbt` on a wolf-template mob re-runs the wolf's taming side effects (its maximum
/// health to the wolf's 8 or 40, maybe a heal): merge, then put its health back.
fn merge(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, nbt: Compound) {
    let health = living.health(&*host);
    let _ = entity.merge_nbt(host, nbt);
    let _ = living.set_attribute_base(host, "minecraft:max_health", MAX_HEALTH as f64);
    if let Some(h) = health {
        let _ = living.set_health(host, h.min(MAX_HEALTH));
    }
}

/// `setAnimation`: the server's own count, and the clients told.
fn start_anim(data: &mut CreatureData, brain: &mut Brain, id: u8) {
    brain.anim = id;
    brain.anim_tick = 0;
    data.anim = (data.anim.wrapping_add(16) & 0xF0) | id;
}

fn particles(host: &mut dyn ServerHost, entity: EntityRef, which: usize, count: i32) {
    let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) else { return };
    if let Some(keys) = PARTICLES.get() {
        let options = mod_api::ParticleOptions::simple(keys[which]);
        let _ = level.send_particles(host, &options, None, [at[0], at[1] + 0.5, at[2]], [0.6, 0.5, 0.6], 0.0, count);
    }
}

fn sound(host: &mut dyn ServerHost, entity: EntityRef, sound: &str, volume: f32, pitch: f32) {
    if let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) {
        let _ = level.play_sound(host, sound, at, SoundSource::Hostile, volume, pitch);
    }
}

/// A cockatrice joined its level. The first time it becomes a hen or a rooster (or what the tag
/// `iaf_variant_<n>` says) and gets its loot table; each time its goals become Ice and Fire's,
/// the wolf's sitting and its owner's defence kept, and its health comes back.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(_)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 {
        let tags = entity.tags(&*host).unwrap_or_default();
        let pos = entity.block_position(&*host).unwrap_or([0, 64, 0]);
        let mut rng = (id as u64) << 32 ^ (pos[0] as i64 as u64).wrapping_mul(0x9E37_79B9) ^ pos[2] as i64 as u64 ^ 0xC0C4;
        // `finalizeSpawn`: `setHen(random.nextBoolean())`.
        data.variant = match tag_number(&tags, "iaf_variant_") {
            Some(v) => v.clamp(0, 1) as u8,
            None => (next(&mut rng) & 1) as u8,
        };
        data.health = MAX_HEALTH;
        data.ready = 1;
        let mut nbt = Compound::new();
        nbt.insert("DeathLootTable".into(), Tag::String(LOOT.into()));
        merge(host, entity, living, nbt);
    }
    let goals = vec![
        (1, GoalSpec::Float),
        (6, GoalSpec::LookAtPlayer { range: 6.0, probability: 0.02, only_horizontal: false, mobs: true, only: None }),
        (7, GoalSpec::RandomLookAround),
    ];
    let targets = vec![(4, GoalSpec::HurtByTarget { alert: false })];
    let plan = super::goals::Plan::keeping(&["SitWhenOrdered"], goals, &["OwnerHurtBy", "OwnerHurt"], targets);
    super::goals::on_first_tick(id, plan);
    let alive = living.health(&*host).is_some_and(|h| h > 0.0);
    let _ = living.set_attribute_base(host, "minecraft:max_health", MAX_HEALTH as f64);
    if data.health > 0.0 && alive {
        let _ = living.set_health(host, data.health.min(MAX_HEALTH));
    }
    let _ = living.set_attribute_base(host, "minecraft:scale", PICK_SCALE);
    let _ = CREATURE.set(host, Holder::Entity(id), data);
}

/// `hasRestriction`: patrolling with a home, it keeps within 30 blocks of it.
fn restrict(host: &mut dyn ServerHost, mob: MobRef, data: &CreatureData, brain: &mut Brain) {
    let want = (data.command == 3 && data.has(flag::HOME)).then_some(data.home);
    if want != brain.restricted {
        match want {
            Some(home) => {
                let _ = mob.restrict_to(host, home, 30);
            }
            None => {
                let _ = mob.clear_restriction(host);
            }
        }
        brain.restricted = want;
    }
}

fn effect(host: &mut dyn ServerHost, living: LivingRef, id: &str, duration: i32, amplifier: i32, visible: bool) {
    if let Some(key) = host.effect_key(id) {
        let e = ActiveEffect::new(key, duration, amplifier, false, visible, visible);
        let _ = living.add_effect(host, &e);
    }
}

fn has_effect(host: &dyn ServerHost, living: LivingRef, id: &str) -> bool {
    host.effect_key(id).is_some_and(|key| living.potion_affected(host, key))
}

/// `EntityGorgon.isBlindfolded`: a blindfold on its head, or blind.
fn blindfolded(host: &dyn ServerHost, living: LivingRef) -> bool {
    living.equipment(host, EquipmentSlot::Head).is_some_and(|s| s.item().id(host) == BLINDFOLD)
        || has_effect(host, living, "minecraft:blindness")
}

/// `EntityGorgon.isEntityLookingAt`: `looker`'s eyes are on `seen` (within `degree`, widened by a
/// tenth for each block between them), and nothing stands between. A statue is never seen.
pub(crate) fn looking_at(host: &dyn ServerHost, looker: EntityRef, seen: EntityRef, degree: f64) -> bool {
    let (Some(lp), Some(sp)) = (looker.position(host), seen.position(host)) else { return false };
    let degree = degree * (1.0 + dist2(lp, sp).sqrt() * 0.1);
    let Some(dot) = gaze_dot(host, looker, seen) else { return false };
    let d0 = gaze_length(host, looker, seen);
    if d0 < 1.0e-6 || dot <= 1.0 - degree / d0 || super::is_dead_mob(seen.id()) {
        return false;
    }
    host.living(looker).and_then(|l| l.has_line_of_sight(host, seen)).unwrap_or(false)
}

/// The cosine between `looker`'s view (its head's yaw, its pitch) and the line from its eyes to
/// `seen`'s.
fn gaze_dot(host: &dyn ServerHost, looker: EntityRef, seen: EntityRef) -> Option<f64> {
    let (lp, sp) = (looker.position(host)?, seen.position(host)?);
    let rot = looker.rotation(host)?;
    let yaw = looker.head_yaw(host).unwrap_or(rot[0]);
    let (view, _) = look(yaw, rot[1]);
    let v = [
        sp[0] - lp[0],
        sp[1] + seen.eye_height(host).unwrap_or(0.0) - (lp[1] + looker.eye_height(host).unwrap_or(0.0)),
        sp[2] - lp[2],
    ];
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len < 1.0e-6 {
        return None;
    }
    Some((view[0] * v[0] + view[1] * v[1] + view[2] * v[2]) / len)
}

fn gaze_length(host: &dyn ServerHost, looker: EntityRef, seen: EntityRef) -> f64 {
    let (Some(lp), Some(sp)) = (looker.position(host), seen.position(host)) else { return 0.0 };
    let dy = sp[1] + seen.eye_height(host).unwrap_or(0.0) - (lp[1] + looker.eye_height(host).unwrap_or(0.0));
    ((sp[0] - lp[0]).powi(2) + dy * dy + (sp[2] - lp[2]).powi(2)).sqrt()
}

/// `canUseStareOn`: its gaze turns nothing that can't be stone (another cockatrice, a dragon
/// egg, a statue).
fn can_stare_on(host: &dyn ServerHost, e: EntityRef) -> bool {
    let kind = kind_of(host, e);
    kind != TYPE && kind != crate::dragon::egg::EGG_TYPE && !super::is_dead_mob(e.id())
}

/// `isAlliedTo`: chickens; for a tame one also its owner and its owner's tamed creatures.
fn allied(host: &mut dyn ServerHost, e: EntityRef, owner: Option<u128>) -> bool {
    if kind_of(&*host, e) == "minecraft:chicken" {
        return true;
    }
    let Some(owner) = owner else { return false };
    e.uuid(host) == Some(owner) || host.living(e).and_then(|l| l.owner(&*host)) == Some(owner)
}

/// A creative player or a spectator: no target.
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

/// One server tick of a cockatrice, before its template's: Ice and Fire's `aiStep`, and the goal
/// that moves it.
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
        brain.taming = data.level as i32;
        brain.saved_health = data.health;
        // A world reopened: its goals are gone, its gaze too.
        data.set(flag::STARING, false);
        data.set(flag::GAZE, false);
    }
    restrict(host, mob, &data, &mut brain);
    let baby = living.baby(&*host).unwrap_or(false);
    let owner = living.owner(&*host);
    let tame = owner.is_some();
    let sitting = data.command == 1;
    // Hurt, its wolf stood up; Ice and Fire's cockatrice keeps sitting.
    if sitting && brain.ticks % 20 == 0 && !super::template_sits(host, entity) {
        let mut nbt = Compound::new();
        nbt.insert("Sitting".into(), Tag::Byte(1));
        merge(host, entity, living, nbt);
    }
    let difficulty = level.difficulty(&*host).unwrap_or("normal");
    if brain.ticks % 10 == 0 {
        note_scarers(&*host, level, pos);
    }

    // The target it keeps (its target goals' `canContinueToUse`): gone, dead, out of its range,
    // out of sight for three seconds, a creative player, a player in peace, an ally: none.
    let mut target = mob.target(&*host);
    // Without AI (`Mob.isNoAi`) no goal runs: it keeps and takes nobody, and so neither stares
    // nor strikes.
    let no_ai = mob.no_ai(&*host) == Some(true);
    if no_ai && target.is_some() {
        let _ = mob.set_target(host, None);
        target = None;
    }
    if let Some(t) = target {
        let te = t.entity();
        let far = te.position(&*host).is_none_or(|tp| dist2(tp, pos) > 64.0 * 64.0);
        let seen = living.has_line_of_sight(&*host, te).unwrap_or(false);
        brain.unseen = if seen { 0 } else { brain.unseen + 1 };
        let player = kind_of(&*host, te) == "minecraft:player";
        if t.health(&*host).is_none_or(|h| h <= 0.0)
            || far
            || brain.unseen > 60
            || untouchable(host, te)
            || (difficulty == "peaceful" && player)
            || sitting
            || allied(host, te, owner)
        {
            let _ = mob.set_target(host, None);
            target = None;
        }
    }
    if target.is_none() {
        brain.aggro = None;
        brain.unseen = 0;
    }
    // `CockatriceAIAggroLook`: a wild one turns on a player who looks it in the eye within 25
    // blocks, and drops them when they look away.
    if !tame && difficulty != "peaceful" && !no_ai {
        aggro_look(host, entity, mob, &mut brain, &mut target, pos);
    }
    // `CockatriceAITarget`: one tick in forty (its 1 in 20, asked every other tick) it picks
    // the nearest it sees within its follow range: a wild one a player, a tame one a monster.
    if target.is_none() && !sitting && !no_ai && difficulty != "peaceful" && chance(&mut brain.rng, 40) {
        target = pick_target(host, entity, living, mob, owner, &brain, pos);
    }

    let can_move = !sitting && !(brain.anim == anim_id::JUMPAT && brain.anim_tick < 7);
    let t_pos = target.and_then(|t| t.entity().position(&*host));
    let d2 = t_pos.map_or(f64::MAX, |tp| dist2(tp, pos));
    // `TARGET_ENTITY`: what it stares at, once staring or more than five blocks away.
    match target {
        None => data.target = 0,
        Some(t) => {
            if data.has(flag::STARING) || d2 > 25.0 {
                data.target = t.entity().id() as i32;
            }
        }
    }
    // Its bite lands seven ticks in, its leap from ten on, close enough (and the leap throws).
    if let (Some(t), Some(tp)) = (target, t_pos) {
        let damage = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(5.0).floor() as f32;
        if brain.anim == anim_id::BITE && brain.anim_tick == 7 && d2 < 8.0 {
            let _ = t.entity().hurt(host, "minecraft:mob_attack", damage, Some(entity), Some(entity));
        }
        if brain.anim == anim_id::JUMPAT && d2 < 4.0 && brain.anim_tick > 10 {
            let hit = t.entity().hurt(host, "minecraft:mob_attack", damage, Some(entity), Some(entity)) == Some(true);
            let (dx, dz) = (tp[0] - pos[0], tp[2] - pos[2]);
            let leap = (dx * dx + dz * dz).sqrt();
            if hit && leap >= 1.0e-4 {
                let own = entity.velocity(&*host).unwrap_or([0.0; 3]);
                let v = t.entity().velocity(&*host).unwrap_or([0.0; 3]);
                let push = [v[0] + dx / leap * 0.8 + own[0] * 0.2, v[1], v[2] + dz / leap * 0.8 + own[2] * 0.2];
                let _ = t.entity().set_velocity(host, push);
            }
        }
    }
    // `shouldMelee`: close by, blind, or its target can't be stone.
    let self_blind = has_effect(&*host, living, "minecraft:blindness");
    let target_blind = target.is_some_and(|t| has_effect(&*host, t, "minecraft:blindness"));
    let should_melee = target.is_some_and(|t| d2 < 16.0 || self_blind || target_blind || !can_stare_on(&*host, t.entity()));
    if data.has(flag::STARING) && (target.is_none() || should_melee) {
        data.set(flag::STARING, false);
    }
    if let (Some(t), Some(tp)) = (target, t_pos) {
        let te = t.entity();
        let eye = te.eye_height(&*host).unwrap_or(1.0);
        let _ = mob.look_at(host, [tp[0], tp[1] + eye, tp[2]]);
        // `forcePreyToLook`: a mob it stares at looks back.
        if !should_melee
            && kind_of(&*host, te) != "minecraft:player"
            && let Some(prey) = host.mob(te)
        {
            let own = entity.eye_height(&*host).unwrap_or(0.85);
            let _ = prey.look_at(host, [pos[0], pos[1] + own, pos[2]]);
        }
    }
    let blind = self_blind || target_blind;
    if blind {
        data.set(flag::STARING, false);
    }
    // The gaze: it and its target eye to eye, the target not blindfolded.
    let mut gaze = false;
    if let Some(t) = target
        && !blind
        && looking_at(&*host, entity, t.entity(), VIEW_RADIUS)
        && looking_at(&*host, t.entity(), entity, VIEW_RADIUS)
        && !blindfolded(&*host, t)
    {
        gaze = data.target != 0;
        if !should_melee {
            if !data.has(flag::STARING) {
                data.set(flag::STARING, true);
            } else {
                stare(host, entity, living, mob, &mut data, &mut brain, t, pos, tame, difficulty);
            }
        }
    }
    data.set(flag::GAZE, gaze && mob.target(&*host).is_some());
    // Now and then, at ease, it shakes its wattle (`random.nextInt(300) == 0`).
    if mob.target(&*host).is_none() && brain.anim == 0 && chance(&mut brain.rng, 300) {
        start_anim(&mut data, &mut brain, anim_id::WATTLESHAKE);
    }
    // `switchAI`: its first switch, to melee, gives it the stare and melee goals.
    if should_melee && !brain.melee {
        brain.melee = true;
        brain.engaged = true;
        brain.path_recalc = 0;
    }
    if !should_melee && brain.melee {
        brain.melee = false;
        brain.view_spot = None;
    }

    let target = mob.target(&*host);
    move_it(host, entity, living, mob, &mut data, &mut brain, target, pos, baby, can_move, sitting, owner);

    // Its animation runs on (`AnimationHandler.updateAnimations`).
    if brain.anim != 0 {
        brain.anim_tick += 1;
        if brain.anim_tick >= anim_length(brain.anim) {
            brain.anim = 0;
            brain.anim_tick = 0;
            if brain.melee {
                // Off the ground again after its leap: the chase goes on at once.
                brain.path_recalc = 0;
            }
        }
    }
    // Its health, kept for the next load (a wild wolf's is cut to 8 as it loads).
    if let Some(h) = living.health(&*host)
        && h > 0.0
        && ((h - brain.saved_health).abs() >= 1.0 || (brain.ticks % 100 == 0 && h != brain.saved_health))
    {
        data.health = h;
        brain.saved_health = h;
    }
    // Its client sits by the sitting pose, not the order (`isOrderedToSit` on the client reads
    // `isInSittingPose`): `SitWhenOrderedToGoal` takes it only for a tame bird on the ground and
    // out of water, and keeps it while the order stands.
    let pose = if data.command != 1 {
        false
    } else {
        data.has(flag::SITTING)
            || (tame && entity.on_ground(&*host).unwrap_or(false) && !entity.is_in_water(&*host).unwrap_or(false))
    };
    data.set(flag::SITTING, pose);
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
    put_brain(id, brain);
}

/// `CockatriceAIAggroLook`.
fn aggro_look(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, brain: &mut Brain, target: &mut Option<LivingRef>, pos: [f64; 3]) {
    if let Some(pid) = brain.aggro {
        // `canContinueToUse`: while they look (within 0.4), it looks back and keeps them.
        let keep = host.entity(pid).is_some_and(|pe| looking_at(&*host, pe, entity, 0.4) && !untouchable(host, pe));
        if !keep {
            brain.aggro = None;
            let _ = mob.set_target(host, None);
            *target = None;
        }
        return;
    }
    if brain.ticks % 2 != 0 {
        return;
    }
    let Some(level) = entity.level(&*host) else { return };
    let mut best: Option<(f64, EntityRef)> = None;
    for p in level.online_players(&*host).unwrap_or_default() {
        let pe = p.entity();
        let Some(pp) = pe.position(&*host) else { continue };
        let d = dist2(pp, pos);
        // `TargetingConditions.forCombat().range(25)`, a sneaking player seen at eight tenths.
        let range = if pe.is_shift_key_down(&*host).unwrap_or(false) { 25.0 * 0.8 } else { 25.0 };
        if d > range * range || untouchable(host, pe) || !looking_at(&*host, pe, entity, VIEW_RADIUS) {
            continue;
        }
        if best.as_ref().is_none_or(|(b, _)| d < *b) {
            best = Some((d, pe));
        }
    }
    if let Some((_, pe)) = best
        && let Some(pl) = host.living(pe)
    {
        let _ = mob.set_target(host, Some(pl));
        *target = Some(pl);
        brain.aggro = Some(pe.id());
    }
}

/// `CockatriceAITarget`: the nearest within 64 blocks (four up or down) it can see.
fn pick_target(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    mob: MobRef,
    owner: Option<u128>,
    brain: &Brain,
    pos: [f64; 3],
) -> Option<LivingRef> {
    if brain.anim == anim_id::JUMPAT && brain.anim_tick < 7 && owner.is_some() {
        return None;
    }
    let level = entity.level(&*host)?;
    let lo = [pos[0] - 64.0, pos[1] - 4.0, pos[2] - 64.0];
    let hi = [pos[0] + 64.0, pos[1] + 4.0, pos[2] + 64.0];
    let mut best: Option<(f64, LivingRef)> = None;
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if e.id() == entity.id() {
            continue;
        }
        let kind = kind_of(&*host, e);
        let fits = if kind == "minecraft:player" {
            owner.is_none() && !untouchable(host, e)
        } else {
            owner.is_some()
                && e.classification(&*host) == Some(MobCategory::Monster)
                && !SPARED.contains(&kind.as_str())
                && kind != TYPE
        };
        if !fits {
            continue;
        }
        let Some(l) = host.living(e) else { continue };
        if l.health(&*host).is_none_or(|h| h <= 0.0) || allied(host, e, owner) {
            continue;
        }
        let Some(at) = e.position(&*host) else { continue };
        let d = dist2(at, pos);
        let range = if e.is_shift_key_down(&*host).unwrap_or(false) { 64.0 * 0.8 } else { 64.0 };
        if d > range * range || !living.has_line_of_sight(&*host, e).unwrap_or(false) {
            continue;
        }
        if best.as_ref().is_none_or(|(b, _)| d < *b) {
            best = Some((d, l));
        }
    }
    let (_, t) = best?;
    let _ = mob.set_target(host, Some(t));
    Some(t)
}

/// Its gaze on `t`, held: it withers, slows and reels (the harder the more cockatrices stare at
/// it with it, and on hard difficulty), and a player's stare tames a wild one bit by bit.
#[allow(clippy::too_many_arguments)]
fn stare(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    mob: MobRef,
    data: &mut CreatureData,
    brain: &mut Brain,
    t: LivingRef,
    pos: [f64; 3],
    tame: bool,
    difficulty: &str,
) {
    let mut strength = friends(host, entity, t, pos);
    if difficulty == "hard" {
        strength += 1;
    }
    effect(host, t, "minecraft:wither", 10, 2 + strength.min(1), true);
    effect(host, t, "minecraft:slowness", 10, strength.min(4), true);
    effect(host, t, "minecraft:nausea", 200, 0, true);
    if strength >= 2 && t.entity().tick_count(&*host).unwrap_or(1) % 40 == 0 {
        let _ = t.entity().hurt(host, "minecraft:wither", (strength - 1) as f32, None, None);
    }
    let te = t.entity();
    if !tame && kind_of(&*host, te) == "minecraft:player" {
        brain.taming_player = te.uuid(host);
        brain.taming += 1;
        if brain.taming % 100 == 0 {
            particles(host, entity, 1, 7);
            data.level = brain.taming.min(u16::MAX as i32) as u16;
        }
        if brain.taming >= 1000 {
            particles(host, entity, 0, 7);
            if let Some(uuid) = brain.taming_player.take() {
                let mut nbt = Compound::new();
                nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(uuid).to_vec()));
                merge(host, entity, living, nbt);
            }
            let _ = mob.set_target(host, None);
            data.target = 0;
            data.set(flag::STARING, false);
            brain.aggro = None;
        }
    }
}

/// `getFriendsCount`: the other cockatrices up to 32 blocks on (its box stretched towards the
/// positive corner, as `expandTowards` does) that stare at the same target, eye to eye.
fn friends(host: &mut dyn ServerHost, entity: EntityRef, t: LivingRef, pos: [f64; 3]) -> i32 {
    let Some(level) = entity.level(&*host) else { return 0 };
    let lo = [pos[0] - 0.55, pos[1], pos[2] - 0.55];
    let hi = [pos[0] + 0.55 + CHICKEN_SEARCH, pos[1] + 1.0 + CHICKEN_SEARCH, pos[2] + 0.55 + CHICKEN_SEARCH];
    let mut count = 0;
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if e.id() == entity.id() || kind_of(&*host, e) != TYPE {
            continue;
        }
        let same = host.mob(e).and_then(|m| m.target(&*host)).is_some_and(|o| o.entity().id() == t.entity().id());
        if same && looking_at(&*host, e, t.entity(), VIEW_RADIUS) && looking_at(&*host, t.entity(), e, VIEW_RADIUS) {
            count += 1;
        }
    }
    count
}

/// The goal that moves it this tick, the higher first: its stare or melee (once it has them,
/// with a target), then following its owner or fleeing a player, then food, then a wander.
#[allow(clippy::too_many_arguments)]
fn move_it(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    mob: MobRef,
    data: &mut CreatureData,
    brain: &mut Brain,
    target: Option<LivingRef>,
    pos: [f64; 3],
    baby: bool,
    can_move: bool,
    sitting: bool,
    owner: Option<u128>,
) {
    if sitting {
        brain.activity = Activity::Idle;
        return;
    }
    if !can_move {
        // Its leap's wind-up: it stands (`travel` with no input).
        let _ = mob.stop(host);
    }
    if brain.engaged
        && let Some(t) = target
    {
        if brain.melee {
            brain.activity = Activity::Melee;
            melee(host, mob, data, brain, t, pos, baby, can_move);
        } else {
            brain.activity = Activity::Stare;
            stare_goal(host, entity, mob, data, brain, t, pos);
        }
        return;
    }
    if matches!(brain.activity, Activity::Melee | Activity::Stare) {
        brain.activity = Activity::Idle;
    }
    let done = mob.is_done(&*host).unwrap_or(true);
    // The ones already going keep on while they may.
    match brain.activity {
        Activity::Follow => {
            if !follow(host, entity, mob, data, brain, pos, owner, true) {
                brain.activity = Activity::Idle;
            } else {
                return;
            }
        }
        Activity::Flee if done => brain.activity = Activity::Idle,
        Activity::Flee => return,
        Activity::Food => {
            if !food(host, entity, living, mob, data, brain, pos, true) {
                brain.activity = Activity::Idle;
            } else {
                return;
            }
        }
        Activity::Wander if done => brain.activity = Activity::Idle,
        _ => {}
    }
    // Following its owner or fleeing a player take over from food or a wander.
    if !can_move {
        return;
    }
    if data.command == 2 && follow(host, entity, mob, data, brain, pos, owner, false) {
        brain.activity = Activity::Follow;
        return;
    }
    if brain.ticks % 2 == 0 && flee(host, entity, mob, brain, pos, owner) {
        brain.activity = Activity::Flee;
        return;
    }
    if data.command == 2 {
        // Near its owner it waits for them; it never wanders off.
        if brain.activity == Activity::Wander {
            let _ = mob.stop(host);
        }
        brain.activity = Activity::Idle;
    }
    if matches!(brain.activity, Activity::Idle | Activity::Wander) && food(host, entity, living, mob, data, brain, pos, false) {
        brain.activity = Activity::Food;
        return;
    }
    if brain.activity == Activity::Idle && (data.command == 0 || data.command == 3) && wander(host, mob, data, brain, pos) {
        brain.activity = Activity::Wander;
    }
}

/// `EntityAIAttackMeleeNoCooldown` (a `MeleeAttackGoal` at one and a half times its speed): it
/// chases, re-pathing every 4 to 11 ticks (longer when far), and in reach once a second it
/// strikes, a leap or a bite at random (`doHurtTarget`, which only starts the animation).
#[allow(clippy::too_many_arguments)]
fn melee(host: &mut dyn ServerHost, mob: MobRef, data: &mut CreatureData, brain: &mut Brain, t: LivingRef, pos: [f64; 3], baby: bool, can_move: bool) {
    let te = t.entity();
    let Some(tp) = te.position(&*host) else { return };
    let d2 = dist2(tp, pos);
    brain.path_recalc -= 1;
    if brain.path_recalc <= 0 && can_move {
        brain.path_recalc = 4 + (next(&mut brain.rng) % 7) as i32;
        if d2 > 1024.0 {
            brain.path_recalc += 10;
        } else if d2 > 256.0 {
            brain.path_recalc += 5;
        }
        if !mob.move_to(host, tp, 1.5) {
            brain.path_recalc += 15;
        }
    }
    brain.attack_cooldown = (brain.attack_cooldown - 1).max(-1);
    let width = size(baby)[0] as f64;
    let target_width = te.dimensions(&*host).map(|d| d[0]).unwrap_or(0.6);
    let reach = (width * 2.0) * (width * 2.0) + target_width;
    if d2 <= reach && brain.attack_cooldown <= 0 {
        brain.attack_cooldown = 20;
        if !data.has(flag::STARING) && brain.anim != anim_id::JUMPAT && brain.anim != anim_id::BITE {
            let id = if chance(&mut brain.rng, 2) { anim_id::JUMPAT } else { anim_id::BITE };
            start_anim(data, brain, id);
        }
    }
}

/// `CockatriceAIStareAttack.tick`, every other tick: where its target isn't looking at it, it
/// heads for a spot in their view (`DragonUtils.getBlockInTargetsViewCockatrice`), and stands
/// still to stare once they look.
#[allow(clippy::too_many_arguments)]
fn stare_goal(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain, t: LivingRef, pos: [f64; 3]) {
    let te = t.entity();
    if super::is_dead_mob(te.id()) || t.health(&*host).is_none_or(|h| h <= 0.0) {
        let _ = mob.set_target(host, None);
        data.target = 0;
        let _ = mob.stop(host);
        return;
    }
    if brain.ticks % 2 != 0 {
        return;
    }
    // Its own `isEntityLookingAt`: a wide cone, nothing in between asked.
    let looks = gaze_dot(&*host, te, entity).is_some_and(|d| d > 1.0 - VIEW_RADIUS);
    // `xo != entity.getX()` compares the target's last x with the cockatrice's: always true.
    let _ = mob.stop(host);
    let spot = spot_in_view(host, entity, te, &mut brain.rng);
    if brain.view_spot.is_none_or(|s| dist2(s, spot) > 4.0) {
        brain.view_spot = Some(spot);
    }
    data.target = te.id() as i32;
    if let Some(s) = brain.view_spot
        && dist2(pos, s) > 16.0
        && !looks
    {
        let _ = mob.move_to(host, s, 1.0);
    }
}

/// `getBlockInTargetsViewCockatrice`: the ground 10 to 19 blocks ahead of where its target's head
/// points, if that is more than about five blocks off and something stands between it and the
/// cockatrice's eyes (`isTargetBlocked` answers true for a clear line); else where the target
/// stands.
fn spot_in_view(host: &mut dyn ServerHost, entity: EntityRef, te: EntityRef, rng: &mut u64) -> [f64; 3] {
    let tp = te.position(&*host).unwrap_or([0.0; 3]);
    let here = [tp[0].floor(), tp[1].floor(), tp[2].floor()];
    let Some(level) = entity.level(&*host) else { return here };
    let radius = 10.0 + (next(rng) % 10) as f64;
    let yaw = te.head_yaw(&*host).or_else(|| te.rotation(&*host).map(|r| r[0])).unwrap_or(0.0) as f64;
    let angle = yaw.to_radians();
    let x = (tp[0] + radius * (std::f64::consts::PI + angle).sin()).floor();
    let z = (tp[2] + radius * angle.cos()).floor();
    // The heightmap's top (the first free block over the ground), found by a ray down.
    let Some(hit) = level.clip(&*host, [x + 0.5, tp[1] + 24.0, z + 0.5], [x + 0.5, tp[1] - 24.0, z + 0.5], ClipBlock::Collider, ClipFluid::None)
    else {
        return here;
    };
    if hit.miss {
        return here;
    }
    let ground = [x, hit.block[1] as f64 + 1.0, z];
    let centre = [ground[0] + 0.5, ground[1] + 0.5, ground[2] + 0.5];
    let pos = entity.position(&*host).unwrap_or(tp);
    let eye = [pos[0], pos[1] + entity.eye_height(&*host).unwrap_or(0.85), pos[2]];
    let blocked = level.clip(&*host, eye, centre, ClipBlock::Collider, ClipFluid::None).is_some_and(|h| !h.miss);
    if dist2(pos, centre) > 30.0 && blocked { ground } else { here }
}

/// `CockatriceAIFollowOwner` (`FollowOwnerGoal(1.0, 7, 2)` while told to follow): it sets off
/// when its owner is 7 blocks away, walks to them, re-pathing every half second, until within
/// 2; 12 blocks off it comes to them at once. `going` says whether it is following already.
#[allow(clippy::too_many_arguments)]
fn follow(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, data: &CreatureData, brain: &mut Brain, pos: [f64; 3], owner: Option<u128>, going: bool) -> bool {
    if data.command != 2 {
        return false;
    }
    let Some(player) = owner.and_then(|o| host.player(o)) else { return false };
    let pe = player.entity();
    if pe.spectator(&*host).unwrap_or(false) || pe.level(&*host).map(|l| l.dimension_id().to_string()) != entity.level(&*host).map(|l| l.dimension_id().to_string()) {
        return false;
    }
    let Some(op) = pe.position(&*host) else { return false };
    let d2 = dist2(op, pos);
    if going {
        if mob.is_done(&*host).unwrap_or(true) || d2 <= 4.0 {
            return false;
        }
    } else if d2 < 49.0 {
        return false;
    } else {
        brain.follow_recalc = 0;
    }
    let eye = pe.eye_height(&*host).unwrap_or(1.62);
    let _ = mob.look_at(host, [op[0], op[1] + eye, op[2]]);
    brain.follow_recalc -= 1;
    if brain.follow_recalc <= 0 {
        brain.follow_recalc = 10;
        if d2 >= 144.0 {
            teleport_near(host, entity, mob, brain, op);
        } else {
            let _ = mob.move_to(host, op, 1.0);
        }
    }
    true
}

/// `teleportToOwner`: ten tries at a free, floored spot two or three blocks from its owner.
fn teleport_near(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, brain: &mut Brain, op: [f64; 3]) {
    let Some(level) = entity.level(&*host) else { return };
    let base = [op[0].floor() as i32, op[1].floor() as i32, op[2].floor() as i32];
    for _ in 0..10 {
        let dx = (next(&mut brain.rng) % 7) as i32 - 3;
        let dy = (next(&mut brain.rng) % 3) as i32 - 1;
        let dz = (next(&mut brain.rng) % 7) as i32 - 3;
        if dx.abs() < 2 && dz.abs() < 2 {
            continue;
        }
        let p = [(base[0] + dx) as f64, (base[1] + dy) as f64, (base[2] + dz) as f64];
        let free = level.has_collisions(&*host, [p[0] + 0.5 - 0.55, p[1] + 0.01, p[2] + 0.5 - 0.55, p[0] + 0.5 + 0.55, p[1] + 1.0, p[2] + 0.5 + 0.55]) == Some(false);
        let floor = level.has_collisions(&*host, [p[0] + 0.2, p[1] - 0.2, p[2] + 0.2, p[0] + 0.8, p[1] - 0.01, p[2] + 0.8]) == Some(true);
        if free && floor {
            let _ = entity.teleport_to(host, [p[0] + 0.5, p[1], p[2] + 0.5], None);
            let _ = mob.stop(host);
            return;
        }
    }
}

/// The `AvoidEntityGoal` from players and from what scares cockatrices: a player who isn't in
/// creative, its owner or its owner's, or a creature of `iceandfire:scares_cockatrices` (empty in
/// Ice and Fire, for other mods' ferrets) that isn't a chicken, within 14 blocks (three up or
/// down) and in its sight, sends it off up to 16 blocks away.
fn flee(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, brain: &mut Brain, pos: [f64; 3], owner: Option<u128>) -> bool {
    let Some(level) = entity.level(&*host) else { return false };
    let Some(living) = host.living(entity) else { return false };
    let mut best: Option<(f64, [f64; 3])> = None;
    let lo = [pos[0] - 14.0, pos[1] - 3.0, pos[2] - 14.0];
    let hi = [pos[0] + 14.0, pos[1] + 3.0, pos[2] + 14.0];
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if e.id() == entity.id() || !scares(&*host, e) || host.living(e).is_none() {
            continue;
        }
        let Some(ep) = e.position(&*host) else { continue };
        let d = dist2(ep, pos);
        if d > 14.0 * 14.0 || !living.has_line_of_sight(&*host, e).unwrap_or(false) {
            continue;
        }
        if best.as_ref().is_none_or(|(b, _)| d < *b) {
            best = Some((d, ep));
        }
    }
    for p in level.online_players(&*host).unwrap_or_default() {
        let pe = p.entity();
        let Some(pp) = pe.position(&*host) else { continue };
        if (pp[1] - pos[1]).abs() > 3.0 + 1.0 {
            continue;
        }
        let d = dist2(pp, pos);
        let range = if pe.is_shift_key_down(&*host).unwrap_or(false) { 14.0 * 0.8 } else { 14.0 };
        if d > range * range || untouchable(host, pe) || allied(host, pe, owner) || !living.has_line_of_sight(&*host, pe).unwrap_or(false) {
            continue;
        }
        if best.as_ref().is_none_or(|(b, _)| d < *b) {
            best = Some((d, pp));
        }
    }
    let Some((d, pp)) = best else { return false };
    let away = [pos[0] - pp[0], pos[2] - pp[2]];
    let len = (away[0] * away[0] + away[1] * away[1]).sqrt().max(1.0e-3);
    for _ in 0..5 {
        let turn = (unit(&mut brain.rng) * 2.0 - 1.0) * 0.9;
        let (s, c) = turn.sin_cos();
        let dir = [(away[0] * c - away[1] * s) / len, (away[0] * s + away[1] * c) / len];
        let r = 8.0 + unit(&mut brain.rng) * 8.0;
        let spot = [pos[0] + dir[0] * r, pos[1], pos[2] + dir[1] * r];
        if dist2(spot, pp) > d && mob.move_to(host, spot, 1.0) {
            return true;
        }
    }
    false
}

/// `ServerEvents.doesScareCockatrice`: a creature of `iceandfire:scares_cockatrices`, never a
/// chicken (`isChicken`, for the flight; the five-fold harm asks only the tag).
pub fn scares(host: &dyn ServerHost, e: EntityRef) -> bool {
    let kind = kind_of(host, e);
    host.entity_type_in_tag(&kind, "iceandfire:scares_cockatrices") && !host.entity_type_in_tag(&kind, "iceandfire:chickens")
}

/// The creatures of `iceandfire:scares_cockatrices` the cockatrices have seen about them, by
/// entity id: the damage hook has no world to ask a type of.
static SCARERS: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// Whether `id` is a creature that scares cockatrices (`hurt`: it hurts them five times as much).
pub fn is_scarer(id: u32) -> bool {
    SCARERS.lock().unwrap_or_else(|p| p.into_inner()).contains(&id)
}

/// Notes the creatures of `iceandfire:scares_cockatrices` within 16 blocks of a cockatrice.
fn note_scarers(host: &dyn ServerHost, level: mod_api::LevelRef, pos: [f64; 3]) {
    let lo = [pos[0] - 16.0, pos[1] - 16.0, pos[2] - 16.0];
    let hi = [pos[0] + 16.0, pos[1] + 16.0, pos[2] + 16.0];
    for e in level.entities_in(host, lo, hi).unwrap_or_default() {
        if host.entity_type_in_tag(&kind_of(host, e), "iceandfire:scares_cockatrices") {
            SCARERS.lock().unwrap_or_else(|p| p.into_inner()).insert(e.id());
        }
    }
}

/// `CockatriceAITargetItems`: hurt, one tick in twenty it walks to the nearest seed or rotten
/// flesh within its follow range (four up or down), and eats it within a block: it heals 8.
#[allow(clippy::too_many_arguments)]
fn food(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain, pos: [f64; 3], going: bool) -> bool {
    if going {
        let Some(item) = brain.food.and_then(|id| host.entity(id)) else {
            brain.food = None;
            return false;
        };
        let Some(ie) = host.item_entity(item) else {
            brain.food = None;
            return false;
        };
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
            let _ = living.heal(host, 8.0);
            start_anim(data, brain, anim_id::EAT);
            brain.food = None;
            return false;
        }
        return !mob.is_done(&*host).unwrap_or(true);
    }
    let max = living.max_health(&*host).unwrap_or(MAX_HEALTH);
    if !chance(&mut brain.rng, 20) || living.health(&*host).unwrap_or(max) >= max {
        return false;
    }
    let Some(level) = entity.level(&*host) else { return false };
    let lo = [pos[0] - 64.0, pos[1] - 4.0, pos[2] - 64.0];
    let hi = [pos[0] + 64.0, pos[1] + 4.0, pos[2] + 64.0];
    let mut best: Option<(f64, EntityRef)> = None;
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        let Some(ie) = host.item_entity(e) else { continue };
        let heals = ie.stack(&*host).is_some_and(|s| HEAL_ITEMS.contains(&s.item().id(&*host).as_str()));
        let Some(at) = e.position(&*host) else { continue };
        let d = dist2(at, pos);
        if heals && best.as_ref().is_none_or(|(b, _)| d < *b) {
            best = Some((d, e));
        }
    }
    let Some((_, e)) = best else { return false };
    let Some(at) = e.position(&*host) else { return false };
    brain.food = Some(e.id());
    mob.move_to(host, at, 1.0)
}

/// `CockatriceAIWander`: wandering or patrolling, one tick in forty it walks up to 10 blocks off
/// (7 up or down), within 30 of its home while it patrols.
fn wander(host: &mut dyn ServerHost, mob: MobRef, data: &CreatureData, brain: &mut Brain, pos: [f64; 3]) -> bool {
    if !chance(&mut brain.rng, 40) {
        return false;
    }
    let home = brain.restricted.map(|h| [h[0] as f64 + 0.5, h[1] as f64, h[2] as f64 + 0.5]);
    // `GoalUtils.mobRestricted`: far beyond its home it wanders as if it had none.
    let restricted = home.is_some_and(|h| dist2(h, pos).sqrt() < 30.0 + 10.0 + 1.0) && data.command == 3;
    for _ in 0..10 {
        let dx = (next(&mut brain.rng) % 21) as f64 - 10.0;
        let dy = (next(&mut brain.rng) % 15) as f64 - 7.0;
        let dz = (next(&mut brain.rng) % 21) as f64 - 10.0;
        let spot = [pos[0].floor() + dx + 0.5, pos[1].floor() + dy, pos[2].floor() + dz + 0.5];
        if restricted && home.is_some_and(|h| dist2(h, spot) > 30.0 * 30.0) {
            continue;
        }
        if mob.move_to(host, spot, 1.0) {
            return true;
        }
    }
    false
}

/// The owner clicks their cockatrice (`mobInteract`): seeds or rotten flesh heal it 8; an empty
/// hand tells it to wander, sit, follow or patrol in turn, or with sneak sets or clears its home.
/// A lead, a name tag or a poisonous potato are the game's; anything else does nothing.
pub fn interact(host: &mut dyn ServerHost, id: u32, stack_in_hand: Option<&ItemStack>, hand: Hand) -> Option<InteractionResult> {
    let entity = host.entity(id)?;
    let living = host.living(entity)?;
    let mob = host.mob(entity)?;
    let player = host.players().acting_player()?;
    let item = stack_in_hand.map(|s| s.item().id(&*host)).unwrap_or_default();
    if matches!(item.as_str(), "minecraft:lead" | "minecraft:name_tag" | "minecraft:poisonous_potato") {
        return None;
    }
    if living.owner(&*host) != Some(player.uuid()) {
        return Some(InteractionResult::Fail);
    }
    let mut data = CREATURE.get(host, Holder::Entity(id)).ok()?;
    let pe = player.entity();
    if HEAL_ITEMS.contains(&item.as_str()) {
        let max = living.max_health(&*host).unwrap_or(MAX_HEALTH);
        if living.health(&*host).unwrap_or(max) < max {
            let _ = living.heal(host, 8.0);
            sound(host, entity, "minecraft:entity.generic.eat", 1.0, 1.0);
            if let (Some(s), Some(l)) = (stack_in_hand, host.living(pe)) {
                let _ = l.set_hand_item(host, hand, s.clone().shrink(1));
            }
        }
        return Some(InteractionResult::Success);
    }
    if !item.is_empty() {
        return Some(InteractionResult::Fail);
    }
    let mut brain = take_brain(id);
    if pe.is_shift_key_down(&*host).unwrap_or(false) {
        let line = if data.has(flag::HOME) {
            data.set(flag::HOME, false);
            Text::translate("cockatrice.command.remove_home", vec![])
        } else {
            let pos = entity.block_position(&*host).unwrap_or([0; 3]);
            data.home = pos;
            data.set(flag::HOME, true);
            let dimension = entity.level(&*host).map(|l| l.dimension_id().to_string()).unwrap_or_default();
            let mut args: Vec<Text> = pos.iter().map(|v| Text::literal(v.to_string())).collect();
            args.push(Text::literal(dimension));
            Text::translate("cockatrice.command.new_home", args)
        };
        let _ = player.action_bar(host, line);
    } else {
        data.command = (data.command + 1) % 4;
        let mut nbt = Compound::new();
        nbt.insert("Sitting".into(), Tag::Byte((data.command == 1) as i8));
        merge(host, entity, living, nbt);
        if data.command == 1 {
            let _ = mob.set_target(host, None);
        }
        let _ = player.action_bar(host, Text::translate(format!("cockatrice.command.{}", data.command), vec![]));
        sound(host, entity, "minecraft:entity.zombie.infect", 1.0, 1.0);
        brain.activity = Activity::Idle;
    }
    restrict(host, mob, &data, &mut brain);
    put_brain(id, brain);
    let _ = CREATURE.set(host, Holder::Entity(id), data);
    Some(InteractionResult::Success)
}

/// A cockatrice died.
pub fn on_death(id: u32) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

// ---- chickens ---------------------------------------------------------------------------------

/// A chicken `chicken` was attacked or targeted by `attacker`.
pub fn alarm(chicken: u32, attacker: u32) {
    if chicken != attacker && attacker != 0 {
        ALARMS.lock().unwrap_or_else(|p| p.into_inner()).push((chicken, attacker));
    }
}

/// `ServerEvents.signalChickenAlarm`, each server tick for the chickens told: every cockatrice
/// within 32 blocks (10 up or down) turns on whoever went for the chicken, unless that is a
/// cockatrice, shares its owner, is its owner, or is a player in creative.
pub fn sound_alarms(host: &mut dyn ServerHost) {
    let alarms = std::mem::take(&mut *ALARMS.lock().unwrap_or_else(|p| p.into_inner()));
    for (chicken, attacker) in alarms {
        let (Some(ce), Some(ae)) = (host.entity(chicken), host.entity(attacker)) else { continue };
        let Some(al) = host.living(ae) else { continue };
        if kind_of(&*host, ae) == TYPE {
            continue;
        }
        let (Some(level), Some(cp)) = (ce.level(&*host), ce.position(&*host)) else { continue };
        let lo = [cp[0] - CHICKEN_SEARCH, cp[1] - 10.0, cp[2] - CHICKEN_SEARCH];
        let hi = [cp[0] + 1.0 + CHICKEN_SEARCH, cp[1] + 1.0 + 10.0, cp[2] + 1.0 + CHICKEN_SEARCH];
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

/// When a chicken next lays (`ChickenData.timeUntilNextEgg`), as a game time: kept with the
/// chicken, not synced.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChickenData {
    pub next: i64,
}

fn new_chicken() -> ChickenData {
    ChickenData::default()
}

fn encode_chicken(d: &ChickenData) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    c.insert("next".into(), Tag::Long(d.next));
    Ok(c)
}

fn decode_chicken(c: &Compound) -> Result<ChickenData, AttachmentError> {
    Ok(ChickenData {
        next: match c.get(&"next".into()) {
            Some(Tag::Long(v)) => *v,
            Some(Tag::Int(v)) => *v as i64,
            _ => 0,
        },
    })
}

pub static CHICKEN: AttachmentType<ChickenData> = AttachmentType {
    namespace: "iceandfire",
    name: "chicken",
    default: new_chicken,
    codec: Some(AttachmentCodec { encode: encode_chicken, decode: decode_chicken }),
    copy_on_death: false,
    sync: false,
};

/// `ChickenData.tickChicken`: a grown chicken tries every 6000 to 11999 ticks, and one try in 31
/// it clucks in pain and lays a rotten egg.
pub fn chicken_tick(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let Some(living) = host.living(entity) else { return };
    if living.baby(&*host).unwrap_or(true) {
        return;
    }
    let Some(level) = entity.level(&*host) else { return };
    let Some(now) = level.game_time(&*host) else { return };
    let Ok(mut d) = CHICKEN.get(host, Holder::Entity(id)) else { return };
    if d.next != 0 && now < d.next {
        return;
    }
    let mut rng = ((id as u64) << 32 ^ now as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    if d.next != 0 && entity.tick_count(&*host).unwrap_or(0) > 30 && chance(&mut rng, 31) {
        let pitch = |r: &mut u64| ((unit(r) - unit(r)) * 0.2 + 1.0) as f32;
        let (p1, p2) = (pitch(&mut rng), pitch(&mut rng));
        if let Some(at) = entity.position(&*host) {
            let _ = level.play_sound(host, "minecraft:entity.chicken.hurt", at, SoundSource::Neutral, 2.0, p1);
            let _ = level.play_sound(host, "minecraft:entity.chicken.egg", at, SoundSource::Neutral, 1.0, p2);
            if let Some(egg) = stack(&*host, ROTTEN_EGG, 1) {
                let _ = level.spawn_item(host, at[0], at[1] + 1.0, at[2], egg, 10);
            }
        }
    }
    d.next = now + 6000 + (next(&mut rng) % 6000) as i64;
    let _ = CHICKEN.set(host, Holder::Entity(id), d);
}

// ---- the rotten egg and the blindfold ---------------------------------------------------------

/// `ItemRottenEgg.use`: thrown as an egg is (`EntityCockatriceEgg`).
pub struct RottenEggPart;

#[mod_api::horizon_part]
impl ItemPart for RottenEggPart {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
        super::hippogryph::throw_egg(host, event.stack, event.hand, event.player, super::hippogryph::Egg::Rotten);
        Some(InteractionResult::Success)
    }
}

/// `EntityCockatriceEgg.onHit`: one egg in four hatches, a chick (four, one time in 32), each a
/// hen or a rooster, the thrower's own.
pub fn hatch_rotten(host: &mut dyn ServerHost, projectile: u32, owner: u128, dimension: &str, at: [f64; 3]) {
    let mut rng = ((projectile as u64) << 20 ^ (at[0] * 64.0) as i64 as u64 ^ (at[2] * 64.0) as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    if !chance(&mut rng, 4) {
        return;
    }
    let count = if chance(&mut rng, 32) { 4 } else { 1 };
    for _ in 0..count {
        let mut nbt = Compound::new();
        nbt.insert("Age".into(), Tag::Int(-24000));
        nbt.insert("Tags".into(), Tag::List(vec![Tag::String(format!("iaf_variant_{}", next(&mut rng) & 1).as_str().into())]));
        if owner != 0 {
            nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(owner).to_vec()));
        }
        let _ = host.summon(dimension, TYPE, at, nbt);
    }
}

/// `ItemBlindfold.onArmorTick`: worn, it blinds (Blindness for 50 ticks, no particles).
pub struct BlindfoldPart;

#[mod_api::horizon_part]
impl ItemPart for BlindfoldPart {
    fn inventory_tick(&self, host: &mut dyn ServerHost, event: &mut InventoryTickEvent<'_>) {
        if event.slot != 103 {
            return;
        }
        let Some(player) = host.players().acting_player() else { return };
        if let Some(living) = host.living(player.entity()) {
            effect(host, living, "minecraft:blindness", 50, 0, false);
        }
    }
}

// ---- drawing ----------------------------------------------------------------------------------

/// What the client keeps of each cockatrice it draws: its eased sit and stare, its animation, its
/// gaze's build-up (`clientSideAttackTime`), and where its beam runs.
#[derive(Default)]
struct Look {
    sit: f32,
    stare: f32,
    at: f32,
    anim: u8,
    anim_start: f32,
    red: bool,
    speak_start: Option<f32>,
    gaze: f32,
    target: i32,
    /// Its position and its target's middle, last tick and this.
    beam: Option<[[f64; 3]; 4]>,
}

static LOOKS: LazyLock<Mutex<HashMap<u32, Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Each client tick: forget the cockatrices the client no longer sees; build up each gaze and
/// read where its beam runs.
pub fn client_tick(host: &mut dyn ClientHost) {
    let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
    looks.retain(|id, _| super::seen(*id).is_some());
    for (id, look) in looks.iter_mut() {
        let data = super::seen(*id).unwrap_or_default();
        if data.target != look.target {
            look.target = data.target;
            look.gaze = 0.0;
            look.beam = None;
        }
        if !data.has(flag::GAZE) || data.target == 0 {
            look.beam = None;
            continue;
        }
        if data.has(flag::STARING) {
            look.gaze = (look.gaze + 1.0).min(80.0);
        }
        let from = host.entity(*id).and_then(|e| e.position(host));
        let to = host.entity(data.target as u32).and_then(|e| {
            let p = e.position(host)?;
            let h = e.dimensions(host).map(|d| d[1]).unwrap_or(1.8);
            Some([p[0], p[1] + h * 0.5, p[2]])
        });
        look.beam = match (from, to) {
            (Some(f), Some(t)) => {
                let (pf, pt) = look.beam.map(|b| (b[1], b[3])).unwrap_or((f, t));
                Some([pf, f, pt, t])
            }
            _ => None,
        };
    }
}

/// `RenderCockatrice`: a grown one's model or a chick's (drawn at half size), as a hen's or a
/// rooster's skin, and its gaze's beam (`CockatriceBeamRender`).
pub struct CockatriceRenderer {
    adult: Mutex<ModelPart>,
    chick: Mutex<ModelPart>,
}

impl CockatriceRenderer {
    pub fn new() -> Self {
        CockatriceRenderer {
            adult: Mutex::new(tabula::build(&adult::PARTS, &adult::POSE, adult::TEX[0], adult::TEX[1])),
            chick: Mutex::new(tabula::build(&chick::PARTS, &chick::POSE, chick::TEX[0], chick::TEX[1])),
        }
    }
}

/// `ModelCockatrice.setupAnim`.
#[allow(clippy::too_many_arguments)]
fn pose_adult(walk: f32, amount: f32, age: f32, yaw: f32, pitch: f32, sit: f32, stare: f32, anim: Option<(u8, f32)>) -> Vec<tabula::Pose> {
    use adult::*;
    let mut a = Anim::new(&POSE);
    if let Some((id, t)) = anim {
        match id {
            anim_id::EAT => a.keyframes(&adult_anim::EAT, t),
            anim_id::JUMPAT => a.keyframes(&adult_anim::JUMPAT, t),
            anim_id::WATTLESHAKE => a.keyframes(&adult_anim::WATTLESHAKE, t),
            anim_id::BITE => a.keyframes(&adult_anim::BITE, t),
            anim_id::SPEAK => a.keyframes(&adult_anim::SPEAK, t),
            _ => {}
        }
    }
    let (sw, si, dw, di) = (0.6, 0.05, 0.5, 0.5);
    let neck = [NECK, NECK2, HEAD];
    let tail = [TAIL1, TAIL2, TAIL3, TAIL4];
    a.chain_wave(&neck, si, di * 0.1, 4.0, age, 1.0);
    a.chain_swing(&tail, si, di * 0.5, 0.0, age, 1.0);
    a.walk(LOWERBODY, si, di * 0.1, false, 0.0, 0.1, age, 1.0);
    a.walk(UPPERBODY, si, di * 0.05, true, 1.0, 0.0, age, 1.0);
    a.walk(LEFTUPPERARM, si, di * 0.2, false, 1.0, 0.1, age, 1.0);
    a.walk(RIGHTUPPERARM, si, di * 0.2, false, 1.0, 0.1, age, 1.0);
    a.walk(LEFTLOWERARM, si, di * 0.2, false, 1.0, 0.1, age, 1.0);
    a.walk(RIGHTLOWERARM, si, di * 0.2, false, 1.0, 0.1, age, 1.0);
    a.flap(LEFTUPPERARM, si, di * 0.2, true, 2.0, -0.3, age, 1.0);
    a.flap(RIGHTUPPERARM, si, di * 0.2, false, 2.0, -0.3, age, 1.0);
    a.face_target(yaw, pitch, 2.0, &[HEAD]);
    a.face_target(yaw, pitch, 2.0, &[NECK]);
    a.chain_wave(&neck, sw, dw * 0.5, 4.0, walk, amount);
    a.walk(LOWERBODY, sw, dw * 0.1, false, 0.0, 0.0, walk, amount);
    a.walk(UPPERBODY, sw, dw * 0.05, true, 1.0, 0.0, walk, amount);
    a.walk(LEFTTHIGH, sw, dw, true, 1.0, 0.1, walk, amount);
    a.walk(RIGHTTHIGH, sw, dw, false, 1.0, 0.1, walk, amount);
    a.walk(LEFTLEG, sw, dw, true, 1.0, 0.1, walk, amount);
    a.walk(RIGHTLEG, sw, dw, false, 1.0, 0.1, walk, amount);
    a.walk(LEFTFOOT, sw, dw * -1.75, true, 1.0, -0.1, walk, amount);
    a.walk(RIGHTFOOT, sw, dw * -1.75, false, 1.0, -0.1, walk, amount);
    a.progress_rotation(NECK, stare, 10f32.to_radians(), 0.0, 0.0);
    a.progress_rotation(NECK2, stare, (-18f32).to_radians(), 0.0, 0.0);
    a.progress_rotation(HEAD, stare, 18f32.to_radians(), 0.0, 0.0);
    a.progress_rotation(RIGHTTHIGH, sit, (-15f32).to_radians(), 0.0, 0.0);
    a.progress_rotation(LEFTTHIGH, sit, (-15f32).to_radians(), 0.0, 0.0);
    a.progress_rotation(RIGHTLEG, sit, 13f32.to_radians(), 0.0, 0.0);
    a.progress_rotation(LEFTLEG, sit, 13f32.to_radians(), 0.0, 0.0);
    a.progress_rotation(RIGHTFOOT, sit, 0.0, 0.0, 0.0);
    a.progress_rotation(LEFTFOOT, sit, 0.0, 0.0, 0.0);
    a.progress_position(RIGHTTHIGH, sit, -3.0, 19.0, 3.0);
    a.progress_position(LEFTTHIGH, sit, 3.0, 19.0, 3.0);
    a.progress_position(LOWERBODY, sit, 0.0, 12.9, -2.5);
    a.pose
}

/// `ModelCockatriceChick.setupAnim`: the grown one's, without the lower arms, its tail of three.
#[allow(clippy::too_many_arguments)]
fn pose_chick(walk: f32, amount: f32, age: f32, yaw: f32, pitch: f32, sit: f32, stare: f32, anim: Option<(u8, f32)>) -> Vec<tabula::Pose> {
    use chick::*;
    let mut a = Anim::new(&POSE);
    if let Some((id, t)) = anim {
        match id {
            anim_id::EAT => a.keyframes(&chick_anim::EAT, t),
            anim_id::JUMPAT => a.keyframes(&chick_anim::JUMPAT, t),
            anim_id::WATTLESHAKE => a.keyframes(&chick_anim::WATTLESHAKE, t),
            anim_id::BITE => a.keyframes(&chick_anim::BITE, t),
            anim_id::SPEAK => a.keyframes(&chick_anim::SPEAK, t),
            _ => {}
        }
    }
    let (sw, si, dw, di) = (0.6, 0.05, 0.5, 0.5);
    let neck = [NECK, NECK2, HEAD];
    let tail = [TAIL1, TAIL2, TAIL3];
    a.chain_wave(&neck, si, di * 0.1, 4.0, age, 1.0);
    a.chain_swing(&tail, si, di * 0.5, 0.0, age, 1.0);
    a.walk(LOWERBODY, si, di * 0.1, false, 0.0, 0.1, age, 1.0);
    a.walk(UPPERBODY, si, di * 0.05, true, 1.0, 0.0, age, 1.0);
    a.walk(LEFTUPPERARM, si, di * 0.2, false, 1.0, 0.1, age, 1.0);
    a.walk(RIGHTUPPERARM, si, di * 0.2, false, 1.0, 0.1, age, 1.0);
    a.flap(LEFTUPPERARM, si, di * 0.2, true, 2.0, -0.3, age, 1.0);
    a.flap(RIGHTUPPERARM, si, di * 0.2, false, 2.0, -0.3, age, 1.0);
    a.face_target(yaw, pitch, 2.0, &[HEAD]);
    a.face_target(yaw, pitch, 2.0, &[NECK]);
    a.chain_wave(&neck, sw, dw * 0.5, 4.0, walk, amount);
    a.walk(LOWERBODY, sw, dw * 0.1, false, 0.0, 0.0, walk, amount);
    a.walk(UPPERBODY, sw, dw * 0.05, true, 1.0, 0.0, walk, amount);
    a.walk(LEFTTHIGH, sw, dw, true, 1.0, 0.1, walk, amount);
    a.walk(RIGHTTHIGH, sw, dw, false, 1.0, 0.1, walk, amount);
    a.walk(LEFTLEG, sw, dw, true, 1.0, 0.1, walk, amount);
    a.walk(RIGHTLEG, sw, dw, false, 1.0, 0.1, walk, amount);
    a.walk(LEFTFOOT, sw, dw * -1.75, true, 1.0, -0.1, walk, amount);
    a.walk(RIGHTFOOT, sw, dw * -1.75, false, 1.0, -0.1, walk, amount);
    a.progress_rotation(NECK, stare, 10f32.to_radians(), 0.0, 0.0);
    a.progress_rotation(NECK2, stare, (-18f32).to_radians(), 0.0, 0.0);
    a.progress_rotation(HEAD, stare, 18f32.to_radians(), 0.0, 0.0);
    a.progress_rotation(RIGHTTHIGH, sit, (-15f32).to_radians(), 0.0, 0.0);
    a.progress_rotation(LEFTTHIGH, sit, (-15f32).to_radians(), 0.0, 0.0);
    a.progress_rotation(RIGHTLEG, sit, 13f32.to_radians(), 0.0, 0.0);
    a.progress_rotation(LEFTLEG, sit, 13f32.to_radians(), 0.0, 0.0);
    a.progress_rotation(RIGHTFOOT, sit, 0.0, 0.0, 0.0);
    a.progress_rotation(LEFTFOOT, sit, 0.0, 0.0, 0.0);
    a.progress_position(RIGHTTHIGH, sit, -3.0, 19.0, 3.0);
    a.progress_position(LEFTTHIGH, sit, 3.0, 19.0, 3.0);
    a.progress_position(LOWERBODY, sit, 0.0, 12.9, -2.5);
    a.pose
}

/// `CockatriceBeamRender`: two crossed strips of the beam texture, scrolling and turning, from its
/// eyes to its target's middle, with a cap at the far end, full bright, its colour going from
/// violet to gold as the gaze builds (`getAttackAnimationScale`). An atlas sprite doesn't repeat,
/// so each strip is cut where the texture would wrap (every 0.4 block).
fn draw_beam(draw: &mut dyn BlockEntityDrawContext, eye: f32, to: [f64; 3], time: f32, odd_tick: bool, scale: f32) {
    let v = [to[0], to[1] - eye as f64, to[2]];
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len < 1.0e-3 {
        return;
    }
    let d = [(v[0] / len) as f32, (v[1] / len) as f32, (v[2] / len) as f32];
    let f4 = len as f32 + 1.0;
    let f5 = d[1].clamp(-1.0, 1.0).acos();
    let f6 = d[2].atan2(d[0]);
    // The beam's own x and z axes (`YP.rotation(PI/2 - f6)` then `XP.rotation(f5)`); its y is `d`.
    let e1 = [f6.sin(), 0.0, -f6.cos()];
    let e3 = [f5.cos() * f6.cos(), -f5.sin(), f5.cos() * f6.sin()];
    let at = |lx: f32, ly: f32, lz: f32| -> [f32; 3] {
        [
            lx * e1[0] + ly * d[0] + lz * e3[0],
            eye + lx * e1[1] + ly * d[1] + lz * e3[1],
            lx * e1[2] + ly * d[2] + lz * e3[2],
        ]
    };
    let f7 = time * 0.05 * -1.5;
    let f8 = scale * scale;
    let (j, k, l) = (64 + (f8 * 191.0) as u32, 32 + (f8 * 191.0) as u32, 128 - (f8 * 64.0) as u32);
    let tint = (j.min(255) << 16) | (k.min(255) << 8) | l.min(255);
    let f2 = (time * 0.5).rem_euclid(1.0);
    let f29 = -1.0 + f2;
    let light = draw.light();
    draw.set_light(0x00F0_00F0);
    let sprite = "iceandfire:entity/cockatrice/beam";
    let both = |draw: &mut dyn BlockEntityDrawContext, c: [[f32; 3]; 4], uv: [f32; 4]| {
        let _ = draw.quad(sprite, c, uv, tint);
        let _ = draw.quad(sprite, [c[3], c[2], c[1], c[0]], [uv[2], uv[1], uv[0], uv[3]], tint);
    };
    for (a1, a2) in [(std::f32::consts::PI, 0.0), (std::f32::consts::FRAC_PI_2, std::f32::consts::PI * 1.5)] {
        let (x1, z1) = ((f7 + a1).cos() * 0.2, (f7 + a1).sin() * 0.2);
        let (x2, z2) = ((f7 + a2).cos() * 0.2, (f7 + a2).sin() * 0.2);
        // V runs 2.5 a block from f29: a piece for each whole turn of the texture.
        let mut ya = 0.0f32;
        while ya < f4 - 1.0e-4 {
            let va = f29 + 2.5 * ya;
            let turn = va.floor();
            let yb = ((turn + 1.0 - f29) / 2.5).min(f4);
            let vb = f29 + 2.5 * yb;
            let (ta, tb) = ((va - turn) * 16.0, ((vb - turn) * 16.0).min(16.0));
            both(draw, [at(x1, yb, z1), at(x1, ya, z1), at(x2, ya, z2), at(x2, yb, z2)], [0.4999 * 16.0, tb, 0.0, ta]);
            if yb <= ya {
                break;
            }
            ya = yb;
        }
    }
    // The cap, its half of the texture flickering between two frames.
    let r = 0.282;
    let corner = |a: f32| ((f7 + a).cos() * r, (f7 + a).sin() * r);
    let pi = std::f32::consts::PI;
    let (c11, c13, c15, c17) = (corner(pi * 0.75), corner(pi * 0.25), corner(pi * 1.25), corner(pi * 1.75));
    let f31 = if odd_tick { 0.0 } else { 0.5 };
    both(
        draw,
        [at(c11.0, f4, c11.1), at(c15.0, f4, c15.1), at(c17.0, f4, c17.1), at(c13.0, f4, c13.1)],
        [0.5 * 16.0, (f31 + 0.5) * 16.0, 16.0, f31 * 16.0],
    );
    draw.set_light(light);
}

impl EntityRenderer for CockatriceRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let data = super::seen(entity.id).unwrap_or_default();
        let Some(living) = entity.living else { return Ok(()) };
        let baby = living.is_baby;
        let sitting = data.has(flag::SITTING);
        let staring = data.has(flag::STARING);
        let (sit, stare, anim, gaze, beam) = {
            let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
            // First seen: the animation it has now is no new one (it played while nobody watched).
            let look = looks.entry(entity.id).or_insert_with(|| Look { anim: data.anim, ..Default::default() });
            let dt = (entity.age - look.at).clamp(0.0, 5.0);
            look.at = entity.age;
            let ease = |v: f32, on: bool| if on { (v + 0.5 * dt).min(20.0) } else { (v - 0.5 * dt).max(0.0) };
            look.sit = ease(look.sit, sitting);
            look.stare = ease(look.stare, staring);
            if data.anim != look.anim {
                look.anim = data.anim;
                look.anim_start = entity.age;
            }
            // Hurt, it cries out (`playHurtSound` sets `ANIMATION_SPEAK`).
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
            (look.sit, look.stare, anim, look.gaze, look.beam)
        };
        let skin = format!("iceandfire:entity/cockatrice/cockatrice_{}{}", data.variant.min(1), if baby { "_chick" } else { "" });
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        let (walk, amount) = (living.walk_animation_pos, living.walk_animation_speed);
        let drawn = {
            draw.push();
            draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
            if living.death_time > 0.0 {
                let f = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
                draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
            }
            draw.scale([-1.0, -1.0, 1.0]);
            if baby {
                draw.scale([0.5, 0.5, 0.5]);
            }
            draw.translate([0.0, -1.501, 0.0]);
            let drawn = if baby {
                let pose = pose_chick(walk, amount, entity.age, living.y_rot, living.x_rot, sit, stare, anim);
                let mut model = self.chick.lock().map_err(|_| "cockatrice model lock poisoned".to_string())?;
                tabula::apply(&mut model, &pose);
                draw.model_part(&model, &skin, tint)
            } else {
                let pose = pose_adult(walk, amount, entity.age, living.y_rot, living.x_rot, sit, stare, anim);
                let mut model = self.adult.lock().map_err(|_| "cockatrice model lock poisoned".to_string())?;
                tabula::apply(&mut model, &pose);
                draw.model_part(&model, &skin, tint)
            };
            draw.pop();
            drawn
        };
        // The beam, between where the two are this frame.
        if let Some([pf, f, pt, t]) = beam {
            let p = entity.partial as f64;
            let lerp = |a: [f64; 3], b: [f64; 3]| [a[0] + (b[0] - a[0]) * p, a[1] + (b[1] - a[1]) * p, a[2] + (b[2] - a[2]) * p];
            let (from, to) = (lerp(pf, f), lerp(pt, t));
            let rel = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
            let eye = size(baby)[2];
            let time = entity.age;
            let odd = (entity.age.floor() as i64) % 2 != 0;
            draw_beam(draw, eye, rel, time, odd, ((gaze + entity.partial) / 80.0).min(1.0));
        }
        if !drawn {
            return Err(format!("cockatrice texture {skin} is missing"));
        }
        Ok(())
    }
}
