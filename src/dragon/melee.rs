//! A dragon's one-shot animations on the server and its melee (`EntityDragonBase.setAnimation`,
//! `randomizeAttacks`, the dragons' `aiStep` and `doHurtTarget`, `IafDragonLogic.updateDragonAttack`
//! and `attackTarget`, `updatePreyInMouth`), and its crumbs (`spawnItemCrackParticles`).
//!
//! Its template (the wolf) strikes its target itself; a dragon's `doHurtTarget` hurts nothing, and
//! its blows land on its animations' ticks instead. The template's strikes are stopped in
//! `living_incoming_damage` ([`template_strike`]).
use super::anim;
use super::{charge, life, DragonData, DragonKind};
use crate::ride::{chance, next, unit};
use mod_api::{ClipBlock, ClipFluid, Compound, EntityRef, HostBlockStates, ItemStack, LivingRef, MobRef, ParticleKey, ParticleOptions, ServerHost, Tag};
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};

/// `IafDragonAttacks.Ground`, in its order.
pub const BITE: u8 = 0;
pub const SHAKE_PREY: u8 = 1;
pub const TAIL_WHIP: u8 = 2;
pub const WING_BLAST: u8 = 3;
pub const FIRE: u8 = 4;
/// `IafDragonAttacks.Air`, in its order (used from 7b4b).
pub const SCORCH_STREAM: u8 = 0;
pub const HOVER_BLAST: u8 = 1;
pub const TACKLE: u8 = 2;

/// What the server keeps of a dragon's animation and fight, not saved.
#[derive(Default)]
pub struct Combat {
    /// Ticks since its animation began (`getAnimationTick`).
    pub anim_tick: u32,
    /// Its next ground and air attack (`groundAttack`, `airAttack`), and `usingGroundAttack`.
    pub ground: u8,
    pub air: u8,
    pub using_ground: bool,
    /// Whether its attacks were picked (once, when it is made or loaded).
    pub rolled: bool,
    /// The prey in its mouth, and whether it had `NoAI` and `NoGravity` of its own.
    pub prey: Option<u32>,
    prey_flags: (bool, bool),
    /// `isBreathingFire` and `fireTicks`: its breath at a target, and how long it has lasted.
    pub breathing: bool,
    pub fire_ticks: u32,
    /// `IafDragonFlightManager.target`: where it flies while it fights in the air.
    pub air_point: Option<[f64; 3]>,
    /// `startPreyVec` and `startAttackVec`: where its target and it were when it took that target,
    /// and which target that was (`prevAttackTarget`).
    start: Option<([f64; 3], [f64; 3])>,
    target_id: Option<u32>,
    /// `tacklingTicks`: a tackle's ticks on the ground.
    tackle_ticks: u32,
    /// Set when a tackle ends it on the ground (`setFlying(false)`): the flight lands it.
    pub land: bool,
    /// Where it was in the air a tick ago, for a collision with a wall (`horizontalCollision`).
    pub last_air: Option<[f64; 3]>,
    /// Ticks of hovering up left after it took off (`hoverTicks` to 40): it isn't flying yet, so
    /// neither its flight's point nor its tackle's rules apply; and whether it took off from water.
    pub lift: u32,
    pub lift_water: bool,
}

/// Set while a dragon's own blow lands, so that [`template_strike`] lets it through.
static OWN_HIT: AtomicBool = AtomicBool::new(false);
/// Every dragon's entity id the server has ticked, for [`template_strike`] (which can't take the
/// dragons' brains: a dragon's tick holds them while it bites).
static DRAGONS: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
static ITEM_PARTICLE: OnceLock<ParticleKey> = OnceLock::new();

pub fn register(r: &mut dyn mod_api::Registrar) {
    let _ = ITEM_PARTICLE.set(r.particle_key("minecraft:item"));
}

/// A dragon is ticked: its blows are its own from now on.
pub fn known(id: u32) {
    DRAGONS.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
}

pub fn forget_all() {
    DRAGONS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// Whether a blow is a dragon template's own strike, which it never makes.
pub fn template_strike(damage_type: &str, causing: i32) -> bool {
    causing > 0
        && damage_type == "minecraft:mob_attack"
        && !OWN_HIT.load(Ordering::SeqCst)
        && DRAGONS.lock().unwrap_or_else(|p| p.into_inner()).contains(&(causing as u32))
}

/// `attackTarget` without a rider: `mobAttack(dragon)`. True when it hurt.
pub fn own_hit(host: &mut dyn ServerHost, dragon: EntityRef, target: EntityRef, damage: f32) -> bool {
    OWN_HIT.store(true, Ordering::SeqCst);
    let hurt = target.hurt(host, "minecraft:mob_attack", damage, Some(dragon), Some(dragon)).unwrap_or(false);
    OWN_HIT.store(false, Ordering::SeqCst);
    hurt
}

/// `setAnimation`: a new animation from its first tick, the client told by the serial.
pub fn set_anim(data: &mut DragonData, c: &mut Combat, a: u8) {
    data.anim = a;
    data.anim_serial = data.anim_serial.wrapping_add(1);
    c.anim_tick = 0;
}

/// One tick of its animation (`AnimationHandler.updateAnimations`): it ends at its length. True when
/// its data changed.
pub fn advance(kind: DragonKind, data: &mut DragonData, c: &mut Combat) -> bool {
    if data.anim == anim::NONE {
        return false;
    }
    c.anim_tick += 1;
    if c.anim_tick >= anim::length(kind, data.anim) {
        data.anim = anim::NONE;
        c.anim_tick = 0;
        return true;
    }
    false
}

/// `randomizeAttacks`.
pub fn randomize(c: &mut Combat, rng: &mut u64) {
    c.air = (next(rng) % 3) as u8;
    c.ground = (next(rng) % 5) as u8;
}

/// Whether it holds prey in its mouth (it stands still meanwhile: `canMove`).
pub fn holding(c: &Combat) -> bool {
    c.prey.is_some()
}

fn inflate(b: [[f64; 3]; 2], by: f64) -> [[f64; 3]; 2] {
    [[b[0][0] - by, b[0][1] - by, b[0][2] - by], [b[1][0] + by, b[1][1] + by, b[1][2] + by]]
}

fn intersects(a: [[f64; 3]; 2], b: [[f64; 3]; 2]) -> bool {
    (0..3).all(|k| a[0][k] < b[1][k] && a[1][k] > b[0][k])
}

fn attack_damage(host: &dyn ServerHost, living: LivingRef) -> f32 {
    living.attribute_value(host, "minecraft:attack_damage").unwrap_or(1.0).floor() as f32
}

/// A dragon's fight, each tick it has no rider and is awake: its blows (`aiStep` → `doHurtTarget`),
/// their damage on its animations' ticks (`updateDragonAttack`), and the prey in its mouth. True when
/// its data changed.
#[allow(clippy::too_many_arguments)]
pub fn fight(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, kind: DragonKind, data: &mut DragonData, c: &mut Combat, rng: &mut u64) -> bool {
    if !c.rolled {
        c.rolled = true;
        c.using_ground = true;
        randomize(c, rng);
    }
    // `IafDragonLogic`: a baby can't breathe; it picks another attack, with a puff.
    if c.ground == FIRE && data.stage() < 2 {
        c.using_ground = true;
        randomize(c, rng);
        puff(host, entity, kind);
    }
    if c.prey.is_some() {
        return hold_prey(host, entity, living, data, c);
    }
    let Some(target) = mob.target(host) else { return false };
    if target.alive(&*host) != Some(true) {
        return false;
    }
    let te = target.entity();
    let (Some(bb), Some(tbb), Some(at), Some(tp)) = (entity.bounding_box(&*host), te.bounding_box(&*host), entity.position(&*host), te.position(&*host)) else {
        return false;
    };
    let rs = data.render_size() as f64;
    let mut dirty = false;
    // `aiStep`: its fire attack, on the ground or while it fights there (`shootFireAtMob`).
    if c.ground == FIRE && (c.using_ground || entity.on_ground(&*host).unwrap_or(false)) {
        dirty |= shoot_fire_at_mob(host, entity, kind, data, c, rng, te, tp);
    }
    // `doHurtTarget`, while the target is within its reach and no blow is under way.
    if intersects(inflate(bb, 2.5 + rs * 0.33), tbb) {
        dirty |= hurt_target(host, entity, data, c, rng, te, [bb, tbb], [at, tp]);
    }
    // `aiStep`'s tackle: within ten blocks of its target, not fighting on the ground, it lunges at
    // the top of the target (in the air its flight takes it, see [`air_fight`]); close enough it
    // strikes, comes down and fights on the ground.
    let flying = data.has(super::flag::FLYING);
    if c.air == TACKLE && !c.using_ground && dist2(at, tp) < 100.0 {
        let t_height = tbb[1][1] - tbb[0][1];
        if !flying {
            let v = entity.velocity(&*host).unwrap_or([0.0; 3]);
            let pull = [(tp[0] - at[0]) * 0.1, (tp[1] + t_height - at[1]) * 0.1, (tp[2] - at[2]) * 0.1];
            let _ = entity.set_velocity(host, [v[0] + pull[0], v[1] + pull[1], v[2] + pull[2]]);
        }
        if intersects(inflate(bb, 1.0 + rs * 0.5), tbb) {
            dirty |= hurt_target(host, entity, data, c, rng, te, [bb, tbb], [at, tp]);
            c.using_ground = true;
            randomize(c, rng);
            c.land = true;
        }
    }
    // `updateDragonAttack`: in sight and near enough, its blow lands on the animation's ticks.
    if anim::is_attack(data.anim) && living.has_line_of_sight(&*host, te) == Some(true) {
        let dist = ((tp[0] - at[0]).powi(2) + (tp[1] - at[1]).powi(2) + (tp[2] - at[2]).powi(2)).sqrt();
        if dist < rs * 0.2574 * 2.0 + 2.0 {
            let t = c.anim_tick;
            let (hit, push) = match data.anim {
                anim::BITE => (t > 15 && t < 25, false),
                anim::TAIL_WHACK => (t > 20 && t < 30, true),
                anim::WING_BLAST => (t == 15 || t == 25 || t == 35, true),
                _ => (false, false),
            };
            if hit {
                let damage = attack_damage(&*host, living);
                own_hit(host, entity, te, damage);
                if push {
                    let yaw = entity.rotation(&*host).map_or(0.0, |r| r[0] as f64).to_radians();
                    super::breath::knockback(host, te, data.stage() as f64 * 0.6, yaw.sin(), -yaw.cos());
                }
                c.using_ground = chance(rng, 2);
                randomize(c, rng);
            }
        }
    }
    dirty
}

/// `updateDragonServer` and `updateDragonCommon`, each tick: its breath (`isBreathingFire`) counts its
/// ticks (`fireTicks`) and stops, and it picks new attacks, when it sleeps (`stop`) or after its stage
/// × 25 ticks.
pub fn breath_tick(c: &mut Combat, stage: i32, stop: bool, rng: &mut u64) {
    if !c.breathing {
        c.fire_ticks = 0;
        return;
    }
    c.fire_ticks += 1;
    if stop || c.fire_ticks > (stage.max(1) * 25) as u32 {
        c.breathing = false;
        c.fire_ticks = 0;
        randomize(c, rng);
    }
}

fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// `doHurtTarget` (the fire, ice and lightning dragon's): unless a blow is under way, its ground
/// attack's animation begins; shaking needs prey less than half its width, a clear line to it,
/// a stage above 1 and no dragon, else it bites. Fire has no blow. True when an animation began.
#[allow(clippy::too_many_arguments)]
fn hurt_target(host: &mut dyn ServerHost, entity: EntityRef, data: &mut DragonData, c: &mut Combat, rng: &mut u64, te: EntityRef, boxes: [[[f64; 3]; 2]; 2], places: [[f64; 3]; 2]) -> bool {
    if anim::is_attack(data.anim) {
        return false;
    }
    let [bb, tbb] = boxes;
    let [at, tp] = places;
    match c.ground {
        BITE => set_anim(data, c, anim::BITE),
        TAIL_WHIP => set_anim(data, c, anim::TAIL_WHACK),
        WING_BLAST => set_anim(data, c, anim::WING_BLAST),
        SHAKE_PREY => {
            let is_player = te.uuid(host).and_then(|u| host.player(u)).is_some();
            let width = bb[1][0] - bb[0][0];
            let t_width = tbb[1][0] - tbb[0][0];
            let height = bb[1][1] - bb[0][1];
            let t_height = tbb[1][1] - tbb[0][1];
            let other_dragon = te.kind(&*host).map(|k| k.id(&*host)).is_some_and(|t| DragonKind::of_type(&t).is_some());
            let from = [at[0], at[1] + height / 2.0, at[2]];
            let to = [tp[0], tp[1] + t_height / 2.0 + height * 0.5, tp[2]];
            let clear = entity
                .level(&*host)
                .and_then(|l| l.clip(&*host, from, to, ClipBlock::Collider, ClipFluid::None))
                .is_none_or(|hit| hit.miss);
            if chance(rng, 2) && clear && t_width < width * 0.5 && data.stage() > 1 && !other_dragon {
                set_anim(data, c, anim::SHAKE_PREY);
                grab(host, te, is_player, c);
            } else {
                c.ground = BITE;
                set_anim(data, c, anim::BITE);
            }
        }
        // FIRE: no blow; its breath and charges are `shootFireAtMob`'s.
        _ => return false,
    }
    true
}

/// `setTarget` → `IafDragonFlightManager.onSetAttackTarget`: with a new target (or none) it keeps
/// where the target (or, with none, it) and it are, for its scorching passes.
pub fn note_target(c: &mut Combat, me: [f64; 3], target: Option<(u32, [f64; 3])>) {
    let id = target.map(|t| t.0);
    if id != c.target_id || c.start.is_none() {
        c.start = Some((target.map_or(me, |t| t.1), me));
        c.target_id = id;
    }
}

/// `IafDragonLogic`: a tackle ends (with new attacks) when it has no target or another air attack;
/// on the ground it lasts 40 ticks (`tacklingTicks`). Each tick it isn't ridden.
pub fn tackle_tick(data: &mut DragonData, c: &mut Combat, rng: &mut u64, has_target: bool, on_ground: bool) {
    if !data.has(super::flag::TACKLING) {
        c.tackle_ticks = 0;
        return;
    }
    if !has_target || c.air != TACKLE {
        data.set(super::flag::TACKLING, false);
        c.tackle_ticks = 0;
        randomize(c, rng);
    } else if !data.has(super::flag::FLYING) && on_ground {
        c.tackle_ticks += 1;
        if c.tackle_ticks >= 40 {
            c.tackle_ticks = 0;
            data.set(super::flag::TACKLING, false);
        }
    }
}

/// One tick of its fight in the air, flying with a live target (`IafDragonLogic.updateDragonServer`
/// and `IafDragonFlightManager.update`). Where it flies (the flight's point, kept between ticks):
/// - tackle: at the top of its target; it shows its tackle, and when its box, grown by 2 towards +x,
///   +y and +z (`expandTowards`), meets the target it strikes for its stage × 3, comes down and
///   fights on the ground. A wall in its way (`horizontalCollision`) or the ground brings it down
///   too; a block between it and the target makes it pick again;
/// - hovering blast: a point 5 + 2 × stage above the target, up to 10 off on each side, picked again
///   when it is within 4 blocks across of the target or beyond 30; it charges, and a charge flies at
///   the target on the charge's tick 20, then it picks again;
/// - scorching stream: across the target, as far as the target was from it when it took it, 5 + 2 ×
///   stage up, and the other way when it is within 10 blocks of that; it breathes (after 20 ticks)
///   at a point that runs from below it to the target in 40 ticks.
/// The point is no higher than 256 (`maxDragonFlight`). While it fights on the ground its air attack
/// is the tackle; an ice dragon in water tackles. `collided`: it was stopped across. Returns whether
/// its data changed and the point.
#[allow(clippy::too_many_arguments)]
pub fn air_fight(host: &mut dyn ServerHost, entity: EntityRef, kind: DragonKind, data: &mut DragonData, c: &mut Combat, rng: &mut u64, target: LivingRef, collided: bool) -> (bool, Option<[f64; 3]>) {
    let te = target.entity();
    let (Some(bb), Some(tbb), Some(at), Some(tp)) = (entity.bounding_box(&*host), te.bounding_box(&*host), entity.position(&*host), te.position(&*host)) else {
        return (false, c.air_point);
    };
    let stage = data.stage() as f64;
    let mut dirty = false;
    if kind == DragonKind::Ice && entity.is_in_water(&*host).unwrap_or(false) {
        c.air = TACKLE;
    }
    let t_height = tbb[1][1] - tbb[0][1];
    match c.air {
        TACKLE => c.air_point = Some([tp[0], tp[1] + t_height, tp[2]]),
        HOVER_BLAST => {
            let across = (tp[0] - at[0]).powi(2) + (tp[2] - at[2]).powi(2);
            if c.air_point.is_none() || !(16.0..=900.0).contains(&across) {
                let dx = (next(rng) % 20) as f64 - 10.0;
                let dz = (next(rng) % 20) as f64 - 10.0;
                c.air_point = Some([tp[0] + dx, tp[1] + 5.0 + stage * 2.0, tp[2] + dz]);
            }
            dirty |= blast_charge(host, entity, kind, data, c, rng, tp);
        }
        SCORCH_STREAM => {
            if let Some((prey, attack)) = c.start {
                let (dx, dz) = (prey[0] - attack[0], prey[2] - attack[2]);
                let up = 5.0 + stage * 2.0;
                let mut point = [tp[0] + dx, tp[1] + up, tp[2] + dz];
                scorch(host, entity, kind, data, c, at, tp);
                if dist2(at, point) < 100.0 {
                    point = [tp[0] - dx, tp[1] + up, tp[2] - dz];
                }
                c.air_point = Some(point);
            }
        }
        _ => {}
    }
    if let Some(p) = c.air_point.as_mut() {
        p[1] = p[1].min(256.0);
    }
    // `updateDragonServer`: its tackle.
    if c.air == TACKLE {
        data.set(super::flag::TACKLING, true);
        let reach = [bb[0], [bb[1][0] + 2.0, bb[1][1] + 2.0, bb[1][2] + 2.0]];
        if intersects(reach, tbb) {
            c.using_ground = true;
            randomize(c, rng);
            own_hit(host, entity, te, (stage * 3.0) as f32);
            c.land = true;
        }
    }
    if c.air == TACKLE && (collided || entity.on_ground(&*host).unwrap_or(false)) {
        c.using_ground = true;
        c.land = true;
    }
    if c.using_ground {
        c.air = TACKLE;
    }
    if c.air == TACKLE {
        // `isTargetBlocked(target.position())`: a block on the line from its eyes to the target's feet.
        let eye = [at[0], at[1] + entity.eye_height(&*host).unwrap_or(1.0), at[2]];
        let blocked = entity
            .level(&*host)
            .and_then(|l| l.clip(&*host, eye, tp, ClipBlock::Collider, ClipFluid::None))
            .is_some_and(|hit| !hit.miss);
        if blocked {
            randomize(c, rng);
        }
    }
    (dirty, c.air_point)
}

/// `stimulateFire(..., 3)`, a hovering blast: its charge (`FIRECHARGE`), and on the charge's tick 20 a
/// charge at the target's feet, then new attacks.
#[allow(clippy::too_many_arguments)]
fn blast_charge(host: &mut dyn ServerHost, dragon: EntityRef, kind: DragonKind, data: &mut DragonData, c: &mut Combat, rng: &mut u64, tp: [f64; 3]) -> bool {
    if data.anim != anim::FIRE_CHARGE {
        set_anim(data, c, anim::FIRE_CHARGE);
        return true;
    }
    if c.anim_tick == 20 {
        if let Some(head) = life::head_position(&*host, dragon, data.render_size()) {
            let _ = charge::shoot(host, dragon, kind, head, tp, None, charge::Shot::Hover, rng);
        }
        randomize(c, rng);
    }
    false
}

/// `tryScorchTarget`: breathing (after 20 ticks) at a point that runs from below it to the target as
/// its breath lasts (`fireTicks / 40` of the way), at the target's height.
fn scorch(host: &mut dyn ServerHost, dragon: EntityRef, kind: DragonKind, data: &DragonData, c: &mut Combat, at: [f64; 3], tp: [f64; 3]) {
    if !c.breathing {
        c.breathing = true;
        return;
    }
    if c.fire_ticks <= 20 {
        return;
    }
    charge::stream_sound(host, dragon, kind, c.fire_ticks);
    let f = c.fire_ticks as f64 / 40.0;
    let burn = [at[0] + (tp[0] - at[0]) * f, tp[1], at[2] + (tp[2] - at[2]) * f];
    if let Some(head) = life::head_position(&*host, dragon, data.render_size()) {
        let d = [burn[0] - head[0], burn[1] - head[1], burn[2] - head[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
        let dir = [d[0] / len, d[1] / len, d[2] / len];
        super::breath::breathe(host, dragon, kind, head, dir, len + 1.0, Some(burn), None, data.stage());
    }
}

/// `getBabyFireSound`, as a baby that can't breathe tries.
fn puff(host: &mut dyn ServerHost, dragon: EntityRef, kind: DragonKind) {
    let sound = match kind {
        DragonKind::Ice => "minecraft:item.bottle.fill_dragonbreath",
        _ => "minecraft:block.fire.extinguish",
    };
    if let (Some(level), Some(at)) = (dragon.level(&*host), dragon.position(&*host)) {
        let _ = level.play_sound(host, sound, at, mod_api::SoundSource::Neutral, 1.0, 1.0);
    }
}

/// `shootFireAtMob`: fighting on the ground with fire (or in the air with a scorching stream or a
/// hovering blast). One tick in five on the ground (always in a hovering blast) it charges: its
/// `FIRECHARGE` begins, and a charge flies at the target if the roll falls on the animation's tick
/// 20, after which it picks new attacks. Otherwise it breathes at the target once its breath has
/// warmed up (`isActuallyBreathingFire`: 20 ticks); the breath stops when the target dies. True when
/// its data changed.
#[allow(clippy::too_many_arguments)]
fn shoot_fire_at_mob(host: &mut dyn ServerHost, dragon: EntityRef, kind: DragonKind, data: &mut DragonData, c: &mut Combat, rng: &mut u64, target: EntityRef, tp: [f64; 3]) -> bool {
    let fighting = (c.using_ground && c.ground == FIRE) || (!c.using_ground && (c.air == SCORCH_STREAM || c.air == HOVER_BLAST));
    if !fighting {
        return false;
    }
    let alive = host.living(target).and_then(|l| l.alive(&*host)) == Some(true);
    let mut dirty = false;
    if (c.using_ground && chance(rng, 5)) || (!c.using_ground && c.air == HOVER_BLAST) {
        if data.anim != anim::FIRE_CHARGE {
            set_anim(data, c, anim::FIRE_CHARGE);
            dirty = true;
        } else if c.anim_tick == 20 {
            if let Some(head) = life::head_position(&*host, dragon, data.render_size()) {
                let _ = charge::shoot(host, dragon, kind, head, tp, None, charge::Shot::Ground, rng);
            }
            if !alive {
                c.breathing = false;
            }
            randomize(c, rng);
        }
    } else if c.breathing {
        if c.fire_ticks > 20 {
            charge::stream_sound(host, dragon, kind, c.fire_ticks);
            // `stimulateFire(target, 1)`: the breath from its head at the target's feet.
            if let Some(head) = life::head_position(&*host, dragon, data.render_size()) {
                let d = [tp[0] - head[0], tp[1] - head[1], tp[2] - head[2]];
                let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
                let dir = [d[0] / len, d[1] / len, d[2] / len];
                let reach = 12.0 + 4.0 * data.stage() as f64;
                super::breath::breathe(host, dragon, kind, head, dir, reach.max(len + 1.0), Some(tp), None, data.stage());
            }
            if !alive {
                c.breathing = false;
                randomize(c, rng);
            }
        }
    } else {
        c.breathing = true;
    }
    dirty
}

/// Holds the prey in its mouth: still, without gravity or physics, as a rider it can't move.
fn grab(host: &mut dyn ServerHost, prey: EntityRef, is_player: bool, c: &mut Combat) {
    c.prey = Some(prey.id());
    if is_player {
        c.prey_flags = (false, false);
        return;
    }
    let nbt = prey.nbt(host);
    let flag = |k: &str| matches!(nbt.as_ref().and_then(|n| n.get(&k.into()).cloned()), Some(Tag::Byte(b)) if b != 0);
    c.prey_flags = (flag("NoAI"), flag("NoGravity"));
    // Saved while held (its dragon unloaded or the world closed), it is let go when it loads.
    let _ = prey.add_tag(host, PREY_TAG);
    let _ = prey.add_tag(host, &format!("{PREY_TAG}_{}{}", c.prey_flags.0 as u8, c.prey_flags.1 as u8));
    let mut set = Compound::new();
    set.insert("NoAI".into(), Tag::Byte(1));
    set.insert("NoGravity".into(), Tag::Byte(1));
    let _ = prey.merge_nbt(host, set);
    let _ = prey.set_no_physics(host, true);
    let _ = prey.set_velocity(host, [0.0; 3]);
}

/// Lets the prey go (`stopRiding`), where a rider gets off (`LivingEntity.getDismountLocationForPassenger`).
fn release(host: &mut dyn ServerHost, dragon: EntityRef, c: &mut Combat) {
    let Some(id) = c.prey.take() else { return };
    let Some(prey) = host.entity(id) else { return };
    if prey.uuid(host).and_then(|u| host.player(u)).is_none() {
        unhold(host, prey, c.prey_flags);
    }
    if let Some(at) = dismount_spot(host, dragon) {
        let _ = prey.teleport_to(host, at, None);
        let _ = prey.set_velocity(host, [0.0; 3]);
    }
}

/// The tag a held prey carries while in a dragon's mouth, with its own `NoAI` and `NoGravity` in a
/// second (`iaf_prey_01`).
const PREY_TAG: &str = "iaf_prey";

fn unhold(host: &mut dyn ServerHost, prey: EntityRef, flags: (bool, bool)) {
    let mut set = Compound::new();
    set.insert("NoAI".into(), Tag::Byte(flags.0 as i8));
    set.insert("NoGravity".into(), Tag::Byte(flags.1 as i8));
    let _ = prey.merge_nbt(host, set);
    let _ = prey.set_no_physics(host, false);
    for t in prey.tags(&*host).unwrap_or_default() {
        if t.starts_with(PREY_TAG) {
            let _ = prey.remove_tag(host, &t);
        }
    }
}

/// An entity loaded from disk that was held in a dragon's mouth when it was saved: let go.
pub fn join(host: &mut dyn ServerHost, entity: EntityRef) {
    let tags = entity.tags(&*host).unwrap_or_default();
    if !tags.iter().any(|t| t == PREY_TAG) {
        return;
    }
    let flags = tags
        .iter()
        .find_map(|t| t.strip_prefix(&format!("{PREY_TAG}_")))
        .map(|f| (f.starts_with('1'), f.ends_with('1')))
        .unwrap_or((false, false));
    unhold(host, entity, flags);
}

/// `getDismountLocationForPassenger`: of the eight blocks around the dragon, in vanilla's order for
/// the way it faces (`DismountHelper.offsetsForDirection`: right, left, back right, back left, front
/// right, front left, back, front), the first with a floor and room for two blocks above it; failing
/// those, the top of the dragon (`Entity.getDismountLocationForPassenger`).
fn dismount_spot(host: &mut dyn ServerHost, dragon: EntityRef) -> Option<[f64; 3]> {
    let level = dragon.level(&*host)?;
    let at = dragon.position(&*host)?;
    let bb = dragon.bounding_box(&*host)?;
    let yaw = dragon.rotation(&*host).map_or(0.0, |r| r[0] as f64);
    // `Direction.fromYRot`: south 0, west 90, north 180, east 270.
    let facing: [i32; 2] = match (((yaw / 90.0).round() as i64).rem_euclid(4)) as i32 {
        0 => [0, 1],
        1 => [-1, 0],
        2 => [0, -1],
        _ => [1, 0],
    };
    let right = [-facing[1], facing[0]];
    let left = [-right[0], -right[1]];
    let back = [-facing[0], -facing[1]];
    let order = [
        right,
        left,
        [back[0] + right[0], back[1] + right[1]],
        [back[0] + left[0], back[1] + left[1]],
        [facing[0] + right[0], facing[1] + right[1]],
        [facing[0] + left[0], facing[1] + left[1]],
        back,
        facing,
    ];
    let base = [at[0].floor() as i32, at[1].floor() as i32, at[2].floor() as i32];
    let solid = |host: &dyn ServerHost, p: [i32; 3]| level.block_state(host, p).and_then(|s| host.block_states().is_solid_render(s)).unwrap_or(true);
    for o in order {
        let feet = [base[0] + o[0], base[1], base[2] + o[1]];
        let below = [feet[0], feet[1] - 1, feet[2]];
        let head = [feet[0], feet[1] + 1, feet[2]];
        if solid(&*host, below) && !solid(&*host, feet) && !solid(&*host, head) {
            return Some([feet[0] as f64 + 0.5, feet[1] as f64, feet[2] as f64 + 0.5]);
        }
    }
    Some([at[0], bb[1][1], at[2]])
}

/// When the server stops, or a dragon goes: its prey is let go.
pub fn drop_prey(host: &mut dyn ServerHost, dragon: EntityRef, c: &mut Combat) {
    release(host, dragon, c);
}

/// `updatePreyInMouth`: shaken at its mouth, then after tick 55 bitten for twice its attack, the
/// dragon healed by half of that (`canDragonsHealFromBiting`) and fed 1 for prey that isn't a player,
/// and let go. True when its data changed.
fn hold_prey(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, data: &mut DragonData, c: &mut Combat) -> bool {
    let Some(id) = c.prey else { return false };
    let alive = host.entity(id).and_then(|e| host.living(e)).and_then(|l| l.alive(&*host)) == Some(true);
    if !alive {
        release(host, entity, c);
        return false;
    }
    // `updatePreyInMouth`: while it holds prey its animation is the shake, started over if anything
    // else (a roar) took its place.
    if data.anim != anim::SHAKE_PREY {
        set_anim(data, c, anim::SHAKE_PREY);
    }
    let Some(prey) = host.entity(id) else {
        c.prey = None;
        return false;
    };
    let t = c.anim_tick as f32;
    if t > 55.0 {
        let damage = attack_damage(&*host, living) * 2.0;
        let is_player = prey.uuid(host).and_then(|u| host.player(u)).is_some();
        if own_hit(host, entity, prey, damage) {
            let _ = living.heal(host, damage * 0.5);
        }
        release(host, entity, c);
        if !is_player {
            data.hunger = (data.hunger + 1).min(100);
            return true;
        }
        return false;
    }
    let Some(at) = entity.position(&*host) else { return false };
    let yaw = entity.rotation(&*host).map_or(0.0, |r| r[0]);
    let body = entity.body_yaw(&*host).unwrap_or(yaw);
    let rs = data.render_size();
    let m0 = t - 25.0;
    let m1 = if t > 25.0 && t < 55.0 { 8.0 * (std::f32::consts::PI + m0 * 0.25).sin().clamp(-0.8, 0.8) } else { 0.0 };
    let m2 = if t > 30.0 { 10.0 } else { (t - 20.0).max(0.0) };
    let radius = 0.75 * (0.6 * rs / 3.0) * -3.0;
    let angle = 0.017_453_292_5 * body + 3.15 + (m1 * 2.0) * 0.015;
    let x = radius * (std::f32::consts::PI + angle).sin();
    let z = radius * angle.cos();
    let y = if m2 == 0.0 { 0.0 } else { 0.035 * (rs / 3.0 + m2 * 0.5 * (rs / 3.0)) };
    let to = [at[0] + x as f64, at[1] + y as f64, at[2] + z as f64];
    let _ = prey.teleport_to(host, to, None);
    let _ = prey.set_velocity(host, [0.0; 3]);
    false
}

/// `spawnItemCrackParticles`: 15 of the item's particles at its head, each with its own speed.
pub fn crumbs(host: &mut dyn ServerHost, entity: EntityRef, item: &str, render_size: f32, rng: &mut u64) {
    let Some(&key) = ITEM_PARTICLE.get() else { return };
    let (Some(level), Some(head)) = (entity.level(&*host), super::life::head_position(&*host, entity, render_size)) else { return };
    let Some(stack) = mod_api::Identifier::parse(item).ok().and_then(|id| host.item_key(&id)).and_then(|k| ItemStack::new(k, 1)) else { return };
    let mut options = ParticleOptions::simple(key);
    options.item_stack = Some(stack);
    for _ in 0..15 {
        let mut gauss = || {
            let (u1, u2) = (unit(rng).max(1e-12), unit(rng));
            (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos()
        };
        let speed = [gauss() * 0.07, gauss() * 0.07, gauss() * 0.07];
        // `sendParticles(option, x, y, z, 1, dx, dy, dz, 0.1)`: one particle, its offsets the spread.
        let _ = level.send_particles(host, &options, None, head, speed, 0.1, 1);
    }
}
