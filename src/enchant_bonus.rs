//! Smite, Bane of Arthropods and Impaling against Ice and Fire's creatures. The game gives these
//! enchantments' extra damage to the entity types in `#minecraft:sensitive_to_smite`,
//! `#minecraft:sensitive_to_bane_of_arthropods` and `#minecraft:sensitive_to_impaling`, and the
//! port's data puts its creatures in them as Ice and Fire's mob types do (`MobType.UNDEAD` for the
//! dread mobs and the gorgon, `ARTHROPOD` for the scuttler and the myrmex, `WATER` for the
//! hippocampus and the sea serpent). Horizon f1bb66f reads the tags for enchantment effects from
//! the game's own data only (`horizon-items/src/enchant.rs`, `entity_tags`), so a mod's additions
//! never count there. The port gives the bonus itself, as the enchantments' `minecraft:damage`
//! effect does: 2.5 a level on a melee blow or a thrown trident, before armour. Bane of Arthropods
//! also slows the arthropod it hits (`post_attack`: Slowness IV for 1.5 seconds, up to 0.5 more a
//! level above the first), at the tick's end, where a world can be written.
//!
//! Unlike the game's bonus, this one is not scaled by a weak swing's charge (the hook doesn't know
//! it).

use mod_api::{ActiveEffect, ItemStack, ServerHost, Tag};
use std::sync::Mutex;

/// `#minecraft:sensitive_to_smite` as the port's data has it.
const UNDEAD: [&str; 7] = [
    "iceandfire:dread_lich",
    "iceandfire:dread_thrall",
    "iceandfire:dread_ghoul",
    "iceandfire:dread_beast",
    "iceandfire:dread_knight",
    "iceandfire:dread_horse",
    "iceandfire:gorgon",
];

/// `#minecraft:sensitive_to_bane_of_arthropods` as the port's data has it.
const ARTHROPOD: [&str; 6] = [
    "iceandfire:dread_scuttler",
    "iceandfire:myrmex_worker",
    "iceandfire:myrmex_soldier",
    "iceandfire:myrmex_sentinel",
    "iceandfire:myrmex_royal",
    "iceandfire:myrmex_queen",
];

/// `#minecraft:sensitive_to_impaling` as the port's data has it.
const AQUATIC: [&str; 2] = ["iceandfire:hippocampus", "iceandfire:sea_serpent"];

/// Whether `kind` is one of Ice and Fire's sea creatures that Impaling hurts more.
pub fn is_aquatic(kind: &str) -> bool {
    AQUATIC.contains(&kind)
}

/// Arthropods hit with Bane of Arthropods this tick, with its level.
static SLOWED: Mutex<Vec<(u32, i32)>> = Mutex::new(Vec::new());

/// The extra damage a blow of `damage_type` with `weapon` does to a creature of `kind`, and the
/// Bane of Arthropods level that slows it (0 for none).
pub fn bonus(kind: &str, damage_type: &str, weapon: Option<&ItemStack>) -> (f32, i32) {
    let melee = matches!(damage_type, "minecraft:player_attack" | "minecraft:mob_attack" | "minecraft:mob_attack_no_aggro");
    if !melee && damage_type != "minecraft:trident" {
        return (0.0, 0);
    }
    let enchantment = if UNDEAD.contains(&kind) {
        "minecraft:smite"
    } else if ARTHROPOD.contains(&kind) {
        "minecraft:bane_of_arthropods"
    } else if AQUATIC.contains(&kind) {
        "minecraft:impaling"
    } else {
        return (0.0, 0);
    };
    let level = weapon.map_or(0, |w| level_of(w, enchantment));
    if level <= 0 {
        return (0.0, 0);
    }
    let slow = if melee && enchantment == "minecraft:bane_of_arthropods" { level } else { 0 };
    (2.5 * level as f32, slow)
}

/// Bane of Arthropods hit `entity` at `level`: it is slowed at the tick's end.
pub fn slow(entity: u32, level: i32) {
    SLOWED.lock().unwrap_or_else(|p| p.into_inner()).push((entity, level));
}

/// The tick's end: the arthropods hit with Bane of Arthropods get Slowness IV for 30 to
/// 30 + 10 × (level − 1) ticks.
pub fn tick_end(host: &mut dyn ServerHost) {
    let slowed = std::mem::take(&mut *SLOWED.lock().unwrap_or_else(|p| p.into_inner()));
    if slowed.is_empty() {
        return;
    }
    let Some(key) = host.effect_key("minecraft:slowness") else { return };
    for (id, level) in slowed {
        let Some(living) = host.entity(id).and_then(|e| host.living(e)) else { continue };
        let spread = 10 * (level - 1).max(0);
        let duration = 30 + if spread > 0 { (roll() % (spread as u64 + 1)) as i32 } else { 0 };
        let _ = living.add_effect(host, &ActiveEffect::new(key, duration, 3, false, true, true));
    }
}

/// The level of enchantment `id` on `stack`, read from its component patch (the hook has no host
/// to read the stack through).
fn level_of(stack: &ItemStack, id: &str) -> i32 {
    let Some(patch) = stack.components().map(|c| c.as_nbt()) else { return 0 };
    let Some(Tag::Compound(ench)) = patch.get(&"minecraft:enchantments".into()) else { return 0 };
    let levels = match ench.get(&"levels".into()) {
        Some(Tag::Compound(l)) => l,
        _ => ench,
    };
    match levels.get(&id.into()) {
        Some(Tag::Byte(v)) => *v as i32,
        Some(Tag::Short(v)) => *v as i32,
        Some(Tag::Int(v)) => *v,
        Some(Tag::Long(v)) => *v as i32,
        _ => 0,
    }
}

/// A small generator of its own for the slowness's length.
fn roll() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static RNG: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
    let mut x = RNG.load(Ordering::Relaxed);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    RNG.store(x, Ordering::Relaxed);
    x >> 11
}
