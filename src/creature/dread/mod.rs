//! Ice and Fire's dread mobs (`EntityDreadMob` and its kinds): the dread lich and the dead it
//! raises, the thrall, ghoul, beast and scuttler, and the lich's skull.
//!
//! Each copies the zombie, so it spawns, despawns and counts as a monster does. What the zombie
//! is beyond that is undone: its finalization (gear, babies, reinforcements, bonuses) is
//! skipped, it never drowns into a drowned, and a stone button on its head keeps the sun off
//! (a thrall's chainmail helmet does too, and takes no wear from it). Its goals are Ice and
//! Fire's: it fights players it sees, whatever hurts it, and else the nearest living thing that
//! is not a dread mob, as far as it can follow; a thrall or ghoul a lich raised fights what the
//! lich fights. It rises from the ground when it first appears (`ANIMATION_SPAWN`).
pub mod lich;
pub mod render;
pub mod skull;

use super::{flag, set_goals, stack, CreatureData, CREATURE};
use crate::ride::{next, unit};
use mod_api::{
    Compound, DamageItemEvent, EntityRef, EntityUuid, EquipmentSlot, Flow, GoalSpec, Hand, Holder, ItemPart, LivingRef,
    MobFilter, MobRef, ParticleKey, ServerHost, Tag,
};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};

/// The dread lich (`EntityDreadLich`).
pub const LICH: &str = "iceandfire:dread_lich";
/// The dread thrall (`EntityDreadThrall`).
pub const THRALL: &str = "iceandfire:dread_thrall";
/// The dread ghoul (`EntityDreadGhoul`).
pub const GHOUL: &str = "iceandfire:dread_ghoul";
/// The dread beast (`EntityDreadBeast`).
pub const BEAST: &str = "iceandfire:dread_beast";
/// The dread scuttler (`EntityDreadScuttler`).
pub const SCUTTLER: &str = "iceandfire:dread_scuttler";
/// The dread knight (`EntityDreadKnight`).
pub const KNIGHT: &str = "iceandfire:dread_knight";
/// The dread horse (`EntityDreadHorse`, a skeleton horse): no horse here, but a zombie drawn as
/// one, that walks about and fights nothing.
pub const HORSE: &str = "iceandfire:dread_horse";

/// Every dread mob type the port has (`IDreadMob`): each one's allies.
pub const KINDS: [&str; 7] = [LICH, THRALL, GHOUL, BEAST, SCUTTLER, KNIGHT, HORSE];

/// A dread knight carries its shield (`populateDefaultEquipmentSlots`, one time in two): a bit of
/// [`CreatureData::flags`], for the clients that draw it.
pub const SHIELD: u32 = 1024;

/// Whether `kind` is a dread mob (`entity instanceof IDreadMob`).
pub fn is_dread(kind: &str) -> bool {
    KINDS.contains(&kind)
}

/// The particles they make: the block they rise through and the lich's snowflakes.
pub static PARTICLES: OnceLock<[ParticleKey; 2]> = OnceLock::new();

/// Their animations (`IAnimatedEntity`), in the low four bits of [`CreatureData::anim`].
pub mod anim_id {
    /// `ANIMATION_SPAWN`: rising from the ground, 40 ticks.
    pub const SPAWN: u8 = 1;
    /// The lich's `ANIMATION_SUMMON`: arms raised, 15 ticks.
    pub const SUMMON: u8 = 2;
    /// The ghoul's `ANIMATION_SLASH`: both claws, 25 ticks.
    pub const SLASH: u8 = 3;
    /// The beast's and the scuttler's `ANIMATION_BITE`, 15 ticks.
    pub const BITE: u8 = 4;
}

/// How long animation `id` lasts, in ticks.
pub fn anim_length(id: u8) -> u32 {
    match id {
        anim_id::SPAWN => 40,
        anim_id::SUMMON => 15,
        anim_id::SLASH => 25,
        anim_id::BITE => 15,
        _ => 0,
    }
}

/// How long an arm's swing lasts (`LivingEntity.getCurrentSwingDuration`).
pub const SWING_TICKS: i64 = 6;

/// What a dread mob keeps in memory only (Ice and Fire keeps it in fields it never saves).
#[derive(Default)]
pub(super) struct Brain {
    started: bool,
    rng: u64,
    ticks: u64,
    /// The animation playing and its tick (`getAnimation`, `getAnimationTick`).
    anim: u8,
    anim_tick: u32,
    /// The lich's `fireCooldown` and `minionCooldown`.
    fire_cooldown: i32,
    minion_cooldown: i32,
    /// `DreadLichAIStrife`'s state: how long it has seen its target, how long it has strafed,
    /// and which way.
    see_time: i32,
    strafing_time: i32,
    clockwise: bool,
    backwards: bool,
    strafing: bool,
    /// The ghoul's `hostileTicks`.
    hostile_ticks: i32,
    /// The lich it serves, by entity id, once found by its UUID.
    commander: Option<u32>,
    /// The horse a knight goes to ride (`DreadAIRideHorse.horse`), by entity id.
    horse: Option<u32>,
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn take_brain(id: u32) -> Brain {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id).unwrap_or_default()
}

fn put_brain(id: u32, brain: Brain) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
}

/// The ghouls, beasts and scuttlers about: they hurt with their animations, not their template's
/// strike (`doHurtTarget` only starts the animation).
static ANIMATED: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
/// The thralls and liches about: their strikes swing an arm.
static SWINGERS: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
/// The strikes since the last tick, by striker.
static SWUNG: LazyLock<Mutex<Vec<u32>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// A dread horse's grazing and rearing ticks (`eatingCounter`, `standCounter`), and its dice.
struct Horse {
    eat: i32,
    stand: i32,
    rng: u64,
}
static HORSE_STATE: LazyLock<Mutex<HashMap<u32, Horse>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Dread horses hurt since their last tick: one in three rears (`AbstractHorse.hurt`).
static HORSES_HURT: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// Something was hurt (`living_damage_post`): if it is a dread horse, it may rear.
pub fn hurt(entity: u32) {
    if HORSE_STATE.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&entity) {
        HORSES_HURT.lock().unwrap_or_else(|p| p.into_inner()).insert(entity);
    }
}

/// One tick of a dread horse (`AbstractHorse.aiStep` and `tick`): now and then it grazes on
/// grass, and a blow may rear it; meanwhile it stands where it is (`isImmobile`). Its client
/// draws both from its flags.
fn horse_tick(host: &mut dyn ServerHost, id: u32, entity: EntityRef, mob: MobRef, data: &mut CreatureData) {
    let hurt = HORSES_HURT.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    let mut horses = HORSE_STATE.lock().unwrap_or_else(|p| p.into_inner());
    let h = horses.entry(id).or_insert_with(|| Horse { eat: 0, stand: 0, rng: mix(id as u64 ^ 0x4805_E0A7) | 1 });
    // `standIfPossible`: up for 20 ticks, and no grazing meanwhile (`setStanding`).
    if hurt && next(&mut h.rng) % 3 == 0 {
        h.stand = 20;
        h.eat = 0;
    } else if h.stand > 0 {
        h.stand -= 1;
    }
    // Grazing, one tick in 300 on a grass block with nobody on it, for 50 ticks.
    let ridden = !entity.passengers(&*host).unwrap_or_default().is_empty();
    if h.eat == 0 && h.stand == 0 && !ridden && next(&mut h.rng) % 300 == 0
        && let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host))
    {
        let below = [pos[0].floor() as i32, (pos[1] - 0.5).floor() as i32, pos[2].floor() as i32];
        if level.block_state(&*host, below).and_then(|s| host.block_state_string(s)).is_some_and(|b| b.split('[').next() == Some("minecraft:grass_block")) {
            h.eat = 1;
        }
    }
    if h.eat > 0 {
        h.eat += 1;
        if h.eat > 50 {
            h.eat = 0;
        }
    }
    let (grazing, rearing) = (h.eat > 0, h.stand > 0);
    drop(horses);
    data.set(flag::GRAZING, grazing);
    data.set(flag::REARING, rearing);
    if grazing || rearing {
        let _ = mob.stop(host);
    }
}
/// Set while the mod deals a dread mob's own hit, so that it is not taken for the template's.
static OWN_HIT: AtomicBool = AtomicBool::new(false);

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Starts animation `id` (`setAnimation`): saved and synced with the game time it began.
pub(super) fn start_anim(data: &mut CreatureData, brain: &mut Brain, id: u8, now: i64) {
    let counter = (data.anim >> 4).wrapping_add(1) & 15;
    data.anim = (counter << 4) | id;
    data.anim_at = now;
    brain.anim = id;
    brain.anim_tick = 0;
}

/// A dread mob joined its level. The first time it is set up as Ice and Fire's
/// `finalizeSpawn` sets it up: its kind's look and gear, and it rises from the ground. Each time
/// its goals become Ice and Fire's and its template's ways are undone.
pub fn join(host: &mut dyn ServerHost, id: u32, kind: &str) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 {
        let now = entity.level(&*host).and_then(|l| l.game_time(&*host)).unwrap_or(0);
        let mut rng = mix(id as u64 ^ (now as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)) | 1;
        let mut brain = take_brain(id);
        set_up(host, entity, living, &mut data, kind, &mut rng);
        // A dread horse comes as a horse comes: it does not rise from the ground.
        if kind != HORSE {
            start_anim(&mut data, &mut brain, anim_id::SPAWN, now);
        }
        brain.started = false;
        put_brain(id, brain);
        data.ready = 1;
        let _ = CREATURE.set(host, Holder::Entity(id), data.clone());
    }
    let _ = mob.set_baby(host, false);
    let _ = mob.set_can_pick_up_loot(host, false);
    // The zombie burns in the sun unless something is on its head: a stone button, never
    // dropped, where it wears no helmet.
    if living.equipment(&*host, EquipmentSlot::Head).is_none()
        && let Some(button) = stack(&*host, "minecraft:stone_button", 1)
    {
        let _ = living.set_equipment(host, EquipmentSlot::Head, Some(button));
        let mut nbt = Compound::new();
        let mut chances = Compound::new();
        chances.insert("head".into(), Tag::Float(0f32.to_bits()));
        nbt.insert("drop_chances".into(), Tag::Compound(chances));
        let _ = entity.merge_nbt(host, nbt);
    }
    let own = goals(&*host, living, kind);
    if kind == HORSE {
        // `AbstractHorse.registerGoals` of a skeleton horse, which takes no targets; it is kept
        // as a horse is.
        set_goals(host, mob, &own, &[]);
        let _ = mob.set_persistence_required(host);
        return;
    }
    set_goals(host, mob, &own, &targets());
    // A beast's and scuttler's size is their scale (`getScale`), kept in its data; its box is
    // the size's, which the game asks for again as a zombie grows up.
    if matches!(kind, BEAST | SCUTTLER) && data.size > 0.0 {
        let _ = living.set_attribute_base(host, "minecraft:scale", data.size as f64);
        let _ = mob.set_baby(host, true);
        let _ = mob.set_baby(host, false);
    }
    match kind {
        GHOUL | BEAST | SCUTTLER => {
            ANIMATED.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
        }
        _ => {
            SWINGERS.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
        }
    }
}

/// Ice and Fire's `finalizeSpawn` (and `populateDefaultEquipmentSlots`) for `kind`.
fn set_up(host: &mut dyn ServerHost, _entity: EntityRef, living: LivingRef, data: &mut CreatureData, kind: &str, rng: &mut u64) {
    match kind {
        LICH => {
            // A staff in its hand (`populateDefaultEquipmentSlots`) and one of five looks.
            if let Some(staff) = stack(&*host, skull::STAFF, 1) {
                let _ = living.set_equipment(host, EquipmentSlot::MainHand, Some(staff));
            }
            data.variant = (next(rng) % 5) as u8;
        }
        THRALL => {
            // A dread sword three times in four, three times in four (each finer sword it rolls
            // for gives way to the dread sword after it); each piece of chainmail three times in
            // four, most worn as its own (`HasCustom*`, which nothing draws); one of eight looks of
            // its armour.
            if unit(rng) < 0.75 && unit(rng) < 0.75
                && let Some(sword) = stack(&*host, "iceandfire:dread_sword", 1)
            {
                let _ = living.set_equipment(host, EquipmentSlot::MainHand, Some(sword));
            }
            let pieces = [
                (EquipmentSlot::Head, "minecraft:chainmail_helmet"),
                (EquipmentSlot::Chest, "minecraft:chainmail_chestplate"),
                (EquipmentSlot::Legs, "minecraft:chainmail_leggings"),
                (EquipmentSlot::Feet, "minecraft:chainmail_boots"),
            ];
            data.gear = 0;
            for (i, (slot, item)) in pieces.into_iter().enumerate() {
                if unit(rng) < 0.75
                    && let Some(s) = stack(&*host, item, 1)
                {
                    let _ = living.set_equipment(host, slot, Some(s));
                    if next(rng) % 8 != 0 {
                        data.gear |= 16 << i;
                    }
                }
            }
            data.variant = (next(rng) % 8) as u8;
        }
        GHOUL => {
            data.variant = (next(rng) % 3) as u8;
        }
        KNIGHT => {
            // Its knight's sword, a shield with the dread banner one time in two, one of three
            // armours (`populateDefaultEquipmentSlots`).
            if let Some(sword) = stack(&*host, "iceandfire:dread_knight_sword", 1) {
                let _ = living.set_equipment(host, EquipmentSlot::MainHand, Some(sword));
            }
            if next(rng) % 2 == 0
                && let Some(shield) = knight_shield(&*host)
            {
                let _ = living.set_equipment(host, EquipmentSlot::OffHand, Some(shield));
            }
            data.variant = (next(rng) % 3) as u8;
        }
        BEAST => {
            // One of two looks, 0.85 to 1.35 times its size.
            data.variant = (next(rng) % 2) as u8;
            data.size = (0.85 + unit(rng) * 0.5) as f32;
        }
        SCUTTLER => {
            // 0.5 to 1.65 times its size.
            data.size = (0.5 + unit(rng) * 1.15) as f32;
        }
        _ => {}
    }
}

/// `EntityDreadKnight.SHIELD`: a shield of a cyan banner, which in Ice and Fire bears the dread
/// skull in white. This game reads no banner pattern of a mod's (only `data/minecraft`'s), so the
/// skull is left off: a stack naming a pattern the game lacks is not one to save or drop.
pub fn knight_shield(host: &dyn mod_api::Host) -> Option<mod_api::ItemStack> {
    let id = mod_api::Identifier::parse("minecraft:shield").ok()?;
    let mut shield = mod_api::ItemStack::new(host.item_key(&id)?, 1)?;
    let mut patch = Compound::new();
    patch.insert("minecraft:base_color".into(), Tag::String("cyan".into()));
    let _ = shield.apply_components(&patch);
    Some(shield)
}

/// Ice and Fire's goals for `kind` (`registerGoals`, and the lich's `setCombatTask`).
fn goals(host: &dyn ServerHost, living: LivingRef, kind: &str) -> Vec<(i32, GoalSpec)> {
    let stroll = |speed: f64| GoalSpec::Stroll { speed, interval: 120, water_avoiding: Some(0.001), swim: false, flying: false };
    let look = GoalSpec::LookAtPlayer { range: 8.0, probability: 0.02, only_horizontal: false, mobs: false, only: None };
    let mut g = vec![(1, GoalSpec::Float)];
    if kind == HORSE {
        g.push((1, GoalSpec::Panic { speed: 1.2, water_range: None }));
        g.push((6, stroll(0.7)));
        g.push((7, GoalSpec::LookAtPlayer { range: 6.0, probability: 0.02, only_horizontal: false, mobs: false, only: None }));
        g.push((8, GoalSpec::RandomLookAround));
        return g;
    }
    match kind {
        LICH => {
            // With its staff it keeps its distance and casts (`DreadLichAIStrife`, driven from its
            // tick); without, it closes in.
            if !lich::holds_staff(host, living) {
                g.push((4, GoalSpec::MeleeAttack { speed: 1.0, follow_unseen: false }));
            }
            g.push((5, stroll(1.0)));
        }
        GHOUL => {
            g.push((2, GoalSpec::MeleeAttack { speed: 1.0, follow_unseen: true }));
            g.push((5, stroll(0.5)));
        }
        _ => {
            g.push((2, GoalSpec::MeleeAttack { speed: 1.0, follow_unseen: true }));
            g.push((5, stroll(1.0)));
        }
    }
    g.push((6, look));
    g.push((7, GoalSpec::RandomLookAround));
    g
}

/// The targets every dread mob takes: whatever hurts it, then players it sees (checked one tick
/// in ten); the nearest living thing that is no dread mob (`DreadAITargetNonDread`) is the
/// tick's ([`seek`]).
fn targets() -> Vec<(i32, GoalSpec)> {
    vec![
        (1, GoalSpec::HurtByTarget { alert: false }),
        (2, GoalSpec::NearestTarget { prey: MobFilter::Player, must_see: true, must_reach: false, interval: 10 }),
    ]
}

/// What it holds, for the clients that draw it ([`CreatureData::command`] of a dread mob).
pub mod held {
    pub const NONE: u8 = 0;
    pub const DREAD_SWORD: u8 = 1;
    pub const LICH_STAFF: u8 = 2;
    pub const OTHER: u8 = 3;
    pub const KNIGHT_SWORD: u8 = 4;
    /// The item each code draws.
    pub fn item(code: u8) -> Option<&'static str> {
        match code {
            DREAD_SWORD => Some("iceandfire:dread_sword"),
            LICH_STAFF => Some(super::skull::STAFF),
            KNIGHT_SWORD => Some("iceandfire:dread_knight_sword"),
            _ => None,
        }
    }
}

/// What a dread mob wears and holds, as the clients draw it: the low four bits of
/// [`CreatureData::gear`] are a chainmail piece on its head, chest, legs and feet (the high four
/// are Ice and Fire's `HasCustom*` flags), and [`CreatureData::command`] what is in its hand.
fn wear(host: &dyn ServerHost, living: LivingRef, data: &mut CreatureData) {
    let slots = [EquipmentSlot::Head, EquipmentSlot::Chest, EquipmentSlot::Legs, EquipmentSlot::Feet];
    let mut worn = 0u8;
    for (i, slot) in slots.into_iter().enumerate() {
        if living.equipment(host, slot).is_some_and(|s| s.item().id(host).contains("chainmail_")) {
            worn |= 1 << i;
        }
    }
    data.gear = (data.gear & 0xF0) | worn;
    data.command = match living.hand_item(host, Hand::Main).map(|s| s.item().id(host)) {
        None => held::NONE,
        Some(id) if id == "iceandfire:dread_sword" => held::DREAD_SWORD,
        Some(id) if id == skull::STAFF => held::LICH_STAFF,
        Some(id) if id == "iceandfire:dread_knight_sword" => held::KNIGHT_SWORD,
        Some(_) => held::OTHER,
    };
    let shield = living.hand_item(host, Hand::Off).is_some_and(|s| s.item().id(host) == "minecraft:shield");
    data.set(SHIELD, shield);
}

/// One tick of a dread mob (`EntityDreadMob.aiStep` and its kind's).
pub fn tick(host: &mut dyn ServerHost, id: u32, kind: &str) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if kind == HORSE && data.ready != 0 && living.alive(&*host).unwrap_or(false) {
        let before = data.clone();
        horse_tick(host, id, entity, mob, &mut data);
        if data != before {
            let _ = CREATURE.set(host, Holder::Entity(id), data);
        }
        return;
    }
    if data.ready == 0 || !living.alive(&*host).unwrap_or(false) || kind == HORSE {
        return;
    }
    let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let now = level.game_time(&*host).unwrap_or(0);
    let mut brain = take_brain(id);
    if !brain.started {
        brain.started = true;
        brain.rng = mix(id as u64 ^ (now as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)) | 1;
        // An animation saved part way through goes on from where it was.
        let playing = data.anim & 15;
        let into = now - data.anim_at;
        if playing != 0 && into >= 0 && (into as u32) < anim_length(playing) {
            brain.anim = playing;
            brain.anim_tick = into as u32;
        }
    }
    brain.ticks += 1;
    let before = data.clone();
    if brain.ticks % 20 == 1 {
        wear(&*host, living, &mut data);
    }
    // Rising from the ground: the block it rises through crumbles about its feet, and it is
    // held where it stands (a lich and a ghoul only along x, as Ice and Fire holds them).
    if brain.anim == anim_id::SPAWN && brain.anim_tick < 30 {
        rise(host, entity, level, pos, kind, &mut brain);
    }
    // A strike in the last tick swings its arm, from that tick (`swing` before `doHurtTarget`).
    if SWUNG.lock().unwrap_or_else(|p| p.into_inner()).contains(&id) {
        SWUNG.lock().unwrap_or_else(|p| p.into_inner()).retain(|s| *s != id);
        data.until = now - 1;
    }
    // A knight on foot goes to ride a horse first (`DreadAIRideHorse`, its first goal, which
    // keeps it from walking anywhere else); then it fights as the others do.
    let riding = kind == KNIGHT && ride_horse(host, entity, mob, level, &mut brain, pos, now);
    if !riding {
        // Without AI (`Mob.isNoAi`) no goal runs: it keeps and takes nobody.
        if mob.no_ai(&*host) == Some(true) {
            if mob.target(&*host).is_some() {
                let _ = mob.set_target(host, None);
            }
        } else {
            seek(host, entity, living, mob, &mut data, &mut brain, kind, pos);
        }
    }
    match kind {
        LICH => lich::tick(host, entity, living, mob, &mut data, &mut brain, now),
        GHOUL => {
            claws(host, entity, living, mob, &mut data, &mut brain, anim_id::SLASH, &[9, 19], now);
            let hunting = mob.target(&*host).is_some();
            scream(&mut data, &mut brain, hunting, entity.tick_count(&*host).unwrap_or(0));
        }
        BEAST => claws(host, entity, living, mob, &mut data, &mut brain, anim_id::BITE, &[6], now),
        SCUTTLER => {
            claws(host, entity, living, mob, &mut data, &mut brain, anim_id::BITE, &[6], now);
            climb(host, entity, mob, level, pos);
        }
        _ => {}
    }
    // `AnimationHandler.updateAnimations`: the animation's tick goes on, and it ends.
    if brain.anim != 0 {
        brain.anim_tick += 1;
        if brain.anim_tick >= anim_length(brain.anim) {
            brain.anim = 0;
            brain.anim_tick = 0;
        }
    }
    data.set(crate::creature::flag::RIDING, entity.is_passenger(&*host).unwrap_or(false));
    data.set(crate::creature::flag::LEFT_HANDED, mob.left_handed(&*host).unwrap_or(false));
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
    put_brain(id, brain);
}

/// The horses a dread knight rides (`AbstractHorse`): vanilla's, and the dread horse.
const HORSES: [&str; 10] = [
    "minecraft:horse",
    "minecraft:donkey",
    "minecraft:mule",
    "minecraft:skeleton_horse",
    "minecraft:zombie_horse",
    "minecraft:llama",
    "minecraft:trader_llama",
    "minecraft:camel",
    "minecraft:camel_husk",
    HORSE,
];

/// `DreadAIRideHorse`: a knight that rides nothing looks, every fourth tick of the world, for a
/// horse nobody rides within 16 blocks (7 up and down); it walks to it at 1.2 times its speed
/// looking at it, and within two blocks tames it and gets on. True while it is going to one.
fn ride_horse(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, level: mod_api::LevelRef, brain: &mut Brain, pos: [f64; 3], now: i64) -> bool {
    if entity.is_passenger(&*host).unwrap_or(false) {
        brain.horse = None;
        return false;
    }
    let free = |host: &dyn ServerHost, e: EntityRef| {
        e.passengers(host).is_none_or(|p| p.is_empty())
            && host.living(e).is_some_and(|l| l.alive(host).unwrap_or(false))
            && e.kind(host).is_some_and(|k| HORSES.contains(&k.id(host).as_str()))
    };
    if now % 4 == 0 {
        let box_ = entity.bounding_box(&*host).unwrap_or([pos, pos]);
        let lo = [box_[0][0] - 16.0, box_[0][1] - 7.0, box_[0][2] - 16.0];
        let hi = [box_[1][0] + 16.0, box_[1][1] + 7.0, box_[1][2] + 16.0];
        let mut best: Option<(f64, u32)> = None;
        for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
            if e.id() == entity.id() || !free(&*host, e) {
                continue;
            }
            let d = e.position(&*host).map_or(f64::MAX, |p| dist2(p, pos));
            if best.is_none_or(|(b, _)| d < b) {
                best = Some((d, e.id()));
            }
        }
        let had = brain.horse.is_some();
        brain.horse = best.map(|(_, id)| id);
        if had && brain.horse.is_none() {
            let _ = mob.stop(host);
        }
    }
    let Some(horse) = brain.horse.and_then(|id| host.entity(id)).filter(|h| free(&*host, *h)) else {
        brain.horse = None;
        return false;
    };
    let Some(at) = horse.position(&*host) else { return false };
    // The goal holds the knight's legs: it does not chase what it would fight meanwhile.
    let _ = mob.set_target(host, None);
    let eye = horse.eye_position(&*host).unwrap_or(at);
    let _ = mob.look_at(host, eye);
    let _ = mob.move_to(host, at, 1.2);
    if dist2(at, pos) < 4.0 {
        // `setTamed(true)`: a vanilla horse is tamed by its knight.
        if horse.kind(&*host).is_some_and(|k| k.id(&*host) != HORSE) {
            let mut tame = Compound::new();
            tame.insert("Tame".into(), Tag::Byte(1));
            let _ = horse.merge_nbt(host, tame);
        }
        let _ = mob.stop(host);
        if !entity.start_riding(host, horse, false) {
            let _ = entity.start_riding(host, horse, true);
        }
        brain.horse = None;
    }
    true
}

/// `ANIMATION_SPAWN`'s first 30 ticks (`aiStep`): five crumbs of the block below it each tick
/// about its feet, and no going sideways.
fn rise(host: &mut dyn ServerHost, entity: EntityRef, level: mod_api::LevelRef, pos: [f64; 3], kind: &str, brain: &mut Brain) {
    let below = [pos[0].floor() as i32, (pos[1] - 1.0).floor() as i32, pos[2].floor() as i32];
    if let (Some(state), Some(keys)) = (level.block_state(&*host, below), PARTICLES.get())
        && host.block_state_string(state).is_some_and(|s| !s.ends_with(":air") && !s.contains(":air["))
    {
        let width = entity.dimensions(&*host).map(|d| d[0] as f64).unwrap_or(0.6);
        let options = mod_api::ParticleOptions::simple(keys[0]);
        for _ in 0..5 {
            let at = [pos[0] + unit(&mut brain.rng) * width * 2.0 - width, pos[1], pos[2] + unit(&mut brain.rng) * width * 2.0 - width];
            let v = [gaussian(&mut brain.rng), gaussian(&mut brain.rng), gaussian(&mut brain.rng)];
            let _ = level.send_particles(host, &options, Some(state), at, v, 0.02, 0);
        }
    }
    let v = entity.velocity(&*host).unwrap_or([0.0; 3]);
    let held = if matches!(kind, LICH | GHOUL | KNIGHT) { [0.0, v[1], v[2]] } else { [0.0, v[1], 0.0] };
    let _ = entity.set_velocity(host, held);
}

fn gaussian(rng: &mut u64) -> f64 {
    let a = unit(rng).max(1e-12);
    let b = unit(rng);
    (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
}

/// Whether `e` is a living thing a dread mob may set upon (`DragonUtils.canHostilesTarget` and
/// the combat targeting's rules): alive, no statue, no armour stand, no player in creative or
/// spectating, no dread mob.
fn fair_game(host: &mut dyn ServerHost, e: EntityRef) -> bool {
    let Some(l) = host.living(e) else { return false };
    if !l.alive(&*host).unwrap_or(false) || super::is_dead_mob(e.id()) {
        return false;
    }
    let kind = e.kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
    if is_dread(&kind) || kind == "minecraft:armor_stand" {
        return false;
    }
    if kind == "minecraft:player" {
        if e.spectator(&*host).unwrap_or(false) {
            return false;
        }
        let creative = e.uuid(host).and_then(|u| host.player(u)).is_some_and(|p| p.is_creative(&*host).unwrap_or(false));
        return !creative;
    }
    true
}

/// The targeting of `EntityDreadMob.aiStep` and `DreadAITargetNonDread`: a thrall or ghoul a
/// lich raised takes the lich's target; a target dead, gone, out of reach or no longer fair game
/// is dropped (`TargetGoal.canContinueToUse`); with none, the nearest fair living thing within
/// its follow range (four blocks up or down) becomes it, sight or no sight.
fn seek(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain, kind: &str, pos: [f64; 3]) {
    let range = living.attribute_value(&*host, "minecraft:follow_range").unwrap_or(16.0);
    if matches!(kind, THRALL | GHOUL)
        && data.commander != 0
        && let Some(lich) = commander(host, data, brain)
        && let Some(t) = host.mob(lich).and_then(|m| m.target(&*host))
        && t.alive(&*host).unwrap_or(false)
        && mob.target(&*host).map(|c| c.entity().id()) != Some(t.entity().id())
    {
        let _ = mob.set_target(host, Some(t));
    }
    if let Some(t) = mob.target(&*host) {
        let te = t.entity();
        let near = te.position(&*host).is_some_and(|tp| dist2(tp, pos) <= range * range);
        if near && fair_game(host, te) {
            return;
        }
        let _ = mob.set_target(host, None);
    }
    // Target goals run every other tick.
    if brain.ticks % 2 != 0 {
        return;
    }
    let Some(level) = entity.level(&*host) else { return };
    let lo = [pos[0] - range, pos[1] - 4.0, pos[2] - range];
    let hi = [pos[0] + range, pos[1] + 4.0, pos[2] + range];
    let mut best: Option<(f64, EntityRef)> = None;
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if e.id() == entity.id() || !fair_game(host, e) {
            continue;
        }
        let Some(p) = e.position(&*host) else { continue };
        let d = dist2(p, pos);
        if d <= range * range && best.as_ref().is_none_or(|(b, _)| d < *b) {
            best = Some((d, e));
        }
    }
    if let Some((_, e)) = best
        && let Some(l) = host.living(e)
    {
        let _ = mob.set_target(host, Some(l));
    }
}

/// The lich a thrall or ghoul serves (`getCommander`), if it is about.
fn commander(host: &mut dyn ServerHost, data: &CreatureData, brain: &mut Brain) -> Option<EntityRef> {
    if let Some(id) = brain.commander
        && let Some(e) = host.entity(id)
        && e.uuid(host) == Some(data.commander)
    {
        return Some(e);
    }
    let e = host.entity_by_uuid(EntityUuid(data.commander))?;
    brain.commander = Some(e.id());
    Some(e)
}

pub(super) fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// A dread mob's own hit on `target` (a ghoul's slash, a beast's bite): its attack damage, then
/// a little push away from it.
pub(super) fn strike(host: &mut dyn ServerHost, attacker: EntityRef, living: LivingRef, target: LivingRef) {
    let damage = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(1.0) as f32;
    OWN_HIT.store(true, Ordering::SeqCst);
    let _ = target.entity().hurt(host, "minecraft:mob_attack", damage, Some(attacker), Some(attacker));
    OWN_HIT.store(false, Ordering::SeqCst);
    if let (Some(a), Some(t)) = (attacker.position(&*host), target.entity().position(&*host)) {
        super::knockback(host, target, 0.25, a[0] - t[0], a[2] - t[2]);
    }
}

/// A ghoul's, beast's or scuttler's attack (`aiStep`): its target within four blocks and in
/// sight, it turns to it and starts its slash or bite, which hurts on the animation's `hits`
/// ticks.
fn claws(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain, id: u8, hits: &[u32], now: i64) {
    let Some(t) = mob.target(&*host) else { return };
    let te = t.entity();
    let (Some(pos), Some(tp)) = (entity.position(&*host), te.position(&*host)) else { return };
    if dist2(pos, tp) >= 16.0 || !living.has_line_of_sight(&*host, te).unwrap_or(false) {
        return;
    }
    if brain.anim == 0 {
        start_anim(data, brain, id, now);
    }
    // `lookAt(target, 360, 80)`.
    let eye = te.eye_position(&*host).unwrap_or(tp);
    let my_eye = entity.eye_position(&*host).unwrap_or(pos);
    let (dx, dz) = (tp[0] - pos[0], tp[2] - pos[2]);
    let yaw = (dz.atan2(dx).to_degrees() - 90.0) as f32;
    let pitch = (-(eye[1] - my_eye[1]).atan2((dx * dx + dz * dz).sqrt()).to_degrees()).clamp(-80.0, 80.0) as f32;
    let _ = entity.set_rotation(host, yaw, pitch);
    if brain.anim == id && hits.contains(&brain.anim_tick) {
        strike(host, entity, living, t);
    }
}

/// The ghoul's scream (`aiStep`, `SCREAMS`): its mouth opens a second after it finds a target
/// and then gapes and closes each second; without one it shuts.
fn scream(data: &mut CreatureData, brain: &mut Brain, hunting: bool, age: i32) {
    let half = age.rem_euclid(20) < 10;
    if hunting {
        brain.hostile_ticks += 1;
        if data.count == 0 {
            if brain.hostile_ticks > 20 {
                data.count = 1;
            }
        } else {
            data.count = if half { 1 } else { 2 };
        }
    } else {
        if data.count > 0 {
            data.count = if half && data.count == 2 { 1 } else { 0 };
        }
        brain.hostile_ticks = 0;
    }
}

/// The scuttler climbs what it walks against, as a spider does (`onClimbable` while
/// `horizontalCollision`): beside a wall it rises at a climber's speed. A target above it that
/// no path reaches it walks straight at, as a spider's `WallClimberNavigation` does, so that it
/// meets the wall.
fn climb(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, level: mod_api::LevelRef, pos: [f64; 3]) {
    if let Some(tp) = mob.target(&*host).and_then(|t| t.entity().position(&*host))
        && tp[1] > pos[1] + 1.0
        && mob.is_done(&*host).unwrap_or(false)
    {
        let _ = mob.set_wanted_position(host, tp, 1.0);
    }
    let Some([lo, hi]) = entity.bounding_box(&*host) else { return };
    let e = 0.06;
    let beside = [lo[0] - e, lo[1] + 0.05, lo[2] - e, hi[0] + e, hi[1], hi[2] + e];
    if level.has_collisions(&*host, beside).unwrap_or(false) {
        let v = entity.velocity(&*host).unwrap_or([0.0; 3]);
        // `travel`: 0.2 after the move, less a tick's gravity, as it moves the next.
        let _ = entity.set_velocity(host, [v[0], (0.2 - 0.08) * 0.98, v[2]]);
        let _ = entity.reset_fall_distance(host);
    }
}

/// A hit about to land (`living_incoming_damage`): a ghoul's, beast's or scuttler's template
/// strike does nothing, its animation hurts instead. True to cancel it.
pub fn incoming(damage_type: &str, causing: i32) -> bool {
    causing > 0
        && damage_type == "minecraft:mob_attack"
        && !OWN_HIT.load(Ordering::SeqCst)
        && ANIMATED.lock().unwrap_or_else(|p| p.into_inner()).contains(&(causing as u32))
}

/// A strike begins (`living_incoming_damage`, before any shield or harm): a thrall's, lich's or
/// knight's swings its arm (`MeleeAttackGoal` swings before `doHurtTarget`), blocked or not.
pub fn struck(damage_type: &str, causing: i32) {
    if causing > 0
        && damage_type == "minecraft:mob_attack"
        && SWINGERS.lock().unwrap_or_else(|p| p.into_inner()).contains(&(causing as u32))
    {
        SWUNG.lock().unwrap_or_else(|p| p.into_inner()).push(causing as u32);
    }
}

/// A dread mob died (`EntityDreadMob.remove`): a thrall or ghoul a lich raised leaves the lich
/// one minion fewer.
pub fn on_death(host: &mut dyn ServerHost, id: u32, kind: &str) {
    let brain = take_brain(id);
    ANIMATED.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    SWINGERS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    if !matches!(kind, THRALL | GHOUL) {
        return;
    }
    let Ok(data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.commander == 0 {
        return;
    }
    let mut brain = brain;
    if let Some(lich) = commander(host, &data, &mut brain)
        && lich.kind(&*host).map(|k| k.id(&*host)).as_deref() == Some(LICH)
        && let Ok(mut ld) = CREATURE.get(host, Holder::Entity(lich.id()))
    {
        ld.count = ld.count.saturating_sub(1);
        let _ = CREATURE.set(host, Holder::Entity(lich.id()), ld);
    }
}

/// A world closed.
pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    ANIMATED.lock().unwrap_or_else(|p| p.into_inner()).clear();
    SWINGERS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    SWUNG.lock().unwrap_or_else(|p| p.into_inner()).clear();
    HORSE_STATE.lock().unwrap_or_else(|p| p.into_inner()).clear();
    HORSES_HURT.lock().unwrap_or_else(|p| p.into_inner()).clear();
    skull::forget_all();
}

/// A thrall's chainmail helmet takes no wear from the sun (Ice and Fire's thrall never burns):
/// any wear on it while a dread mob wears it is the zombie's sun.
pub struct HelmetPart;

#[mod_api::horizon_part]
impl ItemPart for HelmetPart {
    fn damage_item(&self, host: &mut dyn ServerHost, event: &mut DamageItemEvent<'_>) -> Flow {
        let worn_by_dread = event
            .entity
            .and_then(|l| l.entity().kind(&*host))
            .is_some_and(|k| is_dread(&k.id(&*host)));
        if worn_by_dread { Flow::Cancel } else { Flow::Continue }
    }
}

/// Whether the hand holding `stack`... (kept for the lich's staff test).
pub(super) fn main_hand_is(host: &dyn ServerHost, living: LivingRef, item: &str) -> bool {
    living.hand_item(host, Hand::Main).is_some_and(|s| s.item().id(host) == item)
}

/// Unused flag bits for dread mobs, kept apart from the other creatures' meanings.
#[allow(dead_code)]
const _FLAGS: u32 = flag::STONE;
