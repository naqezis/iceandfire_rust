//! Myrmex (`EntityMyrmexBase` and its castes `EntityMyrmexWorker`, `Soldier`, `Sentinel`, `Royal`
//! and `Queen`, with `MyrmexAIAttackMelee`, `MyrmexAIAttackPlayers`, `MyrmexAIDefendHive` and
//! `MyrmexAIWander`): the giant ants of the desert and jungle hives. They grow from larva and
//! pupa, fight with bite and sting by their caste's animations, trade with players their colony
//! trusts and keep a register of their colony (`hive`).
//!
//! Each caste copies the wandering trader, whose merchant screen is the one Ice and Fire opens;
//! the trader's goals give way to the vanilla ones Ice and Fire keeps (float, look at players,
//! look around), and the rest runs in the tick. What a myrmex is: `variant` its colour (1 for
//! jungle), `count` its growth stage, `anim`/`anim_at` the animation it plays, `flags` its poses
//! ([`flag_bits`]); its growth ticks, hive and the queen's egg count are kept unsynced ([`SAVE`]).
//! A larva or pupa is a baby to the game (`Age` far below 0), so it drops nothing, gives no XP,
//! trades nothing and sounds a half octave higher, as vanilla's babies do in Ice and Fire.
pub mod blocks;
pub mod egg;
pub mod flight;
pub mod hive;
pub mod life;
pub mod render;
pub mod staff;
pub mod swarmer;
pub mod trades;

use super::{CreatureData, CREATURE};
use mod_api::{
    ActiveEffect, AttachmentCodec, AttachmentError, AttachmentType, Compound, EntityRef, Hand, Holder, InteractionResult,
    ItemStack, LevelRef, LivingRef, MobRef, ParticleKey, ParticleOptions, ServerHost, SoundSource, Tag,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};

pub const WORKER: &str = "iceandfire:myrmex_worker";
pub const SOLDIER: &str = "iceandfire:myrmex_soldier";
pub const SENTINEL: &str = "iceandfire:myrmex_sentinel";
pub const ROYAL: &str = "iceandfire:myrmex_royal";
pub const QUEEN: &str = "iceandfire:myrmex_queen";

/// `IafConfig.myrmexLarvaTicks` and `myrmexEggTicks`: both read "Myrmex Hatch Length", whose
/// second definition (35000) is the one Forge keeps.
pub const HATCH_TICKS: i32 = 35000;
/// `myrmexPregnantTicks`.
pub const PREGNANT_TICKS: i32 = 2500;
/// A larva's or pupa's `Age`: a baby to the game that grows up on its own never.
const BABY_AGE: i32 = -1_000_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Caste {
    Worker,
    Soldier,
    Sentinel,
    Royal,
    Queen,
}

/// A caste's values (`bakeAttributes`, `IafEntityRegistry`, the renderers).
pub struct Stats {
    pub size: [f32; 2],
    pub health: f64,
    pub speed: f64,
    pub attack: f64,
    pub follow: f64,
    pub armor: f64,
    pub xp: i32,
    pub importance: i32,
    pub model_scale: f32,
}

impl Caste {
    pub const ALL: [Caste; 5] = [Caste::Worker, Caste::Soldier, Caste::Sentinel, Caste::Royal, Caste::Queen];

    pub fn of(kind: &str) -> Option<Caste> {
        Some(match kind {
            WORKER => Caste::Worker,
            SOLDIER => Caste::Soldier,
            SENTINEL => Caste::Sentinel,
            ROYAL => Caste::Royal,
            QUEEN => Caste::Queen,
            _ => return None,
        })
    }

    pub fn id(self) -> &'static str {
        match self {
            Caste::Worker => WORKER,
            Caste::Soldier => SOLDIER,
            Caste::Sentinel => SENTINEL,
            Caste::Royal => ROYAL,
            Caste::Queen => QUEEN,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Caste::Worker => "worker",
            Caste::Soldier => "soldier",
            Caste::Sentinel => "sentinel",
            Caste::Royal => "royal",
            Caste::Queen => "queen",
        }
    }

    pub fn stats(self) -> Stats {
        // B = myrmexBaseAttackStrength, 3.
        let b = 3.0;
        match self {
            Caste::Worker => Stats { size: [0.9, 0.9], health: 20.0, speed: 0.3, attack: b, follow: 32.0, armor: 4.0, xp: 3, importance: 0, model_scale: 0.6 },
            Caste::Soldier => Stats { size: [1.2, 0.95], health: 40.0, speed: 0.35, attack: b * 2.0, follow: 64.0, armor: 6.0, xp: 5, importance: 1, model_scale: 0.8 },
            Caste::Sentinel => Stats { size: [1.3, 1.95], health: 60.0, speed: 0.35, attack: b * 3.0, follow: 64.0, armor: 12.0, xp: 8, importance: 2, model_scale: 0.8 },
            Caste::Royal => Stats { size: [1.9, 1.86], health: 50.0, speed: 0.3, attack: b * 2.0, follow: 64.0, armor: 9.0, xp: 10, importance: 2, model_scale: 1.25 },
            Caste::Queen => Stats { size: [2.9, 1.86], health: 120.0, speed: 0.2, attack: b * 3.5, follow: 128.0, armor: 15.0, xp: 20, importance: 3, model_scale: 1.75 },
        }
    }

    pub fn model_scale(self) -> f32 {
        self.stats().model_scale
    }

    /// The egg's `MyrmexCaste` / the item's `EggOrdinal`: 1 soldier, 2 royal, 3 sentinel, 4 queen,
    /// anything else a worker.
    pub fn from_ordinal(n: i32) -> Caste {
        match n {
            1 => Caste::Soldier,
            2 => Caste::Royal,
            3 => Caste::Sentinel,
            4 => Caste::Queen,
            _ => Caste::Worker,
        }
    }

    /// The priorities of its target goals (`registerGoals`): hurt-by, players, nearest.
    fn target_priorities(self) -> [u8; 3] {
        match self {
            Caste::Worker => [4, 4, 5],
            Caste::Soldier | Caste::Sentinel | Caste::Royal => [3, 4, 4],
            Caste::Queen => [2, 3, 3],
        }
    }
}

/// `getScale`: 0.5 for a larva, 0.75 for a pupa, 1 grown.
pub fn growth_scale(stage: u8) -> f32 {
    match stage {
        0 => 0.5,
        1 => 0.75,
        _ => 1.0,
    }
}

/// The client aims at the trader's 0.6 x 1.95 box (halved for a baby) times `minecraft:scale`:
/// this scale gives it the myrmex's width.
pub fn pick_scale(caste: Caste, stage: u8) -> f64 {
    let w = caste.stats().size[0] as f64 * growth_scale(stage) as f64;
    if stage < 2 { w / 0.3 } else { w / 0.6 }
}

pub mod anim_id {
    pub const NONE: u8 = 0;
    pub const BITE: u8 = 1;
    pub const STING: u8 = 2;
    pub const GRAB: u8 = 3;
    pub const NIBBLE: u8 = 4;
    pub const SLASH: u8 = 5;
    pub const EGG: u8 = 6;
    pub const DIGNEST: u8 = 7;
    pub const WIGGLE: u8 = 8;
}

/// `Animation.create(n)` of each caste's animations.
pub fn anim_length(caste: Caste, id: u8) -> i32 {
    match id {
        anim_id::BITE => 15,
        anim_id::STING => {
            if caste == Caste::Sentinel {
                25
            } else {
                15
            }
        }
        anim_id::GRAB => 15,
        anim_id::NIBBLE => 10,
        anim_id::SLASH => 25,
        anim_id::EGG => 20,
        anim_id::DIGNEST => 45,
        anim_id::WIGGLE => 20,
        _ => 0,
    }
}

/// The myrmex's own bits in [`CreatureData::flags`].
pub mod flag_bits {
    /// A sentinel holds what it grabbed (`getHeldEntity`).
    pub const HOLDING: u32 = 1 << 20;
    /// A sentinel hides in the ground (`isHiding`).
    pub const HIDING: u32 = 1 << 21;
    /// A player trades with it (`hasCustomer`): a hiding sentinel comes up meanwhile.
    pub const TRADING: u32 = 1 << 26;
}

/// The myrmex each player clicked to trade with (by uuid), and the ones whose trading screen is
/// open now: Horizon can't name the host window's trading player (`getTradingPlayer`), so the
/// click and the merchant menu that follows it stand in.
static CLICKED: LazyLock<Mutex<HashMap<u128, u32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static CUSTOMERS: LazyLock<Mutex<HashMap<u128, u32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// A player opened a menu (`player_container_open`): a merchant's after a click on a myrmex is its
/// trade.
pub fn menu_opened(player: u128, menu: &str) {
    let clicked = CLICKED.lock().unwrap_or_else(|p| p.into_inner()).remove(&player);
    if menu == "minecraft:merchant"
        && let Some(id) = clicked
    {
        CUSTOMERS.lock().unwrap_or_else(|p| p.into_inner()).insert(player, id);
    }
}

/// A player closed a menu: its trade, if any, is over.
pub fn menu_closed(player: u128, menu: &str) {
    if menu == "minecraft:merchant" {
        CUSTOMERS.lock().unwrap_or_else(|p| p.into_inner()).remove(&player);
    }
}

fn has_customer(id: u32) -> bool {
    CUSTOMERS.lock().unwrap_or_else(|p| p.into_inner()).values().any(|&m| m == id)
}

// ---- the unsynced save ------------------------------------------------------------------------

/// What a myrmex keeps that its clients don't need: `GrowthTicks`, `HiveUUID`, the queen's
/// `EggTicks` and whether she lacks a home (`MadeHome` false).
#[derive(Clone, Debug, PartialEq)]
pub struct Save {
    pub growth: i32,
    pub hive: u128,
    pub egg_ticks: i32,
    pub no_home: bool,
    /// A royal's `ReleaseTicks`.
    pub release: i32,
    /// A swarmer's summoner (`SummonerUUID`) and its age (`SummonTicks`).
    pub summoner: u128,
    pub alive: i32,
}

impl Default for Save {
    fn default() -> Self {
        Save { growth: 1, hive: 0, egg_ticks: 0, no_home: false, release: 0, summoner: 0, alive: 0 }
    }
}

fn new_save() -> Save {
    Save::default()
}

fn encode(d: &Save) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    c.insert("growth".into(), Tag::Int(d.growth));
    if d.hive != 0 {
        c.insert("hive".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(d.hive).to_vec()));
    }
    c.insert("egg_ticks".into(), Tag::Int(d.egg_ticks));
    c.insert("no_home".into(), Tag::Byte(d.no_home as i8));
    if d.release != 0 {
        c.insert("release".into(), Tag::Int(d.release));
    }
    if d.summoner != 0 {
        c.insert("summoner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(d.summoner).to_vec()));
    }
    if d.alive != 0 {
        c.insert("alive".into(), Tag::Int(d.alive));
    }
    Ok(c)
}

fn decode(c: &Compound) -> Result<Save, AttachmentError> {
    let int = |k: &str| match c.get(&k.into()) {
        Some(Tag::Int(v)) => *v,
        Some(Tag::Byte(v)) => *v as i32,
        _ => 0,
    };
    let uuid = |k: &str| match c.get(&k.into()) {
        Some(Tag::IntArray(v)) if v.len() == 4 => {
            ((v[0] as u32 as u128) << 96) | ((v[1] as u32 as u128) << 64) | ((v[2] as u32 as u128) << 32) | (v[3] as u32 as u128)
        }
        _ => 0,
    };
    Ok(Save {
        growth: int("growth"),
        hive: uuid("hive"),
        egg_ticks: int("egg_ticks"),
        no_home: int("no_home") != 0,
        release: int("release"),
        summoner: uuid("summoner"),
        alive: int("alive"),
    })
}

pub static SAVE: AttachmentType<Save> = AttachmentType {
    namespace: "iceandfire",
    name: "myrmex",
    default: new_save,
    codec: Some(AttachmentCodec { encode, decode }),
    copy_on_death: false,
    sync: false,
};

// ---- what the server knows of each myrmex ----------------------------------------------------------

/// A myrmex or egg as the server last saw it: its caste (None for an egg), stage, colour, hive.
#[derive(Clone, Copy, Debug)]
pub struct Known {
    pub caste: Option<Caste>,
    pub stage: u8,
    pub jungle: bool,
    pub hive: u128,
}

pub static KNOWN: LazyLock<Mutex<HashMap<u32, Known>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn known(id: u32) -> Option<Known> {
    KNOWN.lock().unwrap_or_else(|p| p.into_inner()).get(&id).copied()
}

fn set_known(id: u32, k: Known) {
    KNOWN.lock().unwrap_or_else(|p| p.into_inner()).insert(id, k);
}

/// `entity_size`: the caste's box times its growth (`getScale`), eyes at 0.85 of its height.
pub fn size(id: u32) -> Option<[f32; 3]> {
    let k = known(id)?;
    let caste = k.caste?;
    let g = growth_scale(k.stage);
    let [w, h] = caste.stats().size;
    Some([w * g, h * g, h * g * 0.85])
}

/// `haveSameHive(a, b)`: two myrmex of one colour and colony, or a myrmex and any egg of its colour.
pub fn same_hive(a: u32, b: u32) -> bool {
    let (Some(x), Some(y)) = (known(a), known(b)) else { return false };
    if y.caste.is_none() {
        return x.jungle == y.jungle;
    }
    x.hive != 0 && y.hive != 0 && x.jungle == y.jungle && x.hive == y.hive
}

pub fn is_myrmex(id: u32) -> bool {
    known(id).is_some_and(|k| k.caste.is_some())
}

// ---- the brain ---------------------------------------------------------------------------------------

/// Where a target came from (its goal), by the order the target goals are tried.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum Source {
    #[default]
    None,
    Defend,
    HurtBy,
    Players,
    Nearest,
}

#[derive(Default)]
pub(crate) struct Brain {
    pub(crate) started: bool,
    pub(crate) rng: u64,
    pub(crate) ticks: u64,
    pub(crate) anim: u8,
    pub(crate) anim_tick: i32,
    pub(crate) anim_count: u8,
    /// `MyrmexAIAttackMelee.attackTick`.
    pub(crate) attack_tick: i32,
    pub(crate) source: Source,
    pub(crate) taken: Option<u32>,
    pub(crate) unseen: i32,
    /// The last blow that may anger it (`getLastHurtByMob`), by its count, and the count the
    /// hurt-by goal took last.
    pub(crate) hurt_by: Option<u32>,
    pub(crate) hurt_count: u32,
    pub(crate) hurt_used: u32,
    pub(crate) path_to: Option<[f64; 3]>,
    pub(crate) repath: i32,
    pub(crate) strolling: bool,
    /// A sentinel's grabbed victim and how long it was seen (`visibleTicks`).
    pub(crate) held: Option<u32>,
    pub(crate) visible_ticks: i32,
    pub(crate) life: life::Life,
    /// Whether something this tick went for a goal by `go_climbing` (else it climbs no more).
    pub(crate) climb_touched: bool,
    /// A royal's `daylightTicks`, `breedingTicks`, `mate`, `isMating`, its move control in the air
    /// and whether `AIFlyAtTarget` runs; the royals it saw last for a mate.
    pub(crate) daylight: i32,
    pub(crate) breeding_ticks: i32,
    pub(crate) mate: Option<u32>,
    pub(crate) mating: bool,
    pub(crate) fly: flight::Fly,
    pub(crate) fly_at: bool,
    pub(crate) mate_list: Vec<u32>,
    /// A hiding sentinel's body (`yRot = yRotO`).
    pub(crate) hide_yaw: Option<f32>,
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Blows on myrmex since the last server tick end: (victim, attacker or 0, amount, landed). A
/// blow coming in (`hurt`'s own code, before the invulnerability window) and a blow that landed
/// (`setLastHurtByMob` and the hive's bookkeeping, after it) are told apart.
static HURTS: LazyLock<Mutex<Vec<(u32, i32, f32, bool)>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// The happy villager particle (event 76).
/// `happy_villager` (healing on resin) and `heart` (a royal's courtship).
pub static PARTICLES: OnceLock<[ParticleKey; 2]> = OnceLock::new();

static OWN_HIT: AtomicBool = AtomicBool::new(false);

/// The myrmex that climb now: what they go for is above their feet (`onClimbable` with
/// `entityOnAndBelowPath`). The game asks it of the block a myrmex stands in.
static CLIMBERS: LazyLock<Mutex<std::collections::HashSet<u32>>> = LazyLock::new(|| Mutex::new(std::collections::HashSet::new()));

pub fn climbs(id: u32) -> bool {
    CLIMBERS.lock().unwrap_or_else(|p| p.into_inner()).contains(&id)
}

fn set_climbing(id: u32, on: bool) {
    let mut c = CLIMBERS.lock().unwrap_or_else(|p| p.into_inner());
    if on {
        c.insert(id);
    } else {
        c.remove(&id);
    }
}

/// `onClimbable` for a myrmex: whatever block it stands in is a ladder while it climbs.
struct Climb;

#[mod_api::horizon_part]
impl mod_api::BlockPart for Climb {
    fn is_ladder(&self, _context: &dyn mod_api::LoopContext, event: &mut mod_api::IsLadderEvent) {
        if climbs(event.entity) {
            event.ladder = true;
        }
    }
}

/// At load: the climbing part on what a myrmex stands in (air and biolights).
pub fn register(r: &mut dyn mod_api::Registrar) {
    let climb = std::sync::Arc::new(Climb);
    for b in ["minecraft:air", "minecraft:cave_air", "minecraft:void_air", "iceandfire:myrmex_desert_biolight", "iceandfire:myrmex_jungle_biolight"] {
        let key = r.block_key(b);
        r.attach_block_part(key, "myrmex_climb", climb.clone());
    }
    let _ = life::COCOON_KEYS.set(blocks::COCOONS.iter().map(|b| r.block_key(b)).collect());
    blocks::register(r);
    staff::register(r);
}

pub(crate) fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub(crate) fn next(rng: &mut u64) -> u64 {
    *rng = mix(*rng);
    *rng
}

pub(crate) fn int(rng: &mut u64, bound: i64) -> i64 {
    (next(rng) % bound.max(1) as u64) as i64
}

pub(crate) fn unit(rng: &mut u64) -> f64 {
    (next(rng) >> 11) as f64 / (1u64 << 53) as f64
}

pub(crate) fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

pub(crate) fn kind_of(host: &dyn ServerHost, e: EntityRef) -> String {
    e.kind(host).map(|k| k.id(host)).unwrap_or_default()
}

pub(crate) fn block_id(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> String {
    level.block(host, pos).map(|k| k.id(host)).unwrap_or_default()
}

/// `DragonUtils.isAlive`: living, no statue, no myrmex egg (`IDeadMob`), no dead dragon.
pub(crate) fn alive(host: &dyn ServerHost, e: EntityRef) -> bool {
    if super::is_dead_mob(e.id()) || known(e.id()).is_some_and(|k| k.caste.is_none()) {
        return false;
    }
    host.living(e).and_then(|l| l.health(host)).is_some_and(|h| h > 0.0)
}

pub(crate) fn player_of(host: &mut dyn ServerHost, e: EntityRef) -> Option<mod_api::PlayerRef> {
    if kind_of(&*host, e) != "minecraft:player" {
        return None;
    }
    e.uuid(host).and_then(|u| host.player(u))
}

/// A player in creative or spectator mode (`canBeSeenAsEnemy` false).
pub(crate) fn untouchable(host: &mut dyn ServerHost, e: EntityRef) -> bool {
    player_of(host, e).is_some_and(|p| p.is_creative(&*host).unwrap_or(false) || p.is_spectator(&*host).unwrap_or(false))
}

/// Ice and Fire's monsters (`Enemy`), though the port's copy a wolf or a zombie.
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

fn is_enemy(host: &dyn ServerHost, e: EntityRef, kind: &str) -> bool {
    MONSTERS.contains(&kind) || e.classification(host) == Some(mod_api::MobCategory::Monster)
}

/// `canSeeSkyFromBelowWater(blockPosition())`: above the sea, open sky; below it, a clear column
/// (air or water) up to the sea and open sky there.
pub fn can_see_sky(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    const SEA: i32 = 63;
    if pos[1] >= SEA {
        return level.can_see_sky(host, pos).unwrap_or(false);
    }
    let mut p = [pos[0], SEA, pos[2]];
    if !level.can_see_sky(host, p).unwrap_or(false) {
        return false;
    }
    p[1] -= 1;
    while p[1] > pos[1] {
        let id = block_id(host, level, p);
        if !(id.ends_with("air") || id == "minecraft:water") {
            return false;
        }
        p[1] -= 1;
    }
    true
}

pub(crate) fn block_pos(p: [f64; 3]) -> [i32; 3] {
    [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32]
}

/// `BlockMyrmexResin` (plain or sticky) or `BlockMyrmexConnectedResin` (block or glass).
fn resin(id: &str) -> bool {
    id.starts_with("iceandfire:myrmex_resin_")
        || (id.starts_with("iceandfire:myrmex_") && (id.ends_with("_resin_block") || id.ends_with("_resin_glass")))
}

/// `isOnResin`: the first block below its feet that isn't air is resin.
fn on_resin(host: &dyn ServerHost, level: LevelRef, pos: [f64; 3]) -> bool {
    let mut p = block_pos(pos);
    p[1] -= 1;
    loop {
        let id = block_id(host, level, p);
        if (id.ends_with("air") || id.is_empty()) && p[1] > 1 {
            p[1] -= 1;
            continue;
        }
        return resin(&id);
    }
}

pub(crate) fn sound(host: &mut dyn ServerHost, level: LevelRef, at: [f64; 3], id: &str, volume: f32, pitch: f32) {
    let _ = level.play_sound(host, id, at, SoundSource::Hostile, volume, pitch);
}

/// `playBiteSound` / `playStingSound`: `getMyrmexPitch` (its width) lands as the volume.
fn bite_sound(host: &mut dyn ServerHost, level: LevelRef, at: [f64; 3], width: f32) {
    sound(host, level, at, "iceandfire:myrmex_bite", width, 1.0);
}

fn sting_sound(host: &mut dyn ServerHost, level: LevelRef, at: [f64; 3], width: f32) {
    sound(host, level, at, "iceandfire:myrmex_sting", width, 0.6);
}

pub(crate) fn add_effect(host: &mut dyn ServerHost, living: LivingRef, id: &str, duration: i32, amplifier: i32) {
    if let Some(key) = host.effect_key(id) {
        let _ = living.add_effect(host, &ActiveEffect::new(key, duration, amplifier, false, true, true));
    }
}

/// A blow of its own (`hurt(mobAttack(this), damage)`); true if it hurt.
fn own_hit(host: &mut dyn ServerHost, by: EntityRef, t: EntityRef, damage: f32) -> bool {
    OWN_HIT.store(true, Ordering::SeqCst);
    let hurt = t.hurt(host, "minecraft:mob_attack", damage, Some(by), Some(by));
    OWN_HIT.store(false, Ordering::SeqCst);
    hurt.unwrap_or(false)
}

/// Its box, from its feet.
fn bounds(pos: [f64; 3], size: [f32; 2]) -> [[f64; 3]; 2] {
    let half = size[0] as f64 / 2.0;
    [[pos[0] - half, pos[1], pos[2] - half], [pos[0] + half, pos[1] + size[1] as f64, pos[2] + half]]
}

fn intersects(a: [[f64; 3]; 2], b: [[f64; 3]; 2]) -> bool {
    (0..3).all(|k| a[0][k] < b[1][k] && b[0][k] < a[1][k])
}

/// `getAttackBounds`: its box grown by 1 + 0.65 of its growth's scale on every side.
fn attack_bounds(pos: [f64; 3], size: [f32; 2], stage: u8) -> [[f64; 3]; 2] {
    let g = 1.0 + growth_scale(stage) as f64 * 0.65;
    let b = bounds(pos, size);
    [[b[0][0] - g, b[0][1] - g, b[0][2] - g], [b[1][0] + g, b[1][1] + g, b[1][2] + g]]
}

fn target_bounds(host: &dyn ServerHost, t: EntityRef) -> Option<[[f64; 3]; 2]> {
    let p = t.position(host)?;
    let d = t.dimensions(host).map(|d| [d[0] as f32, d[1] as f32]).unwrap_or([0.6, 1.8]);
    Some(bounds(p, d))
}

/// The animation it plays now; `setAnimation` stores a new one and keeps the tick running
/// (Citadel's handler only starts the count over when one ends).
pub(crate) fn set_anim(brain: &mut Brain, data: &mut CreatureData, id: u8, now: i64) {
    if brain.anim == id {
        return;
    }
    brain.anim = id;
    brain.anim_count = brain.anim_count.wrapping_add(1);
    data.anim = (brain.anim_count << 4) | (id & 15);
    data.anim_at = now - brain.anim_tick as i64;
}

/// `AnimationHandler.updateAnimations`, last in its tick.
fn advance_anim(caste: Caste, brain: &mut Brain, data: &mut CreatureData) {
    if brain.anim == anim_id::NONE {
        brain.anim_tick = 0;
        return;
    }
    let len = anim_length(caste, brain.anim);
    if brain.anim_tick < len {
        brain.anim_tick += 1;
    }
    if brain.anim_tick >= len {
        brain.anim_tick = 0;
        brain.anim = anim_id::NONE;
        data.anim &= !15;
    }
}

// ---- joining -----------------------------------------------------------------------------------

fn tag_value<'a>(tags: &'a [String], prefix: &str) -> Option<&'a str> {
    tags.iter().find_map(|t| t.strip_prefix(prefix))
}

/// A myrmex joined its level. The first time (`finalizeSpawn` and the creating code): its colour
/// and stage from the tags the creating code gave it (`iaf_variant_<0|1>`, `iaf_stage_<n>`,
/// `iaf_hive_<uuid>`, `iaf_nohive`), else the hive nearest within 400 and its biome, else a coin;
/// its offers; its loot table. Every time: Ice and Fire's goals and values.
pub fn join(host: &mut dyn ServerHost, id: u32, loaded: bool) {
    let Some(entity) = host.entity(id) else { return };
    let Some(caste) = Caste::of(&kind_of(&*host, entity)) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    let mut save = SAVE.get(host, Holder::Entity(id)).unwrap_or_default();
    let dimension = level.dimension_id().to_string();
    let stats = caste.stats();
    let uuid = entity.uuid(host).unwrap_or(0);
    let fresh = data.ready == 0;
    if fresh {
        let tags = entity.tags(&*host).unwrap_or_default();
        let now = level.game_time(&*host).unwrap_or(0) as u64;
        let mut rng = mix(id as u64 ^ now.rotate_left(17) ^ 0x3E1F_0000) | 1;
        let variant = tag_value(&tags, "iaf_variant_").and_then(|n| n.parse::<u8>().ok());
        let stage = tag_value(&tags, "iaf_stage_").and_then(|n| n.parse::<u8>().ok()).unwrap_or(2).min(2);
        let mut hive = tag_value(&tags, "iaf_hive_").and_then(|h| u128::from_str_radix(h, 16).ok());
        let no_hive = tags.iter().any(|t| t == "iaf_nohive");
        let no_home = tags.iter().any(|t| t == "iaf_nohome");
        // `finalizeSpawn`: the nearest hive within 400 (plus its own radius) is its own.
        if hive.is_none() && !no_hive && variant.is_none() {
            hive = hive::nearest(host, &dimension, block_pos(pos), 400);
        }
        let jungle = match variant {
            Some(v) => v == 1,
            None => match hive.and_then(|h| hive::get(host, &dimension, h)) {
                Some(h) => {
                    let biome = level.biome_at(&*host, h.center).unwrap_or_default();
                    level.biome_in_tag(&*host, &biome, "minecraft:is_jungle").unwrap_or(false)
                }
                None => next(&mut rng) & 1 == 1,
            },
        };
        for t in tags.iter().filter(|t| t.starts_with("iaf_variant_") || t.starts_with("iaf_stage_") || t.starts_with("iaf_hive_") || *t == "iaf_nohive" || *t == "iaf_nohome") {
            let _ = entity.remove_tag(host, t);
        }
        data.ready = 1;
        data.variant = jungle as u8;
        data.count = stage;
        save.growth = 1;
        save.hive = hive.unwrap_or(0);
        save.no_home = no_home;
        if let Some(h) = hive {
            let _ = hive::update(host, &dimension, h, |h| h.add_member(uuid));
        }
        // Its offers, rolled once (`getOffers` at its first save), and what it drops.
        let offers = trades::roll(caste, jungle, &mut |bound| int(&mut rng, bound as i64) as i32);
        let mut nbt = Compound::new();
        nbt.insert("Offers".into(), Tag::Compound(offers));
        nbt.insert("DespawnDelay".into(), Tag::Int(0));
        nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
        nbt.insert("Age".into(), Tag::Int(if stage < 2 { BABY_AGE } else { 0 }));
        let colour = if jungle { "jungle" } else { "desert" };
        nbt.insert("DeathLootTable".into(), Tag::String(format!("iceandfire:entities/myrmex_{}_{colour}", caste.name()).as_str().into()));
        let _ = entity.merge_nbt(host, nbt);
    } else if loaded && save.hive != 0 {
        // `readAdditionalSaveData` binds it to its hive again (`getHiveFromUUID`, `setHive`).
        if hive::get(host, &dimension, save.hive).is_some() {
            let _ = hive::update(host, &dimension, save.hive, |h| h.add_member(uuid));
        } else {
            save.hive = 0;
        }
    }
    use mod_api::GoalSpec;
    let (look, around) = match caste {
        Caste::Worker => (9, 10),
        Caste::Soldier => (7, 8),
        Caste::Sentinel => (6, 7),
        Caste::Royal => (7, 7),
        Caste::Queen => (6, 7),
    };
    super::set_goals(
        host,
        mob,
        &[
            (0, GoalSpec::Float),
            (look, GoalSpec::LookAtPlayer { range: 6.0, probability: 0.02, only_horizontal: false, mobs: false, only: None }),
            (around, GoalSpec::RandomLookAround),
        ],
        &[],
    );
    let _ = mob.set_persistence_required(host);
    let stage = data.count.min(2);
    let _ = living.set_attribute_base(host, "minecraft:max_health", stats.health);
    let _ = living.set_attribute_base(host, "minecraft:movement_speed", stats.speed);
    let _ = living.set_attribute_base(host, "minecraft:attack_damage", stats.attack);
    let _ = living.set_attribute_base(host, "minecraft:follow_range", stats.follow);
    let _ = living.set_attribute_base(host, "minecraft:armor", stats.armor);
    let _ = living.set_attribute_base(host, "minecraft:step_height", 1.0);
    let _ = living.set_attribute_base(host, "minecraft:jump_strength", 0.52);
    let _ = living.set_attribute_base(host, "minecraft:scale", pick_scale(caste, stage));
    if fresh {
        let _ = living.set_health(host, stats.health as f32);
    }
    set_known(id, Known { caste: Some(caste), stage, jungle: data.variant == 1, hive: save.hive });
    let _ = CREATURE.set(host, Holder::Entity(id), data);
    let _ = SAVE.set(host, Holder::Entity(id), save);
}

pub fn forget(id: u32) {
    set_climbing(id, false);
    life::forget(id);
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    KNOWN.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    KNOWN.lock().unwrap_or_else(|p| p.into_inner()).clear();
    HURTS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    CLIMBERS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    DIGGING.lock().unwrap_or_else(|p| p.into_inner()).clear();
    life::forget_all();
    swarmer::forget_all();
    staff::forget_all();
    egg::forget_all();
    blocks::forget_all();
    hive::forget_all();
    render::forget_all();
}

/// What a myrmex gives in experience (`getExperienceReward`): its caste's, nothing as a baby.
pub fn experience(id: u32, kind: &str) -> Option<i32> {
    let caste = Caste::of(kind)?;
    Some(match known(id) {
        Some(k) if k.stage < 2 => 0,
        _ => caste.stats().xp,
    })
}

// ---- the tick ------------------------------------------------------------------------------------

/// Myrmex taken away this tick (two royals that mated): the game ticks no removed entity.
static GONE: LazyLock<Mutex<std::collections::HashSet<u32>>> = LazyLock::new(|| Mutex::new(std::collections::HashSet::new()));

/// One server tick of a myrmex, before its template's.
pub fn tick(host: &mut dyn ServerHost, id: u32) {
    if GONE.lock().unwrap_or_else(|p| p.into_inner()).contains(&id) {
        return;
    }
    let taken = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    let mut brain = taken.unwrap_or_default();
    tick_with(host, id, &mut brain);
    if host.entity(id).is_some() {
        BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
    }
}

/// The myrmex as one tick sees it.
pub(crate) struct Me {
    pub(crate) id: u32,
    pub(crate) entity: EntityRef,
    pub(crate) living: LivingRef,
    pub(crate) mob: MobRef,
    pub(crate) level: LevelRef,
    pub(crate) dimension: String,
    pub(crate) pos: [f64; 3],
    pub(crate) caste: Caste,
    pub(crate) stage: u8,
    pub(crate) size: [f32; 2],
    pub(crate) hive: Option<u128>,
    pub(crate) jungle: bool,
    pub(crate) now: i64,
    /// A sentinel hiding; a royal in the air (`isFlying() && !onGround()`).
    pub(crate) hiding: bool,
    pub(crate) flying: bool,
}

fn tick_with(host: &mut dyn ServerHost, id: u32, brain: &mut Brain) {
    let Some(entity) = host.entity(id) else { return };
    let Some(caste) = Caste::of(&kind_of(&*host, entity)) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 || living.health(&*host).is_none_or(|h| h <= 0.0) {
        return;
    }
    let mut save = SAVE.get(host, Holder::Entity(id)).unwrap_or_default();
    let before = data.clone();
    let save_before = save.clone();
    if !brain.started {
        brain.started = true;
        brain.rng = mix(id as u64 ^ 0x3E1F_7A11) | 1;
        // A myrmex loaded or seen anew takes its animation up where its data says.
        brain.anim = data.anim & 15;
        brain.anim_count = data.anim >> 4;
        let now = level.game_time(&*host).unwrap_or(0);
        brain.anim_tick = (now - data.anim_at).clamp(0, 100) as i32;
        if brain.anim != anim_id::NONE && brain.anim_tick >= anim_length(caste, brain.anim) {
            brain.anim = anim_id::NONE;
            brain.anim_tick = 0;
            data.anim &= !15;
        }
    }
    brain.ticks += 1;
    let now = level.game_time(&*host).unwrap_or(0);
    let dimension = level.dimension_id().to_string();
    let mut stage = data.count.min(2);
    let stats = caste.stats();
    let g = growth_scale(stage);
    let me = Me {
        id,
        entity,
        living,
        mob,
        level,
        dimension: dimension.clone(),
        pos,
        caste,
        stage,
        size: [stats.size[0] * g, stats.size[1] * g],
        hive: (save.hive != 0).then_some(save.hive),
        jungle: data.variant == 1,
        now,
        hiding: data.has(flag_bits::HIDING),
        flying: data.has(crate::creature::flag::FLYING) && !entity.on_ground(&*host).unwrap_or(true),
    };

    // A queen ticks her hive (`MyrmexHive.tick`, called by nothing else).
    if caste == Caste::Queen
        && let Some(h) = me.hive
    {
        hive::tick(host, &dimension, h);
        // A named queen names her colony (`setCustomName`: `colonyName`).
        if brain.ticks % 20 == 0
            && let Some(name) = custom_name(host, entity)
        {
            let _ = hive::update(host, &dimension, h, |hv| {
                if hv.colony_name != name {
                    hv.colony_name = name.clone();
                }
            });
        }
    }

    let hiding = data.has(flag_bits::HIDING);
    let can_move = stage >= 2
        && match caste {
            Caste::Sentinel => brain.held.is_none() && !hiding,
            Caste::Queen => !save.no_home,
            _ => true,
        };

    // The target goals; without AI (`Mob.isNoAi`) none runs: it keeps and takes nobody.
    let target = if me.mob.no_ai(&*host) == Some(true) {
        if me.mob.target(&*host).is_some() {
            let _ = me.mob.set_target(host, None);
        }
        None
    } else {
        targets(host, &me, brain, can_move)
    };

    // `MyrmexAIAttackMelee`.
    if let Some(t) = target
        && can_move
    {
        attack(host, &me, brain, &mut data, t);
    } else {
        set_climbing(id, false);
    }

    // The castes' `aiStep`: blows on their animations' ticks.
    match caste {
        Caste::Sentinel => sentinel_step(host, &me, brain, &mut data, target),
        Caste::Royal => {
            if royal_step(host, &me, brain, &mut data, &mut save, target, can_move) {
                // It mated: it is gone, a queen stands where it was.
                return;
            }
        }
        Caste::Queen => {
            // `aiStep`: a queen under the sky digs her nest and skips the rest of her step.
            if queen_nest(host, &me, brain, &mut data, &mut save) {
                set_known(id, Known { caste: Some(caste), stage, jungle: data.variant == 1, hive: save.hive });
                advance_anim(caste, brain, &mut data);
                let _ = CREATURE.set(host, Holder::Entity(id), data);
                let _ = SAVE.set(host, Holder::Entity(id), save);
                return;
            }
            queen_eggs(host, &me, brain, &mut data, &mut save);
            queen_step(host, &me, brain, &mut data, target);
        }
        _ => {}
    }

    // The hive goals (`life`).
    let busy = life::tick(host, &me, brain, &mut data, can_move && target.is_none());

    // `MyrmexAIWander`: a myrmex with no hive strolls (a worker only under the open sky), when no
    // goal before it drives it.
    let target_now = me.mob.target(&*host);
    let wanders = me.hive.is_none() && (caste != Caste::Worker || can_see_sky(&*host, level, block_pos(pos)));
    if target_now.is_none() && can_move && wanders && !busy {
        wander(host, &me, brain);
    } else {
        brain.strolling = false;
    }

    // `EntityMyrmexBase.tick` after the AI: growth, the baby's wiggle, the targets it lets go,
    // its healing on resin.
    if stage < 2 {
        save.growth += 1;
        if save.growth == HATCH_TICKS {
            stage += 1;
            save.growth = 0;
            data.count = stage;
            grow(host, &me, stage);
        }
        if int(&mut brain.rng, 150) == 0 && brain.anim == anim_id::NONE {
            set_anim(brain, &mut data, anim_id::WIGGLE, now);
        }
    }
    if let Some(t) = me.mob.target(&*host) {
        let te = t.entity();
        let player = player_of(host, te);
        let peaceful = level.difficulty(&*host) == Some("peaceful");
        // The climbing navigator isn't done while it hangs on a wall on its way.
        let navigating = !nav_done(&*host, &me) || !entity.on_ground(&*host).unwrap_or(true);
        let mut drop = (peaceful && player.is_some()) || (player.is_none() && !navigating);
        if same_hive(id, te.id()) {
            drop = true;
        }
        if let (Some(p), Some(h)) = (player, me.hive)
            && hive::get(host, &dimension, h).is_some_and(|hv| hv.reputation_of(p.uuid()) >= 25)
        {
            drop = true;
        }
        if drop {
            let _ = me.mob.set_target(host, None);
            brain.taken = None;
            brain.source = Source::None;
        }
    }
    let health = living.health(&*host).unwrap_or(0.0);
    let max = living.attribute_value(&*host, "minecraft:max_health").unwrap_or(stats.health) as f32;
    if health < max && entity.tick_count(&*host).unwrap_or(1) % 500 == 0 && on_resin(&*host, level, pos) {
        let _ = living.heal(host, 1.0);
        if let Some(keys) = PARTICLES.get() {
            let [w, h] = me.size;
            let at = [pos[0], pos[1] + 0.5 + h as f64 * 0.5, pos[2]];
            let _ = level.send_particles(host, &ParticleOptions::simple(keys[0]), None, at, [w as f64 * 0.6, h as f64 * 0.3, w as f64 * 0.6], 0.02, 7);
        }
    }
    if !brain.climb_touched {
        set_climbing(id, false);
    }
    brain.climb_touched = false;
    advance_anim(caste, brain, &mut data);
    let carries = caste == Caste::Worker && entity.passengers(&*host).is_some_and(|p| !p.is_empty());
    data.set(flag_bits::HOLDING, brain.held.is_some() || carries);
    // A royal's flight pose and beating wings need it off the ground too (`isFlying() &&
    // !onGround()`); Horizon's client keeps no reliable `on_ground`, so the server's goes along.
    data.set(crate::creature::flag::AIRBORNE, !entity.on_ground(&*host).unwrap_or(true));
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data.clone());
    }
    if save != save_before {
        let _ = SAVE.set(host, Holder::Entity(id), save.clone());
    }
    set_known(id, Known { caste: Some(caste), stage, jungle: data.variant == 1, hive: save.hive });
}

/// Its growth stage moved on: its box, its aim and whether the game counts it a baby.
fn grow(host: &mut dyn ServerHost, me: &Me, stage: u8) {
    let _ = me.living.set_attribute_base(host, "minecraft:scale", pick_scale(me.caste, stage));
    let mut nbt = Compound::new();
    nbt.insert("Age".into(), Tag::Int(if stage < 2 { BABY_AGE } else { 0 }));
    let _ = me.entity.merge_nbt(host, nbt);
}

// ---- targets -------------------------------------------------------------------------------------

/// `TargetGoal.canContinueToUse` for what it fights, then, every other tick, the target goals in
/// their order: the hive's defence, the one that hurt it, players, the nearest living thing.
fn targets(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, can_move: bool) -> Option<LivingRef> {
    let follow = me.living.attribute_value(&*host, "minecraft:follow_range").unwrap_or(me.caste.stats().follow);
    let mut target = me.mob.target(&*host);
    if let Some(t) = target {
        let te = t.entity();
        if brain.taken != Some(te.id()) {
            // Set by something else (its sting, a command): treat it as the hurt-by goal's.
            brain.taken = Some(te.id());
            brain.source = Source::HurtBy;
            brain.unseen = 0;
        }
        let near = te.position(&*host).is_some_and(|tp| dist2(tp, me.pos) <= follow * follow);
        let same_level = te.level(&*host).is_some_and(|l| l == me.level);
        let mut keep = alive(&*host, te) && near && same_level && !untouchable(host, te);
        if keep && brain.source != Source::Defend {
            if me.living.has_line_of_sight(&*host, te).unwrap_or(false) {
                brain.unseen = 0;
            } else {
                brain.unseen += 1;
                keep = brain.unseen <= 60;
            }
        }
        if !keep {
            let _ = me.mob.set_target(host, None);
            brain.taken = None;
            brain.source = Source::None;
            target = None;
        }
    } else {
        brain.taken = None;
        brain.source = Source::None;
    }
    if brain.ticks % 2 != 0 {
        return target;
    }
    let [hurt_p, players_p, nearest_p] = me.caste.target_priorities();
    let current = match brain.source {
        Source::None => u8::MAX,
        Source::Defend => 1,
        Source::HurtBy => hurt_p,
        Source::Players => players_p,
        Source::Nearest => nearest_p,
    };
    let take = |host: &mut dyn ServerHost, brain: &mut Brain, t: LivingRef, source: Source| {
        let _ = me.mob.set_target(host, Some(t));
        brain.taken = Some(t.entity().id());
        brain.source = source;
        brain.unseen = 0;
        Some(t)
    };
    // `MyrmexAIDefendHive` (1): its hive's nearest aggressor, else one time in twenty the nearest
    // player its colony would fight.
    if current > 1
        && can_move
        && let Some(h) = me.hive
    {
        let mut found = hive::nearest_aggressor(host, &me.dimension, h, me.pos)
            .and_then(|a| host.entity(a))
            .filter(|e| e.id() != me.id && alive(&*host, *e))
            .and_then(|e| host.living(e));
        if let Some(t) = found
            && untouchable(host, t.entity())
        {
            found = None;
        }
        if found.is_none() && int(&mut brain.rng, 20) == 0 {
            found = hive::nearest_target_player(host, me.level, h, me.pos)
                .map(|p| p.entity())
                .filter(|e| alive(&*host, *e))
                .and_then(|e| host.living(e));
            if let Some(t) = found
                && untouchable(host, t.entity())
            {
                found = None;
            }
        }
        if let Some(t) = found {
            return take(host, brain, t, Source::Defend);
        }
    }
    // `HurtByTargetGoal`: a new blow (the hive's rules decided whether it counts).
    if current > hurt_p
        && brain.hurt_count != brain.hurt_used
        && let Some(a) = brain.hurt_by.and_then(|a| host.entity(a))
    {
        brain.hurt_used = brain.hurt_count;
        if a.id() != me.id && alive(&*host, a) && !untouchable(host, a) && !same_hive(me.id, a.id())
            && let Some(t) = host.living(a)
        {
            return take(host, brain, t, Source::HurtBy);
        }
    }
    // `MyrmexAIAttackPlayers`: a player in reach it sees, if it has no hive or the colony would
    // fight them (one time in ten).
    if current > players_p && int(&mut brain.rng, 5) == 0 {
        let eye = [me.pos[0], me.pos[1] + me.size[1] as f64 * 0.85, me.pos[2]];
        let mut best: Option<(f64, LivingRef)> = None;
        for p in me.level.online_players(&*host).unwrap_or_default() {
            let pe = p.entity();
            if !alive(&*host, pe) || untouchable(host, pe) {
                continue;
            }
            if let Some(h) = me.hive
                && hive::get(host, &me.dimension, h).is_some_and(|hv| hv.reputation_of(p.uuid()) >= 25)
            {
                continue;
            }
            let Some(at) = pe.position(&*host) else { continue };
            let d = dist2(at, eye);
            if d > follow * follow || !me.living.has_line_of_sight(&*host, pe).unwrap_or(false) {
                continue;
            }
            if best.as_ref().is_none_or(|(b, _)| d < *b)
                && let Some(l) = host.living(pe)
            {
                best = Some((d, l));
            }
        }
        if let Some((_, t)) = best {
            return take(host, brain, t, Source::Players);
        }
    }
    // `NearestAttackableTargetGoal<LivingEntity>`: the nearest living thing it sees that is no
    // monster and no colony mate (a worker only with an empty mouth), one time in ten (the
    // sentinel's one time in four).
    let chance = if me.caste == Caste::Sentinel { 2 } else { 5 };
    if current > nearest_p && int(&mut brain.rng, chance) == 0 {
        let held = me.living.equipment(&*host, mod_api::EquipmentSlot::MainHand).is_some();
        if !(me.caste == Caste::Worker && held)
            && let Some(t) = nearest_prey(host, me, follow)
        {
            return take(host, brain, t, Source::Nearest);
        }
    }
    target
}

fn nearest_prey(host: &mut dyn ServerHost, me: &Me, follow: f64) -> Option<LivingRef> {
    let eye = [me.pos[0], me.pos[1] + me.size[1] as f64 * 0.85, me.pos[2]];
    let half = me.size[0] as f64 / 2.0;
    let lo = [me.pos[0] - half - follow, me.pos[1] - 4.0, me.pos[2] - half - follow];
    let hi = [me.pos[0] + half + follow, me.pos[1] + me.size[1] as f64 + 4.0, me.pos[2] + half + follow];
    let mut best: Option<(f64, LivingRef)> = None;
    for e in me.level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if e.id() == me.id || !alive(&*host, e) || same_hive(me.id, e.id()) {
            continue;
        }
        let kind = kind_of(&*host, e);
        if kind == "minecraft:armor_stand" || is_enemy(&*host, e, &kind) || untouchable(host, e) {
            continue;
        }
        if me.caste == Caste::Royal {
            let k = known(e.id());
            let royal = kind == swarmer::TYPE || k.is_some_and(|k| k.caste == Some(Caste::Royal));
            if royal || (k.is_some_and(|k| k.caste.is_some()) && life::breeding(host, me.stage, me.hive, &me.dimension)) {
                continue;
            }
        }
        let Some(l) = host.living(e) else { continue };
        let Some(at) = e.position(&*host) else { continue };
        let d = dist2(at, eye);
        if d > follow * follow || !me.living.has_line_of_sight(&*host, e).unwrap_or(false) {
            continue;
        }
        if best.as_ref().is_none_or(|(b, _)| d < *b) {
            best = Some((d, l));
        }
    }
    best.map(|(_, l)| l)
}

// ---- fighting -------------------------------------------------------------------------------------

/// `MyrmexAIAttackMelee`: after its target every tick at its own speed, and a blow when it is in
/// reach (4 x width² + the target's width against the distance² to its feet), 20 ticks apart.
fn attack(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, data: &mut CreatureData, t: LivingRef) {
    let te = t.entity();
    if let Some(p) = player_of(host, te)
        && let Some(h) = me.hive
        && hive::get(host, &me.dimension, h).is_some_and(|hv| hv.reputation_of(p.uuid()) >= 25)
    {
        return;
    }
    let Some(tp) = te.position(&*host) else { return };
    if me.flying {
        // In the air its navigator flies (`FlyMoveHelper`): at the target, unless `AIFlyAtTarget`
        // has its eyes in view.
        if !brain.fly_at {
            brain.fly.want(tp, 1.0);
        }
    } else {
        brain.repath -= 1;
        let moved = brain.path_to.is_none_or(|p| dist2(p, tp) >= 1.0);
        if moved || brain.repath <= 0 || me.mob.is_done(&*host).unwrap_or(true) {
            let _ = me.mob.move_to(host, tp, 1.0);
            brain.path_to = Some(tp);
            brain.repath = 4 + int(&mut brain.rng, 7) as i32;
        }
        // The climbing navigator goes up walls: with no path left, straight at the target,
        // climbing when it is above.
        go_climbing(host, me, brain, tp);
    }
    if let Some(eye) = te.eye_position(&*host) {
        let _ = me.mob.look_at(host, eye);
    }
    brain.attack_tick = (brain.attack_tick - 1).max(0);
    let tw = te.dimensions(&*host).map(|d| d[0] as f64).unwrap_or(0.6);
    let w = me.size[0] as f64;
    let reach = (w * 2.0) * (w * 2.0) + tw;
    if dist2(me.pos, tp) <= reach && brain.attack_tick <= 0 {
        brain.attack_tick = 20;
        let _ = me.living.swing(host, Hand::Main, true);
        hurt_target(host, me, brain, data, t);
    }
}

/// With its path done short of `goal`, straight at it; climbing while `goal` is above its feet.
pub(crate) fn go_climbing(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, goal: [f64; 3]) {
    let above = goal[1] > me.pos[1] + 0.5;
    let near = (goal[0] - me.pos[0]).powi(2) + (goal[2] - me.pos[2]).powi(2) < 24.0 * 24.0;
    set_climbing(me.id, above && near);
    brain.climb_touched = true;
    if me.mob.is_done(&*host).unwrap_or(true) && dist2(goal, me.pos) > 1.0 {
        let _ = me.mob.set_wanted_position(host, goal, 1.0);
    }
}

/// `getNavigation().isDone()` of the climbing navigator: the game's path is done, and it isn't
/// climbing towards its goal.
pub(crate) fn nav_done(host: &dyn ServerHost, me: &Me) -> bool {
    me.mob.is_done(host).unwrap_or(true) && !climbs(me.id)
}

/// The castes' `doHurtTarget`.
fn hurt_target(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, data: &mut CreatureData, t: LivingRef) {
    let te = t.entity();
    let damage = me.living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(me.caste.stats().attack) as f32;
    match me.caste {
        Caste::Worker | Caste::Soldier => {
            if brain.anim == anim_id::STING || brain.anim == anim_id::BITE {
                return;
            }
            let sting = next(&mut brain.rng) & 1 == 1;
            set_anim(brain, data, if sting { anim_id::STING } else { anim_id::BITE }, me.now);
            let hurt = own_hit(host, me.entity, te, damage);
            if sting && hurt {
                sting_sound(host, me.level, me.pos, me.size[0]);
                add_effect(host, t, "minecraft:poison", 200, 2);
                let _ = me.mob.set_target(host, Some(t));
            } else {
                bite_sound(host, me.level, me.pos, me.size[0]);
            }
            drop_held(host, me, brain);
        }
        Caste::Sentinel => {
            if matches!(brain.anim, anim_id::STING | anim_id::SLASH | anim_id::GRAB) || brain.held.is_some() {
                return;
            }
            let tw = te.dimensions(&*host).map(|d| d[0]).unwrap_or(0.6);
            let id = if int(&mut brain.rng, 2) == 0 && tw < 2.0 {
                anim_id::GRAB
            } else if next(&mut brain.rng) & 1 == 1 {
                anim_id::STING
            } else {
                anim_id::SLASH
            };
            set_anim(brain, data, id, me.now);
            brain.visible_ticks = 300;
        }
        Caste::Royal | Caste::Queen => {
            if brain.anim == anim_id::STING || brain.anim == anim_id::BITE {
                return;
            }
            let sting = next(&mut brain.rng) & 1 == 1;
            set_anim(brain, data, if sting { anim_id::STING } else { anim_id::BITE }, me.now);
            if me.caste == Caste::Queen {
                drop_held(host, me, brain);
            }
        }
    }
}

/// One time in three it lets fall what it holds in its mouth (server), and what rides it gets off.
fn drop_held(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain) {
    if int(&mut brain.rng, 3) == 0
        && let Some(stack) = me.living.equipment(&*host, mod_api::EquipmentSlot::MainHand)
    {
        let _ = me.level.spawn_item(host, me.pos[0], me.pos[1] + 0.5, me.pos[2], stack, 10);
        let _ = me.living.set_equipment(host, mod_api::EquipmentSlot::MainHand, None);
    }
    for p in me.entity.passengers(&*host).unwrap_or_default() {
        let _ = p.stop_riding(host);
    }
}

/// A blow on its target if their boxes meet (`getAttackBounds().intersects`).
fn reaches(host: &dyn ServerHost, me: &Me, t: EntityRef) -> bool {
    target_bounds(host, t).is_some_and(|b| intersects(attack_bounds(me.pos, me.size, me.stage), b))
}

/// `EntityMyrmexSentinel.aiStep`.
fn sentinel_step(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, data: &mut CreatureData, target: Option<LivingRef>) {
    let target = target.filter(|_| me.mob.target(&*host).is_some());
    brain.visible_ticks = (brain.visible_ticks - 1).max(0);
    if target.is_some() {
        brain.visible_ticks = 100;
    }
    let holding = brain.held.is_some();
    if holding || on_resin(&*host, me.level, me.pos) || target.is_some() || brain.visible_ticks > 0 {
        data.set(flag_bits::HIDING, false);
    }
    // Hiding, its body stays still (`yRot = yRotO`), unless someone trades with it (`hiding &&
    // !hasCustomer`), when it comes up for the while.
    let trading = has_customer(me.entity.id());
    data.set(flag_bits::TRADING, trading);
    if data.has(flag_bits::HIDING) && !trading {
        let now = me.entity.rotation(&*host).unwrap_or([0.0; 2]);
        let yaw = *brain.hide_yaw.get_or_insert(now[0]);
        if now[0] != yaw {
            let _ = me.entity.set_rotation(host, yaw, now[1]);
        }
    } else {
        brain.hide_yaw = None;
    }
    let damage = me.living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(9.0) as i32;
    let tick = brain.anim_tick;
    if let Some(v) = brain.held.and_then(|v| host.entity(v)) {
        set_anim(brain, data, anim_id::NIBBLE, me.now);
        if brain.anim_tick == 5 {
            bite_sound(host, me.level, me.pos, me.size[0]);
            own_hit(host, me.entity, v, (damage / 6) as f32);
        }
    }
    if let Some(t) = target {
        let te = t.entity();
        if brain.anim == anim_id::GRAB && tick == 7 {
            sting_sound(host, me.level, me.pos, me.size[0]);
            if reaches(&*host, me, te) {
                own_hit(host, me.entity, te, (damage / 2) as f32);
                let dead_dragon = crate::dragon::DragonKind::of_type(&kind_of(&*host, te)).is_some() && !alive(&*host, te);
                if !dead_dragon && alive(&*host, te) {
                    let _ = te.stop_riding(host);
                    brain.held = Some(te.id());
                }
            }
        }
        if brain.anim == anim_id::SLASH && tick % 5 == 0 && tick <= 20 {
            bite_sound(host, me.level, me.pos, me.size[0]);
            if reaches(&*host, me, te) {
                own_hit(host, me.entity, te, (damage / 4) as f32);
            }
        }
    }
    if brain.anim == anim_id::STING && (tick == 0 || tick == 10) {
        sting_sound(host, me.level, me.pos, me.size[0]);
    }
    if let Some(t) = target
        && brain.anim == anim_id::STING
        && (tick == 6 || tick == 16)
        && t.entity().position(&*host).is_some_and(|tp| dist2(tp, me.pos) < 18.0)
    {
        own_hit(host, me.entity, t.entity(), damage as f32);
        add_effect(host, t, "minecraft:poison", 100, 3);
    }
    hold(host, me, brain);
}

/// `positionRider` for what a sentinel holds: 1.25 blocks before it, 0.35 up (a tall one's feet
/// lower), drawn in over its grab; a player who sneaks gets away.
fn hold(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain) {
    let Some(v) = brain.held.and_then(|v| host.entity(v)) else {
        brain.held = None;
        return;
    };
    if !alive(&*host, v) {
        brain.held = None;
        return;
    }
    if player_of(host, v).is_some() && v.is_shift_key_down(&*host).unwrap_or(false) {
        brain.held = None;
        return;
    }
    let (mut radius, mut extra_y) = (1.25f64, 0.35f64);
    if brain.anim == anim_id::GRAB {
        let m = brain.anim_tick.clamp(0, 10) as f64;
        radius = 3.25 - m * 0.2;
        extra_y = m * 0.035;
    }
    if let Some(d) = v.dimensions(&*host)
        && d[1] >= 1.75
    {
        extra_y = d[1] as f64 - 2.0;
    }
    let yaw = me.entity.rotation(&*host).map(|r| r[0]).unwrap_or(0.0) as f64;
    let a = yaw.to_radians();
    let at = [me.pos[0] + radius * (std::f64::consts::PI + a).sin(), me.pos[1] + extra_y, me.pos[2] + radius * a.cos()];
    let _ = v.teleport_to(host, at, None);
    match player_of(host, v) {
        Some(p) => {
            let _ = p.set_velocity(host, [0.0, 0.0, 0.0]);
        }
        None => {
            let _ = v.set_velocity(host, [0.0, 0.0, 0.0]);
        }
    }
    let _ = v.reset_fall_distance(host);
}

/// `EntityMyrmexRoyal.aiStep`: its lift in the air (+0.08 a tick, 0.16 in water), its take-off
/// (under the open sky after 300 ticks of daylight in the breeding season, with no target, on the
/// ground and not mating), its release ticks, its courtship (`MyrmexAIFindMate` and the mating), the
/// flight goals (`AIFlyAtTarget`, `AIFlyRandom`) and its `FlyMoveHelper`, and its blows: bite 6 or
/// sting 12 with poison II for 70 ticks, on tick 6. True when it mated: it and its mate are gone,
/// and a queen with no home stands where it was.
#[allow(clippy::too_many_arguments)]
fn royal_step(
    host: &mut dyn ServerHost,
    me: &Me,
    brain: &mut Brain,
    data: &mut CreatureData,
    save: &mut Save,
    target: Option<LivingRef>,
    can_move: bool,
) -> bool {
    use crate::creature::flag;
    let sky = can_see_sky(&*host, me.level, block_pos(me.pos));
    let on_ground = me.entity.on_ground(&*host).unwrap_or(true);
    let flying = me.flying;
    let breeding = life::breeding(host, me.stage, me.hive, &me.dimension);
    let mut v = me.entity.velocity(&*host).unwrap_or([0.0; 3]);
    let mut moved = false;
    if flying {
        v[1] += if me.entity.is_in_water(&*host).unwrap_or(false) { 0.16 } else { 0.08 };
        moved = true;
    }
    brain.daylight = if sky { brain.daylight + 1 } else { 0 };
    if flying && sky && breeding {
        save.release += 1;
    }
    if !flying && sky && brain.daylight > 300 && breeding && me.mob.target(&*host).is_none() && can_move && on_ground && !brain.mating {
        data.set(flag::FLYING, true);
        v[1] += 0.42;
        moved = true;
    }
    // `MyrmexAIFindMate`, with its target selector, every other tick.
    if brain.ticks % 2 == 0 {
        find_mate(host, me, brain, save, can_move);
    }
    // In the air: the flight goals, then the move control.
    if flying {
        if let Some(t) = target {
            if flight::fly_at_target(host, me.entity, &mut brain.fly, &mut brain.fly_at, &mut brain.rng, t.entity()) {
                hurt_target(host, me, brain, data, t);
            }
        } else {
            brain.fly_at = false;
            if brain.ticks % 2 == 0 && brain.life.act != life::Act::ToMate {
                flight::fly_random(host, me.mob, me.level, me.pos, &mut brain.fly, &mut brain.rng, None, false);
            }
        }
        flight::fly_move(host, me.entity, me.level, me.pos, &mut brain.fly, &mut v, target.map(|t| t.entity()), &mut brain.rng);
    } else {
        brain.fly_at = false;
    }
    // The mating: hearts every tick; within 10 both land, and on the ground for more than 100
    // ticks they are gone and a queen with no home stands here.
    if let Some(m) = brain.mate {
        flight::hearts(host, me.level, me.pos, me.size, 7);
        match host.entity(m).filter(|e| alive(&*host, *e)) {
            None => {
                brain.mate = None;
                with_brain(m, |b| b.mate = None);
            }
            Some(mate) => {
                let mp = mate.position(&*host).unwrap_or(me.pos);
                if dist2(mp, me.pos) < 100.0 {
                    data.set(flag::FLYING, false);
                    if let Ok(mut md) = CREATURE.get(host, Holder::Entity(m))
                        && md.has(flag::FLYING)
                    {
                        md.set(flag::FLYING, false);
                        let _ = CREATURE.set(host, Holder::Entity(m), md);
                    }
                    brain.mating = true;
                    if on_ground && mate.on_ground(&*host).unwrap_or(true) {
                        brain.breeding_ticks += 1;
                        if brain.breeding_ticks > 100 {
                            GONE.lock().unwrap_or_else(|p| p.into_inner()).extend([m, me.id]);
                            let _ = mate.discard(host);
                            let _ = me.entity.discard(host);
                            let mut nbt = Compound::new();
                            nbt.insert(
                                "Tags".into(),
                                Tag::List(vec![
                                    Tag::String(format!("iaf_variant_{}", me.jungle as u8).as_str().into()),
                                    Tag::String("iaf_nohome".into()),
                                ]),
                            );
                            if let Some(rot) = me.entity.rotation(&*host) {
                                nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(rot[0].to_bits()), Tag::Float(rot[1].to_bits())]));
                            }
                            let _ = host.summon(&me.dimension, QUEEN, me.pos, nbt);
                            brain.mating = false;
                            return true;
                        }
                    }
                }
                with_brain(m, |b| b.mate = Some(me.id));
            }
        }
    }
    if moved || flying {
        let _ = me.entity.set_velocity(host, v);
    }
    let Some(t) = target else { return false };
    let damage = me.living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(6.0) as i32;
    if brain.anim_tick != 6 {
        return false;
    }
    if brain.anim == anim_id::BITE {
        bite_sound(host, me.level, me.pos, me.size[0]);
        if reaches(&*host, me, t.entity()) {
            own_hit(host, me.entity, t.entity(), damage as f32);
        }
    }
    if brain.anim == anim_id::STING {
        sting_sound(host, me.level, me.pos, me.size[0]);
        if reaches(&*host, me, t.entity()) {
            own_hit(host, me.entity, t.entity(), (damage * 2) as f32);
            add_effect(host, t, "minecraft:poison", 70, 1);
        }
    }
    false
}

/// Its custom name (`hasCustomName`, `getCustomName`), if it has one.
pub(crate) fn custom_name(host: &mut dyn ServerHost, entity: EntityRef) -> Option<String> {
    let named = entity.nbt(host).is_some_and(|n| n.get(&"CustomName".into()).is_some());
    named.then(|| entity.name(&*host)).flatten().filter(|n| !n.is_empty())
}

/// Changes the brain of another myrmex (one not ticking now).
fn with_brain(id: u32, f: impl FnOnce(&mut Brain)) {
    if let Some(b) = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&id) {
        f(b);
    }
}

/// `MyrmexAIFindMate`: after 400 ticks of release, at least √2000 from the middle of its hive (or
/// the nearest within 100), with no target and no mate, the nearest grown royal within
/// (100, 50, 100) it may mate with becomes its mate (20 hearts). The royals about it are looked over
/// every fourth tick.
fn find_mate(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, save: &Save, can_move: bool) {
    if !can_move || me.mob.target(&*host).is_some() || save.release < 400 || brain.mate.is_some() {
        brain.mate_list.clear();
        return;
    }
    let village = me
        .hive
        .and_then(|h| hive::get(host, &me.dimension, h))
        .or_else(|| hive::nearest(host, &me.dimension, block_pos(me.pos), 100).and_then(|u| hive::get(host, &me.dimension, u)));
    if let Some(v) = village {
        let dx = v.center[0] as f64 + 0.5 - me.pos[0];
        let dz = v.center[2] as f64 + 0.5 - me.pos[2];
        if dx * dx + 0.25 + dz * dz < 2000.0 {
            return;
        }
    }
    if brain.ticks % 4 == 0 {
        let half = me.size[0] as f64 / 2.0;
        let lo = [me.pos[0] - half - 100.0, me.pos[1] - 50.0, me.pos[2] - half - 100.0];
        let hi = [me.pos[0] + half + 100.0, me.pos[1] + me.size[1] as f64 + 50.0, me.pos[2] + half + 100.0];
        brain.mate_list = me
            .level
            .entities_in(&*host, lo, hi)
            .unwrap_or_default()
            .into_iter()
            .filter(|e| known(e.id()).is_some_and(|k| k.caste == Some(Caste::Royal) && k.stage >= 2))
            .map(|e| e.id())
            .collect();
    }
    let mut found: Vec<(f64, u32)> = brain
        .mate_list
        .iter()
        .filter_map(|&id| host.entity(id).and_then(|e| e.position(&*host)).map(|p| (dist2(p, me.pos), id)))
        .collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    if let Some(&(_, m)) = found.iter().find(|(_, id)| can_mate(me, *id)) {
        brain.mate = Some(m);
        flight::hearts(host, me.level, me.pos, me.size, 20);
    }
}

/// `canMate`: another royal (not a swarmer), of another hive when both have one.
fn can_mate(me: &Me, other: u32) -> bool {
    if other == me.id {
        return false;
    }
    let Some(k) = known(other) else { return false };
    if k.caste != Some(Caste::Royal) {
        return false;
    }
    match me.hive {
        Some(a) if k.hive != 0 => a != k.hive,
        _ => true,
    }
}

/// `EntityMyrmexQueen.aiStep`'s blows: bite 10 on tick 6; sting 20 with poison III and a push to
/// the north-west (always that way: `-0.5 / f * 4` on both axes).
fn queen_step(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, _data: &mut CreatureData, target: Option<LivingRef>) {
    let damage = me.living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(10.5) as i32;
    if brain.anim == anim_id::STING && brain.anim_tick == 0 {
        sting_sound(host, me.level, me.pos, me.size[0]);
    }
    let Some(t) = target else { return };
    let te = t.entity();
    if brain.anim == anim_id::BITE && brain.anim_tick == 6 {
        bite_sound(host, me.level, me.pos, me.size[0]);
        if reaches(&*host, me, te) {
            own_hit(host, me.entity, te, damage as f32);
        }
    }
    if brain.anim == anim_id::STING && brain.anim_tick == 6 && reaches(&*host, me, te) {
        own_hit(host, me.entity, te, (damage * 2) as f32);
        add_effect(host, t, "minecraft:poison", 200, 2);
        let f = (0.5f64 * 0.5 + 0.5 * 0.5).sqrt() as f32 as f64;
        let v = te.velocity(&*host).unwrap_or([0.0; 3]);
        let mut nv = [v[0] * 0.5 - 0.5 / f * 4.0, v[1] + 1.0, v[2] * 0.5 - 0.5 / f * 4.0];
        if te.on_ground(&*host).unwrap_or(false) {
            nv[1] += 0.4;
        }
        match player_of(host, te) {
            Some(p) => {
                let _ = p.set_velocity(host, nv);
            }
            None => {
                let _ = te.set_velocity(host, nv);
            }
        }
    }
}

/// Queens in their digging animation, which nothing hurts (`isInvulnerableTo`).
static DIGGING: LazyLock<Mutex<std::collections::HashSet<u32>>> = LazyLock::new(|| Mutex::new(std::collections::HashSet::new()));

/// The queen's home (`EntityMyrmexQueen.aiStep`): with a home, grown and under a roof she counts
/// towards her next egg; under the open sky (any queen, a larva too) she digs (`DIGNEST`), and on
/// its 42nd tick a nest is dug 11 to 20 blocks below her (`placeSmallGen`), she moves into its
/// chamber, invisible for 30 ticks, and three workers come with her. True when she dug.
fn queen_nest(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, data: &mut CreatureData, save: &mut Save) -> bool {
    let block = block_pos(me.pos);
    let sky = can_see_sky(&*host, me.level, block);
    let mut digging = false;
    if !save.no_home && me.stage >= 2 && !sky {
        save.egg_ticks += 1;
    } else if sky {
        set_anim(brain, data, anim_id::DIGNEST, me.now);
        digging = true;
    }
    {
        let mut d = DIGGING.lock().unwrap_or_else(|p| p.into_inner());
        if digging || brain.anim == anim_id::DIGNEST {
            d.insert(me.id);
        } else {
            d.remove(&me.id);
        }
    }
    if !(digging && brain.anim_tick == 42) {
        return false;
    }
    let down = 15.max(block[1] - 20 + int(&mut brain.rng, 10) as i32);
    let at = [block[0], down, block[2]];
    let uuid = ((next(&mut brain.rng) as u128) << 64) | next(&mut brain.rng) as u128;
    let seed = next(&mut brain.rng);
    let mut hive_made = {
        let mut live = crate::world::myrmex_hive::Live { host: &mut *host, level: me.level };
        crate::world::myrmex_hive::small_hive(&mut live, seed, me.jungle, uuid, at)
    };
    if let Some(queen) = me.entity.uuid(host) {
        hive_made.add_member(queen);
    }
    hive::add(host, &me.dimension, hive_made);
    save.no_home = false;
    save.hive = uuid;
    let spot = [at[0] as f64, down as f64, at[2] as f64];
    let _ = me.entity.teleport_to(host, spot, None);
    add_effect(host, me.living, "minecraft:invisibility", 30, 0);
    let variant = me.jungle as u8;
    for _ in 0..3 {
        let mut nbt = Compound::new();
        nbt.insert(
            "Tags".into(),
            Tag::List(vec![
                Tag::String(format!("iaf_variant_{variant}").as_str().into()),
                Tag::String(format!("iaf_hive_{uuid:032x}").as_str().into()),
            ]),
        );
        let _ = host.summon(&me.dimension, WORKER, spot, nbt);
    }
    DIGGING.lock().unwrap_or_else(|p| p.into_inner()).remove(&me.id);
    true
}

/// `getRandomCaste`: with royals 50 % workers, 25 % soldiers, 15 % sentinels, 10 % royals;
/// without, 60 % workers, 20 % soldiers, 20 % sentinels. As an egg ordinal.
fn random_caste(rng: &mut u64, royal: bool) -> i32 {
    let r = unit(rng) as f32;
    if royal {
        if r > 0.9 {
            2
        } else if r > 0.75 {
            3
        } else if r > 0.5 {
            1
        } else {
            0
        }
    } else if r > 0.8 {
        3
    } else if r > 0.6 {
        1
    } else {
        0
    }
}

/// The queen's eggs: with a home, grown and under a roof she counts; past 2500 (and with no hive,
/// or one with room and breeding) she lays one 5.25 blocks behind her, where there is air, on her
/// egg animation's tenth tick.
fn queen_eggs(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain, data: &mut CreatureData, save: &mut Save) {
    if save.egg_ticks <= PREGNANT_TICKS {
        return;
    }
    let hive = me.hive.and_then(|h| hive::get(host, &me.dimension, h));
    if me.hive.is_some() && !hive.as_ref().is_some_and(|h| h.repopulate()) {
        return;
    }
    let body = me.entity.body_yaw(&*host).unwrap_or(0.0);
    let radius = -5.25f32;
    let angle = 0.017_453_292_f32 * body;
    let extra_x = (radius * (std::f32::consts::PI + angle).sin()) as f64;
    let extra_z = (radius * angle.cos()) as f64;
    let at = [me.pos[0] + extra_x, me.pos[1] + 0.75, me.pos[2] + extra_z];
    let spot = block_pos(at);
    if !block_id(&*host, me.level, spot).ends_with("air") {
        return;
    }
    set_anim(brain, data, anim_id::EGG, me.now);
    if brain.anim_tick == 10 {
        let royal = hive.as_ref().is_none_or(|h| h.reproduces);
        let ordinal = random_caste(&mut brain.rng, royal);
        egg::spawn(host, me.level, at, me.jungle, ordinal, me.hive);
        save.egg_ticks = 0;
    }
}

// ---- strolling ------------------------------------------------------------------------------------

/// `WaterAvoidingRandomStrollGoal(1.0)`: now and then (one goal tick in 60) a walk to a random
/// standing place within 10 blocks across and 7 up or down that is not water, the best of ten by
/// `getWalkTargetValue` (resin or grass under it beats the rest).
pub(crate) fn wander(host: &mut dyn ServerHost, me: &Me, brain: &mut Brain) {
    if brain.strolling {
        if me.mob.is_done(&*host).unwrap_or(true) {
            brain.strolling = false;
        }
        return;
    }
    if brain.ticks % 2 != 0 || me.mob.no_action_time(&*host).unwrap_or(0) >= 100 || int(&mut brain.rng, 60) != 0 {
        return;
    }
    let base = block_pos(me.pos);
    let mut best: Option<(f32, [i32; 3])> = None;
    for _ in 0..10 {
        let mut p = [
            base[0] + int(&mut brain.rng, 21) as i32 - 10,
            base[1] + int(&mut brain.rng, 15) as i32 - 7,
            base[2] + int(&mut brain.rng, 21) as i32 - 10,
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
    if let Some((_, p)) = best
        && me.mob.move_to(host, [p[0] as f64 + 0.5, p[1] as f64, p[2] as f64 + 0.5], 1.0)
    {
        brain.strolling = true;
    }
}

// ---- blows, deaths and clicks ---------------------------------------------------------------------

/// A blow coming in (`hurt`): a larva or pupa takes nothing from a wall. Cancel when true.
pub fn incoming(id: u32, damage_type: &str, causing: i32, amount: f32) -> bool {
    let Some(k) = known(id) else { return false };
    if k.caste.is_none() {
        return egg::incoming(id, damage_type);
    }
    if k.stage < 2 && damage_type == "minecraft:in_wall" {
        return true;
    }
    // A royal takes no fall damage (`checkFallDamage` does nothing).
    if k.caste == Some(Caste::Royal) && damage_type == "minecraft:fall" {
        return true;
    }
    // A digging queen is invulnerable (`isInvulnerableTo`), but not to what passes invulnerability.
    if DIGGING.lock().unwrap_or_else(|p| p.into_inner()).contains(&id)
        && !matches!(damage_type, "minecraft:generic_kill" | "minecraft:out_of_world")
    {
        return true;
    }
    HURTS.lock().unwrap_or_else(|p| p.into_inner()).push((id, causing, amount, false));
    false
}

/// A blow that landed on a myrmex (past its invulnerability): who did it is remembered and its
/// hive's bookkeeping follows at the tick end.
pub fn landed(id: u32, causing: i32, amount: f32) {
    if is_myrmex(id) {
        HURTS.lock().unwrap_or_else(|p| p.into_inner()).push((id, causing, amount, true));
    }
}

/// The blows since the last tick end, as the server can now answer for them: a baby wiggles, a
/// worker or queen drops what it holds, a sentinel lets go and stops hiding; a myrmex of a hive
/// remembers who hurt it only if no hive asks otherwise (a player its colony would fight), and
/// the hive takes the attacker for an aggressor and lowers a player's standing by its caste.
pub fn tick_end(host: &mut dyn ServerHost) {
    GONE.lock().unwrap_or_else(|p| p.into_inner()).clear();
    // The overworld's register is read before the world generator asks it for hives near a start.
    hive::ensure_loaded(host, "minecraft:overworld");
    let hurts = std::mem::take(&mut *HURTS.lock().unwrap_or_else(|p| p.into_inner()));
    for (victim, attacker, amount, landed) in hurts {
        let Some(k) = known(victim) else { continue };
        let Some(caste) = k.caste else { continue };
        let Some(entity) = host.entity(victim) else { continue };
        let Some(level) = entity.level(&*host) else { continue };
        let dimension = level.dimension_id().to_string();
        if landed {
            hive_blow(host, victim, k, caste, level, &dimension, attacker);
            continue;
        }
        let mut brains = BRAINS.lock().unwrap_or_else(|p| p.into_inner());
        let brain = brains.entry(victim).or_default();
        if brain.rng == 0 {
            brain.rng = mix(victim as u64 ^ 0x5EED) | 1;
        }
        if k.stage < 2 && brain.anim == anim_id::NONE {
            brain.anim = anim_id::WIGGLE;
            brain.anim_tick = 0;
        }
        if amount >= 1.0 {
            match caste {
                Caste::Worker => {
                    if int(&mut brain.rng, 3) == 0
                        && let Some(living) = host.living(entity)
                        && let Some(stack) = living.equipment(&*host, mod_api::EquipmentSlot::MainHand)
                        && let Some(at) = entity.position(&*host)
                    {
                        let _ = level.spawn_item(host, at[0], at[1] + 0.5, at[2], stack, 10);
                        let _ = living.set_equipment(host, mod_api::EquipmentSlot::MainHand, None);
                    }
                    for p in entity.passengers(&*host).unwrap_or_default() {
                        let _ = p.stop_riding(host);
                    }
                }
                Caste::Sentinel => {
                    if brain.held.is_some() && int(&mut brain.rng, 2) == 0 {
                        brain.held = None;
                    }
                    brain.visible_ticks = 300;
                }
                _ => {}
            }
        }
        drop(brains);
        if caste == Caste::Sentinel
            && let Ok(mut data) = CREATURE.get(host, Holder::Entity(victim))
            && data.has(flag_bits::HIDING)
        {
            data.set(flag_bits::HIDING, false);
            let _ = CREATURE.set(host, Holder::Entity(victim), data);
        }
    }
    egg::tick_end(host);
    // What the server knew of myrmex that are gone (dead ones keep theirs through their dying:
    // their experience asks their stage).
    let sweep = {
        let mut n = SWEEP.lock().unwrap_or_else(|p| p.into_inner());
        *n += 1;
        *n % 200 == 0
    };
    if sweep {
        let ids: Vec<u32> = KNOWN.lock().unwrap_or_else(|p| p.into_inner()).keys().copied().collect();
        for id in ids {
            if host.entity(id).is_none() {
                forget(id);
            }
        }
        // The swarmers' brains and records too (they are no caste the server knows).
        let brains: Vec<u32> = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).keys().copied().collect();
        for id in brains {
            if host.entity(id).is_none() {
                BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
                swarmer::forget(id);
            }
        }
        swarmer::sweep(&*host);
    }
}

static SWEEP: LazyLock<Mutex<u64>> = LazyLock::new(|| Mutex::new(0));

/// A blow that landed (`setLastHurtByMob`): a myrmex without a hive remembers whoever hurt it, one
/// of a hive only a player its colony would fight; the hive takes the attacker for an aggressor
/// (by the hurt one's importance) and a player loses 5 for each step of its caste.
#[allow(clippy::too_many_arguments)]
fn hive_blow(host: &mut dyn ServerHost, victim: u32, k: Known, caste: Caste, level: LevelRef, dimension: &str, attacker: i32) {
    if attacker <= 0 || attacker as u32 == victim {
        return;
    }
    let Some(a) = host.entity(attacker as u32) else { return };
    let player = player_of(host, a);
    let hive = (k.hive != 0).then_some(k.hive);
    let remembers = match (hive, player) {
        (None, _) => true,
        (Some(h), Some(p)) => hive::get(host, dimension, h).is_some_and(|hv| hv.reputation_of(p.uuid()) < 25),
        (Some(_), None) => false,
    };
    if remembers {
        let mut brains = BRAINS.lock().unwrap_or_else(|p| p.into_inner());
        let brain = brains.entry(victim).or_default();
        brain.hurt_by = Some(attacker as u32);
        brain.hurt_count = brain.hurt_count.wrapping_add(1);
    }
    if let Some(h) = hive {
        let importance = if k.stage < 2 { 1 } else { caste.stats().importance };
        let _ = hive::update(host, dimension, h, |hv| hv.add_aggressor(attacker as u32, importance));
        if let Some(p) = player {
            let _ = hive::modify_reputation(host, level, h, p.uuid(), -5 * caste.stats().importance);
        }
    }
}

/// A myrmex of a hive died: whoever killed it loses 15 with the colony (`die`).
pub fn died(host: &mut dyn ServerHost, id: u32, causing: i32) {
    let Some(k) = known(id) else { return };
    if k.caste.is_some()
        && k.hive != 0
        && causing > 0
        && let Some(e) = host.entity(id)
        && let Some(level) = e.level(&*host)
        && let Some(killer) = host.entity(causing as u32)
        && let Some(uuid) = killer.uuid(host)
    {
        let _ = hive::modify_reputation(host, level, k.hive, uuid, -15);
    }
}

/// A click on a myrmex (`mobInteract`): a name tag or lead as on any mob; the trade screen only
/// with the main hand, for a grown myrmex of a hive, for a player who is not sneaking, not its
/// target and has 50 or more with its colony. None lets the template answer (its trade screen).
pub fn interact(host: &mut dyn ServerHost, id: u32, stack: Option<&ItemStack>, hand: Hand) -> Option<InteractionResult> {
    let item = stack.map(|s| s.item().id(&*host)).unwrap_or_default();
    // A staff is bound to its colony (`onStaffInteract`), and the click is taken.
    if staff::is_staff(&item) {
        if let (Some(k), Some(entity)) = (known(id), host.entity(id)) {
            staff::bind(host, entity, k.hive, hand);
        }
        return Some(InteractionResult::Success);
    }
    if item == "minecraft:name_tag" || item == "minecraft:lead" {
        return None;
    }
    let k = known(id)?;
    let entity = host.entity(id)?;
    let Some(p) = host.players().acting_player() else { return Some(InteractionResult::Consume) };
    let player = p.uuid();
    let sneaking = p.entity().is_shift_key_down(&*host).unwrap_or(false);
    let targeted = host.mob(entity).and_then(|m| m.target(&*host)).is_some_and(|t| t.entity().id() == p.entity().id());
    let trusts = k.hive != 0
        && entity
            .level(&*host)
            .map(|l| l.dimension_id().to_string())
            .and_then(|d| hive::get(host, &d, k.hive))
            .is_some_and(|h| h.reputation_of(player) >= 50);
    if hand == Hand::Main && k.stage >= 2 && !sneaking && !targeted && trusts {
        // Its trading screen opens next (`player_container_open`).
        CLICKED.lock().unwrap_or_else(|p| p.into_inner()).insert(player, id);
        return None;
    }
    Some(InteractionResult::Consume)
}

/// A trade with a myrmex (`onVillagerTrade`): +1 with its colony (the template already gives the
/// trade's experience orb).
pub fn traded(host: &mut dyn ServerHost, merchant: u32) {
    let Some(k) = known(merchant) else { return };
    if k.hive == 0 {
        return;
    }
    let Some(player) = host.players().acting_player() else { return };
    let Some(level) = host.entity(merchant).and_then(|e| e.level(&*host)) else { return };
    let _ = hive::modify_reputation(host, level, k.hive, player.uuid(), 1);
}

/// Whether a mob may take a myrmex for its target: the zombies and illagers hunt the wandering
/// trader the myrmex copy, not myrmex, unless the myrmex hurt them.
pub fn may_target(host: &dyn mod_api::Host, mob: MobRef, target: EntityRef) -> bool {
    if !is_myrmex(target.id()) {
        return true;
    }
    let kind = mob.entity().kind(host).map(|k| k.id(host)).unwrap_or_default();
    let hunts_traders = matches!(
        kind.as_str(),
        "minecraft:zombie"
            | "minecraft:husk"
            | "minecraft:drowned"
            | "minecraft:zombie_villager"
            | "minecraft:vindicator"
            | "minecraft:pillager"
            | "minecraft:evoker"
            | "minecraft:illusioner"
            | "minecraft:ravager"
            | "minecraft:vex"
            | "minecraft:witch"
    );
    if !hunts_traders {
        return true;
    }
    host.living(mob.entity())
        .and_then(|l| l.last_attacker(host))
        .is_some_and(|a| a.id() == target.id())
}
