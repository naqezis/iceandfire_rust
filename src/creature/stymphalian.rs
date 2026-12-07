//! Stymphalian birds (`EntityStymphalianBird`, the `StymphalianBirdAI*` goals,
//! `StymphalianBirdFlock`, `ModelStymphalianBird`, `RenderStymphalianBird`), the bronze-feathered
//! hunters of the swamps, their feathers (`EntityStymphalianFeather`) and the feather bundle
//! (`ItemStymphalianFeatherBundle`).
//!
//! Birds keep together in flocks round a leader. They peck what they reach and loose volleys of
//! feathers from the air at what they hunt (players not in creative, villagers, golems).
//! Whoever kills one is its flock's victor: the birds never hunt that player again and flee them
//! on sight.
//!
//! It copies the zombie (a monster), with a stone button on its head against the sun as the
//! port's zombie-born creatures have. The template's strike only starts the peck, which hurts on
//! its seventh tick. It flies as Ice and Fire's bird does: pushes on its motion under the usual
//! gravity, towards the place in the air it wants. Its feathers fly as vanilla arrows carrying
//! the feather item.
use super::{flag, set_goals, stack, CreatureData, CREATURE};
use crate::anim::Anim;
use crate::models::{stymphalian_bird as model, stymphalian_bird_anim as tables};
use crate::tabula;
use mod_api::{
    BlockEntityDrawContext, ClientHost, ClipBlock, ClipFluid, Compound, EntityRef, EntityRenderState, EntityRenderer,
    EquipmentSlot, GoalSpec, HostSide, Holder, InteractionResult, ItemPart, LevelRef, LivingRef, MobFilter, MobRef,
    ModelPart, ServerHost, SoundSource, Tag, UseItemEvent,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

pub const TYPE: &str = "iceandfire:stymphalian_bird";
/// `sized(1.3F, 1.2F)`, its eyes at 0.85 of its height.
pub const SIZE: [f32; 3] = [1.3, 1.2, 1.2 * 0.85];
/// The zombie's box (0.6 x 1.95) to the client, times this.
pub const PICK_SCALE: f64 = 0.8;
pub const FEATHER: &str = "iceandfire:stymphalian_bird_feather";
pub const BUNDLE: &str = "iceandfire:stymphalian_feather_bundle";
/// `stymphalianBirdFlockLength`.
const FLOCK_LENGTH: f64 = 40.0;
/// `stymphalianBirdFlightHeight`.
const FLIGHT_HEIGHT: i32 = 80;
/// `stymphalianBirdFeatherAttackStength`.
const FEATHER_DAMAGE: f64 = 1.0;
/// The kinds it hunts besides players (`AbstractVillager`, `AbstractGolem`).
const PREY: [&str; 6] = [
    "minecraft:villager",
    "minecraft:wandering_trader",
    "minecraft:iron_golem",
    "minecraft:snow_golem",
    "minecraft:copper_golem",
    "minecraft:shulker",
];

/// Its animations (`getAnimations`), in [`CreatureData::anim`]'s low bits.
mod anim_id {
    pub const PECK: u8 = 1;
    pub const SHOOT: u8 = 2;
    pub const SPEAK: u8 = 3;
}

fn anim_length(id: u8) -> u32 {
    match id {
        anim_id::PECK => 20,
        anim_id::SHOOT => 30,
        anim_id::SPEAK => 10,
        _ => 0,
    }
}

/// Its own fields (`EntityStymphalianBird`'s and its air-target goal's).
struct Brain {
    rng: u64,
    anim: u8,
    anim_tick: u32,
    /// `isFlying` (the `Flying` flag, kept in [`flag::FLYING`] too).
    flying: bool,
    /// `flyProgress`, 0 to 20.
    fly_progress: f32,
    /// `airTarget`.
    air_target: Option<[i32; 3]>,
    /// `StymphalianBirdAIAirTarget` runs.
    air_goal: bool,
    /// Its flock, by the id of the bird that began it.
    flock: Option<u32>,
    fly_ticks: u32,
    launch_ticks: u32,
    /// `aiFlightLaunch`.
    launch: bool,
    /// `airBorneCounter`.
    air_borne: u32,
    /// The target it had last tick (a leader calls its flock to a new one).
    target: u32,
}

impl Brain {
    fn new(id: u32) -> Self {
        Brain {
            rng: mix(id as u64 ^ 0x5713_9B1D) | 1,
            anim: 0,
            anim_tick: 0,
            flying: false,
            fly_progress: 0.0,
            air_target: None,
            air_goal: false,
            flock: None,
            fly_ticks: 0,
            launch_ticks: 0,
            launch: false,
            air_borne: 0,
            target: 0,
        }
    }
}

/// `StymphalianBirdFlock`: its leader and its members (the leader among them).
struct Flock {
    leader: u32,
    members: Vec<u32>,
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static FLOCKS: LazyLock<Mutex<HashMap<u32, Flock>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Birds whose template struck this tick: the strike is their peck.
static PECKS: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// The peck's own blow is under way.
static OWN_HIT: AtomicBool = AtomicBool::new(false);
/// The feathers in flight or stuck: (born game time, a bird's).
static FEATHERS: LazyLock<Mutex<HashMap<u32, (i64, bool)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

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

fn centre(p: [i32; 3]) -> [f64; 3] {
    [p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5]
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

fn is_air(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level
        .block_state(host, pos)
        .and_then(|s| host.block_state_string(s))
        .is_some_and(|s| matches!(s.split('[').next(), Some("minecraft:air" | "minecraft:cave_air" | "minecraft:void_air")))
}

/// `isTargetBlocked`: whether the line from `at` to the bird's eyes is clear (Ice and Fire's
/// name says the opposite of what it tests).
fn clear_line(host: &dyn ServerHost, level: LevelRef, at: [f64; 3], eye: [f64; 3]) -> bool {
    level.clip(host, at, eye, ClipBlock::Collider, ClipFluid::None).is_none_or(|h| h.miss)
}

fn start_anim(data: &mut CreatureData, brain: &mut Brain, id: u8, now: i64) {
    let counter = (data.anim >> 4).wrapping_add(1) & 15;
    data.anim = (counter << 4) | id;
    data.anim_at = now;
    brain.anim = id;
    brain.anim_tick = 0;
}

/// A bird joined its level: the zombie's setup undone the first time; each time its goals, the
/// button against the sun, kept for good.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    let mut brain = Brain::new(id);
    if data.ready == 0 {
        data.ready = 1;
        super::undo_zombie_setup(host, living);
        let mut nbt = Compound::new();
        let mut chances = Compound::new();
        chances.insert("head".into(), Tag::Float(0f32.to_bits()));
        nbt.insert("drop_chances".into(), Tag::Compound(chances));
        let _ = entity.merge_nbt(host, nbt);
    }
    brain.flying = data.has(flag::FLYING);
    let _ = mob.set_baby(host, false);
    let _ = mob.set_can_pick_up_loot(host, false);
    let _ = mob.set_persistence_required(host);
    let _ = living.set_attribute_base(host, "minecraft:scale", PICK_SCALE);
    if living.equipment(&*host, EquipmentSlot::Head).is_none()
        && let Some(button) = stack(&*host, "minecraft:stone_button", 1)
    {
        let _ = living.set_equipment(host, EquipmentSlot::Head, Some(button));
    }
    let prey = MobFilter::Species(PREY.iter().map(|s| s.to_string()).collect());
    set_goals(
        host,
        mob,
        &[
            (1, GoalSpec::Float),
            (3, GoalSpec::MeleeAttack { speed: 1.5, follow_unseen: false }),
            (5, GoalSpec::Stroll { speed: 1.0, interval: 120, water_avoiding: Some(0.001), swim: false, flying: false }),
            (7, GoalSpec::LookAtPlayer { range: 6.0, probability: 0.02, only_horizontal: false, mobs: true, only: None }),
            (8, GoalSpec::RandomLookAround),
        ],
        &[
            (1, GoalSpec::HurtByTarget { alert: false }),
            (2, GoalSpec::NearestTarget { prey: MobFilter::Player, must_see: true, must_reach: false, interval: 1 }),
            (2, GoalSpec::NearestTarget { prey, must_see: true, must_reach: false, interval: 1 }),
        ],
    );
    let _ = CREATURE.set(host, Holder::Entity(id), data);
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
}

/// A bird is gone: out of its flock (a new leader is drawn at the flock's next update).
pub fn forget(id: u32) {
    let flock = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id).and_then(|b| b.flock);
    if let Some(f) = flock {
        let mut flocks = FLOCKS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(fl) = flocks.get_mut(&f) {
            fl.members.retain(|m| *m != id);
            if fl.members.is_empty() {
                flocks.remove(&f);
            }
        }
    }
}

pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    FLOCKS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    PECKS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    FEATHERS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// Whether a hit is a bird template's own strike (`MeleeAttackGoal`'s `doHurtTarget`), which
/// only starts its peck: true to cancel it.
pub fn incoming(damage_type: &str, causing: i32) -> bool {
    if causing <= 0 || damage_type != "minecraft:mob_attack" || OWN_HIT.load(Ordering::SeqCst) {
        return false;
    }
    let id = causing as u32;
    if !BRAINS.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&id) {
        return false;
    }
    PECKS.lock().unwrap_or_else(|p| p.into_inner()).push(id);
    true
}

/// `checkFallDamage`, `fall`: no fall damage.
pub fn immune(damage_type: &str) -> bool {
    damage_type.ends_with("fall")
}

/// The player this bird's flock fears (`getVictor`: a player only).
fn victor(host: &dyn ServerHost, data: &CreatureData) -> Option<EntityRef> {
    (data.commander != 0).then(|| host.player(data.commander)).flatten().map(|p| p.entity())
}

/// One tick of a bird, before its template's (`aiStep` and the goals of its own).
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
    if data.ready == 0 || living.health(&*host).is_none_or(|h| h <= 0.0) {
        return;
    }
    // `tick`: none in peace.
    if level.difficulty(&*host) == Some("peaceful") {
        let _ = entity.discard(host);
        return;
    }
    let before = data.clone();
    let now = level.game_time(&*host).unwrap_or(0);
    let on_ground = entity.on_ground(&*host).unwrap_or(true);
    if brain.anim != 0 {
        brain.anim_tick += 1;
        if brain.anim_tick >= anim_length(brain.anim) {
            brain.anim = 0;
            brain.anim_tick = 0;
        }
    }
    // `doHurtTarget`: the template's strike starts the peck.
    let struck = {
        let mut pecks = PECKS.lock().unwrap_or_else(|p| p.into_inner());
        let had = pecks.contains(&id);
        pecks.retain(|p| *p != id);
        had
    };
    if struck && brain.anim == 0 {
        start_anim(&mut data, brain, anim_id::PECK, now);
    }
    // `aiStep`: no creative player and never the victor as a target.
    let victor = victor(&*host, &data);
    let mut target = mob.target(&*host).filter(|t| t.health(&*host).is_some_and(|h| h > 0.0));
    // Without AI (`Mob.isNoAi`) no goal runs: it keeps nobody to fight.
    if mob.no_ai(&*host) == Some(true) && target.is_some() {
        let _ = mob.set_target(host, None);
        target = None;
    }
    if let Some(t) = target {
        let creative = t
            .entity()
            .uuid(host)
            .and_then(|u| host.player(u))
            .is_some_and(|p| p.entity().id() == t.entity().id() && p.is_creative(&*host).unwrap_or(false));
        if creative || victor.is_some_and(|v| v.id() == t.entity().id()) {
            let _ = mob.set_target(host, None);
            target = None;
        }
    }
    flock_step(host, id, entity, mob, brain, pos, on_ground, target);
    // A leader's new target is its flock's (`onLeaderAttack`).
    let target_id = target.map_or(0, |t| t.entity().id());
    if target_id != 0 && target_id != brain.target && leads(id, brain) {
        call_flock(host, id, brain, target.expect("target"));
    }
    brain.target = target_id;
    if let Some(t) = target {
        attack(host, entity, living, &mut data, brain, pos, on_ground, t, now);
    }
    // The pose's flight (`flyProgress`).
    let pose_flying = brain.flying && !on_ground || brain.air_borne > 10 || brain.anim == anim_id::SHOOT;
    if pose_flying && brain.fly_progress < 20.0 {
        brain.fly_progress += 1.0;
    } else if !pose_flying && brain.fly_progress > 0.0 {
        brain.fly_progress -= 1.0;
    }
    if !brain.flying && brain.air_target.is_some() && on_ground {
        brain.air_target = None;
    }
    if brain.flying && target.is_none() {
        fly_around(host, entity, brain, pos, id);
    } else if target.is_some() {
        fly_towards_target(host, entity, brain, pos, id);
    }
    // The flag, in Ice and Fire's order.
    let shooting = brain.anim == anim_id::SHOOT;
    if wants_to_land(id, brain) && !brain.launch && !shooting {
        brain.flying = false;
        brain.air_target = None;
    }
    let in_liquid = entity.is_in_water(&*host).unwrap_or(false) || entity.is_in_lava(&*host).unwrap_or(false);
    if !in_liquid && !brain.flying {
        // `isFree(0, 0, 0)`: nothing in its box, no liquid.
        brain.flying = true;
        brain.launch_ticks = 0;
        brain.fly_ticks = 0;
        brain.launch = true;
    }
    if on_ground && brain.flying && !brain.launch && !shooting {
        brain.flying = false;
        brain.air_target = None;
    }
    let ridden = entity.passengers(&*host).is_some_and(|p| !p.is_empty());
    if (brain.flock.is_none() || leads(id, brain)) && int(&mut brain.rng, 100) == 0 && !brain.flying && !ridden && on_ground {
        brain.flying = true;
        brain.launch_ticks = 0;
        brain.fly_ticks = 0;
        brain.launch = true;
    }
    if brain.launch && brain.launch_ticks < 40 {
        brain.launch_ticks += 1;
    } else {
        brain.launch_ticks = 0;
        brain.launch = false;
    }
    brain.fly_ticks = if brain.flying { brain.fly_ticks + 1 } else { 0 };
    brain.air_borne = if on_ground { 0 } else { brain.air_borne + 1 };
    if shooting && !brain.flying {
        brain.flying = true;
        brain.launch = true;
    }
    // Its own goals: fleeing the victor (2) and the place in the air (6).
    flee(host, entity, living, mob, brain, pos, victor);
    air_goal(host, entity, brain, level, pos, id, target);
    data.set(flag::FLYING, brain.flying);
    // The pose's flight, for the client (which can't tell whether a mob stands on the ground).
    data.set(flag::OVER_AIR, pose_flying);
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
}

/// Whether `id` leads its flock.
fn leads(id: u32, brain: &Brain) -> bool {
    brain.flock.is_some_and(|f| FLOCKS.lock().unwrap_or_else(|p| p.into_inner()).get(&f).is_some_and(|fl| fl.leader == id))
}

/// Its flock's leader (other than itself), if it is a member.
fn leader_of(id: u32, brain: &Brain) -> Option<u32> {
    let f = brain.flock?;
    let leader = FLOCKS.lock().unwrap_or_else(|p| p.into_inner()).get(&f)?.leader;
    (leader != id).then_some(leader)
}

/// `doesWantToLand`: a member as its leader does; else after 500 ticks in the air, or 40 with
/// the pose landed.
fn wants_to_land(id: u32, brain: &Brain) -> bool {
    if let Some(leader) = leader_of(id, brain)
        && let Some(l) = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get(&leader)
    {
        return l.fly_ticks > 500 || l.fly_ticks > 40 && l.fly_progress == 0.0;
    }
    brain.fly_ticks > 500 || brain.fly_ticks > 40 && brain.fly_progress == 0.0
}

/// The flock's part of `aiStep`: join or begin one; a member flies to a far leader and lands
/// with it; the flock's update draws a new leader for a dead one.
#[allow(clippy::too_many_arguments)]
fn flock_step(
    host: &mut dyn ServerHost,
    id: u32,
    entity: EntityRef,
    mob: MobRef,
    brain: &mut Brain,
    pos: [f64; 3],
    on_ground: bool,
    _target: Option<LivingRef>,
) {
    let Some(level) = entity.level(&*host) else { return };
    match brain.flock {
        None => {
            // `getNearbyFlock`: a bird within 40 (10 up and down) that has one.
            let lo = [pos[0] - FLOCK_LENGTH, pos[1] - 10.0, pos[2] - FLOCK_LENGTH];
            let hi = [pos[0] + 1.0 + FLOCK_LENGTH, pos[1] + 11.0, pos[2] + 1.0 + FLOCK_LENGTH];
            let near: Vec<u32> = level
                .entities_in(&*host, lo, hi)
                .unwrap_or_default()
                .into_iter()
                .filter(|e| e.id() != id && e.kind(&*host).is_some_and(|k| k.id(&*host) == TYPE))
                .map(|e| e.id())
                .collect();
            let found = {
                let brains = BRAINS.lock().unwrap_or_else(|p| p.into_inner());
                near.iter().find_map(|n| brains.get(n).and_then(|b| b.flock))
            };
            let mut flocks = FLOCKS.lock().unwrap_or_else(|p| p.into_inner());
            match found.filter(|f| flocks.contains_key(f)) {
                Some(f) => {
                    if let Some(fl) = flocks.get_mut(&f) {
                        fl.members.push(id);
                    }
                    brain.flock = Some(f);
                }
                None => {
                    flocks.insert(id, Flock { leader: id, members: vec![id] });
                    brain.flock = Some(id);
                }
            }
        }
        Some(f) => {
            if let Some(leader) = leader_of(id, brain)
                && let Some(le) = host.entity(leader)
                && let Some(lp) = le.position(&*host)
            {
                let d = dist2(pos, lp);
                let leader_flying = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get(&leader).is_some_and(|b| b.flying);
                if d > 360.0 {
                    brain.flying = true;
                    let _ = mob.stop(host);
                    brain.air_target = Some(leader_air_target(host, leader));
                    brain.launch = false;
                } else if !leader_flying {
                    brain.flying = false;
                    brain.air_target = None;
                    brain.launch = false;
                }
                if on_ground && d < 40.0 && brain.anim != anim_id::SHOOT {
                    brain.flying = false;
                }
            }
            // `update`: a dead or lost leader gives way to a member drawn at random.
            let mut flocks = FLOCKS.lock().unwrap_or_else(|p| p.into_inner());
            if let Some(fl) = flocks.get_mut(&f) {
                let alive = host.entity(fl.leader).is_some();
                if !alive && !fl.members.is_empty() {
                    let i = int(&mut brain.rng, fl.members.len() as i64) as usize;
                    fl.leader = fl.members[i];
                }
            } else {
                brain.flock = None;
            }
        }
    }
}

/// `onLeaderAttack`: the members with no target take the leader's.
fn call_flock(host: &mut dyn ServerHost, id: u32, brain: &Brain, target: LivingRef) {
    let Some(f) = brain.flock else { return };
    let members: Vec<u32> = FLOCKS.lock().unwrap_or_else(|p| p.into_inner()).get(&f).map(|fl| fl.members.clone()).unwrap_or_default();
    for m in members {
        if m == id {
            continue;
        }
        if let Some(mm) = host.entity(m).and_then(|e| host.mob(e))
            && mm.target(&*host).is_none()
        {
            let _ = mm.set_target(host, Some(target));
        }
    }
}

/// `getNearbyAirTarget(leader)` for a member far from its leader: the leader's target's eyes, or
/// a place in the leader's view, or where the leader is.
fn leader_air_target(host: &mut dyn ServerHost, leader: u32) -> [i32; 3] {
    let Some(le) = host.entity(leader) else { return [0, 0, 0] };
    let lp = le.position(&*host).unwrap_or([0.0; 3]);
    let here = [lp[0].floor() as i32, lp[1].floor() as i32, lp[2].floor() as i32];
    if let Some(t) = host.mob(le).and_then(|m| m.target(&*host)) {
        return target_eyes(host, t).unwrap_or(here);
    }
    let taken = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&leader);
    let Some(mut lb) = taken else { return here };
    let spot = le.level(&*host).and_then(|level| block_in_view(host, le, level, &mut lb, lp, leader));
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(leader, lb);
    match (spot, le.level(&*host)) {
        (Some(p), Some(level)) if is_air(&*host, level, p) => p,
        _ => here,
    }
}

/// `BlockPos.containing(target.getBlockX(), target.getY() + target.getEyeHeight(), target.getBlockZ())`.
fn target_eyes(host: &dyn ServerHost, t: LivingRef) -> Option<[i32; 3]> {
    let tp = t.entity().position(host)?;
    let eye = t.entity().eye_height(host).unwrap_or(1.62);
    Some([tp[0].floor() as i32, (tp[1] + eye).floor() as i32, tp[2].floor() as i32])
}

/// `MOTION_BLOCKING_NO_LEAVES` at a column: the first place above its top block that stops
/// motion or holds a liquid, leaves left out, searched from 40 above `from_y` to 64 below.
fn ground_y(host: &dyn ServerHost, level: LevelRef, x: i32, z: i32, from_y: i32) -> i32 {
    for y in (from_y - 64..=from_y + 40).rev() {
        let Some(s) = level.block_state(host, [x, y, z]) else { continue };
        let name = host.block_state_string(s).unwrap_or_default();
        let id = name.split('[').next().unwrap_or("");
        if matches!(id, "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air") || id.ends_with("leaves") {
            continue;
        }
        let blocks = level.block_shape(host, s, [x, y, z], mod_api::BlockShapeKind::Collision).is_some_and(|b| !b.is_empty());
        if blocks || id.contains("water") || id.contains("lava") {
            return y + 1;
        }
    }
    from_y - 64
}

/// `getStymphalianFlockDirection`: towards its leader, or the leader's way when it is close.
fn flock_direction(host: &dyn ServerHost, id: u32, brain: &Brain, entity: EntityRef, pos: [f64; 3]) -> Option<f32> {
    let leader = leader_of(id, brain)?;
    let le = host.entity(leader)?;
    let lp = le.position(host)?;
    let yaw = entity.rotation(host).map_or(0.0, |r| r[0]);
    if dist2(pos, lp) > 2.0 {
        let f = ((lp[2] - pos[2]).atan2(lp[0] - pos[0]).to_degrees() - 90.0) as f32;
        Some(yaw + wrap(f - yaw))
    } else {
        le.body_yaw(host)
    }
}

/// `DragonUtils.getBlockInViewStymphalian`: a place behind or beside it (towards its leader for
/// a member), high over low ground or a little above itself, taken only when it is more than √6
/// away and the line to it is blocked.
fn block_in_view(host: &dyn ServerHost, entity: EntityRef, level: LevelRef, brain: &mut Brain, pos: [f64; 3], id: u32) -> Option<[i32; 3]> {
    let radius = 0.75f32 * (0.7 * 6.0) * -3.0 - int(&mut brain.rng, 24) as f32;
    let neg = if next(&mut brain.rng) & 1 == 0 { 1.0 } else { -1.0 };
    let yaw = flock_direction(host, id, brain, entity, pos).unwrap_or_else(|| entity.body_yaw(host).unwrap_or(0.0));
    let angle = 0.017_453_292_f32 * yaw + 3.15 + unit(&mut brain.rng) as f32 * neg;
    let extra_x = (radius * (std::f32::consts::PI + angle).sin()) as f64;
    let extra_z = (radius * angle.cos()) as f64;
    let (x, z) = ((pos[0] + extra_x).floor() as i32, (pos[2] + extra_z).floor() as i32);
    let ground = ground_y(host, level, x, z, pos[1].floor() as i32);
    let from_ground = pos[1] as i32 - ground;
    let flight = FLIGHT_HEIGHT.min(ground + int(&mut brain.rng, 16) as i32);
    let y = if from_ground > 16 { flight } else { pos[1] as i32 + int(&mut brain.rng, 16) as i32 + 1 };
    let spot = [x, y, z];
    let eye = entity.eye_position(host)?;
    let c = centre(spot);
    let far = ((pos[0] - c[0]).powi(2) + (pos[1] - c[1]).powi(2) + (pos[2] - c[2]).powi(2)) as f32 > 6.0;
    (far && !clear_line(host, level, c, eye)).then_some(spot)
}

/// `getNearbyAirTarget` for this bird: its target's eyes, else a place in its view, else (a
/// leader first sends its flock on) where it is.
fn nearby_air_target(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    level: LevelRef,
    brain: &mut Brain,
    pos: [f64; 3],
    id: u32,
    target: Option<LivingRef>,
) -> [i32; 3] {
    let here = [pos[0].floor() as i32, pos[1].floor() as i32, pos[2].floor() as i32];
    if let Some(t) = target {
        return target_eyes(&*host, t).unwrap_or(here);
    }
    if let Some(p) = block_in_view(&*host, entity, level, brain, pos, id)
        && is_air(&*host, level, p)
    {
        return p;
    }
    if leads(id, brain) {
        set_flock_target(host, id, brain);
    }
    here
}

/// `StymphalianBirdFlock.setTarget`: every member but the leader takes a new place in the air.
fn set_flock_target(host: &mut dyn ServerHost, id: u32, brain: &Brain) {
    let Some(f) = brain.flock else { return };
    let members: Vec<u32> = FLOCKS.lock().unwrap_or_else(|p| p.into_inner()).get(&f).map(|fl| fl.members.clone()).unwrap_or_default();
    for m in members {
        if m == id {
            continue;
        }
        let Some(me) = host.entity(m) else { continue };
        let (Some(level), Some(mp)) = (me.level(&*host), me.position(&*host)) else { continue };
        let target = host.mob(me).and_then(|mm| mm.target(&*host));
        let taken = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&m);
        let Some(mut mb) = taken else { continue };
        let here = [mp[0].floor() as i32, mp[1].floor() as i32, mp[2].floor() as i32];
        let spot = match target {
            Some(t) => target_eyes(&*host, t).unwrap_or(here),
            None => block_in_view(&*host, me, level, &mut mb, mp, m).filter(|p| is_air(&*host, level, *p)).unwrap_or(here),
        };
        mb.air_target = Some(spot);
        BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(m, mb);
    }
}

/// `StymphalianBirdAIAirTarget`: while it flies and doesn't want to land, a place in the air;
/// one it can see straight to is dropped (`isTargetBlocked`) before a new one is found.
fn air_goal(host: &mut dyn ServerHost, entity: EntityRef, brain: &mut Brain, level: LevelRef, pos: [f64; 3], id: u32, target: Option<LivingRef>) {
    if brain.air_goal && (!brain.flying || brain.air_target.is_none()) {
        brain.air_goal = false;
    }
    if brain.air_goal || !brain.flying || wants_to_land(id, brain) {
        return;
    }
    if let (Some(t), Some(eye)) = (brain.air_target, entity.eye_position(&*host))
        && clear_line(&*host, level, centre(t), eye)
    {
        brain.air_target = None;
    }
    if brain.air_target.is_none() {
        brain.air_target = Some(nearby_air_target(host, entity, level, brain, pos, id, target));
        brain.air_goal = true;
    }
}

fn target_in_air(host: &dyn ServerHost, level: LevelRef, brain: &Brain) -> bool {
    brain.air_target.is_some_and(|t| is_air(host, level, t))
}

/// `flyAround`: towards its place in the air, dropped when it is no longer air or after 6000
/// ticks of flight.
fn fly_around(host: &mut dyn ServerHost, entity: EntityRef, brain: &mut Brain, pos: [f64; 3], id: u32) {
    let Some(level) = entity.level(&*host) else { return };
    if brain.air_target.is_some() && brain.flying {
        if !target_in_air(&*host, level, brain) || brain.fly_ticks > 6000 {
            brain.air_target = None;
        }
        fly_towards_target(host, entity, brain, pos, id);
    }
}

/// `getFlySpeed`: 2, 4 for a member far from its leader, a twentieth across while it shoots.
fn fly_speed(host: &dyn ServerHost, id: u32, brain: &Brain, pos: [f64; 3], up: bool) -> f64 {
    let mut speed = 2.0;
    if let Some(leader) = leader_of(id, brain)
        && let Some(lp) = host.entity(leader).and_then(|e| e.position(host))
        && dist2(pos, lp) > 10.0
    {
        speed = 4.0;
    }
    if brain.anim == anim_id::SHOOT && !up {
        speed *= 0.05;
    }
    speed
}

/// `flyTowardsTarget`: its motion pushed towards half a block a tick along each axis to its
/// place, turned to its course; there and wanting to land, it lands.
fn fly_towards_target(host: &mut dyn ServerHost, entity: EntityRef, brain: &mut Brain, pos: [f64; 3], id: u32) {
    let Some(level) = entity.level(&*host) else { return };
    let in_air = target_in_air(&*host, level, brain);
    let flat = |t: [i32; 3]| ((pos[0] - t[0] as f64).powi(2) + (pos[2] - t[2] as f64).powi(2)) as f32;
    match brain.air_target {
        Some(t) if in_air && brain.flying && flat(t) > 3.0 => {
            let v = entity.velocity(&*host).unwrap_or([0.0; 3]);
            let d = [t[0] as f64 + 0.5 - pos[0], (t[1] as f64).min(256.0) + 1.0 - pos[1], t[2] as f64 + 0.5 - pos[2]];
            let across = fly_speed(&*host, id, brain, pos, false);
            let up = fly_speed(&*host, id, brain, pos, true);
            let nv = [
                v[0] + (d[0].signum() * 0.5 - v[0]) * 0.100_000_000_372_529 * across,
                v[1] + (d[1].signum() * 0.5 - v[1]) * 0.100_000_000_372_529 * up,
                v[2] + (d[2].signum() * 0.5 - v[2]) * 0.100_000_000_372_529 * across,
            ];
            let _ = entity.set_velocity(host, nv);
            let angle = (nv[2].atan2(nv[0]).to_degrees() - 90.0) as f32;
            let yaw = entity.rotation(&*host).map_or(0.0, |r| r[0]);
            let pitch = entity.rotation(&*host).map_or(0.0, |r| r[1]);
            let _ = entity.set_rotation(host, yaw + wrap(angle - yaw), pitch);
        }
        _ => brain.air_target = None,
    }
    if let Some(t) = brain.air_target
        && target_in_air(&*host, level, brain)
        && brain.flying
        && flat(t) < 3.0
        && wants_to_land(id, brain)
    {
        brain.flying = false;
    }
}

/// The attack of `aiStep`: the peck's blow at its seventh tick; at a distance the volley,
/// rising to loose it, four feathers at its seventh and fourteenth ticks.
#[allow(clippy::too_many_arguments)]
fn attack(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    data: &mut CreatureData,
    brain: &mut Brain,
    pos: [f64; 3],
    on_ground: bool,
    t: LivingRef,
    now: i64,
) {
    let Some(tp) = t.entity().position(&*host) else { return };
    let d = dist2(pos, tp);
    if brain.anim == anim_id::PECK && brain.anim_tick == 7 {
        if d < 1.5 {
            let damage = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(6.0).floor() as f32;
            OWN_HIT.store(true, Ordering::SeqCst);
            let _ = t.entity().hurt(host, "minecraft:mob_attack", damage, Some(entity), Some(entity));
            OWN_HIT.store(false, Ordering::SeqCst);
        }
        if on_ground {
            brain.flying = false;
        }
    }
    if brain.anim != anim_id::PECK && brain.anim != anim_id::SHOOT && d > 3.0 && d < 225.0 {
        start_anim(data, brain, anim_id::SHOOT, now);
    }
    if brain.anim != anim_id::SHOOT {
        return;
    }
    // `lookAt(target, 360, 360)`, then the body's way while it flies.
    if let (Some(eye), Some(teye)) = (entity.eye_position(&*host), t.entity().eye_position(&*host)) {
        let (dx, dy, dz) = (teye[0] - eye[0], teye[1] - eye[1], teye[2] - eye[2]);
        let yaw = (dz.atan2(dx).to_degrees() - 90.0) as f32;
        let pitch = (-(dy.atan2((dx * dx + dz * dz).sqrt()).to_degrees())) as f32;
        let _ = entity.set_rotation(host, yaw, pitch);
    }
    if !brain.flying {
        brain.flying = true;
        return;
    }
    let body = entity.body_yaw(&*host).unwrap_or(0.0);
    let pitch = entity.rotation(&*host).map_or(0.0, |r| r[1]);
    let _ = entity.set_rotation(host, body, pitch);
    if brain.anim_tick != 7 && brain.anim_tick != 14 {
        return;
    }
    let Some(level) = entity.level(&*host) else { return };
    if !clear_line(&*host, level, tp, pos) {
        return;
    }
    let _ = level.play_sound(host, "iceandfire:stymphalian_bird_attack", pos, SoundSource::Hostile, 1.0, 1.0);
    let difficulty = match level.difficulty(&*host) {
        Some("easy") => 1.0,
        Some("normal") => 2.0,
        Some("hard") => 3.0,
        _ => 0.0,
    };
    let target_feet = t.entity().bounding_box(&*host).map_or(tp[1], |b| b[0][1]);
    let owner = entity.uuid(host);
    for i in 0..4 {
        let a = ((body + 180.0 * (i % 2) as f32) as f64).to_radians();
        let wing = [pos[0] + 0.9 * a.cos(), pos[1] + 1.0, pos[2] + 0.9 * a.sin()];
        let (d0, d1, d2) = (tp[0] - wing[0], target_feet - wing[1], tp[2] - wing[2]);
        let d3 = (d0 * d0 + d2 * d2).sqrt();
        let motion = shoot(&mut brain.rng, [d0, d1 + d3 * 0.100_000_002_980_232_24, d2], 1.6, 14.0 - difficulty * 4.0);
        spawn_feather(host, level, wing, motion, owner, true);
        let pitch = 1.0 / (unit(&mut brain.rng) as f32 * 0.4 + 0.8);
        let _ = level.play_sound(host, "minecraft:entity.skeleton.shoot", pos, SoundSource::Hostile, 1.0, pitch);
    }
}

/// `Projectile.shoot`: the direction, scattered (`triangle(0, 0.0172275 * inaccuracy)` each way),
/// times the speed.
fn shoot(rng: &mut u64, dir: [f64; 3], speed: f64, inaccuracy: f64) -> [f64; 3] {
    let n = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt().max(1e-9);
    let spread = 0.017_227_5 * inaccuracy;
    let mut tri = || spread * (unit(rng) - unit(rng));
    [(dir[0] / n + tri()) * speed, (dir[1] / n + tri()) * speed, (dir[2] / n + tri()) * speed]
}

/// A feather (`EntityStymphalianFeather`): an arrow carrying the feather, of damage 1, that only a
/// player's may be picked up; gone after 100 ticks.
fn spawn_feather(host: &mut dyn ServerHost, level: LevelRef, at: [f64; 3], motion: [f64; 3], owner: Option<u128>, by_bird: bool) {
    let horizontal = (motion[0] * motion[0] + motion[2] * motion[2]).sqrt();
    let yaw = motion[0].atan2(motion[2]).to_degrees() as f32;
    let pitch = motion[1].atan2(horizontal).to_degrees() as f32;
    let mut nbt = Compound::new();
    nbt.insert("Motion".into(), Tag::List(motion.iter().map(|v| Tag::Double(v.to_bits())).collect()));
    nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(yaw.to_bits()), Tag::Float(pitch.to_bits())]));
    if let Some(u) = owner {
        nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(u).to_vec()));
    }
    nbt.insert("damage".into(), Tag::Double(FEATHER_DAMAGE.to_bits()));
    nbt.insert("pickup".into(), Tag::Byte(if by_bird { 0 } else { 1 }));
    let mut item = Compound::new();
    item.insert("id".into(), Tag::String(FEATHER.into()));
    item.insert("count".into(), Tag::Int(1));
    nbt.insert("item".into(), Tag::Compound(item));
    let dimension = level.dimension_id().to_string();
    let born = level.game_time(&*host).unwrap_or(0);
    if let Some(id) = host.summon(&dimension, "minecraft:arrow", at, nbt) {
        FEATHERS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, (born, by_bird));
    }
}

/// A saved arrow joined its level: a feather is gone 100 ticks later, its count begun again as
/// Ice and Fire's begins (`tickCount` isn't saved).
pub fn adopt_feather(host: &mut dyn ServerHost, id: u32) {
    let Some(e) = host.entity(id) else { return };
    let Some(nbt) = e.nbt(host) else { return };
    let item = match nbt.get(&"item".into()) {
        Some(Tag::Compound(c)) => match c.get(&"id".into()) {
            Some(Tag::String(s)) => s.to_string().unwrap_or_default(),
            _ => String::new(),
        },
        _ => String::new(),
    };
    if item != FEATHER {
        return;
    }
    let by_bird = matches!(nbt.get(&"pickup".into()), Some(Tag::Byte(0)));
    let born = e.level(&*host).and_then(|l| l.game_time(&*host)).unwrap_or(0);
    FEATHERS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, (born, by_bird));
}

/// An arrow meets something: a bird's feather goes through birds (`onHitEntity`). True to cancel
/// the impact.
pub fn feather_passes(host: &dyn ServerHost, projectile: u32, hit: Option<u32>) -> bool {
    let by_bird = FEATHERS.lock().unwrap_or_else(|p| p.into_inner()).get(&projectile).is_some_and(|f| f.1);
    by_bird
        && hit
            .and_then(|h| host.entity(h))
            .and_then(|e| e.kind(host))
            .is_some_and(|k| k.id(host) == TYPE)
}

/// The end of a server tick: feathers older than 100 ticks are gone.
pub fn tick_end(host: &mut dyn ServerHost) {
    let feathers: Vec<(u32, i64)> = FEATHERS.lock().unwrap_or_else(|p| p.into_inner()).iter().map(|(id, f)| (*id, f.0)).collect();
    for (id, born) in feathers {
        let Some(e) = host.entity(id) else {
            FEATHERS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            continue;
        };
        let now = e.level(&*host).and_then(|l| l.game_time(&*host)).unwrap_or(born);
        if now - born > 100 {
            let _ = e.discard(host);
            FEATHERS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
        }
    }
}

/// `StymphalianBirdAIFlee`: its victor, seen within 10 (3 up and down), sends it to a place away
/// from them, 3 above it, at speed 3.
#[allow(clippy::too_many_arguments)]
fn flee(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, brain: &mut Brain, pos: [f64; 3], victor: Option<EntityRef>) {
    let Some(v) = victor else { return };
    let (Some(vp), Some(level)) = (v.position(&*host), entity.level(&*host)) else { return };
    let [w, h] = entity.dimensions(&*host).unwrap_or([1.3, 1.2]);
    let near = (vp[0] - pos[0]).abs() <= 10.0 + w / 2.0 && (vp[2] - pos[2]).abs() <= 10.0 + w / 2.0 && vp[1] >= pos[1] - 3.0 && vp[1] <= pos[1] + h + 3.0;
    if !near || !living.has_line_of_sight(&*host, v).unwrap_or(false) {
        return;
    }
    if let Some(spot) = away(&*host, level, brain, pos, vp) {
        let at = [spot[0], spot[1] + 3.0, spot[2]];
        let _ = mob.set_wanted_position(host, at, 3.0);
        let _ = mob.look_at(host, at);
    }
}

/// `DefaultRandomPos.getPosAway(32, 7)`: a place up to 32 across and 7 up or down, farther from
/// `from` than the bird is, over ground.
fn away(host: &dyn ServerHost, level: LevelRef, brain: &mut Brain, pos: [f64; 3], from: [f64; 3]) -> Option<[f64; 3]> {
    let base = (pos[2] - from[2]).atan2(pos[0] - from[0]);
    for _ in 0..10 {
        let angle = base + (unit(&mut brain.rng) - 0.5) * std::f64::consts::PI;
        let reach = (unit(&mut brain.rng).sqrt() * 32.0).max(1.0);
        let x = (pos[0] + angle.cos() * reach).floor() as i32;
        let z = (pos[2] + angle.sin() * reach).floor() as i32;
        let y0 = pos[1].floor() as i32 + int(&mut brain.rng, 15) as i32 - 7;
        let mut y = y0;
        while y < y0 + 8 && !is_air(host, level, [x, y, z]) {
            y += 1;
        }
        if !is_air(host, level, [x, y, z]) || is_air(host, level, [x, y - 1, z]) {
            continue;
        }
        let spot = [x as f64 + 0.5, y as f64, z as f64 + 0.5];
        if dist2(spot, from) >= dist2(pos, from) {
            return Some(spot);
        }
    }
    None
}

/// A bird died (`die`): whoever killed it is its victor, and its flock's.
pub fn died(host: &mut dyn ServerHost, id: u32, causing: i32) {
    if causing > 0
        && let Some(killer) = host.entity(causing as u32)
        && host.living(killer).is_some()
        && let Some(uuid) = killer.uuid(host)
    {
        let flock = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get(&id).and_then(|b| b.flock);
        let mut birds = vec![id];
        if let Some(f) = flock {
            birds.extend(FLOCKS.lock().unwrap_or_else(|p| p.into_inner()).get(&f).map(|fl| fl.members.clone()).unwrap_or_default());
        }
        birds.sort_unstable();
        birds.dedup();
        for b in birds {
            if let Ok(mut d) = CREATURE.get(host, Holder::Entity(b))
                && d.commander != uuid
            {
                d.commander = uuid;
                let _ = CREATURE.set(host, Holder::Entity(b), d);
            }
        }
    }
    forget(id);
}

/// The feather bundle (`ItemStymphalianFeatherBundle.use`): eight feathers round the player,
/// level, every 45 degrees from where their head turns; the egg's throw; 15 ticks' rest; one
/// bundle used outside creative.
pub struct BundlePart;

#[mod_api::horizon_part]
impl ItemPart for BundlePart {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else { return Some(InteractionResult::Consume) };
        let Some(player) = host.player(event.player) else { return Some(InteractionResult::Consume) };
        let pe = player.entity();
        let (Some(level), Some(pos), Some(eye)) = (pe.level(&*host), pe.position(&*host), pe.eye_position(&*host)) else {
            return Some(InteractionResult::Consume);
        };
        let _ = level.play_sound(host, "minecraft:entity.egg.throw", pos, SoundSource::Players, 1.0, 1.0);
        let mut rotation = pe.head_yaw(&*host).unwrap_or(0.0);
        let mut rng = mix(level.game_time(&*host).unwrap_or(0) as u64 ^ pe.id() as u64) | 1;
        let own = pe.velocity(&*host).unwrap_or([0.0; 3]);
        let grounded = pe.on_ground(&*host).unwrap_or(true);
        for _ in 0..8 {
            rotation += 45.0;
            // `shootFromRotation(player, 0, rotation, 0, 1.5, 1)`, with the player's own movement.
            let y = (rotation as f64).to_radians();
            let mut motion = shoot(&mut rng, [-y.sin(), 0.0, y.cos()], 1.5, 1.0);
            motion[0] += own[0];
            motion[2] += own[2];
            if !grounded {
                motion[1] += own[1];
            }
            spawn_feather(host, level, [pos[0], eye[1] - 0.1, pos[2]], motion, Some(event.player), false);
        }
        let _ = player.set_item_cooldown(host, BUNDLE, 15);
        if !player.is_creative(&*host).unwrap_or(false)
            && let Some(l) = host.living(pe)
        {
            let _ = l.set_hand_item(host, event.hand, event.stack.clone().shrink(1));
        }
        Some(InteractionResult::Consume)
    }
}

// ---- the client --------------------------------------------------------------------------------

/// What the client keeps of each bird: its pose's flight and its current animation.
#[derive(Default)]
struct Look {
    fly_progress: f32,
    anim: u8,
    red: bool,
    speak_start: Option<f32>,
}

static LOOKS: LazyLock<Mutex<HashMap<u32, Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Each client tick: the flight in each bird's pose (`flyProgress`, a step a tick towards the
/// server's word on whether the pose flies).
pub fn client_tick(_host: &mut dyn ClientHost) {
    let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
    looks.retain(|id, _| super::seen(*id).is_some());
    for (id, look) in looks.iter_mut() {
        let data = super::seen(*id).unwrap_or_default();
        let flying = data.has(flag::OVER_AIR);
        if flying && look.fly_progress < 20.0 {
            look.fly_progress += 1.0;
        } else if !flying && look.fly_progress > 0.0 {
            look.fly_progress -= 1.0;
        }
    }
}

/// `ModelStymphalianBird.setupAnim`.
fn pose(walk: f32, amount: f32, age: f32, yaw: f32, pitch: f32, fly_progress: f32, anim: Option<(u8, f32)>) -> Vec<tabula::Pose> {
    use model::*;
    let mut a = Anim::new(&POSE);
    if let Some((id, t)) = anim {
        match id {
            anim_id::PECK => a.keyframes(&tables::PECK, t),
            anim_id::SPEAK => a.keyframes(&tables::SPEAK, t),
            anim_id::SHOOT => a.keyframes(&tables::SHOOT_ARROWS, t),
            _ => {}
        }
    }
    let (speed_walk, speed_idle, speed_fly) = (0.3, 0.05, 0.4);
    let (degree_walk, degree_idle, degree_fly) = (0.4, 0.5, 0.7);
    let neck = [NECK1, NECK2, HEADBASE];
    let feathers = [CREST1, CREST2, CREST3];
    let wing_left = [WINGL, WINGL2, WINGL3];
    let wing_right = [WINGR, WINGR2, WINGR3];
    a.face_target(yaw, pitch, 2.0, &[HEADBASE]);
    a.face_target(yaw, pitch, 2.0, &[NECK2]);
    let shooting = anim.is_some_and(|(id, _)| id == anim_id::SHOOT);
    if fly_progress > 0.0 {
        a.progress_rotations(&tables::FLY, fly_progress);
        let flap = speed_fly + if shooting { 0.25 } else { 0.0 };
        a.chain_flap(&wing_left, flap, -degree_fly * 0.5, 0.0, age, 1.0);
        a.chain_flap(&wing_right, flap, degree_fly * 0.5, 0.0, age, 1.0);
        if !shooting {
            a.chain_wave(&neck, speed_fly, degree_fly * 0.15, 4.0, age, 1.0);
            a.bob(BODY, speed_fly * 0.5, degree_fly * 2.5, true, age, 1.0);
            a.walk(BACKLEGL1, speed_fly, degree_fly * 0.15, true, 1.0, 0.2, age, 1.0);
            a.walk(BACKLEGR1, speed_fly, degree_fly * 0.15, false, 1.0, -0.2, age, 1.0);
        }
    } else {
        a.chain_wave(&neck, speed_idle, degree_idle * 0.15, 4.0, age, 1.0);
        a.chain_wave(&feathers, speed_idle, degree_idle * -0.1, 0.0, age, 1.0);
        a.walk(LOWERBODY, speed_idle, degree_idle * 0.1, false, 0.0, 0.1, age, 1.0);
        a.walk(BODY, speed_idle, degree_idle * 0.05, true, 1.0, 0.0, age, 1.0);
        a.walk(BACKLEGR1, speed_idle, degree_idle * -0.1, false, 0.0, 0.1, age, 1.0);
        a.walk(BACKLEGR1, speed_idle, degree_idle * -0.05, true, 1.0, 0.0, age, 1.0);
        a.walk(BACKLEGL1, speed_idle, degree_idle * -0.1, false, 0.0, 0.1, age, 1.0);
        a.walk(BACKLEGL1, speed_idle, degree_idle * -0.05, true, 1.0, 0.0, age, 1.0);
        a.chain_wave(&neck, speed_walk, degree_walk * 0.5, -3.0, walk, amount);
        a.chain_wave(&feathers, speed_walk, degree_walk * -0.1, 0.0, walk, amount);
        a.walk(LOWERBODY, speed_walk, degree_walk * 0.1, false, 0.0, 0.0, walk, amount);
        a.walk(BODY, speed_walk, degree_walk * 0.25, true, 1.0, 0.0, walk, amount);
        a.walk(BACKLEGR1, speed_walk, degree_walk * 0.1, false, 0.0, 0.0, walk, amount);
        a.walk(BACKLEGR1, speed_walk, degree_walk * 0.25, true, 1.0, 0.0, walk, amount);
        a.walk(BACKLEGL1, speed_walk, degree_walk * 0.1, false, 0.0, 0.0, walk, amount);
        a.walk(BACKLEGL1, speed_walk, degree_walk * 0.25, true, 1.0, 0.0, walk, amount);
        a.walk(BACKLEGL1, speed_walk, degree_walk, true, 1.0, -0.1, walk, amount);
        a.walk(BACKLEGL2, speed_walk, degree_walk, true, 1.0, -0.1, walk, amount);
        a.walk(BACKLEGR1, speed_walk, degree_walk, false, 1.0, 0.1, walk, amount);
        a.walk(BACKLEGR2, speed_walk, degree_walk, false, 1.0, 0.1, walk, amount);
        a.walk(TOEL1, speed_walk, degree_walk * 1.25, false, 1.0, 0.1, walk, amount);
        a.walk(TOEL2, speed_walk, degree_walk * -1.75, true, 1.0, 0.1, walk, amount);
        a.walk(TOEL3, speed_walk, degree_walk * -1.75, true, 1.0, 0.1, walk, amount);
        a.walk(TOEL4, speed_walk, degree_walk * -1.75, true, 1.0, 0.1, walk, amount);
        a.walk(TOER1, speed_walk, degree_walk * 1.25, true, 1.0, -0.1, walk, amount);
        a.walk(TOER2, speed_walk, degree_walk * -1.75, false, 1.0, -0.1, walk, amount);
        a.walk(TOER3, speed_walk, degree_walk * -1.75, false, 1.0, -0.1, walk, amount);
        a.walk(TOEL4_1, speed_walk, degree_walk * -1.75, false, 1.0, -0.1, walk, amount);
    }
    a.pose
}

/// `RenderStymphalianBird`: the model at three quarters of its size; it tips over as it dies.
pub struct BirdRenderer {
    model: Mutex<ModelPart>,
}

impl BirdRenderer {
    pub fn new() -> Self {
        BirdRenderer { model: Mutex::new(tabula::build(&model::PARTS, &model::POSE, model::TEX[0], model::TEX[1])) }
    }
}

impl EntityRenderer for BirdRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(living) = entity.living else { return Ok(()) };
        let data = super::seen(entity.id).unwrap_or_default();
        let game_time = draw.game_time();
        let (anim, fly_progress) = {
            let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
            // First seen in flight, it is already in its flight pose (the server's `flyProgress`
            // has long been full).
            let look = looks.entry(entity.id).or_insert_with(|| Look {
                fly_progress: if data.has(flag::OVER_AIR) { 20.0 } else { 0.0 },
                ..Default::default()
            });
            if data.anim != look.anim {
                look.anim = data.anim;
            }
            let id = data.anim & 15;
            let t = crate::creature::elapsed(game_time, data.anim_at, entity.partial);
            let mut anim = (id != 0 && t >= 0.0 && t < anim_length(id) as f32).then_some((id, t));
            // `playAmbientSound` and `playHurtSound`: it squawks (SPEAK) only when it plays
            // nothing else.
            if (super::spoke(entity.id) || living.has_red_overlay && !look.red && living.death_time <= 0.0) && look.speak_start.is_none() && anim.is_none() {
                look.speak_start = Some(entity.age);
            }
            look.red = living.has_red_overlay;
            if anim.is_none()
                && let Some(start) = look.speak_start
            {
                let t = entity.age - start;
                if t < anim_length(anim_id::SPEAK) as f32 {
                    anim = Some((anim_id::SPEAK, t));
                } else {
                    look.speak_start = None;
                }
            }
            (anim, look.fly_progress)
        };
        let pose = pose(living.walk_animation_pos, living.walk_animation_speed, entity.age, living.y_rot, living.x_rot, fly_progress, anim);
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if living.death_time > 0.0 {
            let f = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.scale([0.75, 0.75, 0.75]);
        draw.translate([0.0, -1.501, 0.0]);
        let skin = "iceandfire:entity/stymphalianbird/stymphalian_bird";
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "stymphalian bird model lock poisoned".to_string())?;
            tabula::apply(&mut model, &pose);
            draw.model_part(&model, skin, tint)
        };
        draw.pop();
        if !drawn {
            return Err(format!("stymphalian bird texture {skin} is missing"));
        }
        Ok(())
    }
}
