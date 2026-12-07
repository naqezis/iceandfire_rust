//! Cyclopes (`EntityCyclops`, `EntityCyclopsEye`, `CyclopsAIAttackMelee`,
//! `EntitySheepAIFollowCyclops`, `ModelCyclops`, `RenderCyclops`): one-eyed giants of the beach
//! caves and the plains, who keep sheep. In reach, a cyclops stomps, kicks, or lifts its prey to
//! its mouth and bites it; an arrow in its eye blinds it, and then it only fights what is
//! close. It tears through leaves and logs, and sheep gather round it.
//!
//! It copies the zombie, so it counts as a monster; its goals are Ice and Fire's, it is never a
//! baby, picks nothing up, and wears a stone button so the zombie's sun never sets it alight.
//! Its eye is no part of its own (the game has no parts for a mod): the top 0.6 of its box, where
//! the eye's box sat on its head, takes the arrows that blind it. Its grasp holds the prey by
//! moving it, as no rider can be seated where the eye's owner wants it.
use super::{flag, set_goals, stack, CreatureData, CREATURE};
use crate::anim::Anim;
use crate::models::{cyclops as model, cyclops_anim};
use crate::tabula;
use mod_api::{
    BlockEntityDrawContext, Compound, EntityRef, EntityRenderState, EntityRenderer, EquipmentSlot, GoalSpec, Holder,
    LivingRef, MobCategory, MobRef, ModelPart, ServerHost, SoundSource, Tag,
};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

pub const TYPE: &str = "iceandfire:cyclops";
const SHEEP: &str = "iceandfire:sheep";
const UNLIFTABLE: &str = "iceandfire:cyclops_unliftables";
/// Its box (`sized(1.95F, 7.4F)`) with the eye's on top (`EntityCyclopsEye`, 0.6 high at
/// y + 7.4); its eyes at 0.85 of its own height.
pub const SIZE: [f32; 3] = [1.95, 8.0, 7.4 * 0.85];
/// Where the eye's box begins.
const EYE_Y: f64 = 7.4;
/// The client aims at the zombie's box (0.6 x 1.95) times this, as tall as its box.
pub const PICK_SCALE: f64 = 8.0 / 1.95;
/// `cyclopsAttackStrength`, `cyclopsBiteStrength`, `cyclopsGriefing`, `cyclopesSheepSearchLength`.
const BITE: f32 = 40.0;
const GRIEFING: bool = true;
pub const SHEEP_SEARCH: f64 = 17.0;

pub mod anim_id {
    pub const STOMP: u8 = 1;
    pub const EAT: u8 = 2;
    pub const KICK: u8 = 3;
    pub const ROAR: u8 = 4;
}

fn anim_length(id: u8) -> u32 {
    match id {
        anim_id::STOMP => 27,
        anim_id::EAT => 40,
        anim_id::KICK => 20,
        anim_id::ROAR => 30,
        _ => 0,
    }
}

/// Its own fields (`EntityCyclops`, its melee and target goals).
struct Brain {
    rng: u64,
    anim: u8,
    anim_tick: u32,
    /// What it holds in its grasp (`ANIMATION_EATPLAYER`'s rider).
    held: Option<u32>,
    /// The target its own target goal took, whether it must stay in sight, and for how long it
    /// has been out of sight.
    taken: Option<u32>,
    unseen: i32,
    ticks: u64,
}

impl Brain {
    fn new(id: u32) -> Self {
        Brain { rng: mix(id as u64 ^ 0xC1C1_0000) | 1, anim: 0, anim_tick: 0, held: None, taken: None, unseen: 0, ticks: 0 }
    }
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// The blinded cyclopes (stone-proof while blind), by entity id.
static BLIND: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
/// Arrows that struck an eye this tick: cyclops, arrow.
static EYE_SHOTS: LazyLock<Mutex<Vec<(u32, u32)>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// Eyes struck since their cyclops last ticked.
static BLINDING: LazyLock<Mutex<Vec<u32>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// Set while a cyclops hurts with its own animation, so that the template's strike, which it
/// never makes, can be told from it.
static OWN_HIT: AtomicBool = AtomicBool::new(false);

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

/// Whether cyclops `id` is blind (`isBlinded`): then it can't be turned to stone.
pub fn is_blind(id: u32) -> bool {
    BLIND.lock().unwrap_or_else(|p| p.into_inner()).contains(&id)
}

/// A cyclops joined its level: never a baby, picking nothing up, the stone button on its head,
/// kept for good; its kind the first time (`finalizeSpawn`'s `nextInt(4)`, or the cave's 0
/// given by a tag); Ice and Fire's goals.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    let mut brain = Brain::new(id);
    if data.ready == 0 {
        data.ready = 1;
        let tags = entity.tags(&*host).unwrap_or_default();
        data.variant = tags
            .iter()
            .find_map(|t| t.strip_prefix("iaf_variant_").and_then(|n| n.parse::<u8>().ok()))
            .unwrap_or((next(&mut brain.rng) % 4) as u8)
            .min(3);
        super::undo_zombie_setup(host, living);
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
    let _ = living.set_attribute_base(host, "minecraft:scale", PICK_SCALE);
    if living.equipment(&*host, EquipmentSlot::Head).is_none()
        && let Some(button) = stack(&*host, "minecraft:stone_button", 1)
    {
        let _ = living.set_equipment(host, EquipmentSlot::Head, Some(button));
    }
    set_goals(
        host,
        mob,
        &[
            (1, GoalSpec::Float),
            (2, GoalSpec::RestrictSun),
            (3, GoalSpec::FleeSun { speed: 1.0 }),
            (3, GoalSpec::MeleeAttack { speed: 1.0, follow_unseen: false }),
            (5, GoalSpec::Stroll { speed: 1.0, interval: 120, water_avoiding: Some(0.001), swim: false, flying: false }),
            (6, GoalSpec::LookAtPlayer { range: 8.0, probability: 1.0, only_horizontal: false, mobs: false, only: None }),
            (6, GoalSpec::RandomLookAround),
        ],
        // Its two target goals of priority 2 (living things and players) are its own search in
        // its tick: a vanilla player goal beside it would take a player over the mob it chose,
        // which the original's equal priorities never do.
        &[(1, GoalSpec::HurtByTarget { alert: false })],
    );
    let blind = data.has(flag::BLINDED);
    let mut b = BLIND.lock().unwrap_or_else(|p| p.into_inner());
    if blind {
        b.insert(id);
    } else {
        b.remove(&id);
    }
    drop(b);
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
}

/// A cyclops died or left: forget it, and let go of what it held.
pub fn forget(id: u32) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    BLIND.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

/// When the server stops.
pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    BLIND.lock().unwrap_or_else(|p| p.into_inner()).clear();
    EYE_SHOTS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    BLINDING.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// Whether a hit is a cyclops template's own strike, which it never makes: its stomp, kick and
/// bite hurt on their animations' ticks instead.
pub fn incoming(damage_type: &str, causing: i32) -> bool {
    causing > 0
        && damage_type == "minecraft:mob_attack"
        && !OWN_HIT.load(Ordering::SeqCst)
        && BRAINS.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&(causing as u32))
}

/// An arrow meets a cyclops (`projectile_impact`) at `at`: in the eye's box (its top 0.6) it
/// strikes the eye. A blind eye takes it without harm (`onHitEye` does nothing more): true to
/// stop the arrow there.
pub fn arrow_in_eye(host: &mut dyn ServerHost, cyclops: u32, arrow: u32, at: [f64; 3]) -> bool {
    let Some(entity) = host.entity(cyclops) else { return false };
    let Some(pos) = entity.position(&*host) else { return false };
    if at[1] < pos[1] + EYE_Y {
        return false;
    }
    if is_blind(cyclops) {
        if let Some(a) = host.entity(arrow) {
            let _ = a.discard(host);
        }
        return true;
    }
    EYE_SHOTS.lock().unwrap_or_else(|p| p.into_inner()).push((cyclops, arrow));
    false
}

/// The damage of a hit on a cyclops (`living_incoming_damage`): an arrow in its eye blinds it
/// and hurts three times as much (`onHitEye`). The new damage, if it changes.
pub fn eye_damage(cyclops: u32, damage_type: &str, direct: i32, damage: f32) -> Option<f32> {
    if !damage_type.ends_with("arrow") || direct <= 0 {
        return None;
    }
    let mut shots = EYE_SHOTS.lock().unwrap_or_else(|p| p.into_inner());
    let i = shots.iter().position(|&(c, a)| c == cyclops && a == direct as u32)?;
    shots.remove(i);
    drop(shots);
    BLINDING.lock().unwrap_or_else(|p| p.into_inner()).push(cyclops);
    Some(damage * 3.0)
}

/// Between ticks: eye shots that found no hit are forgotten.
pub fn tick_end() {
    EYE_SHOTS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

fn start_anim(data: &mut CreatureData, brain: &mut Brain, id: u8, now: i64, synced: bool) {
    if brain.anim == 0 || synced {
        let counter = (data.anim >> 4).wrapping_add(1) & 15;
        data.anim = (counter << 4) | id;
        data.anim_at = now - if brain.anim == 0 { 0 } else { brain.anim_tick as i64 };
    }
    if brain.anim == 0 {
        brain.anim_tick = 0;
    }
    brain.anim = id;
}

/// One tick of a cyclops, before its template's (`aiStep`, its melee goal's attack, and its
/// target goal). Its brain is out of the table meanwhile, as what it does may call back.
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
    let before = data.clone();
    let now = level.game_time(&*host).unwrap_or(0);
    brain.ticks += 1;
    if living.health(&*host).unwrap_or(1.0) <= 0.0 {
        release(host, brain);
        return;
    }
    // `onHitEye`: blind now, it seeks no further than six blocks, and roars.
    let blinded = {
        let mut b = BLINDING.lock().unwrap_or_else(|p| p.into_inner());
        let hit = b.contains(&id);
        b.retain(|&c| c != id);
        hit
    };
    if blinded && !data.has(flag::BLINDED) {
        data.set(flag::BLINDED, true);
        BLIND.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
        let _ = living.set_attribute_base(host, "minecraft:follow_range", 6.0);
        let _ = living.set_attribute_base(host, "minecraft:movement_speed", 0.35);
        start_anim(&mut data, brain, anim_id::ROAR, now, true);
    }
    let blind = data.has(flag::BLINDED);
    let mut target = mob.target(&*host);
    // Without AI (`Mob.isNoAi`) no goal runs: it keeps and takes nobody.
    target = if mob.no_ai(&*host) == Some(true) {
        if target.is_some() {
            let _ = mob.set_target(host, None);
        }
        None
    } else {
        keep_or_take(host, entity, living, mob, brain, pos, target, blind)
    };
    // Peaceful: no players for prey. Blind: nothing beyond √6.
    let peaceful = level.difficulty(&*host) == Some("peaceful");
    if let Some(t) = target {
        let te = t.entity();
        let far = te.position(&*host).is_some_and(|tp| dist2(tp, pos) > 6.0);
        if (peaceful && kind_of(&*host, te) == "minecraft:player") || (blind && far) {
            let _ = mob.set_target(host, None);
            brain.taken = None;
            target = None;
        }
    }
    // `CyclopsAIAttackMelee.checkAndPerformAttack`, every tick in reach (it has no cooldown):
    // a stomp, its grasp, or a kick (`doHurtTarget`).
    if let Some(t) = target
        && brain.held.is_none()
        && let Some(tp) = t.entity().position(&*host)
    {
        let d2 = dist2(tp, pos);
        let tw = t.entity().dimensions(&*host).map(|d| d[0] as f64).unwrap_or(0.6);
        let reach = (SIZE[0] as f64 * 2.0).powi(2) + tw;
        if !(blind && d2 >= 36.0) && d2 <= reach {
            let _ = living.swing(host, mod_api::Hand::Main, true);
            match next(&mut brain.rng) % 3 {
                0 => start_anim(&mut data, brain, anim_id::STOMP, now, false),
                1 => {
                    let te = t.entity();
                    let kind = kind_of(&*host, te);
                    let liftable = tw < 1.95
                        && crate::dragon::DragonKind::of_type(&kind).is_none()
                        && !host.entity_type_in_tag(&kind, UNLIFTABLE);
                    if liftable {
                        start_anim(&mut data, brain, anim_id::EAT, now, true);
                        brain.held = Some(te.id());
                        let _ = te.stop_riding(host);
                    } else {
                        start_anim(&mut data, brain, anim_id::STOMP, now, false);
                    }
                }
                _ => start_anim(&mut data, brain, anim_id::KICK, now, false),
            }
        }
    }
    // `aiStep`'s sounds and strikes on their animation's ticks.
    let tick = brain.anim_tick;
    if brain.anim == anim_id::ROAR && tick == 5 {
        let _ = level.play_sound(host, "iceandfire:cyclops_blinded", pos, SoundSource::Hostile, 1.0, 1.0);
    }
    if brain.anim == anim_id::EAT && tick == 25 {
        let _ = level.play_sound(host, "iceandfire:cyclops_bite", pos, SoundSource::Hostile, 1.0, 1.0);
    }
    let attack = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(15.0) as f32;
    if let Some(t) = mob.target(&*host)
        && let Some(tp) = t.entity().position(&*host)
    {
        let d2 = dist2(tp, pos);
        if brain.anim == anim_id::STOMP && d2 < 12.0 && tick == 14 {
            own_hit(host, entity, t, attack);
        }
        if brain.anim == anim_id::KICK && d2 < 14.0 && tick == 12 {
            own_hit(host, entity, t, attack);
            super::knockback(host, t, 2.0, pos[0] - tp[0], pos[2] - tp[2]);
        }
        if brain.anim == 0 && unit(&mut brain.rng) < 0.01 {
            start_anim(&mut data, brain, anim_id::ROAR, now, false);
        }
    }
    hold(host, entity, mob, brain, pos);
    if brain.held.is_some() && brain.anim != anim_id::EAT {
        start_anim(&mut data, brain, anim_id::EAT, now, true);
    }
    // `travel`: still while it eats.
    if brain.anim == anim_id::EAT {
        let _ = mob.stop(host);
        let v = entity.velocity(&*host).unwrap_or([0.0; 3]);
        let _ = entity.set_velocity(host, [0.0, v[1], 0.0]);
    }
    // `AnimationHandler.updateAnimations`.
    if brain.anim != 0 {
        if brain.anim_tick < anim_length(brain.anim) {
            brain.anim_tick += 1;
        }
        if brain.anim_tick >= anim_length(brain.anim) {
            brain.anim = 0;
            brain.anim_tick = 0;
            release(host, brain);
        }
    }
    if GRIEFING {
        grief(host, entity, pos);
    }
    if brain.ticks % 2 == 0 {
        herd(host, entity, pos);
    }
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
}

fn own_hit(host: &mut dyn ServerHost, entity: EntityRef, t: LivingRef, damage: f32) {
    OWN_HIT.store(true, Ordering::SeqCst);
    let _ = t.entity().hurt(host, "minecraft:mob_attack", damage, Some(entity), Some(entity));
    OWN_HIT.store(false, Ordering::SeqCst);
}

/// `positionRider` for what it holds: lifted from its feet to its mouth over the grasp (5.2
/// blocks up from tick 10, drawn in from 2.75 to 2 blocks from tick 15), still, and bitten and
/// let go at tick 32.
fn hold(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, brain: &mut Brain, pos: [f64; 3]) {
    let Some(victim) = brain.held.and_then(|v| host.entity(v)) else {
        brain.held = None;
        return;
    };
    let alive = host.living(victim).and_then(|l| l.health(&*host)).is_some_and(|h| h > 0.0);
    if !alive {
        brain.held = None;
        return;
    }
    let tick = brain.anim_tick as f64;
    let raise = if tick < 10.0 { 0.0 } else { ((tick * 3.0 - 30.0) * 0.2).min(5.2) };
    let pull = if tick < 15.0 { 0.0 } else { ((tick - 15.0) * 0.15).min(0.75) };
    let body = entity.body_yaw(&*host).unwrap_or(0.0) as f64;
    let radius = -2.75 + pull;
    let angle = body.to_radians() + 3.15;
    let at = [pos[0] + radius * (std::f64::consts::PI + angle).sin(), pos[1] + raise, pos[2] + radius * angle.cos()];
    let _ = victim.teleport_to(host, at, None);
    let v = victim.velocity(&*host).unwrap_or([0.0; 3]);
    let _ = victim.set_velocity(host, [0.0, v[1].max(0.0), 0.0]);
    if brain.anim_tick == 32 {
        if let Some(t) = host.living(victim) {
            own_hit(host, entity, t, BITE);
        }
        brain.held = None;
    }
    let _ = mob;
}

fn release(_host: &mut dyn ServerHost, brain: &mut Brain) {
    brain.held = None;
}

/// `breakBlock`: the leaves and logs about it, from a block above its feet to two above its
/// head (not above 127), broken with their drops.
fn grief(host: &mut dyn ServerHost, entity: EntityRef, pos: [f64; 3]) {
    let Some(level) = entity.level(&*host) else { return };
    let half = SIZE[0] as f64 / 2.0;
    let (x0, x1) = ((pos[0] - half).round() as i32 - 1, (pos[0] + half).round() as i32 + 1);
    let (z0, z1) = ((pos[2] - half).round() as i32 - 1, (pos[2] + half).round() as i32 + 1);
    let y0 = pos[1].round() as i32 + 1;
    let y1 = ((pos[1] + EYE_Y).round() as i32 + 2).min(127);
    for x in x0..=x1 {
        for y in y0..=y1 {
            for z in z0..=z1 {
                let p = [x, y, z];
                let Some(block) = level.block(&*host, p) else { continue };
                let tree = host.block_in_tag(block, "minecraft:leaves") == Some(true)
                    || host.block_in_tag(block, "minecraft:logs") == Some(true);
                if tree {
                    let _ = level.destroy_block(host, p, true, None, false);
                }
            }
        }
    }
}

/// `EntitySheepAIFollowCyclops`: sheep within 16 blocks (8 up or down), further than √10, head
/// for a spot two blocks towards it.
fn herd(host: &mut dyn ServerHost, entity: EntityRef, pos: [f64; 3]) {
    let Some(level) = entity.level(&*host) else { return };
    let lo = [pos[0] - 16.0, pos[1] - 8.0, pos[2] - 16.0];
    let hi = [pos[0] + 16.0, pos[1] + 8.0, pos[2] + 16.0];
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        let kind = kind_of(&*host, e);
        if !host.entity_type_in_tag(&kind, SHEEP) {
            continue;
        }
        let Some(sp) = e.position(&*host) else { continue };
        let d2 = dist2(sp, pos);
        // Its goal starts again every other tick and stops at once (its `canContinueToUse`
        // gives up while the cyclops lives), so only `canUse` counts: in the box and further
        // than √10.
        if d2 < 10.0 {
            continue;
        }
        let Some(m) = host.mob(e) else { continue };
        let len = d2.sqrt();
        let to = [sp[0] + (pos[0] - sp[0]) / len * 2.0, sp[1], sp[2] + (pos[2] - sp[2]) / len * 2.0];
        let _ = m.move_to(host, to, 1.2);
    }
}

/// Its own target goal (`NearestAttackableTargetGoal` of priority 2 on living things it sees and
/// reaches) and `TargetGoal.canContinueToUse` for what it took: one tick in five when it has
/// none (`reducedTickDelay(10)`), within its follow range (four blocks up or down).
#[allow(clippy::too_many_arguments)]
fn keep_or_take(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    mob: MobRef,
    brain: &mut Brain,
    pos: [f64; 3],
    target: Option<LivingRef>,
    blind: bool,
) -> Option<LivingRef> {
    let follow = living.attribute_value(&*host, "minecraft:follow_range").unwrap_or(if blind { 6.0 } else { 32.0 });
    if let Some(t) = target {
        let te = t.entity();
        let Some(taken) = brain.taken else { return Some(t) };
        if taken != te.id() {
            brain.taken = None;
            return Some(t);
        }
        let alive = t.health(&*host).is_some_and(|h| h > 0.0) && !super::is_dead_mob(te.id());
        let near = te.position(&*host).is_some_and(|tp| dist2(tp, pos) <= follow * follow);
        let mut keep = alive && near && !untouchable(host, te);
        if keep {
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
    if next(&mut brain.rng) % 5 != 0 {
        return None;
    }
    let level = entity.level(&*host)?;
    let lo = [pos[0] - follow, pos[1] - 4.0, pos[2] - follow];
    let hi = [pos[0] + follow, pos[1] + 4.0, pos[2] + follow];
    let mut best: Option<(f64, LivingRef)> = None;
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if e.id() == entity.id() || super::is_dead_mob(e.id()) || !prey(host, e) {
            continue;
        }
        let Some(l) = host.living(e) else { continue };
        if l.health(&*host).is_none_or(|h| h <= 0.0) {
            continue;
        }
        let Some(at) = e.position(&*host) else { continue };
        let d = dist2(at, pos);
        if d > follow * follow || !living.has_line_of_sight(&*host, e).unwrap_or(false) {
            continue;
        }
        if best.as_ref().is_none_or(|(b, _)| d < *b) {
            best = Some((d, l));
        }
    }
    let (_, t) = best?;
    let _ = mob.set_target(host, Some(t));
    brain.taken = Some(t.entity().id());
    brain.unseen = 0;
    Some(t)
}

/// Its prey's predicate: no water animal, creative player or spectator, cyclops, sheep or
/// animal but a wolf, a polar bear or a dragon.
fn prey(host: &mut dyn ServerHost, e: EntityRef) -> bool {
    let kind = kind_of(&*host, e);
    if kind == TYPE || kind == "minecraft:armor_stand" || untouchable(host, e) || host.entity_type_in_tag(&kind, SHEEP) {
        return false;
    }
    if crate::dragon::DragonKind::of_type(&kind).is_some() || kind == "minecraft:wolf" || kind == "minecraft:polar_bear" {
        return true;
    }
    !matches!(
        e.classification(&*host),
        Some(MobCategory::Creature)
            | Some(MobCategory::WaterCreature)
            | Some(MobCategory::WaterAmbient)
            | Some(MobCategory::UndergroundWaterCreature)
            | Some(MobCategory::Axolotls)
    )
}

/// A player hits a sheep (`ServerEvents.onPlayerAttack`): the cyclopes within 17 blocks of
/// them (on the side `expandTowards` reaches) that aren't blind make them their target.
pub fn sheep_hurt(host: &mut dyn ServerHost, player: EntityRef) {
    if untouchable(host, player) {
        return;
    }
    let (Some(level), Some(bounds)) = (player.level(&*host), player.bounding_box(&*host)) else { return };
    let lo = bounds[0];
    let hi = [bounds[1][0] + SHEEP_SEARCH, bounds[1][1] + SHEEP_SEARCH, bounds[1][2] + SHEEP_SEARCH];
    let Some(target) = host.living(player) else { return };
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if kind_of(&*host, e) != TYPE || is_blind(e.id()) {
            continue;
        }
        if let Some(m) = host.mob(e) {
            let _ = m.set_target(host, Some(target));
        }
    }
}

// ---- drawing ----------------------------------------------------------------------------------

#[derive(Default)]
struct Look {
    anim: u8,
}

static LOOKS: LazyLock<Mutex<HashMap<u32, Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// `RenderCyclops`: its kind's skin, blinking (one tick in five of each fifty) and wounded when
/// blind; at 2.25 times its model's size.
pub struct CyclopsRenderer {
    model: Mutex<ModelPart>,
}

impl CyclopsRenderer {
    pub fn new() -> Self {
        CyclopsRenderer { model: Mutex::new(tabula::build(&model::PARTS, &model::POSE, model::TEX[0], model::TEX[1])) }
    }
}

/// `ModelCyclops.setupAnim` (and `animate`).
fn pose(walk: f32, amount: f32, age: f32, yaw: f32, pitch: f32, anim: Option<(u8, f32)>) -> Vec<tabula::Pose> {
    use model::*;
    let mut a = Anim::new(&POSE);
    if let Some((id, t)) = anim {
        match id {
            anim_id::STOMP => a.keyframes(&cyclops_anim::STOMP, t),
            anim_id::KICK => a.keyframes(&cyclops_anim::KICK, t),
            anim_id::EAT => a.keyframes(&cyclops_anim::EATPLAYER, t),
            anim_id::ROAR => {
                a.keyframes(&cyclops_anim::ROAR, t);
                // The loincloth hangs with the spread legs (`animate`, after the roar's keyframes).
                let (l, r) = (a.pose[LEFTLEG][3], a.pose[RIGHTLEG][3]);
                a.pose[LOIN][3] = l.min(r).min(0.0);
                a.pose[LOINBACK][3] = a.pose[LOIN][3] - l.max(r);
            }
            _ => {}
        }
    }
    let (sw, si, dw, di) = (0.2, 0.05, 0.75, 0.5);
    a.walk(RIGHTLEG, sw, dw * -0.75, true, 0.0, 0.0, walk, amount);
    a.walk(LEFTLEG, sw, dw * -0.75, false, 0.0, 0.0, walk, amount);
    a.walk(RIGHTLEG2, sw, dw * -0.5, true, 1.0, -0.3, walk, amount);
    a.walk(LEFTLEG2, sw, dw * -0.5, false, 1.0, 0.3, walk, amount);
    a.walk(RIGHTARM, sw, dw * -0.75, false, 0.0, 0.0, walk, amount);
    a.walk(LEFTARM, sw, dw * -0.75, true, 0.0, 0.0, walk, amount);
    a.walk(RIGHTARM2, sw, dw * -0.5, false, 1.0, -0.3, walk, amount);
    a.walk(LEFTARM2, sw, dw * -0.5, true, 1.0, 0.3, walk, amount);
    a.swing(BODY, sw, dw * -0.5, false, 0.0, 0.0, walk, amount);
    a.swing(UPPERBODY, sw, dw * -0.25, true, 0.0, 0.0, walk, amount);
    a.swing(BELLY, sw, dw * -0.25, false, 0.0, 0.0, walk, amount);
    a.walk(UPPERBODY, si, di * -0.1, true, 0.0, -0.1, age, 1.0);
    a.flap(LEFTARM, si, di * -0.1, true, 0.0, 0.0, age, 1.0);
    a.flap(RIGHTARM, si, di * -0.1, false, 0.0, 0.0, age, 1.0);
    a.flap(LEFTARM2, si, di * -0.1, true, 0.0, -0.1, age, 1.0);
    a.flap(RIGHTARM2, si, di * -0.1, false, 0.0, -0.1, age, 1.0);
    if anim.is_none_or(|(id, _)| id != anim_id::EAT) {
        a.face_target(yaw, pitch, 1.0, &[HEAD]);
    }
    a.walk(JAW, si, di * -0.15, true, 0.0, -0.1, age, 1.0);
    a.pose
}

impl EntityRenderer for CyclopsRenderer {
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
        let variant = data.variant.min(3);
        let blind = data.has(flag::BLINDED);
        let blinking = !blind && (entity.age as i64).rem_euclid(50) > 40;
        let skin = format!(
            "iceandfire:entity/cyclops/cyclops_{variant}{}",
            if blind { "_injured" } else if blinking { "_blink" } else { "" }
        );
        let pose = pose(living.walk_animation_pos, living.walk_animation_speed, entity.age, living.y_rot, living.x_rot, anim);
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if living.death_time > 0.0 {
            let f = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.scale([2.25, 2.25, 2.25]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "cyclops model lock poisoned".to_string())?;
            tabula::apply(&mut model, &pose);
            draw.model_part(&model, &skin, tint)
        };
        draw.pop();
        if !drawn {
            return Err(format!("cyclops texture {skin} is missing"));
        }
        Ok(())
    }
}
