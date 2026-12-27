//! Pixies (`EntityPixie` with its `AIMoveControl`, `PixieAIFollowOwner`, `PixieAIPickupItem`,
//! `PixieAIFlee`, `PixieAISteal`, `PixieAIMoveRandom`, `PixieAIEnterHouse`, `ModelPixie`,
//! `RenderPixie`, `LayerPixieGlow`, `LayerPixieItem`): little winged folk of the dark woods, in
//! five colours. A wild pixie steals from a player's pack and flees with it; one that picks up
//! a cake a player threw becomes theirs, and blesses them while it stays near. It flies into
//! empty pixie houses, and an empty jar catches a wild one.
//!
//! It copies the wolf, whose taming and owner it keeps; it hovers (the wolf's gravity off, as
//! Ice and Fire lifts it by gravity's 0.08 each tick), steering itself towards the place it
//! wants as Ice and Fire's move control does. Its sitting is its own (`Command`), not the wolf's.
use super::{CreatureData, CREATURE};
use crate::models::pixie as model;
use crate::tabula;
use mod_api::{
    ActiveEffect, AttachmentCodec, AttachmentError, AttachmentHolder, AttachmentQueries, AttachmentType,
    BlockEntityDrawContext, ClipBlock, ClipFluid, Compound, EntityRef, EntityRenderState, EntityRenderer, EquipmentSlot,
    GoalSpec, Hand, Holder, InteractionResult, ItemDisplayContext, ItemStack, LevelRef, LivingRef, MobRef, ModelPart,
    ParticleKey, PlayerRef, ServerHost, SoundSource, Tag,
};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, OnceLock};

pub const TYPE: &str = "iceandfire:pixie";
/// `sized(0.4F, 0.8F)`, its eyes at 0.85 of its height.
pub const SIZE: [f32; 3] = [0.4, 0.8, 0.8 * 0.85];
const MAX_HEALTH: f32 = 10.0;
static HEAL: super::FoodTag = super::FoodTag::new("iceandfire:heal_pixie");
static TAME: super::FoodTag = super::FoodTag::new("iceandfire:tame_pixie");
/// `STEAL_COOLDOWN`.
const STEAL_COOLDOWN: i64 = 3000;
const JAR_EMPTY: &str = "iceandfire:pixie_jar_empty";

/// `PARTICLE_RGB`: pink, purple, blue, green, yellow.
pub const RGB: [[f32; 3]; 5] = [[1.0, 0.752, 0.792], [0.831, 0.662, 1.0], [0.513, 0.843, 1.0], [0.654, 0.909, 0.615], [0.996, 0.788, 0.407]];
/// `positivePotions`: what it gives its owner, by colour.
const BLESSINGS: [&str; 5] = ["minecraft:strength", "minecraft:jump_boost", "minecraft:speed", "minecraft:luck", "minecraft:haste"];
/// `negativePotions`: what it leaves the one it robbed with.
const CURSES: [&str; 5] = ["minecraft:weakness", "minecraft:nausea", "minecraft:slowness", "minecraft:unluck", "minecraft:mining_fatigue"];

/// What it holds, by item id, for its renderer (`LayerPixieItem`): the client reads no mob's
/// hands, so the server sends it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Held(pub String);

fn encode_held(h: &Held) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    c.insert("Item".into(), Tag::String(h.0.as_str().into()));
    Ok(c)
}

fn decode_held(c: &Compound) -> Result<Held, AttachmentError> {
    match c.get(&"Item".into()) {
        Some(Tag::String(s)) => Ok(Held(s.to_string().unwrap_or_default())),
        _ => Ok(Held::default()),
    }
}

pub static HELD_ITEM: AttachmentType<Held> = AttachmentType {
    namespace: "iceandfire",
    name: "pixie_held",
    default: Held::default,
    codec: Some(AttachmentCodec { encode: encode_held, decode: decode_held }),
    copy_on_death: false,
    sync: true,
};

/// `minecraft:dust`, for its trail (Ice and Fire's own `ParticlePixieDust` is a coloured mote).
pub static PARTICLE: OnceLock<ParticleKey> = OnceLock::new();

/// The goal that holds its move.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Goal {
    None,
    Follow,
    Flee,
    Steal,
    Wander,
    House,
}

/// Its own fields (`EntityPixie`'s, its goals' and its move control's).
struct Brain {
    rng: u64,
    /// `MoveControl`'s wanted place and speed while it has one (`hasWanted`).
    wanted: Option<([f64; 3], f64)>,
    /// `slowSpeed`: set by following and fleeing, it steers twice as hard.
    slow: bool,
    /// `ticksUntilHouseAI` and `housePos`.
    house_wait: i32,
    house: Option<[i32; 3]>,
    goal: Goal,
    follow_recalc: i32,
    /// `PixieAISteal.delayTemptCounter`.
    steal_delay: i32,
    /// Where it stood and the horizontal velocity it was given last tick, to tell a wall
    /// (`horizontalCollision`) from open air.
    last_pos: [f64; 3],
    last_v: [f64; 2],
    gravity_off: Option<bool>,
}

impl Brain {
    fn new(id: u32) -> Self {
        Brain {
            rng: mix(id as u64 ^ 0x9171_E000) | 1,
            wanted: None,
            slow: false,
            house_wait: 0,
            house: None,
            goal: Goal::None,
            follow_recalc: 0,
            steal_delay: 0,
            last_pos: [f64::NAN; 3],
            last_v: [0.0; 2],
            gravity_off: None,
        }
    }
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Pixies that shook off what they held when hurt (`hurt`'s one in three), to drop it next tick.
static SHAKEN: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
/// What the damage hooks, which see no world, need of each pixie: whether it holds something,
/// its owner's entity id and whether the owner is within ten blocks.
static GUARD: LazyLock<Mutex<HashMap<u32, (bool, Option<u32>, bool)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// The pixie houses the server knows, by dimension and position: whether one holds a pixie, and
/// the game time it last ticked (each house writes itself here every tick).
pub static HOUSES: LazyLock<Mutex<HashMap<(String, [i32; 3]), (bool, i64)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Pixies that reached a house: what the house takes in at its next tick (colour, item, owner).
#[allow(clippy::type_complexity)]
pub static ENTERING: LazyLock<Mutex<HashMap<(String, [i32; 3]), (u8, Option<ItemStack>, u128)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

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

fn int(rng: &mut u64, bound: i64) -> i64 {
    if bound <= 0 { 0 } else { (next(rng) % bound as u64) as i64 }
}

fn kind_of(host: &dyn mod_api::Host, e: EntityRef) -> String {
    e.kind(host).map(|k| k.id(host)).unwrap_or_default()
}

fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// `isEmptyBlock`: air.
fn is_air(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level
        .block_state(host, pos)
        .and_then(|s| host.block_state_string(s))
        .is_some_and(|s| s == "minecraft:air" || s == "minecraft:cave_air" || s == "minecraft:void_air")
}

fn effect(host: &mut dyn ServerHost, living: LivingRef, id: &str, duration: i32, visible: bool) {
    if let Some(key) = host.effect_key(id) {
        let _ = living.add_effect(host, &ActiveEffect::new(key, duration, 0, false, visible, visible));
    }
}

fn sound(host: &mut dyn ServerHost, entity: EntityRef, id: &str) {
    if let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) {
        let _ = level.play_sound(host, id, at, SoundSource::Neutral, 1.0, 1.0);
    }
}

/// `merge_nbt` on a wolf-template mob runs the wolf's taming effects (its health to 8 or 40):
/// merge, then put its health back.
fn merge(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, nbt: Compound) {
    let health = living.health(&*host);
    let _ = entity.merge_nbt(host, nbt);
    let _ = living.set_attribute_base(host, "minecraft:max_health", MAX_HEALTH as f64);
    if let Some(h) = health {
        let _ = living.set_health(host, h.min(MAX_HEALTH));
    }
}

/// A pixie joined its level: the first time its colour (`finalizeSpawn`'s `nextInt(5)`, or the
/// tag `iaf_variant_<n>` a jar or a house gives) and its hand's drop chance (its own death drops
/// what it holds); each time Ice and Fire's goals and its health back.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(_)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    let mut brain = Brain::new(id);
    let tags = entity.tags(&*host).unwrap_or_default();
    if data.ready == 0 {
        data.variant = tags
            .iter()
            .find_map(|t| t.strip_prefix("iaf_variant_").and_then(|n| n.parse::<u8>().ok()))
            .unwrap_or(int(&mut brain.rng, 5) as u8)
            .min(4);
        data.health = MAX_HEALTH;
        data.ready = 1;
        let mut nbt = Compound::new();
        nbt.insert("DeathLootTable".into(), Tag::String("iceandfire:entities/pixie".into()));
        let mut chances = Compound::new();
        chances.insert("mainhand".into(), Tag::Float(0f32.to_bits()));
        nbt.insert("drop_chances".into(), Tag::Compound(chances));
        merge(host, entity, living, nbt);
    }
    // Let out of a jar or a house: `ticksUntilHouseAI = 500`.
    if tags.iter().any(|t| t == "iaf_house_wait") {
        brain.house_wait = 500;
        let _ = entity.remove_tag(host, "iaf_house_wait");
    }
    let goals = vec![
        (0, GoalSpec::Float),
        (6, GoalSpec::LookAtPlayer { range: 6.0, probability: 0.02, only_horizontal: false, mobs: false, only: None }),
        (7, GoalSpec::RandomLookAround),
    ];
    super::goals::on_first_tick(id, super::goals::Plan::replace(goals, Vec::new()));
    let alive = living.health(&*host).is_some_and(|h| h > 0.0);
    let _ = living.set_attribute_base(host, "minecraft:max_health", MAX_HEALTH as f64);
    if data.health > 0.0 && alive {
        let _ = living.set_health(host, data.health.min(MAX_HEALTH));
    }
    let _ = CREATURE.set(host, Holder::Entity(id), data);
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
}

pub fn forget(id: u32) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    GUARD.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    SHAKEN.lock().unwrap_or_else(|p| p.into_inner()).clear();
    GUARD.lock().unwrap_or_else(|p| p.into_inner()).clear();
    HOUSES.lock().unwrap_or_else(|p| p.into_inner()).clear();
    ENTERING.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// What it holds (its main hand).
fn held(host: &dyn ServerHost, living: LivingRef) -> Option<ItemStack> {
    living.equipment(host, EquipmentSlot::MainHand)
}

fn set_held(host: &mut dyn ServerHost, living: LivingRef, stack: Option<ItemStack>) {
    let _ = living.set_equipment(host, EquipmentSlot::MainHand, stack);
}

/// The player that owns it, if loaded.
fn owner_of(host: &dyn ServerHost, living: LivingRef) -> Option<PlayerRef> {
    host.player(living.owner(host)?)
}

/// `isInvulnerableTo`, `checkFallDamage` and `hurt` of pixie `id`: no fall damage, none from its
/// owner, and none in a wall or under a falling block while its owner is near.
pub fn guarded(id: u32, damage_type: &str, causing: i32) -> bool {
    let t = damage_type.strip_prefix("minecraft:").unwrap_or(damage_type);
    if t == "fall" {
        return true;
    }
    let guard = GUARD.lock().unwrap_or_else(|p| p.into_inner()).get(&id).copied();
    let Some((_, owner, close)) = guard else { return false };
    (causing > 0 && owner == Some(causing as u32)) || (close && matches!(t, "in_wall" | "falling_block"))
}

/// `hurt`: one time in three, a pixie that holds something lets it fall instead of being hurt,
/// and steals nothing for a while. True to cancel the hit.
pub fn shakes_off(id: u32) -> bool {
    let holding = GUARD.lock().unwrap_or_else(|p| p.into_inner()).get(&id).is_some_and(|g| g.0);
    if !holding {
        return false;
    }
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    let mut rng = mix(id as u64 ^ seed);
    if int(&mut rng, 3) != 0 {
        return false;
    }
    SHAKEN.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
    true
}

/// One tick of a pixie, before its template's (`aiStep`, its goals and `AIMoveControl.tick`).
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
    if data.ready == 0 {
        return;
    }
    let before = data.clone();
    let now = level.game_time(&*host).unwrap_or(0);
    let health = living.health(&*host).unwrap_or(0.0);
    // `die`: what it held falls.
    if health <= 0.0 {
        if let Some(stack) = held(&*host, living) {
            set_held(host, living, None);
            let _ = level.spawn_item(host, pos[0], pos[1], pos[2], stack, 10);
        }
        return;
    }
    data.health = health;
    let color = data.variant.min(4) as usize;
    let owner = owner_of(&*host, living);
    let tame = living.owner(&*host).is_some();
    let sitting = data.command == 1;
    // `hurt`: what it held falls, and it steals nothing for a while (`stealCooldown`, kept as the
    // game time it ends in `anim_at`).
    if SHAKEN.lock().unwrap_or_else(|p| p.into_inner()).remove(&id)
        && let Some(stack) = held(&*host, living)
    {
        set_held(host, living, None);
        let _ = level.spawn_item(host, pos[0], pos[1], pos[2], stack, 10);
        data.anim_at = now + STEAL_COOLDOWN;
    }
    let in_hand = held(&*host, living);
    let holding = in_hand.is_some();
    let shown = in_hand.map(|s| s.item().id(&*host)).unwrap_or_default();
    if HELD_ITEM.get(host, Holder::Entity(id)).map(|h| h.0).unwrap_or_default() != shown {
        let _ = HELD_ITEM.set(host, Holder::Entity(id), Held(shown));
    }
    // `ticksHeldItemFor`, kept as the game time it began to hold (`until`).
    if holding && !tame {
        if data.until == 0 {
            data.until = now;
        }
    } else {
        data.until = 0;
    }
    let held_for = if data.until == 0 { 0 } else { now - data.until };
    if brain.house_wait > 0 {
        brain.house_wait -= 1;
    }
    // `isOwnerClose`: tame, its owner within ten blocks.
    let owner_pos = owner.and_then(|o| o.entity().position(&*host));
    let close = owner_pos.is_some_and(|op| dist2(op, pos) < 100.0);
    GUARD.lock().unwrap_or_else(|p| p.into_inner()).insert(id, (holding, owner.map(|o| o.entity().id()), close));
    // It hovers but when it sits or is more than 20 blocks above the ground (`isBeyondHeight`).
    let beyond = level
        .clip(&*host, pos, [pos[0], pos[1] - 20.0, pos[2]], ClipBlock::Collider, ClipFluid::None)
        .is_none_or(|h| h.miss);
    let hover = !sitting && !beyond;
    if brain.gravity_off != Some(hover) {
        let _ = entity.set_no_gravity(host, hover);
        brain.gravity_off = Some(hover);
    }
    // Its owner near, every four seconds, its colour's blessing (no particles, no icon).
    if close
        && entity.tick_count(&*host).unwrap_or(0) % 80 == 0
        && let Some(o) = owner.and_then(|o| host.living(o.entity()))
    {
        effect(host, o, BLESSINGS[color], 100, false);
    }
    // Its trail.
    if let Some(&key) = PARTICLE.get() {
        let mut options = mod_api::ParticleOptions::simple(key);
        let [r, g, b] = RGB[color];
        options.color = [r, g, b, 1.0];
        options.scale = 0.75;
        let w = SIZE[0] as f64;
        let at = [
            pos[0] + unit(&mut brain.rng) * w * 2.0 - w,
            pos[1] + unit(&mut brain.rng) * SIZE[1] as f64,
            pos[2] + unit(&mut brain.rng) * w * 2.0 - w,
        ];
        let _ = level.send_particles(host, &options, None, at, [0.0, 0.0, 0.0], 0.0, 1);
    }
    if sitting {
        brain.wanted = None;
        brain.goal = Goal::None;
        brain.slow = false;
    } else {
        goals(host, entity, living, mob, brain, &mut data, pos, owner, close, held_for, now);
    }
    // In reach of the house it went for, it moves in (`aiStep`).
    if let Some(house) = brain.house
        && dist2(pos, [house[0] as f64 + 0.5, house[1] as f64 + 0.5, house[2] as f64 + 0.5]) < 1.5
    {
        let key = (level.dimension_id().to_string(), house);
        let free = HOUSES.lock().unwrap_or_else(|p| p.into_inner()).get(&key).is_some_and(|&(has, seen)| !has && now - seen <= 2);
        if free {
            HOUSES.lock().unwrap_or_else(|p| p.into_inner()).insert(key.clone(), (true, now));
            let item = held(&*host, living);
            let owner = living.owner(&*host).unwrap_or(0);
            ENTERING.lock().unwrap_or_else(|p| p.into_inner()).insert(key, (color as u8, item, owner));
            let _ = CREATURE.set(host, Holder::Entity(id), data);
            let _ = entity.discard(host);
            return;
        }
        brain.house = None;
    }
    steer(host, entity, brain, pos);
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
}

/// Its goals by priority, as its goal selector runs them: following its owner (1); picking up
/// an item (2, a target goal beside the rest, its move winning); fleeing with stolen goods and
/// stealing (2); wandering (3); going home (4).
#[allow(clippy::too_many_arguments)]
fn goals(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    mob: MobRef,
    brain: &mut Brain,
    data: &mut CreatureData,
    pos: [f64; 3],
    owner: Option<PlayerRef>,
    close: bool,
    held_for: i64,
    now: i64,
) {
    let Some(level) = entity.level(&*host) else { return };
    let tame = owner.is_some() || living.owner(&*host).is_some();
    let holding = held(&*host, living).is_some();
    let mut busy = false;
    // `PixieAIFollowOwner(1.0, 2, 4)`: from two blocks out, towards its owner's eyes, every half
    // second (and at once each time it starts again); past seven blocks it comes to their side.
    if let Some(o) = owner
        && let Some(op) = o.entity().position(&*host)
        && !o.entity().spectator(&*host).unwrap_or(false)
    {
        let d2 = dist2(op, pos);
        let running = brain.goal == Goal::Follow;
        if d2 >= 4.0 {
            if !running || d2 <= 16.0 {
                brain.follow_recalc = 0;
            }
            brain.goal = Goal::Follow;
            busy = true;
            let eye = o.entity().eye_height(&*host).unwrap_or(1.62);
            let _ = mob.look_at(host, [op[0], op[1] + eye, op[2]]);
            brain.follow_recalc -= 1;
            if brain.follow_recalc <= 0 {
                brain.follow_recalc = 10;
                brain.wanted = Some(([op[0], op[1] + eye, op[2]], 0.25));
                brain.slow = true;
                if d2 >= 50.0 {
                    beside(host, entity, level, op);
                }
            }
        } else if running {
            brain.goal = Goal::None;
            brain.slow = false;
        }
    }
    // `PixieAIPickupItem` (a target goal: it runs beside the others): a cake for a wild one,
    // sugar for a tame one that is hurt, the nearest within 16 blocks (four up or down).
    let hurt = living.health(&*host).unwrap_or(MAX_HEALTH) < MAX_HEALTH;
    if now % 2 == 0 {
        let lo = [pos[0] - 16.2, pos[1] - 4.0, pos[2] - 16.2];
        let hi = [pos[0] + 16.2, pos[1] + 4.0 + SIZE[1] as f64, pos[2] + 16.2];
        let mut best: Option<(f64, EntityRef)> = None;
        for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
            if kind_of(&*host, e) != "minecraft:item" {
                continue;
            }
            let Some(stack) = host.item_entity(e).and_then(|i| i.stack(&*host)) else { continue };
            let wanted = if tame { hurt && HEAL.matches(host, Some(&stack)) } else { TAME.matches(host, Some(&stack)) };
            if !wanted {
                continue;
            }
            let Some(p) = e.position(&*host) else { continue };
            let d = dist2(p, pos);
            if best.as_ref().is_none_or(|(b, _)| d < *b) {
                best = Some((d, e));
            }
        }
        if let Some((d, item)) = best {
            let ip = item.position(&*host).unwrap_or(pos);
            brain.wanted = Some((ip, 0.25));
            let _ = mob.look_at(host, ip);
            if d < 1.0 {
                take(host, entity, living, item);
            }
            busy = true;
        }
    }
    // `PixieAIFlee`: a wild one with stolen goods keeps clear of players within ten blocks
    // (three up or down): each time its goal starts, a fresh place away from them, the slower the
    // longer it has held its loot.
    if holding && !tame {
        let lo = [pos[0] - 10.2, pos[1] - 3.0, pos[2] - 10.2];
        let hi = [pos[0] + 10.2, pos[1] + 3.0 + SIZE[1] as f64, pos[2] + 10.2];
        let from = host
            .players()
            .server_players()
            .into_iter()
            .filter(|p| !p.entity().spectator(&*host).unwrap_or(false))
            .filter_map(|p| p.entity().position(&*host))
            .find(|at| (0..3).all(|i| at[i] >= lo[i] && at[i] <= hi[i]));
        if let Some(from) = from {
            if now % 2 == 0
                && let Some(hide) = away(&*host, level, brain, pos, from)
            {
                let speed = if held_for > 6000 {
                    0.1
                } else if held_for > 600 {
                    0.25
                } else {
                    1.0
                };
                brain.wanted = Some(([hide[0], hide[1] + 1.0, hide[2]], speed));
                brain.slow = true;
                let _ = mob.look_at(host, hide);
            }
            brain.goal = Goal::Flee;
            busy = true;
        } else if brain.goal == Goal::Flee {
            brain.goal = Goal::None;
            brain.slow = false;
        }
    } else if brain.goal == Goal::Flee {
        brain.goal = Goal::None;
        brain.slow = false;
    }
    // `PixieAISteal`: a wild one, empty-handed and not cooling down, flies at the nearest player
    // within ten blocks who has something, and takes a stackable thing from their pack.
    if !busy && !tame && !holding && now >= data.anim_at {
        if brain.steal_delay > 0 {
            brain.steal_delay -= 1;
            if brain.goal == Goal::Steal {
                brain.goal = Goal::None;
            }
        } else if int(&mut brain.rng, 200) != 0 && steal(host, entity, living, mob, brain, data, pos, now) {
            brain.goal = Goal::Steal;
            busy = true;
        } else if brain.goal == Goal::Steal {
            brain.goal = Goal::None;
            if brain.steal_delay < 10 {
                brain.steal_delay += 10;
            }
        }
    }
    if busy {
        return;
    }
    // `PixieAIMoveRandom`: with no place in mind, one time in four a place up to seven blocks
    // away near the ground, if the way there is clear.
    if brain.wanted.is_none() && !close && brain.house.is_none() && int(&mut brain.rng, 4) == 0 {
        let target = near_ground(&*host, level, pos[0] + int(&mut brain.rng, 15) as f64 - 7.0, pos[2] + int(&mut brain.rng, 15) as f64 - 7.0, pos);
        let from = [pos[0].floor() + 0.5, pos[1].floor() + 0.5, pos[2].floor() + 0.5];
        let to = [target[0] as f64 + 0.5, target[1] as f64 + SIZE[1] as f64 * 0.5, target[2] as f64 + 0.5];
        let clear = level.clip(&*host, from, to, ClipBlock::Collider, ClipFluid::None).is_none_or(|h| h.miss);
        if clear && is_air(&*host, level, target) {
            let spot = [target[0] as f64 + 0.5, target[1] as f64 + 0.5, target[2] as f64 + 0.5];
            brain.goal = Goal::Wander;
            brain.wanted = Some((spot, 0.25));
            let _ = mob.look_at(host, spot);
        }
        return;
    }
    // `PixieAIEnterHouse`: one time in twenty, with no place in mind, an empty house within ten
    // blocks.
    if brain.wanted.is_none() && !close && brain.house_wait == 0 && int(&mut brain.rng, 20) == 0 {
        let here = [pos[0].floor() as i32, pos[1].floor() as i32, pos[2].floor() as i32];
        let dimension = level.dimension_id().to_string();
        let free = HOUSES
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .iter()
            .filter(|((d, p), (has, seen))| {
                *d == dimension && !*has && now - *seen <= 2 && (0..3).all(|i| p[i] - here[i] >= -10 && p[i] - here[i] < 10)
            })
            .map(|((_, p), _)| *p)
            .min_by_key(|p| (p[0] - here[0]).pow(2) + (p[1] - here[1]).pow(2) + (p[2] - here[2]).pow(2));
        if let Some(h) = free {
            brain.goal = Goal::House;
            brain.house = Some(h);
            brain.wanted = Some(([h[0] as f64 + 0.5, h[1] as f64 + 0.5, h[2] as f64 + 0.5], 0.25));
        }
    }
}

/// `PixieAIFollowOwner`'s jump: the first free place on the ring two blocks around its owner,
/// a block and a half above their feet.
fn beside(host: &mut dyn ServerHost, entity: EntityRef, level: LevelRef, op: [f64; 3]) {
    let (i, j, k) = (op[0].floor() as i32 - 2, op[2].floor() as i32 - 2, op[1].floor() as i32);
    for l in 0..=4 {
        for i1 in 0..=4 {
            let ring = l < 1 || i1 < 1 || l > 3 || i1 > 3;
            if ring && is_air(&*host, level, [i + l, k, j + i1]) && is_air(&*host, level, [i + l, k + 1, j + i1]) {
                let _ = entity.teleport_to(host, [(i + l) as f64 + 0.5, k as f64 + 1.5, (j + i1) as f64 + 0.5], None);
                return;
            }
        }
    }
}

/// `DefaultRandomPos.getPosAway(pixie, 16, 4, from)`: a spot on the ground up to 16 blocks off
/// and four up or down, on the side away from `from`.
fn away(host: &dyn ServerHost, level: LevelRef, brain: &mut Brain, pos: [f64; 3], from: [f64; 3]) -> Option<[f64; 3]> {
    let base = (pos[2] - from[2]).atan2(pos[0] - from[0]);
    for _ in 0..10 {
        let angle = base + (unit(&mut brain.rng) - 0.5) * std::f64::consts::PI;
        let reach = (unit(&mut brain.rng).sqrt() * 16.0).max(1.0);
        let x = (pos[0] + angle.cos() * reach).floor() as i32;
        let z = (pos[2] + angle.sin() * reach).floor() as i32;
        let y0 = pos[1].floor() as i32 + int(&mut brain.rng, 9) as i32 - 4;
        // `moveUpOutOfSolid`, then a floor under it.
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

/// `getPositionRelativetoGround`: above the first block within three below, as high above it as
/// it is below.
fn near_ground(host: &dyn ServerHost, level: LevelRef, x: f64, z: f64, pos: [f64; 3]) -> [i32; 3] {
    let p = [x.floor() as i32, pos[1].floor() as i32, z.floor() as i32];
    for down in 0..3 {
        if !is_air(host, level, [p[0], p[1] - down, p[2]]) {
            return [p[0], p[1] + down, p[2]];
        }
    }
    p
}

/// What it picked up (`PixieAIPickupItem.tick`): sugar heals it, a cake a player threw tames it
/// to them; it holds the rest of the stack.
fn take(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, item: EntityRef) {
    let Some(ie) = host.item_entity(item) else { return };
    let Some(stack) = ie.stack(&*host) else { return };
    let tame = living.owner(host).is_some();
    let food = if tame { &HEAL } else { &TAME };
    let thrower = ie.owner(host);
    if !food.matches(host, Some(&stack)) || !item.discard(host) {
        return;
    }
    if tame {
        let _ = living.heal(host, 5.0);
    } else if let Some(thrower) = thrower
        && kind_of(&*host, thrower) == "minecraft:player"
        && let Some(uuid) = thrower.uuid(host)
    {
        // `tame`; Ice and Fire also sits it down, but its `aiStep` stands it up at once, as its
        // order is still to follow.
        let mut nbt = Compound::new();
        nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(uuid).to_vec()));
        merge(host, entity, living, nbt);
        super::award_taming(host, living, uuid, "pixie");
    }
    set_held(host, living, stack.shrink(1));
    sound(host, entity, "iceandfire:pixie_taunt");
}

/// `PixieAISteal`: towards the nearest player within ten blocks who isn't in creative and has
/// something; within reach, a random stackable thing out of their pack (not the hotbar). False
/// when there is no one to steal from.
#[allow(clippy::too_many_arguments)]
fn steal(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    mob: MobRef,
    brain: &mut Brain,
    data: &mut CreatureData,
    pos: [f64; 3],
    now: i64,
) -> bool {
    let mut nearest: Option<(f64, PlayerRef)> = None;
    for p in host.players().server_players() {
        let Some(at) = p.entity().position(&*host) else { continue };
        let d = dist2(at, pos);
        if d <= 100.0
            && !p.is_creative(&*host).unwrap_or(false)
            && !p.entity().spectator(&*host).unwrap_or(false)
            && nearest.as_ref().is_none_or(|(b, _)| d < *b)
        {
            nearest = Some((d, p));
        }
    }
    let Some((d, player)) = nearest else { return false };
    let slots = player.inventory_slots(&*host).unwrap_or_default();
    if slots.is_empty() {
        return false;
    }
    let pe = player.entity();
    let Some(at) = pe.position(&*host) else { return false };
    let eye = pe.eye_height(&*host).unwrap_or(1.62);
    let _ = mob.look_at(host, [at[0], at[1] + eye, at[2]]);
    if d >= 3.0 {
        brain.wanted = Some(([at[0], at[1] + 1.5, at[2]], 1.0));
        return true;
    }
    // Its pack, armour and off hand, not its hotbar: what stacks.
    let loot: Vec<(u32, ItemStack)> = slots
        .into_iter()
        .filter(|(s, st)| *s >= 9 && host.max_stack_size(st.item()).unwrap_or(1) > 1)
        .collect();
    if loot.is_empty() {
        brain.steal_delay = 200;
        return false;
    }
    let (slot, stack) = loot[int(&mut brain.rng, loot.len() as i64) as usize].clone();
    if player.set_inventory_slot(host, slot, None).is_err() {
        return false;
    }
    set_held(host, living, Some(stack));
    sound(host, entity, "iceandfire:pixie_taunt");
    // Every pixie within 40 blocks keeps from stealing for a while.
    if let Some(level) = entity.level(&*host) {
        let lo = [pos[0] - 40.2, pos[1] - 40.0, pos[2] - 40.2];
        let hi = [pos[0] + 40.2, pos[1] + 40.8, pos[2] + 40.2];
        for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
            if kind_of(&*host, e) != TYPE {
                continue;
            }
            let until = now + 1000 + int(&mut brain.rng, 3000);
            if e.id() == entity.id() {
                data.anim_at = until;
            } else if let Ok(mut d) = CREATURE.get(host, Holder::Entity(e.id())) {
                d.anim_at = until;
                let _ = CREATURE.set(host, Holder::Entity(e.id()), d);
            }
        }
    }
    if let Some(l) = host.living(pe) {
        effect(host, l, CURSES[data.variant.min(4) as usize], 100, true);
    }
    true
}

/// `AIMoveControl.tick`: towards the place it wants, 0.05 of its speed each tick (twice that
/// when `slowSpeed`), facing where it goes; there (within its box's mean size) it stops and its
/// speed halves; against a wall it turns about and makes for a fresh place near the ground.
fn steer(host: &mut dyn ServerHost, entity: EntityRef, brain: &mut Brain, pos: [f64; 3]) {
    let last = brain.last_pos;
    let pushed = brain.last_v;
    brain.last_pos = pos;
    brain.last_v = [0.0; 2];
    let Some((mut to, speed)) = brain.wanted else { return };
    let v = entity.velocity(&*host).unwrap_or([0.0; 3]);
    let mut boost = if brain.slow { 2.0 } else { 1.0 };
    // `horizontalCollision`: it moved much less sideways than it was sent.
    let sent = (pushed[0] * pushed[0] + pushed[1] * pushed[1]).sqrt();
    let moved = ((pos[0] - last[0]).powi(2) + (pos[2] - last[2]).powi(2)).sqrt();
    let rotation = entity.rotation(&*host).unwrap_or([0.0; 2]);
    if sent > 0.02 && moved.is_finite() && moved < sent * 0.3 {
        let _ = entity.set_rotation(host, rotation[0] + 180.0, rotation[1]);
        boost = 0.1;
        if let Some(level) = entity.level(&*host) {
            let t = near_ground(&*host, level, pos[0] + int(&mut brain.rng, 15) as f64 - 7.0, pos[2] + int(&mut brain.rng, 15) as f64 - 7.0, pos);
            to = [t[0] as f64, t[1] as f64, t[2] as f64];
            brain.wanted = Some((to, speed));
        }
    }
    let d = [to[0] - pos[0], to[1] - pos[1], to[2] - pos[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let size = (SIZE[0] * 2.0 + SIZE[1]) as f64 / 3.0;
    if len < size {
        brain.wanted = None;
        if matches!(brain.goal, Goal::Wander | Goal::House) {
            brain.goal = Goal::None;
        }
        let _ = entity.set_velocity(host, [v[0] * 0.5, v[1] * 0.5, v[2] * 0.5]);
        return;
    }
    let k = 0.05 * speed * boost / len;
    let nv = [v[0] + d[0] * k, v[1] + d[1] * k, v[2] + d[2] * k];
    let _ = entity.set_velocity(host, nv);
    brain.last_v = [nv[0], nv[2]];
    let yaw = (-(nv[0].atan2(nv[2])).to_degrees()) as f32;
    let _ = entity.set_rotation(host, yaw, rotation[1]);
}

/// A click on a pixie (`mobInteract`): its owner heals it with sugar or tells it to sit or
/// follow; an empty jar catches a wild one, what it held falling. Nothing else takes: no bone
/// tames it, no wolf's feeding.
pub fn interact(host: &mut dyn ServerHost, id: u32, stack: Option<&ItemStack>, hand: Hand) -> Option<InteractionResult> {
    let entity = host.entity(id)?;
    let living = host.living(entity)?;
    let player = host.players().acting_player()?;
    let pe = player.entity();
    let me = pe.uuid(host);
    let item = stack.map(|s| s.item().id(&*host)).unwrap_or_default();
    let owner = living.owner(&*host);
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return Some(InteractionResult::Consume) };
    let creative = player.is_creative(&*host).unwrap_or(false);
    if owner.is_some() && owner == me {
        let pl = host.living(pe)?;
        if HEAL.matches(host, stack) && living.health(&*host).unwrap_or(MAX_HEALTH) < MAX_HEALTH {
            let _ = living.heal(host, 5.0);
            if !creative {
                let _ = pl.set_hand_item(host, hand, stack.and_then(|s| s.clone().shrink(1)));
            }
            sound(host, entity, "iceandfire:pixie_taunt");
        } else {
            data.command = if data.command == 1 { 0 } else { 1 };
            let _ = CREATURE.set(host, Holder::Entity(id), data);
        }
        return Some(InteractionResult::Success);
    }
    if item == JAR_EMPTY && owner.is_none() {
        let pl = host.living(pe)?;
        if !creative {
            let _ = pl.set_hand_item(host, hand, stack.and_then(|s| s.clone().shrink(1)));
        }
        let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) else { return Some(InteractionResult::Success) };
        if let Some(h) = held(&*host, living) {
            set_held(host, living, None);
            let _ = level.spawn_item(host, at[0], at[1], at[2], h, 10);
        }
        if let Some(jar) = super::stack(&*host, &format!("iceandfire:pixie_jar_{}", data.variant.min(4)), 1) {
            let _ = level.spawn_item(host, at[0], at[1], at[2], jar, 10);
        }
        let _ = entity.discard(host);
        return Some(InteractionResult::Success);
    }
    Some(InteractionResult::Consume)
}

// ---- the client --------------------------------------------------------------------------------

/// What each pixie holds, as the client sees it, for its renderer.
static HELD: LazyLock<Mutex<HashMap<u32, ItemStack>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Each client tick: what the pixies the client sees hold, from their synced item ids.
/// The client level's sky darkening (`getSkyDarken`), for the glow.
static SKY_DARKEN: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(0);

/// How many quarters the glow brightens the skin by (`RenderType.eyes` over the lit model: the
/// skin times 1 + the light): the light where it is drawn, its sky part darkened by the time and
/// weather, through the game's brightness curve (`LightTexture.getBrightness`, no ambient light).
fn glow_quarters(light: u32) -> u32 {
    let sky = ((light & 0xFF) / 16) as i32;
    let block = ((light >> 8) & 0xFF) as i32 / 16;
    let level = block.max(sky - SKY_DARKEN.load(std::sync::atomic::Ordering::Relaxed)).clamp(0, 15);
    let f = level as f32 / 15.0;
    let brightness = f / (4.0 - 3.0 * f);
    (brightness * 4.0).round().clamp(0.0, 4.0) as u32
}

pub fn client_tick(host: &mut dyn mod_api::ClientHost) {
    let Ok(query) = host.query(&HELD_ITEM) else { return };
    let mut held = HELD.lock().unwrap_or_else(|p| p.into_inner());
    held.clear();
    let mut darken_read = false;
    for row in query.iter().flatten() {
        let AttachmentHolder::Entity(entity) = row.holder else { continue };
        if !darken_read
            && let Some(d) = entity.level(&*host).and_then(|l| l.get_sky_darken(&*host))
        {
            SKY_DARKEN.store(d, std::sync::atomic::Ordering::Relaxed);
            darken_read = true;
        }
        if row.value.0.is_empty() {
            continue;
        }
        let Ok(id) = mod_api::Identifier::parse(&row.value.0) else { continue };
        if let Some(stack) = host.item_key(&id).and_then(|k| ItemStack::new(k, 1)) {
            held.insert(entity.id(), stack);
        }
    }
}

/// `ModelPixie.setupAnim`.
pub(crate) fn pose(walk: f32, amount: f32, age: f32, yaw: f32, pitch: f32, holding: bool, sitting: bool) -> Vec<tabula::Pose> {
    use model::*;
    let mut a = crate::anim::Anim::new(&POSE);
    let r = f32::to_radians;
    let pi = std::f32::consts::PI;
    a.pose[LEFT_LEG][3] = (walk * 0.6662 + pi).cos() * amount * 0.5;
    a.pose[RIGHT_LEG][3] = (walk * 0.6662).cos() * amount * 0.5;
    let f12 = amount.clamp(0.0, r(20.0));
    a.pose[BODY][3] = f12;
    a.pose[HEAD][3] -= f12;
    if holding {
        a.face_target(yaw, pitch, 1.0, &[HEAD]);
        a.pose[LEFT_ARM][3] += r(-35.0);
        a.pose[RIGHT_ARM][3] += r(-35.0);
        a.pose[BODY][3] += r(10.0);
        a.pose[LEFT_LEG][3] += r(-10.0);
        a.pose[RIGHT_LEG][3] += r(-10.0);
        a.pose[HEAD][3] += r(-10.0);
    } else {
        a.pose[RIGHT_ARM][3] = (walk * 0.6662 + pi).cos() * amount * 0.5;
        a.pose[LEFT_ARM][3] = (walk * 0.6662).cos() * amount * 0.5;
    }
    if sitting {
        a.pose[RIGHT_ARM][3] += -pi / 5.0;
        a.pose[LEFT_ARM][3] += -pi / 5.0;
        a.pose[RIGHT_LEG][3] = -1.413_716_7;
        a.pose[RIGHT_LEG][4] = pi / 10.0;
        a.pose[RIGHT_LEG][5] = 0.078_539_82;
        a.pose[LEFT_LEG][3] = -1.413_716_7;
        a.pose[LEFT_LEG][4] = -pi / 10.0;
        a.pose[LEFT_LEG][5] = -0.078_539_82;
        a.pose[DRESS][3] += r(-50.0);
        a.pose[DRESS][2] += 0.25;
        a.pose[DRESS][1] += 0.35;
        a.pose[LEFT_WING][5] = r(-28.0);
        a.pose[RIGHT_WING][5] = r(28.0);
        a.pose[LEFT_WING2][5] = r(-8.0);
        a.pose[RIGHT_WING2][5] = r(8.0);
    } else {
        a.chain_wave(&[LEFT_WING, LEFT_WING2], 1.1, 0.75, 1.0, age, 1.0);
        a.chain_wave(&[RIGHT_WING, RIGHT_WING2], 1.1, 0.75, 1.0, age, 1.0);
    }
    a.pose
}

/// `RenderPixie`: its colour's skin at 0.55 of its model, half a block up when it sits, all of
/// it alight (`LayerPixieGlow` draws it again at full light), and what it holds
/// (`LayerPixieItem`).
pub struct PixieRenderer {
    model: Mutex<ModelPart>,
}

impl PixieRenderer {
    pub fn new() -> Self {
        PixieRenderer { model: Mutex::new(tabula::build(&model::PARTS, &model::POSE, model::TEX[0], model::TEX[1])) }
    }
}

impl EntityRenderer for PixieRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(living) = entity.living else { return Ok(()) };
        let data = super::seen(entity.id).unwrap_or_default();
        let sitting = data.command == 1;
        let stack = HELD.lock().ok().and_then(|h| h.get(&entity.id).cloned());
        let skin = format!("iceandfire:entity/pixie/pixie_{}", data.variant.min(4));
        let pose = pose(living.walk_animation_pos, living.walk_animation_speed, entity.age, living.y_rot, living.x_rot, stack.is_some(), sitting);
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        let light = draw.light();
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if living.death_time > 0.0 {
            let f = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.scale([0.55, 0.55, 0.55]);
        if sitting {
            draw.translate([0.0, 0.5, 0.0]);
        }
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "pixie model lock poisoned".to_string())?;
            tabula::apply(&mut model, &pose);
            // `LayerPixieGlow`: lit, and its skin once more at full light on top; drawn as the
            // skin brightened by the light it stands in (see tools/gen_pixie_glow.py).
            let q = glow_quarters(light);
            let glowing = if q == 0 { skin.clone() } else { format!("{skin}_glow{q}") };
            draw.set_light(0xF0F0);
            let drawn = draw.model_part(&model, &glowing, tint);
            draw.set_light(light);
            drawn
        };
        if let Some(stack) = &stack {
            draw.push();
            draw.translate([-0.0625 - 0.075 + 0.05, 0.53125 + 0.55, 0.21875 - 0.05 - 0.4]);
            draw.rotate_about([1.0, 0.0, 0.0], 200.0, [0.0; 3]);
            draw.rotate_about([0.0, 1.0, 0.0], 180.0, [0.0; 3]);
            draw.item(stack, ItemDisplayContext::Fixed, None, entity.id as i32);
            draw.pop();
        }
        draw.pop();
        if !drawn {
            return Err(format!("pixie texture {skin} is missing"));
        }
        Ok(())
    }
}
