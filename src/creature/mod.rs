//! Ice and Fire's creatures besides the dragons. Each is a living type of the mod's content
//! (`data/iceandfire/horizon/entity_type/`) copying one of the game's mobs, which its module here
//! gives Ice and Fire's goals in place of the template's, its abilities and its look.
//!
//! What a creature is beyond its template (its kind, what it carries, whether it is stone) is a
//! [`CreatureData`] attachment, saved with it and synced to the clients that draw it.
pub mod amphithere;
pub mod cockatrice;
pub mod dread;
pub mod cyclops;
pub mod deathworm;
pub mod deathworm_gauntlet;
pub mod fear;
pub mod goals;
pub mod sheep;
pub mod ghost;
pub mod ghost_sword;
pub mod stymphalian;
pub mod gorgon;
pub mod hippocampus;
pub mod hydra;
pub mod myrmex;
pub mod sea_serpent;
pub mod siren;
pub mod siren_charm;
pub mod hippogryph;
pub mod hippogryph_menu;
pub mod pixie;
pub mod pixie_wand;
pub mod statue;
pub mod troll;

use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentHolder, AttachmentQueries, AttachmentType, ClientHost,
    Compound, GoalSpec, Identifier, ItemStack, LevelRef, MobRef, ServerHost, Tag,
};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

/// Tag names survive a data reload. Always ask the server for current membership.
struct FoodTag(&'static str, std::sync::OnceLock<mod_api::TagKey>);

impl FoodTag {
    const fn new(id: &'static str) -> Self {
        Self(id, std::sync::OnceLock::new())
    }

    fn key(&self, host: &dyn ServerHost) -> Option<mod_api::TagKey> {
        if let Some(key) = self.1.get() {
            return Some(*key);
        }
        let key = host.tags().key(&Identifier::parse(self.0).ok()?)?;
        let _ = self.1.set(key);
        Some(key)
    }

    // An item can change or disappear while the creature is walking to it.
    fn eat_one(&self, host: &mut dyn ServerHost, item: mod_api::ItemEntityRef) -> bool {
        let Some(stack) = item.stack(host) else { return false };
        if !self.matches(host, Some(&stack)) {
            return false;
        }
        match stack.shrink(1) {
            Some(rest) => matches!(item.set_stack(host, rest), Ok(true)),
            None => item.entity().discard(host),
        }
    }

    fn matches(&self, host: &dyn ServerHost, stack: Option<&ItemStack>) -> bool {
        stack.is_some_and(|s| {
            self.key(host).and_then(|key| host.tags().is_in_tag(s.item(), key)) == Some(true)
        })
    }
}

/// A creature's state beyond its template's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CreatureData {
    /// 0 until the server first sets it up.
    pub ready: u8,
    /// Its kind within its species (a troll's forest, frost or mountain).
    pub variant: u8,
    /// What it carries (a troll's weapon).
    pub gear: u8,
    /// [`flag`] bits.
    pub flags: u32,
    /// Pickaxe hits a statue has taken (`EntityStoneStatue.crackAmount`).
    pub crack: u8,
    /// Its health when last saved, 0 for none: a wolf-template creature's health is cut to
    /// the wild wolf's 8 when it loads, and put back from here.
    pub health: f32,
    /// A count of its own (a hippogryph's feedings towards taming).
    pub count: u8,
    /// Its home, when [`flag::HOME`] is set.
    pub home: [i32; 3],
    /// The animation it plays (`IAnimatedEntity`): its id in the low four bits and a counter
    /// above them that changes with each start, so a client sees a new start of the same one.
    pub anim: u8,
    /// The entity it fights or stares at, by id (a cockatrice's `TARGET_ENTITY`), 0 for none.
    pub target: i32,
    /// A longer count of its own (a cockatrice's `TamingLevel`, up to 1000).
    pub level: u16,
    /// What its owner told it (a cockatrice's `Command`: 0 wander, 1 sit, 2 follow, 3 patrol).
    pub command: u8,
    /// A game time until which something of its own waits (an amphithere's `FlightCooldown`
    /// after it was shot down), 0 for none.
    pub until: i64,
    /// The game time the animation in `anim` began (a dread mob's): a client that first sees
    /// the creature, or sees it again, takes up the animation where it is.
    pub anim_at: i64,
    /// The UUID of the one it serves (a dread mob's `CommanderUUID`: the lich that raised it), or
    /// the one it fears (a stymphalian bird's `VictorUUID`), 0 for none.
    pub commander: u128,
    /// Its size (a dread beast's or scuttler's `DreadScale`), 0 for none: the game keeps no
    /// `minecraft:scale` of a mod's mob across a reload, so it is given back from here.
    pub size: f32,
    /// Bits of its own by part (a hydra's breathing heads), 0 for none.
    pub parts: u32,
}

/// The voices (`getAmbientSound`) whose creature opens its mouth to speak (`playAmbientSound`
/// sets `ANIMATION_SPEAK` when it plays nothing else).
const SPEAKING: [&str; 6] = [
    "iceandfire:hippogryph_idle",
    "iceandfire:cockatrice_idle",
    "iceandfire:amphithere_idle",
    "iceandfire:stymphalian_bird_idle",
    "iceandfire:hippocampus_idle",
    "iceandfire:troll_idle",
];

/// Creatures the client heard speak, and when: their renderers start their speaking.
static SPOKE: LazyLock<Mutex<HashMap<u32, std::time::Instant>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// The client heard `sound` from creature `id`: if it is one of [`SPEAKING`], it speaks.
pub fn heard(id: u32, sound: &str) {
    if !SPEAKING.contains(&sound) {
        return;
    }
    let mut spoke = SPOKE.lock().unwrap_or_else(|p| p.into_inner());
    spoke.insert(id, std::time::Instant::now());
    if spoke.len() > 64 {
        spoke.retain(|_, t| t.elapsed().as_secs() < 2);
    }
}

/// Whether creature `id` spoke since its last frame (within the last second).
pub fn spoke(id: u32) -> bool {
    SPOKE.lock().unwrap_or_else(|p| p.into_inner()).remove(&id).is_some_and(|t| t.elapsed().as_millis() < 1000)
}

/// Ticks since the server tick `start` (an animation's `anim_at`) at the client's `game_time`
/// and `partial` tick: the difference is taken in whole ticks first, so the `f32` keeps the
/// fraction in a world of any age (the world's time alone outgrows it after about 2^20 ticks).
/// Clamped to a million either way.
pub fn elapsed(game_time: i64, start: i64, partial: f32) -> f32 {
    game_time.saturating_sub(start).clamp(-1_000_000, 1_000_000) as f32 + partial
}

pub mod flag {
    /// Turned to stone (a troll in the sun, a gorgon's victim): a statue.
    pub const STONE: u32 = 1;
    /// In the air (`isFlying`).
    pub const FLYING: u32 = 2;
    /// Rising or hanging in the air (`isHovering`).
    pub const HOVERING: u32 = 4;
    /// Ordered to sit.
    pub const SITTING: u32 = 8;
    /// Has a home it keeps to.
    pub const HOME: u32 = 16;
    /// A player rides it.
    pub const RIDDEN: u32 = 32;
    /// Staring its target down (a cockatrice's `STARING`).
    pub const STARING: u32 = 64;
    /// It and its target look each other in the eye now: a cockatrice's gaze is on.
    pub const GAZE: u32 = 128;
    /// The block under it is air (an amphithere's `flying` pose); a stymphalian bird's pose flies.
    pub const OVER_AIR: u32 = 256;
    /// Shot down, falling (an amphithere's `isFallen`).
    pub const FALLEN: u32 = 512;
    /// Its eye put out (a cyclops's `isBlinded`).
    pub const BLINDED: u32 = 1024;
    /// Still in the light of day (a ghost's `isDaytimeMode`).
    pub const DAYTIME: u32 = 2048;
    /// Let out of a ghost chest (a ghost's `wasFromChest`).
    pub const FROM_CHEST: u32 = 4096;
    /// Not drawn (a ghost faded out by day).
    pub const HIDDEN: u32 = 8192;
    /// Angered (a siren's `AGGRESSIVE`: its naga face and voice).
    pub const AGGRESSIVE: u32 = 16384;
    /// Singing (a siren's `SINGING`).
    pub const SINGING: u32 = 32768;
    /// Breathing bubbles at its target (a sea serpent's `BREATHING`).
    pub const BREATHING: u32 = 1 << 16;
    /// Leaping out of the water (a sea serpent's `JUMPING_OUT_OF_WATER`).
    pub const JUMPING: u32 = 1 << 17;
    /// Ancient (a sea serpent's `ANCIENT`).
    pub const ANCIENT: u32 = 1 << 18;
    /// Rising through the air, out of the water and off the ground (a sea serpent's `jumping`
    /// pose: the client sees neither its water nor its ground); an amphithere's `!onGround()`
    /// (Horizon's client keeps `on_ground` true for it in flight).
    pub const AIRBORNE: u32 = 1 << 19;
    /// Riding something (`isPassenger`: a biped's riding pose); Horizon's client doesn't say.
    pub const RIDING: u32 = 1 << 20;
    /// Grazing (a dread horse's `isEating`).
    pub const GRAZING: u32 = 1 << 21;
    /// Up on its hind legs (a dread horse's `isStanding`).
    pub const REARING: u32 = 1 << 22;
    /// Left-handed (`isLeftHanded`, one mob in twenty from `finalizeSpawn`): it swings and holds
    /// with its left arm.
    pub const LEFT_HANDED: u32 = 1 << 23;
    /// A dead creature's body lying through its own death (a gorgon's 200-tick `tickDeath`; the
    /// game removes the dying one after 20).
    pub const DEAD_BODY: u32 = 1 << 24;
    /// The body gives the dead one's experience when it goes (killed by a player).
    pub const BODY_XP: u32 = 1 << 25;
}

impl CreatureData {
    pub fn has(&self, f: u32) -> bool {
        self.flags & f != 0
    }
    pub fn set(&mut self, f: u32, on: bool) {
        if on {
            self.flags |= f;
        } else {
            self.flags &= !f;
        }
    }
}

fn new_creature() -> CreatureData {
    CreatureData::default()
}

fn encode(d: &CreatureData) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    c.insert("ready".into(), Tag::Byte(d.ready as i8));
    c.insert("variant".into(), Tag::Byte(d.variant as i8));
    c.insert("gear".into(), Tag::Byte(d.gear as i8));
    c.insert("flags".into(), Tag::Int(d.flags as i32));
    c.insert("crack".into(), Tag::Byte(d.crack as i8));
    c.insert("health".into(), Tag::Float(d.health.to_bits()));
    c.insert("count".into(), Tag::Byte(d.count as i8));
    c.insert("home".into(), Tag::IntArray(d.home.to_vec()));
    c.insert("anim".into(), Tag::Byte(d.anim as i8));
    c.insert("target".into(), Tag::Int(d.target));
    c.insert("level".into(), Tag::Int(d.level as i32));
    c.insert("command".into(), Tag::Byte(d.command as i8));
    c.insert("until".into(), Tag::Long(d.until));
    c.insert("anim_at".into(), Tag::Long(d.anim_at));
    if d.commander != 0 {
        c.insert("commander".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(d.commander).to_vec()));
    }
    if d.size != 0.0 {
        c.insert("size".into(), Tag::Float(d.size.to_bits()));
    }
    if d.parts != 0 {
        c.insert("parts".into(), Tag::Int(d.parts as i32));
    }
    Ok(c)
}

fn decode(c: &Compound) -> Result<CreatureData, AttachmentError> {
    let byte = |k: &str| match c.get(&k.into()) {
        Some(Tag::Byte(v)) => *v as u8,
        Some(Tag::Int(v)) => *v as u8,
        _ => 0,
    };
    let health = match c.get(&"health".into()) {
        Some(Tag::Float(bits)) => f32::from_bits(*bits),
        _ => 0.0,
    };
    let home = match c.get(&"home".into()) {
        Some(Tag::IntArray(v)) if v.len() == 3 => [v[0], v[1], v[2]],
        _ => [0; 3],
    };
    Ok(CreatureData {
        ready: byte("ready"),
        variant: byte("variant"),
        gear: byte("gear"),
        flags: match c.get(&"flags".into()) {
            Some(Tag::Byte(v)) => *v as u8 as u32,
            Some(Tag::Int(v)) => *v as u32,
            _ => 0,
        },
        crack: byte("crack"),
        health,
        count: byte("count"),
        home,
        anim: byte("anim"),
        target: match c.get(&"target".into()) {
            Some(Tag::Int(v)) => *v,
            _ => 0,
        },
        level: match c.get(&"level".into()) {
            Some(Tag::Int(v)) => (*v).clamp(0, u16::MAX as i32) as u16,
            _ => 0,
        },
        command: byte("command"),
        until: match c.get(&"until".into()) {
            Some(Tag::Long(v)) => *v,
            _ => 0,
        },
        anim_at: match c.get(&"anim_at".into()) {
            Some(Tag::Long(v)) => *v,
            _ => 0,
        },
        commander: match c.get(&"commander".into()) {
            Some(Tag::IntArray(v)) if v.len() == 4 => {
                ((v[0] as u32 as u128) << 96) | ((v[1] as u32 as u128) << 64) | ((v[2] as u32 as u128) << 32) | (v[3] as u32 as u128)
            }
            _ => 0,
        },
        size: match c.get(&"size".into()) {
            Some(Tag::Float(bits)) => f32::from_bits(*bits),
            _ => 0.0,
        },
        parts: match c.get(&"parts".into()) {
            Some(Tag::Int(v)) => *v as u32,
            _ => 0,
        },
    })
}

pub static CREATURE: AttachmentType<CreatureData> = AttachmentType {
    namespace: "iceandfire",
    name: "creature",
    default: new_creature,
    codec: Some(AttachmentCodec { encode, decode }),
    copy_on_death: false,
    sync: true,
};

/// The statues the server knows of, by entity id: nothing hurts one but a pickaxe.
pub static STATUES: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

pub fn is_statue(id: u32) -> bool {
    STATUES.lock().unwrap_or_else(|p| p.into_inner()).contains(&id)
}

/// `DragonUtils.isAlive`'s other half: a statue, or a skull set out (`IDeadMob.isMobDead`), is no
/// creature's prey and turns to no stone.
pub fn is_dead_mob(id: u32) -> bool {
    is_statue(id) || crate::skull::is_skull(id) || crate::dragon::corpse::is_corpse(id) || gorgon::is_body(id)
}

pub fn set_statue(id: u32, stone: bool) {
    let mut s = STATUES.lock().unwrap_or_else(|p| p.into_inner());
    if stone {
        s.insert(id);
    } else {
        s.remove(&id);
    }
}

/// A world closed.
pub fn forget_all() {
    STATUES.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// What creature `kind` gives in experience when it dies (`getExperienceReward`): a dragon by
/// its stage, the others their class's own; None for what keeps its template's.
pub fn experience(host: &mut dyn ServerHost, entity: u32, kind: &str) -> Option<i32> {
    if crate::dragon::DragonKind::of_type(kind).is_some() {
        let stage = crate::dragon::DRAGON.get(host, mod_api::Holder::Entity(entity)).map(|d| d.stage()).unwrap_or(1);
        return Some(match stage {
            2 => 20,
            3 => 150,
            4 => 300,
            5 => 650,
            _ => 5,
        });
    }
    Some(match kind {
        troll::TYPE => 15,
        gorgon::TYPE => 30,
        cyclops::TYPE => 40,
        pixie::TYPE => 3,
        ghost::TYPE => 5,
        stymphalian::TYPE => 10,
        deathworm::TYPE => deathworm::experience(entity),
        hippocampus::TYPE => 2,
        siren::TYPE => 8,
        sea_serpent::TYPE => sea_serpent::experience(entity),
        hydra::TYPE => 5,
        myrmex::egg::TYPE => 0,
        myrmex::swarmer::TYPE => 0,
        k if myrmex::Caste::of(k).is_some() => return myrmex::experience(entity, k),
        hippogryph::TYPE | cockatrice::TYPE | amphithere::TYPE => 10,
        _ => return None,
    })
}

/// Undoes what the zombie's `finalizeSpawn` gives a zombie-template creature that the game set
/// up without the `finalize_spawn` hook (a structure template's mobs): no reinforcement chance,
/// none of its random bonuses, nothing in its hands or on its body (its head keeps its button).
pub fn undo_zombie_setup(host: &mut dyn ServerHost, living: mod_api::LivingRef) {
    use mod_api::EquipmentSlot;
    let _ = living.set_attribute_base(host, "minecraft:spawn_reinforcements", 0.0);
    for (attribute, modifier) in [
        ("minecraft:follow_range", "minecraft:random_spawn_bonus"),
        ("minecraft:knockback_resistance", "minecraft:random_spawn_bonus"),
        ("minecraft:max_health", "minecraft:leader_zombie_bonus"),
        ("minecraft:spawn_reinforcements", "minecraft:leader_zombie_bonus"),
    ] {
        if let Ok(id) = Identifier::parse(modifier) {
            let _ = living.remove_attribute_modifier(host, attribute, &id);
        }
    }
    for slot in [EquipmentSlot::MainHand, EquipmentSlot::OffHand, EquipmentSlot::Chest, EquipmentSlot::Legs, EquipmentSlot::Feet] {
        if living.equipment(&*host, slot).is_some() {
            let _ = living.set_equipment(host, slot, None);
        }
    }
}

/// The template mob's owner is assigned through NBT, outside vanilla's tame trigger.
fn award_taming(host: &mut dyn ServerHost, mob: mod_api::LivingRef, owner: u128, species: &str) {
    if mob.owner(&*host) == Some(owner)
        && let Some(player) = host.player(owner)
        && let Ok(id) = Identifier::from_parts("iceandfire", &format!("iceandfire/tame_{species}"))
    {
        player.award_advancement(host, &id, Some("tamed"));
    }
}

/// Gives `mob` Ice and Fire's goals in place of its template's (its `registerGoals`).
pub fn set_goals(host: &mut dyn ServerHost, mob: MobRef, goals: &[(i32, GoalSpec)], targets: &[(i32, GoalSpec)]) {
    let _ = host;
    goals::on_first_tick(mob.entity().id(), goals::Plan::replace(goals.to_vec(), targets.to_vec()));
}

/// The mobs an Ice and Fire spawn egg (`spawn_egg_<mob>`) may spawn, so far (`spawn_egg_lich`
/// spawns the dread lich).
const SPAWN_EGG_MOBS: [&str; 29] = [
    "fire_dragon", "ice_dragon", "lightning_dragon", "hippogryph", "troll", "cockatrice", "amphithere", "dread_thrall",
    "dread_ghoul", "dread_beast", "dread_scuttler", "lich", "dread_knight", "dread_horse", "gorgon", "cyclops",
    "pixie", "ghost", "stymphalian_bird", "death_worm", "hippocampus", "siren", "sea_serpent", "hydra",
    "myrmex_worker", "myrmex_soldier", "myrmex_sentinel", "myrmex_royal", "myrmex_queen",
];

/// Old worlds use spawn_egg_<mob>. Horizon picks <entity>_spawn_egg on middle click.
/// Both spellings resolve to the same registered creature.
fn egg_mob(id: &str) -> Option<&str> {
    let name = id.strip_prefix("iceandfire:")?;
    if let Some(legacy) = name.strip_prefix("spawn_egg_") {
        return SPAWN_EGG_MOBS.contains(&legacy).then(|| match legacy {
            "lich" => "dread_lich",
            "death_worm" => "deathworm",
            other => other,
        });
    }
    let mob = name.strip_suffix("_spawn_egg")?;
    match mob {
        "dread_lich" | "deathworm" => Some(mob),
        "lich" | "death_worm" => None,
        _ => SPAWN_EGG_MOBS.contains(&mob).then_some(mob),
    }
}

/// Search also adds unlisted items. Keep the old IDs usable in saves without listing duplicates.
pub fn hide_legacy_eggs(host: &dyn mod_api::Host, event: &mut mod_api::EditCreativeModeTabContentsEvent<'_>) {
    if event.tab.to_string() != "minecraft:search" {
        return;
    }
    for name in SPAWN_EGG_MOBS {
        let Ok(id) = Identifier::from_parts("iceandfire", &format!("spawn_egg_{name}")) else { continue };
        if let Some(stack) = host.item_key(&id).and_then(|item| ItemStack::new(item, 1)) {
            event.edits.push(mod_api::CreativeTabEdit::Remove { stack });
        }
    }
}

#[test]
fn every_old_egg_round_trips_through_horizon_pick() {
    for name in SPAWN_EGG_MOBS {
        let legacy = format!("iceandfire:spawn_egg_{name}");
        let mob = egg_mob(&legacy).unwrap();
        let picked = format!("iceandfire:{mob}_spawn_egg");
        assert_eq!(egg_mob(&picked), Some(mob));
    }
    assert_eq!(egg_mob("iceandfire:deathworm_spawn_egg"), Some("deathworm"));
    assert_eq!(egg_mob("iceandfire:dread_lich_spawn_egg"), Some("dread_lich"));
    assert_eq!(egg_mob("minecraft:wolf_spawn_egg"), None);
    assert_eq!(egg_mob("iceandfire:unknown_spawn_egg"), None);
}

/// Spawn the selected creature on the clicked face.
pub fn spawn_egg(host: &mut dyn ServerHost, click: &mod_api::BlockClick<'_>) -> bool {
    let Some(stack) = click.stack else { return false };
    let id = stack.item().id(&*host);
    let Some(mob) = egg_mob(&id) else { return false };
    let face = click.hit.face;
    let at = [click.pos[0] + face[0], click.pos[1] + face[1], click.pos[2] + face[2]];
    let dimension = click.dimension.key().id();
    if host.summon(dimension, &format!("iceandfire:{mob}"), [at[0] as f64 + 0.5, at[1] as f64, at[2] as f64 + 0.5], Compound::new()).is_none() {
        return false;
    }
    if let Some(player) = host.player(click.player)
        && !player.is_creative(&*host).unwrap_or(false)
        && let Some(living) = host.living(player.entity())
    {
        let _ = living.set_hand_item(host, click.hand, stack.clone().shrink(1));
    }
    true
}

/// `LivingEntity.knockback`: `t` is pushed by `strength` (less its resistance) away along
/// (x, z), half its own motion kept; up a little if it stands. A player's client is told.
/// A wolf-template creature's own most health, kept: `/data merge` (any merge of its NBT) re-runs
/// the template's taming side effects (`Wolf.applyTamingSideEffects`: an untamed wolf has 8), which
/// Ice and Fire's mob never has. Its own value comes back, and the health it had (`saved`).
pub fn keep_max_health(host: &mut dyn ServerHost, living: mod_api::LivingRef, max: f32, saved: f32) {
    let Some(base) = living.attribute_base(&*host, "minecraft:max_health") else { return };
    if (base - max as f64).abs() < 1.0e-3 {
        return;
    }
    let _ = living.set_attribute_base(host, "minecraft:max_health", max as f64);
    if saved > 0.0 {
        let _ = living.set_health(host, saved.min(max));
    }
}

pub fn knockback(host: &mut dyn ServerHost, t: mod_api::LivingRef, strength: f64, x: f64, z: f64) {
    let strength = strength * (1.0 - t.attribute_value(&*host, "minecraft:knockback_resistance").unwrap_or(0.0));
    let len = (x * x + z * z).sqrt();
    if strength <= 0.0 || len < 1.0e-7 {
        return;
    }
    let te = t.entity();
    let v = te.velocity(&*host).unwrap_or([0.0; 3]);
    let (kx, kz) = (x / len * strength, z / len * strength);
    let vy = if te.on_ground(&*host).unwrap_or(false) { (v[1] / 2.0 + strength).min(0.4) } else { v[1] };
    let to = [v[0] / 2.0 - kx, vy, v[2] / 2.0 - kz];
    if !te.set_velocity(host, to)
        && let Some(p) = te.uuid(host).and_then(|u| host.player(u))
    {
        let _ = p.set_velocity(host, to);
    }
}

/// An item stack of `id`, if the game has the item.
/// Hands a projectile the mod flies its next move `v` (over 0.99: a snowball slows by a hundredth
/// before it moves) and tells its watchers. Horizon's client keeps a thrown type off gravity only
/// when it is an arrow (it reads `NoGravity` for arrows alone) and hears of its move every ten
/// ticks, so between it would see the projectile drop and stop at walls. A turn along its own
/// last move at its own speed (`MOMENTUM_DEFLECT` by itself) changes nothing the move set after
/// it doesn't set again, and has it told each tick.
pub(crate) fn fly_projectile(host: &mut dyn ServerHost, entity: mod_api::EntityRef, owner: Option<mod_api::EntityRef>, v: [f64; 3]) {
    let u = [v[0] / 0.99, v[1] / 0.99, v[2] / 0.99];
    let speed = (u[0] * u[0] + u[1] * u[1] + u[2] * u[2]).sqrt();
    if speed > 1.0e-6
        && let Some(proj) = host.projectile(entity)
    {
        let _ = proj.deflect(host, mod_api::Deflection::MomentumDeflect, Some(entity), owner, false, [speed; 3]);
    }
    let _ = entity.set_velocity(host, u);
}

pub fn stack(host: &dyn ServerHost, id: &str, count: u32) -> Option<ItemStack> {
    let id = Identifier::parse(id).ok()?;
    ItemStack::new(host.item_key(&id)?, count)
}

/// Drops `count` of `id` at `at`.
pub fn drop(host: &mut dyn ServerHost, level: LevelRef, at: [f64; 3], id: &str, count: u32) {
    if count > 0
        && let Some(s) = stack(&*host, id, count)
    {
        let _ = level.spawn_item(host, at[0], at[1] + 0.5, at[2], s, 10);
    }
}

// ---- the client's copy ------------------------------------------------------------------------

/// Every creature the client sees, by entity id, as its synced data says.
static SEEN: LazyLock<Mutex<HashMap<u32, CreatureData>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Each client tick: read the creatures' synced data for their renderers.
pub fn client_tick(host: &mut dyn ClientHost) {
    let Ok(query) = host.query(&CREATURE) else { return };
    let mut seen = SEEN.lock().unwrap_or_else(|p| p.into_inner());
    seen.clear();
    for row in query.iter().flatten() {
        if let AttachmentHolder::Entity(entity) = row.holder {
            seen.insert(entity.id(), row.value.clone());
        }
    }
}

/// After [`client_tick`]: the creatures' own client state.
pub fn client_tick_after() {
    hippogryph::client_tick();
}

/// The creatures the client last read, drawn or not.
pub fn seen_ids() -> Vec<u32> {
    SEEN.lock().map(|s| s.keys().copied().collect()).unwrap_or_default()
}

/// On the client: whether creature `id` stands where a sound plays (the client's entity kinds
/// are the templates', so the creature is known by its synced data).
pub fn client_at(host: &dyn ClientHost, id: u32, at: [f64; 3]) -> bool {
    host.entity(id)
        .and_then(|e| e.position(host))
        .is_some_and(|p| (p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2) < 0.25)
}

/// On the client: whether one of the port's creatures stands where a sound plays: its template's
/// own sounds (the wolf's shake after a swim) are none of Ice and Fire's.
pub fn client_creature_at(host: &dyn ClientHost, at: [f64; 3]) -> bool {
    seen_ids().into_iter().any(|id| client_at(host, id, at))
}

/// What the client last read of creature `id`.
pub fn seen(id: u32) -> Option<CreatureData> {
    SEEN.lock().ok().and_then(|s| s.get(&id).cloned())
}

/// Whether its template (the wolf) sits (`Sitting`). The wolf stands up when it is hurt
/// (`Wolf.hurtServer`), which Ice and Fire's tamed creatures don't: their ticks put the order back.
pub fn template_sits(host: &mut dyn mod_api::ServerHost, entity: mod_api::EntityRef) -> bool {
    matches!(entity.nbt(host).and_then(|n| n.get(&"Sitting".into()).cloned()), Some(mod_api::Tag::Byte(b)) if b != 0)
}

