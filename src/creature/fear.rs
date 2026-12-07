//! Villagers and livestock flee Ice and Fire's creatures (`IVillagerFear`, `IAnimalFear`).
//!
//! Ice and Fire gives the fear when a mob is spawned (`ServerEvents.onEntityJoinWorld`, which
//! listens to `MobSpawnEvent.FinalizeSpawn`; settings `villagersFearDragons` and
//! `animalsFearDragons`, both on): a villager (entity tag `iceandfire:villagers`) and an animal
//! (tag `iceandfire:fear_dragons`) get an `AvoidEntityGoal` of priority 1. Goals are not saved,
//! so a mob that comes back from the disk has no fear, nor has any the world generated with
//! its chunks (they are saved before they are ever loaded), nor a bred animal (no
//! `finalizeSpawn`): here the same, by marking what `finalize_spawn` sees and giving the goal
//! when that mob joins the world fresh.
use mod_api::{GoalSpec, Host, MobFilter, ServerHost};
use std::sync::{LazyLock, Mutex};

/// The entity tag of the villagers that fear (`IafTagRegistry.VILLAGERS`).
const VILLAGERS: &str = "iceandfire:villagers";
/// The entity tag of the animals that fear (`IafTagRegistry.FEAR_DRAGONS`).
const LIVESTOCK: &str = "iceandfire:fear_dragons";

/// What villagers flee (`IVillagerFear`; Ice and Fire's predicate asks only whether a creature
/// is one, never its `shouldFear`): the creatures the port has.
const VILLAGER_FEAR: [&str; 20] = [
    "iceandfire:fire_dragon",
    "iceandfire:ice_dragon",
    "iceandfire:lightning_dragon",
    "iceandfire:cockatrice",
    "iceandfire:hippogryph",
    "iceandfire:troll",
    "iceandfire:dread_lich",
    "iceandfire:dread_thrall",
    "iceandfire:dread_ghoul",
    "iceandfire:dread_beast",
    "iceandfire:dread_scuttler",
    "iceandfire:dread_knight",
    "iceandfire:gorgon",
    "iceandfire:cyclops",
    "iceandfire:ghost",
    "iceandfire:stymphalian_bird",
    "iceandfire:deathworm",
    "iceandfire:siren",
    "iceandfire:sea_serpent",
    "iceandfire:hydra",
];

/// What every fearing animal flees (`IAnimalFear` whose `shouldAnimalsFear` is always true).
const ANIMAL_FEAR: [&str; 10] = [
    "iceandfire:deathworm",
    "iceandfire:dread_lich",
    "iceandfire:dread_thrall",
    "iceandfire:dread_ghoul",
    "iceandfire:dread_beast",
    "iceandfire:dread_scuttler",
    "iceandfire:dread_knight",
    "iceandfire:gorgon",
    "iceandfire:sea_serpent",
    "iceandfire:hydra",
];

/// What an animal flees unless it is a tamed one (`shouldAnimalsFear` by
/// `DragonUtils.canTameDragonAttack`): the dragons and the hippogryph, tamed or not.
const ANIMAL_FEAR_WILD: [&str; 4] =
    ["iceandfire:fire_dragon", "iceandfire:ice_dragon", "iceandfire:lightning_dragon", "iceandfire:hippogryph"];

/// The villagers and animals `finalizeSpawn` saw this tick, by kind and place, until they join.
static FRESH: LazyLock<Mutex<Vec<(String, [f64; 3])>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// `MobSpawnEvent.FinalizeSpawn`: a villager or an animal that will fear, about to join.
pub fn finalize(host: &dyn Host, kind: &str, pos: [f64; 3]) {
    if host.entity_type_in_tag(kind, VILLAGERS) || host.entity_type_in_tag(kind, LIVESTOCK) {
        FRESH.lock().unwrap_or_else(|p| p.into_inner()).push((kind.to_string(), pos));
    }
}

/// A villager or animal joining the world fresh after its `finalizeSpawn` takes its fear: a
/// villager flees within 8 blocks at 0.8 times its speed; an animal within 30, at its speed
/// while far and half of it once within 7 (Ice and Fire's `farSpeed`/`nearSpeed`, as written).
pub fn join(host: &mut dyn ServerHost, id: u32, kind: &str, pos: [f64; 3], loaded_from_disk: bool) {
    if loaded_from_disk {
        return;
    }
    let fresh = {
        let mut fresh = FRESH.lock().unwrap_or_else(|p| p.into_inner());
        let at = fresh.iter().position(|(k, p)| k == kind && (0..3).all(|i| (p[i] - pos[i]).abs() < 1e-6));
        at.map(|i| fresh.swap_remove(i)).is_some()
    };
    if !fresh {
        return;
    }
    let Some(entity) = host.entity(id) else { return };
    let Some(mob) = host.mob(entity) else { return };
    if host.entity_type_in_tag(kind, VILLAGERS) {
        let what = MobFilter::Species(VILLAGER_FEAR.iter().map(|s| s.to_string()).collect());
        let _ = mob.add_goal(host, 1, &GoalSpec::AvoidEntity { what, max_dist: 8.0, walk: 0.8, sprint: 0.8 });
    }
    if host.entity_type_in_tag(kind, LIVESTOCK) {
        let tamed = host.living(entity).and_then(|l| l.is_tamed(&*host)).unwrap_or(false);
        let mut species: Vec<String> = ANIMAL_FEAR.iter().map(|s| s.to_string()).collect();
        if !tamed {
            species.extend(ANIMAL_FEAR_WILD.iter().map(|s| s.to_string()));
        }
        let what = MobFilter::Species(species);
        let _ = mob.add_goal(host, 1, &GoalSpec::AvoidEntity { what, max_dist: 30.0, walk: 1.0, sprint: 0.5 });
    }
}

/// At the end of each server tick: marks of spawns that never joined are dropped.
pub fn tick_end() {
    FRESH.lock().unwrap_or_else(|p| p.into_inner()).clear();
}
