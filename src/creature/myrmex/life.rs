//! A hive's life (the hive goals of `entity/ai`): workers carry larvae, pupae and eggs to the
//! nurseries (`MyrmexAIStoreBabies`, `MyrmexAIPickupBabies`), forage outside (`MyrmexAIForage`,
//! `MyrmexAIForageForItems`) and store what they bring in the food rooms' cocoons
//! (`MyrmexAIStoreItems`); myrmex go out (`MyrmexAILeaveHive`) and home through an entrance
//! (`MyrmexAIReEnterHive`), about its rooms (`MyrmexAIMoveThroughHive`) and about its middle
//! (`MyrmexAIWanderHiveCenter`); soldiers guard a hive mate (`MyrmexAIFindGaurdingEntity`,
//! `MyrmexAIEscortEntity`).
//!
//! One goal drives a myrmex at a time, as the goal selector's MOVE flag lets one run, and as the
//! game's selectors do, every other tick: the running goal may go on or stops, the goals of a
//! higher priority are tried in their order (the target selector's searches for items and babies
//! among them), and the running one ticks. Paths are the game's own; where one ends short of a
//! goal above, the myrmex goes straight at it and climbs (the original's climbing navigator).
//! What a worker carries rides it (`startRiding`), held before its jaws by the worker type's
//! passenger attachment (`positionRider`).
use super::*;
use crate::creature::myrmex::blocks::SLOTS;
use mod_api::{BlockKey, EquipmentSlot};
use std::collections::HashSet;

/// `IafConfig.myrmexMaximumWanderRadius`.
const MAX_WANDER: i32 = 50;
/// `MyrmexAIForage.RADIUS`.
const FORAGE_RADIUS: i32 = 16;
/// `MyrmexAIForage`'s `chance`.
const FORAGE_CHANCE: i64 = 2;

/// The cocoon blocks, by key (set at load).
pub static COCOON_KEYS: OnceLock<Vec<BlockKey>> = OnceLock::new();

/// The goal running now, with its state.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Act {
    #[default]
    None,
    StoreBabies([i32; 3]),
    StoreItems { first: bool, main: [i32; 3], room: [i32; 3], cocoon: Option<[i32; 3]> },
    ReEnter { phase: u8, target: [i32; 3] },
    Leave([i32; 3]),
    Forage,
    Items(u32),
    Babies(u32),
    Through([i32; 3]),
    Center([i32; 3]),
    Escort,
    /// A sentinel's hiding spot (`MyrmexAIFindHidingSpot`).
    Hide([i32; 3]),
    /// A royal on its way to its mate (`MyrmexAIMoveToMate`).
    ToMate,
}

/// A myrmex's hive life beyond its goal: `waitTicks`, `keepSearching`, the forage goal's target,
/// `wanderRadius` and `failedToFindPath`, `isEnteringHive`, a soldier's guarded mate, and the
/// searches' lists, kept between their refreshes.
#[derive(Default)]
pub(crate) struct Life {
    pub(crate) act: Act,
    pub(crate) wait_ticks: i32,
    /// `!keepSearching`.
    searching_off: bool,
    forage_target: Option<[i32; 3]>,
    wander_radius: i32,
    failed_paths: i32,
    pub(crate) entering: bool,
    pub(crate) guarding: Option<u32>,
    /// Whether the last path it asked for was found (`!failedToReachDestination`).
    path_ok: bool,
    items: Vec<u32>,
    babies: Vec<u32>,
    /// The tick of its next look about for food (at most one in 20: the look reads 18,513 blocks).
    forage_at: u64,
    /// A sentinel's `wanderRadius` for its hiding spot (32, growing by 32 with each bad spot).
    hide_radius: i32,
}

/// The myrmex a soldier guards (`isBeingGuarded`).
static GUARDED: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
/// The myrmex on their way into their hive (`isEnteringHive`), for the soldiers that guard them.
static ENTERING: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
/// What workers put in cocoons since the cocoons last ticked: (dimension, cocoon, stack).
static DEPOSITS: LazyLock<Mutex<Vec<(String, [i32; 3], ItemStack)>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// What a worker holds in its jaws, by item id, for its renderer (`getItemInHand(MAIN_HAND)`).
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
    name: "myrmex_held",
    default: Held::default,
    codec: Some(AttachmentCodec { encode: encode_held, decode: decode_held }),
    copy_on_death: false,
    sync: true,
};

pub fn forget(id: u32) {
    GUARDED.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    ENTERING.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

pub fn forget_all() {
    GUARDED.lock().unwrap_or_else(|p| p.into_inner()).clear();
    ENTERING.lock().unwrap_or_else(|p| p.into_inner()).clear();
    DEPOSITS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// The deposits waiting for the cocoon at `pos` in `dimension`.
pub fn take_deposits(dimension: &str, pos: [i32; 3]) -> Vec<ItemStack> {
    let mut d = DEPOSITS.lock().unwrap_or_else(|p| p.into_inner());
    if d.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    d.retain(|(dim, at, stack)| {
        if dim == dimension && *at == pos {
            out.push(stack.clone());
            false
        } else {
            true
        }
    });
    out
}

/// `MyrmexAIStoreItems.tick`'s put: into the first slot that is empty or holds the same item with
/// room (the cocoon's 64 at most); what doesn't fit of a stack that merges is lost, as the jaws
/// empty anyway.
pub fn deposit(items: &mut [Option<ItemStack>], stack: ItemStack, max_of: impl Fn(&ItemStack) -> u32) {
    for slot in items.iter_mut() {
        match slot {
            None => {
                *slot = Some(stack);
                return;
            }
            Some(there) if there.same_item(&stack) => {
                let room = max_of(there).min(64).saturating_sub(there.count());
                let k = stack.count().min(room);
                if k > 0 {
                    let _ = there.set_count(there.count() + k);
                    return;
                }
            }
            _ => {}
        }
    }
}

fn center(p: [i32; 3]) -> [f64; 3] {
    [p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5]
}

/// `isCloseEnoughToTarget(target, d)`: within `d` squared of the block's middle.
fn close(me: &Me, target: [i32; 3], d: f64) -> bool {
    dist2(me.pos, center(target)) <= d
}

fn is_empty(host: &dyn ServerHost, level: LevelRef, p: [i32; 3]) -> bool {
    block_id(host, level, p).ends_with("air")
}

/// `MyrmexHive.getGroundedPos`: down while the block below is empty.
fn grounded(host: &dyn ServerHost, level: LevelRef, p: [i32; 3]) -> [i32; 3] {
    let mut q = p;
    while q[1] > 0 && is_empty(host, level, [q[0], q[1] - 1, q[2]]) {
        q[1] -= 1;
    }
    q
}

fn step(facing: u8) -> [i32; 3] {
    match facing {
        0 => [0, 0, 1],
        1 => [-1, 0, 0],
        2 => [0, 0, -1],
        _ => [1, 0, 0],
    }
}

/// `moveToXYZ`: a path there, and whether it was found.
fn go(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, goal: [f64; 3], speed: f64) {
    brain.life.path_ok = me.mob.move_to(host, goal, speed);
}

fn go_block(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, goal: [i32; 3], speed: f64) {
    go(host, me, brain, [goal[0] as f64, goal[1] as f64, goal[2] as f64], speed);
}

/// `pathReachesTarget`: its path was found, and it is still going or there already.
fn reaches(host: &dyn ServerHost, me: &Me, brain: &Brain, target: [i32; 3], d: f64) -> bool {
    brain.life.path_ok && (close(me, target, d) || !nav_done(host, me))
}

/// What a worker carries (`getHeldEntity`: its first passenger).
fn carried(host: &dyn ServerHost, me: &Me) -> Option<EntityRef> {
    me.entity.passengers(host).and_then(|p| p.first().copied())
}

/// `holdingBaby`: what it carries is a myrmex or an egg.
fn holding_baby(host: &dyn ServerHost, me: &Me) -> bool {
    carried(host, me).is_some_and(|e| known(e.id()).is_some())
}

fn main_hand(host: &dyn ServerHost, me: &Me) -> Option<ItemStack> {
    me.living.equipment(host, EquipmentSlot::MainHand)
}

/// `holdingSomething` (a worker's): something on its back, in its jaws, or a target.
fn holding(host: &dyn ServerHost, me: &Me) -> bool {
    if let Some(v) = pass(me.id).and_then(|p| p.holding) {
        return v;
    }
    let v = carried(host, me).is_some() || main_hand(host, me).is_some() || me.mob.target(host).is_some();
    note_pass(me.id, |p| p.holding = Some(v));
    v
}

thread_local! {
    /// While `choose` asks each goal whether it may start, what none of them changes: whether
    /// the myrmex holds something and whether it is in its hive. Several goals ask both, and
    /// `in_hive` reads the floor under every room of the hive.
    static PASS: std::cell::Cell<Option<Pass>> = const { std::cell::Cell::new(None) };
}

#[derive(Clone, Copy)]
struct Pass {
    id: u32,
    holding: Option<bool>,
    in_hive: Option<bool>,
}

/// The pass of myrmex `id`, while `choose` runs for it.
fn pass(id: u32) -> Option<Pass> {
    PASS.with(|p| p.get()).filter(|p| p.id == id)
}

fn note_pass(id: u32, f: impl FnOnce(&mut Pass)) {
    PASS.with(|p| {
        if let Some(mut s) = p.get()
            && s.id == id
        {
            f(&mut s);
            p.set(Some(s));
        }
    });
}

/// Ends the pass however `choose` returns.
struct PassScope;

impl Drop for PassScope {
    fn drop(&mut self) {
        PASS.with(|p| p.set(None));
    }
}

/// `isPassenger`.
fn riding(host: &dyn ServerHost, me: &Me) -> bool {
    me.entity.vehicle(host).is_some()
}

fn sky(host: &dyn ServerHost, me: &Me) -> bool {
    can_see_sky(host, me.level, block_pos(me.pos))
}

/// `Level.isDay`: the sky not darkened by 4 or more (night, a thunderstorm).
fn is_day(host: &dyn ServerHost, level: LevelRef) -> bool {
    level.get_sky_darken(host).is_some_and(|d| d < 4)
}

fn hive_of(host: &mut dyn ServerHost, me: &Me) -> Option<hive::Hive> {
    me.hive.and_then(|h| hive::get(host, &me.dimension, h))
}

/// Which hive a goal goes by.
#[derive(Clone, Copy, PartialEq)]
enum Find {
    /// Its own, else the nearest within the radius (`MyrmexAIReEnterHive`).
    OwnFirst,
    /// The nearest within the radius, else its own (`MyrmexAIMoveThroughHive`).
    NearestThenOwn,
    /// The nearest within the radius only (`MyrmexAILeaveHive`).
    Nearest,
}

fn village(host: &mut dyn ServerHost, me: &Me, radius: i32, find: Find) -> Option<hive::Hive> {
    if find == Find::OwnFirst
        && let Some(h) = hive_of(host, me)
    {
        return Some(h);
    }
    let found = hive::nearest(host, &me.dimension, block_pos(me.pos), radius).and_then(|u| hive::get(host, &me.dimension, u));
    if found.is_none() && find == Find::NearestThenOwn {
        return hive_of(host, me);
    }
    found
}

/// `isInHive`: within √50 of a room's floor (the middle counted); a queen within √300.
pub(crate) fn in_hive(host: &mut dyn ServerHost, me: &Me) -> bool {
    if let Some(v) = pass(me.id).and_then(|p| p.in_hive) {
        return v;
    }
    let v = match hive_of(host, me) {
        None => false,
        Some(h) => {
            let reach = if me.caste == Caste::Queen { 300.0 } else { 50.0 };
            h.all_rooms().into_iter().any(|r| dist2(me.pos, center(grounded(&*host, me.level, r))) <= reach)
        }
    };
    note_pass(me.id, |p| p.in_hive = Some(v));
    v
}

/// `getRandomRoom`: one of the list but its last (`nextInt(size - 1)`), or `fallback`.
fn random_room(rng: &mut u64, list: &[[i32; 3]], fallback: [i32; 3]) -> [i32; 3] {
    if list.is_empty() {
        return fallback;
    }
    list[int(rng, (list.len() as i64 - 1).max(1)) as usize]
}

fn dist_block(a: [i32; 3], b: [i32; 3]) -> i64 {
    (0..3).map(|k| ((a[k] - b[k]) as i64).pow(2)).sum()
}

/// `getClosestEntranceToEntity`: the surface entrance nearest it, three blocks out along its
/// facing, or with `randomize` 7–13 out, 4 up and up to 10 aside.
fn closest_entrance(rng: &mut u64, h: &hive::Hive, at: [i32; 3], randomize: bool) -> [i32; 3] {
    let Some(&(pos, facing)) = h.entrances.iter().min_by_key(|(p, _)| dist_block(*p, at)) else {
        return at;
    };
    let d = step(facing);
    if randomize {
        let out = int(rng, 7) as i32 + 7;
        let p = [pos[0] + d[0] * out, pos[1] + 4, pos[2] + d[2] * out];
        let dx = 10 - int(rng, 20) as i32;
        let dz = 10 - int(rng, 20) as i32;
        [p[0] + dx, p[1], p[2] + dz]
    } else {
        [pos[0] + d[0] * 3, pos[1], pos[2] + d[2] * 3]
    }
}

/// `getClosestEntranceBottomToEntity`.
fn closest_bottom(h: &hive::Hive, at: [i32; 3]) -> [i32; 3] {
    h.bottoms.iter().min_by_key(|(p, _)| dist_block(*p, at)).map(|(p, _)| *p).unwrap_or(at)
}

/// `shouldEnterHive` by caste.
fn should_enter(host: &mut dyn ServerHost, me: &Me, brain: &Brain) -> bool {
    match me.caste {
        Caste::Worker => holding(&*host, me) || !is_day(&*host, me.level),
        Caste::Soldier => match brain.life.guarding.and_then(|g| host.entity(g)) {
            None => true,
            Some(g) => {
                let gsky = g.position(&*host).is_some_and(|p| can_see_sky(&*host, me.level, block_pos(p)));
                !gsky || other_should_enter(host, g, &me.dimension)
            }
        },
        Caste::Sentinel => false,
        Caste::Royal => !breeding(host, me.stage, me.hive, &me.dimension),
        Caste::Queen => true,
    }
}

/// `shouldEnterHive` of another myrmex (the one a soldier guards: a worker, royal or queen).
fn other_should_enter(host: &mut dyn ServerHost, e: EntityRef, dimension: &str) -> bool {
    let Some(k) = known(e.id()) else { return true };
    match k.caste {
        Some(Caste::Worker) => {
            let rides = e.passengers(&*host).is_some_and(|p| !p.is_empty());
            let held = host.living(e).and_then(|l| l.equipment(&*host, EquipmentSlot::MainHand)).is_some();
            let target = host.mob(e).and_then(|m| m.target(&*host)).is_some();
            let day = e.level(&*host).is_some_and(|l| is_day(&*host, l));
            rides || held || target || !day
        }
        Some(Caste::Royal) => !breeding(host, k.stage, (k.hive != 0).then_some(k.hive), dimension),
        Some(Caste::Sentinel) => false,
        _ => true,
    }
}

/// `shouldLeaveHive` by caste.
fn should_leave(host: &mut dyn ServerHost, me: &Me) -> bool {
    match me.caste {
        Caste::Worker => !holding(&*host, me),
        Caste::Soldier | Caste::Queen => false,
        Caste::Sentinel => true,
        Caste::Royal => breeding(host, me.stage, me.hive, &me.dimension),
    }
}

/// `shouldMoveThroughHive` by caste (a worker's never holds: it would have to be holding something
/// and not).
fn should_move_through(host: &mut dyn ServerHost, me: &Me) -> bool {
    match me.caste {
        Caste::Worker => !should_leave(host, me) && !holding(&*host, me),
        Caste::Royal | Caste::Queen => false,
        _ => true,
    }
}

/// `isBreedingSeason`: grown, and no hive or one that breeds.
pub(crate) fn breeding(host: &mut dyn ServerHost, stage: u8, hive: Option<u128>, dimension: &str) -> bool {
    stage >= 2 && hive.and_then(|h| hive::get(host, dimension, h)).is_none_or(|h| h.reproduces)
}

/// A goal's priority by caste (lower runs first), None where the caste has no such goal. The
/// target selector's searches keep their own numbers.
fn priority(caste: Caste, act: &Act) -> Option<u8> {
    use Caste::*;
    Some(match (caste, act) {
        (Worker, Act::StoreBabies(_)) => 2,
        (Worker, Act::Items(_)) => 2,
        (Worker, Act::StoreItems { .. }) => 3,
        (Worker, Act::Babies(_)) => 3,
        (Worker | Royal, Act::ReEnter { .. }) => 4,
        (Soldier, Act::ReEnter { .. }) => 2,
        (Queen, Act::ReEnter { .. }) => 3,
        (Worker | Royal | Soldier, Act::Leave(_)) => 4,
        (Sentinel, Act::Leave(_)) => 3,
        (Worker, Act::Forage) => 6,
        (Worker, Act::Through(_)) => 7,
        (Soldier | Royal, Act::Through(_)) => 5,
        (Royal, Act::Center(_)) => 5,
        (Queen, Act::Center(_)) => 4,
        (Soldier, Act::Escort) => 2,
        (Sentinel, Act::Hide(_)) => 0,
        (Royal, Act::ToMate) => 0,
        _ => return None,
    })
}

/// One tick of the hive life: the worker's carrying and the soldier's guard every tick, the
/// goals every other tick. True when a goal drives it (the stroll then waits).
pub(crate) fn tick(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, data: &mut CreatureData, can_move: bool) -> bool {
    if brain.life.wait_ticks > 0 {
        brain.life.wait_ticks -= 1;
    }
    if me.caste == Caste::Worker {
        carry(host, me);
        let shown = main_hand(&*host, me).map(|s| s.item().id(&*host)).unwrap_or_default();
        if HELD_ITEM.get(host, Holder::Entity(me.id)).map(|h| h.0).unwrap_or_default() != shown {
            let _ = HELD_ITEM.set(host, Holder::Entity(me.id), Held(shown));
        }
    }
    if me.caste == Caste::Soldier {
        guard(host, me, brain, can_move);
    }
    if brain.ticks % 2 == 0 {
        if brain.life.act != Act::None && !continues(host, me, brain, can_move) {
            stop(host, me, brain);
        }
        let current = priority(me.caste, &brain.life.act).unwrap_or(u8::MAX);
        if let Some(next) = choose(host, me, brain, can_move, current) {
            stop(host, me, brain);
            brain.life.act = next;
            start(host, me, brain);
        }
        if brain.life.act != Act::None {
            run(host, me, brain, data);
        }
    }
    let mut e = ENTERING.lock().unwrap_or_else(|p| p.into_inner());
    if brain.life.entering {
        e.insert(me.id);
    } else {
        e.remove(&me.id);
    }
    brain.life.act != Act::None
}

/// The first goal by priority, above `current`, that may start (`canUse`).
fn choose(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, can_move: bool, current: u8) -> Option<Act> {
    if !can_move {
        brain.life.items.clear();
        brain.life.babies.clear();
        return None;
    }
    PASS.with(|p| p.set(Some(Pass { id: me.id, holding: None, in_hive: None })));
    let _pass = PassScope;
    let all = [
        Act::StoreBabies([0; 3]),
        Act::Items(0),
        Act::StoreItems { first: true, main: [0; 3], room: [0; 3], cocoon: None },
        Act::Babies(0),
        Act::ReEnter { phase: 0, target: [0; 3] },
        Act::Leave([0; 3]),
        Act::Forage,
        Act::Through([0; 3]),
        Act::Center([0; 3]),
        Act::Escort,
        Act::Hide([0; 3]),
        Act::ToMate,
    ];
    let mut candidates: Vec<(u8, usize)> = all
        .iter()
        .enumerate()
        .filter(|(_, a)| !me.flying || **a == Act::ToMate)
        .filter_map(|(i, a)| priority(me.caste, a).filter(|p| *p < current).map(|p| (p, i)))
        .collect();
    candidates.sort();
    for (_, i) in candidates {
        if let Some(act) = can_use(host, me, brain, all[i]) {
            return Some(act);
        }
    }
    None
}

/// `canUse` of each goal: the goal with its state when it may start.
fn can_use(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, act: Act) -> Option<Act> {
    let done = nav_done(&*host, me);
    match act {
        Act::StoreBabies(_) => {
            if !holding_baby(&*host, me) || (!should_enter(host, me, brain) && !done) || sky(&*host, me) {
                return None;
            }
            let h = hive_of(host, me)?;
            let room = grounded(&*host, me.level, random_room(&mut brain.rng, &h.nursery, block_pos(me.pos)));
            Some(Act::StoreBabies([room[0], room[1] + 1, room[2]]))
        }
        Act::StoreItems { .. } => {
            if holding_baby(&*host, me) || (!should_enter(host, me, brain) && !done) || main_hand(&*host, me).is_none() {
                return None;
            }
            if riding(&*host, me) || brain.life.wait_ticks > 0 {
                return None;
            }
            let h = hive_of(host, me)?;
            if !in_hive(host, me) {
                return None;
            }
            let main = grounded(&*host, me.level, h.center);
            let room = grounded(&*host, me.level, random_room(&mut brain.rng, &h.food, block_pos(me.pos)));
            let held = main_hand(&*host, me)?;
            let cocoon = nearby_cocoon(host, me, brain, room, &held);
            if cocoon.is_none() {
                brain.life.wait_ticks = 20 + int(&mut brain.rng, 40) as i32;
            }
            go(host, me, brain, center(main), 1.0);
            cocoon.map(|c| Act::StoreItems { first: true, main, room, cocoon: Some(c) })
        }
        Act::ReEnter { .. } => {
            if should_leave(host, me) || !should_enter(host, me, brain) {
                return None;
            }
            let h = village(host, me, 500, Find::OwnFirst)?;
            if riding(&*host, me) || in_hive(host, me) {
                return None;
            }
            let target = grounded(&*host, me.level, closest_entrance(&mut brain.rng, &h, block_pos(me.pos), false));
            go_block(host, me, brain, target, 1.0);
            Some(Act::ReEnter { phase: 0, target })
        }
        Act::Leave(_) => {
            if me.caste == Caste::Queen || riding(&*host, me) || me.stage < 2 {
                return None;
            }
            if !should_leave(host, me) || should_enter(host, me, brain) || !in_hive(host, me) || brain.life.entering {
                return None;
            }
            if me.caste == Caste::Worker && holding(&*host, me) {
                return None;
            }
            let h = village(host, me, 1000, Find::Nearest)?;
            let target = grounded(&*host, me.level, closest_entrance(&mut brain.rng, &h, block_pos(me.pos), true));
            go_block(host, me, brain, target, 1.0);
            Some(Act::Leave(target))
        }
        Act::Forage => forage_can_use(host, me, brain, done).then_some(Act::Forage),
        Act::Items(_) => {
            if holding(&*host, me) || should_enter(host, me, brain) || brain.life.searching_off {
                brain.life.items.clear();
                return None;
            }
            // The list is looked over again every fourth tick.
            if brain.ticks % 4 == 0 {
                brain.life.items = items_near(host, me);
            }
            nearest_of(&*host, me, &brain.life.items).map(Act::Items)
        }
        Act::Babies(_) => {
            if holding(&*host, me) || !done || should_enter(host, me, brain) || brain.life.searching_off || holding_baby(&*host, me) {
                brain.life.babies.clear();
                return None;
            }
            if brain.ticks % 4 == 0 {
                brain.life.babies = babies_near(host, me);
            }
            nearest_of(&*host, me, &brain.life.babies).map(Act::Babies)
        }
        Act::Through(_) => {
            if (me.caste == Caste::Worker && holding(&*host, me)) || !should_move_through(host, me) {
                return None;
            }
            if (!should_enter(host, me, brain) && !done) || sky(&*host, me) {
                return None;
            }
            let h = village(host, me, 300, Find::NearestThenOwn)?;
            if riding(&*host, me) {
                return None;
            }
            let rooms = h.all_rooms();
            let room = grounded(&*host, me.level, random_room(&mut brain.rng, &rooms, block_pos(me.pos)));
            go_block(host, me, brain, room, 1.0);
            Some(Act::Through(room))
        }
        Act::Center(_) => {
            if (!should_enter(host, me, brain) && !done) || sky(&*host, me) {
                return None;
            }
            let h = village(host, me, 300, Find::NearestThenOwn)?;
            let c = grounded(&*host, me.level, h.center);
            let dx = int(&mut brain.rng, 8) as i32 - 4;
            let dz = int(&mut brain.rng, 8) as i32 - 4;
            Some(Act::Center([c[0] + dx, c[1], c[2] + dz]))
        }
        Act::Escort => {
            let g = brain.life.guarding.and_then(|g| host.entity(g))?;
            if me.mob.target(&*host).is_some() || brain.life.entering {
                return None;
            }
            let gsky = g.position(&*host).is_some_and(|p| can_see_sky(&*host, me.level, block_pos(p)));
            (gsky || !sky(&*host, me)).then_some(Act::Escort)
        }
        Act::Hide(_) => {
            // The spot is drawn first, whatever comes of it.
            let radius = if brain.life.hide_radius == 0 { 32 } else { brain.life.hide_radius };
            let spot = hiding_spot(host, me, brain, radius);
            if me.mob.target(&*host).is_some() || !sky(&*host, me) || me.hiding || brain.visible_ticks > 0 {
                return None;
            }
            spot.map(Act::Hide)
        }
        Act::ToMate => {
            if me.mob.target(&*host).is_some() || brain.mate.is_none() || !sky(&*host, me) {
                return None;
            }
            Some(Act::ToMate)
        }
        Act::None => None,
    }
}

/// `getTargetPosition(r)`: a spot on the surface within `r` across.
fn hiding_spot(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, r: i32) -> Option<[i32; 3]> {
    let x = me.pos[0] as i32 + int(&mut brain.rng, 2 * r as i64) as i32 - r;
    let z = me.pos[2] as i32 + int(&mut brain.rng, 2 * r as i64) as i32 - r;
    let y = host
        .surface_heights(&me.dimension, &[(x, z)], mod_api::Heightmap::MotionBlockingNoLeaves)
        .ok()
        .and_then(|v| v.first().copied().flatten())?;
    Some([x, y, z])
}

/// `areMyrmexNear(5)`: another sentinel hiding within (5, 14, 5).
fn hiders_near(host: &mut dyn ServerHost, me: &Me) -> bool {
    let w = me.size[0] as f64 / 2.0;
    let lo = [me.pos[0] - w - 5.0, me.pos[1] - 14.0, me.pos[2] - w - 5.0];
    let hi = [me.pos[0] + w + 5.0, me.pos[1] + me.size[1] as f64 + 14.0, me.pos[2] + w + 5.0];
    me.level.entities_in(&*host, lo, hi).unwrap_or_default().into_iter().any(|e| {
        e.id() != me.id
            && known(e.id()).is_some_and(|k| k.caste == Some(Caste::Sentinel))
            && CREATURE.get(host, Holder::Entity(e.id())).is_ok_and(|d| d.has(flag_bits::HIDING))
    })
}

/// The nearest of `ids` still here.
fn nearest_of(host: &dyn ServerHost, me: &Me, ids: &[u32]) -> Option<u32> {
    let mut best: Option<(f64, u32)> = None;
    for &id in ids {
        let Some(at) = host.entity(id).and_then(|e| e.position(host)) else { continue };
        let d = dist2(at, me.pos);
        if best.is_none_or(|(b, _)| d < b) {
            best = Some((d, id));
        }
    }
    best.map(|(_, id)| id)
}

/// `canContinueToUse` of the running goal.
fn continues(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, can_move: bool) -> bool {
    if !can_move || (me.flying && brain.life.act != Act::ToMate) {
        return false;
    }
    match brain.life.act {
        Act::StoreBabies(room) => {
            holding_baby(&*host, me) && !nav_done(&*host, me) && dist2(me.pos, center(room)) > 3.0 && should_enter(host, me, brain)
        }
        Act::Hide(_) => me.mob.target(&*host).is_none() && !me.hiding && brain.visible_ticks <= 0,
        Act::ToMate => {
            let Some(m) = brain.mate.and_then(|m| host.entity(m)).filter(|e| alive(&*host, *e)) else { return false };
            let near = m.position(&*host).is_some_and(|p| dist2(p, me.pos) < 225.0);
            me.mob.target(&*host).is_none() && (near || !nav_done(&*host, me))
        }
        Act::StoreItems { cocoon, .. } => {
            let Some(c) = cocoon else { return false };
            main_hand(&*host, me).is_some() && usable(host, me, c) && !close(me, c, 3.0) && should_enter(host, me, brain)
        }
        // Home at the middle (`GOTOCENTER`), it keeps to it.
        Act::ReEnter { phase, target } => !(close(me, target, 9.0) && phase != 2),
        Act::Leave(target) => !(close(me, target, 12.0) || should_enter(host, me, brain)) && should_leave(host, me),
        Act::Forage => {
            if brain.life.forage_target.is_none() || brain.life.wait_ticks > 0 {
                return false;
            }
            if should_enter(host, me, brain) {
                brain.life.searching_off = true;
                return false;
            }
            !holding(&*host, me)
        }
        Act::Items(_) => !nav_done(&*host, me) && me.mob.target(&*host).is_none(),
        Act::Babies(_) => !nav_done(&*host, me),
        Act::Through(room) => {
            !should_leave(host, me) && !close(me, room, 3.0) && should_enter(host, me, brain) && !(me.caste == Caste::Worker && holding_baby(&*host, me))
        }
        Act::Center(target) => !nav_done(&*host, me) && dist2(me.pos, center(target)) > 3.0 && should_enter(host, me, brain),
        Act::Escort => {
            let Some(g) = brain.life.guarding.and_then(|g| host.entity(g)) else { return false };
            if me.mob.target(&*host).is_some() || !alive(&*host, g) {
                return false;
            }
            let gp = g.position(&*host).unwrap_or(me.pos);
            let gsky = can_see_sky(&*host, me.level, block_pos(gp));
            (dist2(gp, me.pos) < 225.0 || !nav_done(&*host, me)) && sky(&*host, me) == gsky && !gsky
        }
        Act::None => false,
    }
}

/// `start` of the goal just chosen.
fn start(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain) {
    match brain.life.act {
        Act::StoreBabies(room) => go_block(host, me, brain, room, 1.5),
        Act::Center(target) => go_block(host, me, brain, target, 1.0),
        Act::Items(id) | Act::Babies(id) => {
            if let Some(at) = host.entity(id).and_then(|e| e.position(&*host)) {
                go(host, me, brain, at, 1.0);
            }
        }
        _ => {}
    }
}

/// `stop` of the running goal.
fn stop(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain) {
    match brain.life.act {
        Act::None => return,
        Act::StoreBabies(_) | Act::Leave(_) | Act::Items(_) | Act::Center(_) => {
            let _ = me.mob.stop(host);
        }
        Act::Forage => {
            brain.life.forage_target = None;
            brain.life.searching_off = false;
        }
        Act::Hide(_) => brain.life.hide_radius = 32,
        _ => {}
    }
    if matches!(brain.life.act, Act::Items(_) | Act::Babies(_)) {
        // `TargetGoal.stop`.
        let _ = me.mob.set_target(host, None);
    }
    brain.life.act = Act::None;
}

/// `tick` of the running goal.
fn run(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, data: &mut CreatureData) {
    match brain.life.act {
        Act::Hide(spot) => {
            go(host, me, brain, [spot[0] as f64 + 0.5, spot[1] as f64, spot[2] as f64 + 0.5], 1.0);
            let near = close(me, spot, 9.0);
            if hiders_near(host, me) || on_resin(&*host, me.level, me.pos) {
                if near {
                    let radius = if brain.life.hide_radius == 0 { 32 } else { brain.life.hide_radius } + 32;
                    brain.life.hide_radius = radius;
                    if let Some(next) = hiding_spot(host, me, brain, radius) {
                        brain.life.act = Act::Hide(next);
                    }
                }
            } else if me.mob.target(&*host).is_none() && brain.visible_ticks == 0 && near {
                data.set(flag_bits::HIDING, true);
                let _ = me.mob.stop(host);
            }
        }
        Act::ToMate => {
            // `MyrmexAIMoveToMate.tick`: over the mate, at its own height.
            if let Some(mp) = brain.mate.and_then(|m| host.entity(m)).and_then(|e| e.position(&*host))
                && (dist2(mp, me.pos) > 900.0 || nav_done(&*host, me))
            {
                let at = [mp[0], me.pos[1], mp[2]];
                if me.flying {
                    brain.fly.want(at, 1.0);
                } else {
                    let _ = me.mob.set_wanted_position(host, at, 1.0);
                }
            }
        }
        Act::StoreBabies(room) => {
            go_climbing(host, me, brain, center(room));
            if dist2(me.pos, center(room)) < 4.0 && holding_baby(&*host, me) {
                drop_carried(host, me);
                stop(host, me, brain);
            }
        }
        Act::StoreItems { first, main, room, cocoon } => store_tick(host, me, brain, first, main, room, cocoon),
        Act::ReEnter { phase, target } => {
            let Some(h) = village(host, me, 500, Find::OwnFirst) else { return };
            let (mut phase, mut target) = (phase, target);
            // Can't reach the entrance: another, at random.
            if phase == 0 && !reaches(&*host, me, brain, target, 12.0) {
                target = grounded(&*host, me.level, closest_entrance(&mut brain.rng, &h, block_pos(me.pos), true));
                go_block(host, me, brain, target, 1.0);
            }
            if phase == 0 && close(me, target, 12.0) {
                target = closest_bottom(&h, block_pos(me.pos));
                phase = 1;
                go_block(host, me, brain, target, 1.0);
            }
            if phase == 1 && close(me, target, 12.0) {
                target = grounded(&*host, me.level, h.center);
                phase = 2;
                go_block(host, me, brain, target, 1.0);
            }
            go_climbing(host, me, brain, center(target));
            brain.life.entering = !close(me, target, 14.0) && phase != 2;
            brain.life.act = Act::ReEnter { phase, target };
        }
        Act::Leave(target) => {
            let mut target = target;
            if !reaches(&*host, me, brain, target, 12.0)
                && let Some(h) = village(host, me, 1000, Find::Nearest)
            {
                target = grounded(&*host, me.level, closest_entrance(&mut brain.rng, &h, block_pos(me.pos), true));
                go(host, me, brain, [target[0] as f64, target[1] as f64 + 1.0, target[2] as f64], 1.0);
                brain.life.act = Act::Leave(target);
            }
            go_climbing(host, me, brain, center(target));
        }
        Act::Forage => forage_tick(host, me, brain),
        Act::Items(item) => {
            let Some(e) = host.entity(item).filter(|e| alive_item(&*host, *e)) else {
                stop(host, me, brain);
                return;
            };
            if e.is_in_water(&*host).unwrap_or(false) {
                stop(host, me, brain);
            } else if e.position(&*host).is_some_and(|at| dist2(at, me.pos) < 8.0) {
                pick_up(host, me, e);
                stop(host, me, brain);
            }
        }
        Act::Babies(baby) => {
            if let Some(e) = host.entity(baby)
                && alive(&*host, e)
                && e.position(&*host).is_some_and(|at| dist2(at, me.pos) < 2.0)
            {
                let _ = e.start_riding(host, me.entity, true);
            }
            // `MyrmexAIPickupBabies.tick` ends with `stop()`: the target goes, and the goal runs
            // on while its path does.
            let _ = me.mob.set_target(host, None);
        }
        Act::Through(room) => go_climbing(host, me, brain, center(room)),
        Act::Center(target) => go_climbing(host, me, brain, center(target)),
        Act::Escort => {
            if let Some(g) = brain.life.guarding.and_then(|g| host.entity(g))
                && let Some(gp) = g.position(&*host)
                && (dist2(gp, me.pos) > 900.0 || nav_done(&*host, me))
            {
                go(host, me, brain, gp, 1.0);
            }
        }
        Act::None => {}
    }
}

fn alive_item(host: &dyn ServerHost, e: EntityRef) -> bool {
    host.item_entity(e).and_then(|ie| ie.stack(host)).is_some()
}

/// The soldier's `aiStep` and `MyrmexAIFindGaurdingEntity`: the mate it guards is marked, its way
/// in followed, and let go when dead; with none, every other tick, the nearest grown hive mate
/// that needs a guard (a worker, royal or queen) and has none.
fn guard(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, can_move: bool) {
    if let Some(g) = brain.life.guarding {
        match host.entity(g) {
            Some(e) if alive(&*host, e) => {
                GUARDED.lock().unwrap_or_else(|p| p.into_inner()).insert(g);
                brain.life.entering = ENTERING.lock().unwrap_or_else(|p| p.into_inner()).contains(&g);
            }
            _ => {
                GUARDED.lock().unwrap_or_else(|p| p.into_inner()).remove(&g);
                brain.life.guarding = None;
            }
        }
        return;
    }
    if !can_move || me.mob.target(&*host).is_some() || brain.ticks % 2 != 0 {
        return;
    }
    let follow = me.living.attribute_value(&*host, "minecraft:follow_range").unwrap_or(64.0);
    let lo = [me.pos[0] - follow, me.pos[1] - 4.0, me.pos[2] - follow];
    let hi = [me.pos[0] + follow, me.pos[1] + me.size[1] as f64 + 4.0, me.pos[2] + follow];
    let mut best: Option<(f64, u32)> = None;
    for e in me.level.entities_in(&*host, lo, hi).unwrap_or_default() {
        let Some(k) = known(e.id()) else { continue };
        let needs = matches!(k.caste, Some(Caste::Worker | Caste::Royal | Caste::Queen));
        if !needs || k.stage < 2 || !same_hive(me.id, e.id()) || GUARDED.lock().unwrap_or_else(|p| p.into_inner()).contains(&e.id()) {
            continue;
        }
        let Some(at) = e.position(&*host) else { continue };
        let d = dist2(at, me.pos);
        if best.is_none_or(|(b, _)| d < b) {
            best = Some((d, e.id()));
        }
    }
    if let Some((_, id)) = best {
        brain.life.guarding = Some(id);
    }
}

/// A worker's `aiStep`: an egg item in its jaws becomes an egg that rides it, and what rides it
/// and has grown up gets off.
fn carry(host: &mut dyn ServerHost, me: &Me) {
    if let Some(held) = main_hand(&*host, me) {
        let id = held.item().id(&*host);
        if id == "iceandfire:myrmex_desert_egg" || id == "iceandfire:myrmex_jungle_egg" {
            let ordinal = crate::dragon::tools::custom_data(&*host, &held)
                .and_then(|c| match c.get(&"EggOrdinal".into()) {
                    Some(Tag::Int(v)) => Some(*v),
                    Some(Tag::Byte(v)) => Some(*v as i32),
                    _ => None,
                })
                .unwrap_or(0);
            if let Some(egg) = egg::spawn(host, me.level, me.pos, id.contains("jungle"), ordinal, None)
                && let Some(e) = host.entity(egg)
            {
                let _ = e.start_riding(host, me.entity, true);
            }
            let _ = me.living.set_equipment(host, EquipmentSlot::MainHand, None);
        }
    }
    for p in me.entity.passengers(&*host).unwrap_or_default() {
        if known(p.id()).is_some_and(|k| k.caste.is_some() && k.stage >= 2) {
            let _ = p.stop_riding(host);
        }
    }
}

/// What rides it gets off where it stands (`stopRiding`, `copyPosition`).
fn drop_carried(host: &mut dyn ServerHost, me: &Me) {
    let rotation = me.entity.rotation(&*host);
    for p in me.entity.passengers(&*host).unwrap_or_default() {
        let _ = p.stop_riding(host);
        let _ = p.teleport_to(host, me.pos, rotation);
    }
}

/// The items on the ground within 32 across and 5 up or down that aren't in water.
fn items_near(host: &mut dyn ServerHost, me: &Me) -> Vec<u32> {
    let w = me.size[0] as f64 / 2.0;
    let lo = [me.pos[0] - w - 32.0, me.pos[1] - 5.0, me.pos[2] - w - 32.0];
    let hi = [me.pos[0] + w + 32.0, me.pos[1] + me.size[1] as f64 + 5.0, me.pos[2] + w + 32.0];
    me.level
        .entities_in(&*host, lo, hi)
        .unwrap_or_default()
        .into_iter()
        // `alive_item` is true only for a dropped item: no kind string per entity.
        .filter(|e| alive_item(&*host, *e) && !e.is_in_water(&*host).unwrap_or(false))
        .map(|e| e.id())
        .collect()
}

/// The larvae, pupae and eggs within 20 across and 4 up or down that aren't in a nursery.
fn babies_near(host: &mut dyn ServerHost, me: &Me) -> Vec<u32> {
    let w = me.size[0] as f64 / 2.0;
    let lo = [me.pos[0] - w - 20.0, me.pos[1] - 4.0, me.pos[2] - w - 20.0];
    let hi = [me.pos[0] + w + 20.0, me.pos[1] + me.size[1] as f64 + 4.0, me.pos[2] + w + 20.0];
    let mut out = Vec::new();
    for e in me.level.entities_in(&*host, lo, hi).unwrap_or_default() {
        let Some(k) = known(e.id()) else { continue };
        if k.caste.is_some() && k.stage >= 2 {
            continue;
        }
        if !in_nursery(host, me, e, k) {
            out.push(e.id());
        }
    }
    out
}

/// `isInNursery` of a baby (its hive's: a nursery of it, at random, within 45) or an egg (the
/// nearest hive's within 100).
fn in_nursery(host: &mut dyn ServerHost, me: &Me, baby: EntityRef, k: Known) -> bool {
    let at = baby.position(&*host).unwrap_or(me.pos);
    let h = if k.caste.is_none() {
        hive::nearest(host, &me.dimension, block_pos(at), 100).and_then(|u| hive::get(host, &me.dimension, u))
    } else {
        (k.hive != 0).then(|| hive::get(host, &me.dimension, k.hive)).flatten()
    };
    let Some(h) = h else { return false };
    if h.nursery.is_empty() {
        return false;
    }
    let mut rng = mix(baby.id() as u64 ^ me.now as u64) | 1;
    let room = random_room(&mut rng, &h.nursery, block_pos(at));
    let r = [room[0] as f64, room[1] as f64, room[2] as f64];
    dist2(at, r) < 2025.0
}

/// `MyrmexAIForageForItems.tick`'s take and `onPickupItem`: the whole stack into its jaws; its
/// colony's own resin, thrown by a player, raises that player's standing by 5, with a squish and
/// 1–3 experience by the player.
fn pick_up(host: &mut dyn ServerHost, me: &Me, item: EntityRef) {
    let Some(ie) = host.item_entity(item) else { return };
    let Some(stack) = ie.stack(&*host) else { return };
    let resin = if me.jungle { "iceandfire:myrmex_jungle_resin" } else { "iceandfire:myrmex_desert_resin" };
    if stack.item().id(&*host) == resin
        && let Some(h) = me.hive
        && let Some(thrower) = ie.owner(&*host)
        && let Some(p) = player_of(host, thrower)
    {
        let _ = hive::modify_reputation(host, me.level, h, p.uuid(), 5);
        sound(host, me.level, me.pos, "minecraft:entity.slime.squish", 1.0, 1.0);
        if let Some(at) = thrower.position(&*host) {
            let mut rng = mix(me.id as u64 ^ me.now as u64) | 1;
            let _ = me.level.award_experience(host, at[0], at[1], at[2], 1 + int(&mut rng, 3) as u32);
        }
    }
    let _ = me.living.set_equipment(host, EquipmentSlot::MainHand, Some(stack));
    let _ = item.discard(host);
}

// ---- storing ---------------------------------------------------------------------------------------

/// `MyrmexAIStoreItems.tick`: first to the hive's middle, then to the cocoon; there, what it holds
/// goes in. A cocoon it can't reach gives way to another of the room's.
#[allow(clippy::too_many_arguments)]
fn store_tick(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, first: bool, main: [i32; 3], room: [i32; 3], cocoon: Option<[i32; 3]>) {
    let (mut first, mut cocoon) = (first, cocoon);
    if first {
        if close(me, main, 10.0) {
            if let Some(c) = cocoon {
                go(host, me, brain, center(c), 1.0);
            }
            first = false;
        } else if !reaches(&*host, me, brain, main, 9.0) {
            // "Simple way to stop executing this task."
            cocoon = None;
        } else {
            go_climbing(host, me, brain, center(main));
        }
    }
    if !first && let Some(c) = cocoon {
        let held = main_hand(&*host, me);
        if close(me, c, 9.0)
            && let Some(stack) = held.clone()
            && usable(host, me, c)
        {
            DEPOSITS.lock().unwrap_or_else(|p| p.into_inner()).push((me.dimension.clone(), c, stack));
            let _ = me.living.set_equipment(host, EquipmentSlot::MainHand, None);
            brain.life.entering = false;
        } else if let Some(stack) = held
            && nav_done(&*host, me)
            && !reaches(&*host, me, brain, c, 9.0)
        {
            cocoon = nearby_cocoon(host, me, brain, room, &stack);
            if let Some(next) = cocoon {
                go(host, me, brain, center(next), 1.0);
            }
        } else {
            go_climbing(host, me, brain, center(c));
        }
    }
    brain.life.act = Act::StoreItems { first, main, room, cocoon };
}

fn is_cocoon(host: &dyn ServerHost, level: LevelRef, p: [i32; 3]) -> bool {
    let Some(keys) = COCOON_KEYS.get() else { return false };
    level.block(host, p).is_some_and(|k| keys.contains(&k))
}

/// `isUseableCocoon`: a cocoon there that still takes what it holds.
fn usable(host: &mut dyn ServerHost, me: &Me, cocoon: [i32; 3]) -> bool {
    let Some(held) = main_hand(&*host, me) else { return false };
    is_cocoon(&*host, me.level, cocoon) && !cocoon_full(host, me, cocoon, &held)
}

/// `TileEntityMyrmexCocoon.isFull`, what workers left for it counted.
fn cocoon_full(host: &mut dyn ServerHost, me: &Me, cocoon: [i32; 3], held: &ItemStack) -> bool {
    let Some(be) = host.block_entity(me.level, cocoon) else { return true };
    let mut slots: Vec<Option<ItemStack>> = (0..SLOTS as u32).map(|i| be.item_slot(&*host, i).ok().flatten()).collect();
    let waiting: Vec<ItemStack> = DEPOSITS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .filter(|(dim, at, _)| *dim == me.dimension && *at == cocoon)
        .map(|(_, _, s)| s.clone())
        .collect();
    for stack in waiting {
        deposit(&mut slots, stack, |s| host.max_stack_size(s.item()).unwrap_or(64));
    }
    blocks::is_full(&slots, held, |s| host.max_stack_size(s.item()).unwrap_or(64))
}

/// `getNearbyCocoon`: a cocoon within 15 across and 7 up or down that takes what it holds, at
/// random but never the last one found.
fn nearby_cocoon(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, around: [i32; 3], held: &ItemStack) -> Option<[i32; 3]> {
    let mut found = Vec::new();
    for x in -15..=15 {
        for y in -7..=7 {
            for z in -15..=15 {
                let p = [around[0] + x, around[1] + y, around[2] + z];
                if is_cocoon(&*host, me.level, p) && !cocoon_full(host, me, p, held) {
                    found.push(p);
                }
            }
        }
    }
    if found.is_empty() {
        return None;
    }
    Some(found[int(&mut brain.rng, (found.len() as i64 - 1).max(1)) as usize])
}

// ---- foraging --------------------------------------------------------------------------------------

fn eye(me: &Me) -> [f64; 3] {
    [me.pos[0], me.pos[1] + me.size[1] as f64 * 0.85, me.pos[2]]
}

/// `getEdibleBlocks`: the harvestable blocks within 16 across and 8 up or down, nearest to its
/// eyes first (finding one ends the searching).
fn edible(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain) -> Vec<[i32; 3]> {
    let base = block_pos(me.pos);
    let mut seen: Vec<(BlockKey, bool)> = Vec::new();
    let mut out = Vec::new();
    for x in -FORAGE_RADIUS..=FORAGE_RADIUS {
        for y in -FORAGE_RADIUS / 2..=FORAGE_RADIUS / 2 {
            for z in -FORAGE_RADIUS..=FORAGE_RADIUS {
                let p = [base[0] + x, base[1] + y, base[2] + z];
                let Some(key) = me.level.block(&*host, p) else { continue };
                let food = match seen.iter().find(|(k, _)| *k == key) {
                    Some(&(_, f)) => f,
                    None => {
                        let f = host.block_in_tag(key, "iceandfire:myrmex_harvestables").unwrap_or(false);
                        seen.push((key, f));
                        f
                    }
                };
                if food {
                    out.push(p);
                }
            }
        }
    }
    if !out.is_empty() {
        brain.life.searching_off = true;
    }
    let e = eye(me);
    out.sort_by(|a, b| dist2(center(*a), e).total_cmp(&dist2(center(*b), e)));
    out
}

fn edible_at(host: &dyn ServerHost, me: &Me, p: [i32; 3]) -> bool {
    me.level.block(host, p).and_then(|k| host.block_in_tag(k, "iceandfire:myrmex_harvestables")).unwrap_or(false)
}

/// `MyrmexAIForage.canUse`: a worker that holds nothing, outside its hive, its path done, looks
/// for food about it and sets off for the nearest (one try in two goes on with it); with none,
/// one try in two it searches farther.
fn forage_can_use(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, done: bool) -> bool {
    if me.caste != Caste::Worker || holding(&*host, me) || !done || in_hive(host, me) || should_enter(host, me, brain) {
        return false;
    }
    if riding(&*host, me) || brain.life.wait_ticks > 0 || brain.ticks < brain.life.forage_at {
        return false;
    }
    brain.life.forage_at = brain.ticks + 20;
    let food = edible(host, me, brain);
    match food.first() {
        None => int(&mut brain.rng, FORAGE_CHANCE) == 0 && wander_wider(host, me, brain),
        Some(&nearest) => {
            brain.life.forage_target = Some(nearest);
            go_block(host, me, brain, nearest, 1.0);
            int(&mut brain.rng, FORAGE_CHANCE) == 0
        }
    }
}

/// `increaseRadiusAndWander`: the search widens (the hive's radius, shared and doubled, to 50 at
/// most), and at its widest the worker waits before it looks again (long after ten such); it walks
/// to a random place that far. Its target stays when there is none.
fn wander_wider(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain) -> bool {
    brain.life.searching_off = false;
    if let Some(h) = me.hive
        && let Some(shared) = hive::get(host, &me.dimension, h).map(|hv| hv.wander_radius)
    {
        brain.life.wander_radius = shared;
        let _ = hive::update(host, &me.dimension, h, |hv| hv.wander_radius = (shared * 2).min(MAX_WANDER));
    }
    brain.life.wander_radius *= 2;
    if brain.life.wander_radius >= MAX_WANDER {
        brain.life.wander_radius = MAX_WANDER;
        brain.life.wait_ticks = 80 + int(&mut brain.rng, 40) as i32;
        brain.life.failed_paths += 1;
        if brain.life.failed_paths >= 10 {
            brain.life.wait_ticks = 800 + int(&mut brain.rng, 40) as i32;
        }
    }
    let radius = brain.life.wander_radius;
    if let Some(p) = random_pos(host, me, brain, radius, 7) {
        brain.life.forage_target = Some(p);
    }
    match brain.life.forage_target {
        Some(t) => {
            go_block(host, me, brain, t, 1.0);
            true
        }
        None => false,
    }
}

/// `DefaultRandomPos.getPos`: the best of ten random standing places within `radius` across and
/// `vertical` up or down, on firm ground, out of water.
fn random_pos(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, radius: i32, vertical: i32) -> Option<[i32; 3]> {
    let base = block_pos(me.pos);
    let mut best: Option<(f32, [i32; 3])> = None;
    for _ in 0..10 {
        let mut p = [
            base[0] + int(&mut brain.rng, 2 * radius as i64 + 1) as i32 - radius,
            base[1] + int(&mut brain.rng, 2 * vertical as i64 + 1) as i32 - vertical,
            base[2] + int(&mut brain.rng, 2 * radius as i64 + 1) as i32 - radius,
        ];
        let solid = |host: &dyn ServerHost, p: [i32; 3]| {
            me.level
                .has_collisions(host, [p[0] as f64, p[1] as f64, p[2] as f64, p[0] as f64 + 1.0, p[1] as f64 + 1.0, p[2] as f64 + 1.0])
                .unwrap_or(true)
        };
        let mut up = 0;
        while solid(&*host, p) && up < 8 {
            p[1] += 1;
            up += 1;
        }
        if solid(&*host, p) || !solid(&*host, [p[0], p[1] - 1, p[2]]) {
            continue;
        }
        let here = block_id(&*host, me.level, p);
        if here == "minecraft:water" || here == "minecraft:lava" {
            continue;
        }
        let below = block_id(&*host, me.level, [p[0], p[1] - 1, p[2]]);
        let value = if below.starts_with("iceandfire:myrmex_resin_") || below == "minecraft:grass_block" { 10.0 } else { 0.0 };
        if best.is_none_or(|(b, _)| value > b) {
            best = Some((value, p));
        }
    }
    best.map(|(_, p)| p)
}

/// `MyrmexAIForage.tick`. Searching, at its place (or with no way there) it looks about again and
/// sets off for the nearest food, or searches farther. With food in sight, at it (its eyes within
/// √6) it bites it off: the block goes, the first drop (one of it) into its jaws, the rest
/// strewn; with no way to it, another at random, or it searches again. Food that went meanwhile
/// leaves it standing, as written.
fn forage_tick(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain) {
    let Some(target) = brain.life.forage_target else { return };
    if !brain.life.searching_off {
        if close(me, target, 12.0) || !reaches(&*host, me, brain, target, 12.0) {
            brain.life.failed_paths = 0;
            let food = edible(host, me, brain);
            match food.first() {
                Some(&nearest) => {
                    brain.life.searching_off = true;
                    brain.life.forage_target = Some(nearest);
                    go_block(host, me, brain, nearest, 1.0);
                }
                None => {
                    wander_wider(host, me, brain);
                }
            }
        } else {
            go_climbing(host, me, brain, center(target));
        }
        return;
    }
    brain.life.failed_paths = 0;
    if !edible_at(&*host, me, target) {
        return;
    }
    if dist2(eye(me), center(target)) < 6.0 {
        // `Block.getDrops`, and the block goes only when they aren't empty (a grass block that
        // gives nothing stays, and is tried again).
        let drops = me.level.block_drops(host, target, None, None).ok().flatten().unwrap_or_default();
        let mut drops = drops.into_iter();
        if let Some(first) = drops.next() {
            let _ = me.level.destroy_block(host, target, false, None, false);
            let mut held = first.clone();
            let _ = held.set_count(1);
            let _ = me.living.set_equipment(host, EquipmentSlot::MainHand, Some(held));
            let rest = first.shrink(1);
            let mut rng = mix(me.id as u64 ^ me.now as u64) | 1;
            for stack in rest.into_iter().chain(drops) {
                let at = [target[0] as f64 + unit(&mut rng), target[1] as f64 + unit(&mut rng), target[2] as f64 + unit(&mut rng)];
                let _ = me.level.spawn_item(host, at[0], at[1], at[2], stack, 10);
            }
            // `stop()`, then the selector's own stop: searching again.
            stop(host, me, brain);
            brain.life.wander_radius = FORAGE_RADIUS;
        }
    } else if !reaches(&*host, me, brain, target, 12.0) {
        let food = edible(host, me, brain);
        if food.is_empty() {
            brain.life.searching_off = false;
        } else {
            let pick = food[int(&mut brain.rng, food.len() as i64) as usize];
            brain.life.forage_target = Some(pick);
            go_block(host, me, brain, pick, 1.0);
        }
    } else {
        go_climbing(host, me, brain, center(target));
    }
}
