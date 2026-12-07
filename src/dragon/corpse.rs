//! A dead dragon's body (`EntityDragonBase.tickDeath`, `interactAt`, `getDeadLootTable`,
//! `CustomizeToDragon`) and the skeletons the world is made with (`SpawnDragonSkeleton`).
//!
//! Ice and Fire's dragon never finishes dying: its body stays where it fell (`setModelDead`), lies
//! in its dead pose with its eyes shut, can't be hurt but by the void, and is harvested by hand. In
//! the port the game's own death runs its course (experience, its owner's message, the killer's
//! score) on a body the client no longer draws, and a copy of the dragon takes its place as the
//! body: its data marked dead ([`DragonData::dead`]), without armour, banner or rider.
use super::{DragonData, DragonKind, DRAGON};
use crate::ride::next;
use mod_api::{Compound, EntityRef, Hand, Holder, Identifier, ItemStack, ServerHost, Tag};
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex};

/// The bodies the server has ticked, for the target checks ([`crate::creature::is_dead_mob`]):
/// nothing hunts a dead dragon (`isAlliedTo` is true for one).
static CORPSES: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

pub fn is_corpse(id: u32) -> bool {
    CORPSES.lock().unwrap_or_else(|p| p.into_inner()).contains(&id)
}

pub fn forget_all() {
    CORPSES.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// The last stage of the harvest (`Math.min(getAgeInDays() / 5, 25)`).
pub fn last_stage(data: &DragonData) -> i32 {
    (data.age_days() / 5).min(25)
}

/// `isSkeletal`: half harvested, the body is bones (`getDeathStage() >= (getAgeInDays() / 5) / 2`).
pub fn skeletal(data: &DragonData) -> bool {
    data.dead != 0 && data.death_stage as i32 >= (data.age_days() / 5) / 2
}

/// The dragon died (`living_death`, not cancelled): a copy of it lies down where it fell. A body
/// that dies (the void, `/kill`) leaves nothing.
pub fn lie_down(host: &mut dyn ServerHost, id: u32, kind: DragonKind) {
    let Some(entity) = host.entity(id) else { return };
    let Ok(data) = DRAGON.get(host, Holder::Entity(id)) else { return };
    if data.dead != 0 || data.ready == 0 {
        return;
    }
    let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let Some(mut nbt) = entity.nbt(host) else { return };
    // A new body: its own uuid (the dying one still stands for 20 ticks), alive, still, unridden,
    // and without what the dying one drops or keeps (armour, banner, effects, fire).
    for key in [
        "UUID",
        "Passengers",
        "Motion",
        "Fire",
        "DeathTime",
        "HurtTime",
        "HurtByTimestamp",
        "active_effects",
        "ActiveEffects",
        "equipment",
        "ArmorItems",
        "HandItems",
        "body_armor_item",
        "leash",
        "Leash",
        // Its other data (chains, frost, a shoulder) and its tags are the dying one's; its owner
        // too: the body is nobody's, so the game sends no second death message when it goes.
        "horizon:attachments",
        "Tags",
        "Owner",
    ] {
        nbt.remove(&key.into());
    }
    let max = host.living(entity).and_then(|l| l.max_health(&*host)).unwrap_or(20.0);
    nbt.insert("Health".into(), Tag::Float(max.to_bits()));
    nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
    let dimension = level.dimension_id().to_string();
    let Some(body) = host.summon(&dimension, kind.entity_type(), pos, nbt) else { return };
    let mut dead = data.clone();
    // 2: just fallen, it lies down over its first 40 ticks (`modelDeadProgress`); then 1.
    dead.dead = 2;
    dead.death_stage = 0;
    dead.flags &= super::flag::HOME | super::flag::AGELESS;
    dead.anim = 0;
    dead.armor = [0; 4];
    dead.banner = None;
    dead.health = max;
    let _ = DRAGON.set(host, Holder::Entity(body), dead);
}

/// Each tick of a body (`tickDeath`, `aiStep` while `isModelDead`): no mind, no voice, no hurt but
/// the void's; its rider gets off; it neither flies nor breathes. Harvested to its last stage
/// (`getDeathStage() >= getAgeInDays() / 5`), it is gone in a cloud. True when its data changed.
pub fn tick(host: &mut dyn ServerHost, entity: EntityRef, data: &mut DragonData, first: bool) -> bool {
    let id = entity.id();
    CORPSES.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
    if first {
        if let Some(mob) = host.mob(entity) {
            let _ = mob.set_ai_paused(host, true);
        }
        let _ = entity.set_silent(host, true);
        let _ = entity.set_invulnerable(host, true);
        let _ = entity.set_no_gravity(host, false);
    }
    if entity.passengers(&*host).is_some_and(|p| !p.is_empty()) {
        let _ = entity.eject_passengers(host);
    }
    let mut dirty = false;
    let keep = data.flags & (super::flag::HOME | super::flag::AGELESS);
    if data.flags != keep || data.anim != 0 {
        data.flags = keep;
        data.anim = 0;
        dirty = true;
    }
    if data.death_stage as i32 >= data.age_days() / 5 {
        gone(host, entity);
    }
    dirty
}

/// The body goes, with 40 puffs of cloud about it.
fn gone(host: &mut dyn ServerHost, entity: EntityRef) {
    if let (Some(level), Some(at), Some(bb)) = (entity.level(&*host), entity.position(&*host), entity.bounding_box(&*host)) {
        let w = bb[1][0] - bb[0][0];
        let h = bb[1][1] - bb[0][1];
        if let Some(&cloud) = CLOUD.get() {
            let _ = level.send_particles(host, &mod_api::ParticleOptions::simple(cloud), None, [at[0], at[1] + h / 2.0, at[2]], [w / 2.0, h / 2.0, w / 2.0], 0.02, 40);
        }
    }
    CORPSES.lock().unwrap_or_else(|p| p.into_inner()).remove(&entity.id());
    let _ = entity.discard(host);
}

pub static CLOUD: std::sync::OnceLock<mod_api::ParticleKey> = std::sync::OnceLock::new();

pub fn register(r: &mut dyn mod_api::Registrar) {
    let _ = CLOUD.set(r.particle_key("minecraft:cloud"));
}

fn rand(rng: &mut u64, n: i32) -> i32 {
    if n <= 0 { 0 } else { (next(rng) % n as u64) as i32 }
}

fn item_stack(host: &dyn ServerHost, id: &str, count: i32) -> Option<ItemStack> {
    let id = Identifier::parse(id).ok()?;
    ItemStack::new(host.item_key(&id)?, count.max(1) as u32)
}

/// `getRandomDrop`: one roll of the body's loot table (`getDeadLootTable`, read after the stage
/// went up): its sex's while it has flesh (scales 60, flesh 40, and for a female an egg 2), bones
/// once it is skeletal; `customize_to_dragon` gives the counts (scales age/25 + 0..age/5, flesh and
/// bones 1 + 0..age/25) and its colour.
fn random_drop(kind: DragonKind, data: &DragonData, rng: &mut u64) -> (String, i32) {
    let days = data.age_days();
    let colour = kind.variants()[(data.variant as usize).min(3)];
    if skeletal(data) {
        return ("iceandfire:dragonbone".to_owned(), 1 + rand(rng, 1 + days / 25));
    }
    let total = if data.male { 100 } else { 102 };
    let roll = rand(rng, total);
    if roll < 60 {
        (format!("iceandfire:dragonscales_{colour}"), days / 25 + rand(rng, 1 + days / 5))
    } else if roll < 100 {
        (format!("iceandfire:{}_dragon_flesh", kind.prefix()), 1 + rand(rng, 1 + days / 25))
    } else {
        (format!("iceandfire:dragonegg_{colour}"), 1)
    }
}

/// A player right-clicks a body (`interactAt`), anyone who may build, while its harvest isn't done:
/// - with a glass bottle, in the first half: its blood (the bottle used up outside creative);
/// - with an empty hand: the next stage's yield. One before the last, its skull (its stage and age
///   on it) and the body is gone; at the middle, its heart, and from a female above stage 3 an egg
///   of any colour of its kind; else one roll of its loot table, with the skeleton's rattle for
///   bones and leather's rustle for the rest.
///
/// Every click on a body is spent, whatever is in hand. True when spent.
pub fn harvest(host: &mut dyn ServerHost, id: u32, kind: DragonKind, stack: Option<&ItemStack>, hand: Hand) -> bool {
    let Some(entity) = host.entity(id) else { return true };
    let Ok(mut data) = DRAGON.get(host, Holder::Entity(id)) else { return true };
    if hand != Hand::Main {
        return true;
    }
    let Some(player) = host.players().acting_player() else { return true };
    let last = last_stage(&data);
    if data.death_stage as i32 >= last || !player.may_build(&*host).unwrap_or(true) {
        return true;
    }
    let creative = player.is_creative(&*host).unwrap_or(false);
    let item = stack.filter(|s| s.count() > 0).map(|s| s.item().id(&*host));
    let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) else { return true };
    let mut rng = (id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ ((data.death_stage as u64) << 32) ^ level.game_time(&*host).unwrap_or(0) as u64;
    // `spawnAtLocation(stack, 1)`.
    let spawn = |host: &mut dyn ServerHost, id: &str, count: i32| {
        if let Some(s) = item_stack(&*host, id, count) {
            let _ = entity.spawn_at_location(host, s, 1.0);
        }
    };
    match item.as_deref() {
        Some("minecraft:glass_bottle") => {
            if (data.death_stage as i32) < last / 2 {
                if !creative
                    && let (Some(s), Some(l)) = (stack, host.living(player.entity()))
                {
                    let _ = l.set_hand_item(host, hand, s.clone().shrink(1));
                }
                data.death_stage += 1;
                // `player.getInventory().add`: what doesn't fit is thrown, as `/give` does.
                if let Some(blood) = item_stack(&*host, &format!("iceandfire:{}_dragon_blood", kind.prefix()), 1) {
                    let _ = player.give_stack(host, blood);
                }
            }
        }
        None => {
            let stage = data.death_stage as i32;
            if stage >= last - 1 {
                // The skull, with its stage and age (`Stage`, `DragonType` 0, `DragonAge`).
                data.death_stage += 1;
                if let Some(mut skull) = item_stack(&*host, crate::skull::DRAGON_ITEMS[kind.index()], 1) {
                    let mut custom = Compound::new();
                    custom.insert("Stage".into(), Tag::Int(data.stage()));
                    custom.insert("DragonType".into(), Tag::Int(0));
                    custom.insert("DragonAge".into(), Tag::Int(data.age_days()));
                    let mut patch = Compound::new();
                    patch.insert("minecraft:custom_data".into(), Tag::Compound(custom));
                    let _ = skull.apply_components(&patch);
                    let _ = entity.spawn_at_location(host, skull, 1.0);
                }
                let _ = DRAGON.set(host, Holder::Entity(id), data);
                CORPSES.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
                let _ = entity.discard(host);
                return true;
            } else if stage == last / 2 - 1 {
                spawn(host, &format!("iceandfire:{}_dragon_heart", kind.prefix()), 1);
                if !data.male && data.stage() > 3 {
                    let colour = kind.variants()[rand(&mut rng, 4) as usize];
                    spawn(host, &format!("iceandfire:dragonegg_{colour}"), 1);
                }
                data.death_stage += 1;
            } else {
                data.death_stage += 1;
                let (drop, count) = random_drop(kind, &data, &mut rng);
                let sound = if drop == "iceandfire:dragonbone" { "minecraft:entity.skeleton.ambient" } else { "minecraft:item.armor.equip_leather" };
                let _ = level.play_sound(host, sound, at, mod_api::SoundSource::Neutral, 1.0, 1.0);
                spawn(host, &drop, count);
            }
        }
        Some(_) => {}
    }
    let _ = DRAGON.set(host, Holder::Entity(id), data);
    true
}
