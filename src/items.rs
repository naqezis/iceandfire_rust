//! Items that act while worn, held or eaten, needing no creature of their own:
//! - tide (sea serpent) armour: every piece gives water breathing, and in water or rain strength
//!   by how many pieces are worn (`ItemSeaSerpentArmor.onArmorTick`);
//! - a hydra heart in the hotbar or the off hand regenerates more the less health is left
//!   (`ItemHydraHeart.inventoryTick` hears slots 0 to 8 of every inventory list, so the off
//!   hand's slot 0 too);
//! - a cyclops eye in hand weakens hostile mobs within 15 blocks, and wears for it
//!   (`ItemCyclopsEye`);
//! - fire dragon flesh sets its eater aflame for 5 seconds, lightning dragon flesh calls a bolt
//!   on them (`ItemDragonFlesh`). The other foods' effects are their data (`consumable`);
//! - a dragon skull carried without data gets stage 4 and 75 days (`ItemDragonSkull.inventoryTick`).
use mod_api::{
    ActiveEffect, Compound, EntityRef, EquipmentSlot, Hand, InventoryTickEvent, ItemPart, LivingRef, MobCategory, PlayerRef,
    Registrar, ServerHost, Tag,
};
use std::sync::Arc;
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

const ARMOR_SLOTS: [EquipmentSlot; 4] = [EquipmentSlot::Head, EquipmentSlot::Chest, EquipmentSlot::Legs, EquipmentSlot::Feet];
const HYDRA_HEART: &str = "iceandfire:hydra_heart";
const CYCLOPS_EYE: &str = "iceandfire:cyclops_eye";

/// How many ticks each player's cyclops eye has weakened something since it last wore
/// (`HurtingTicks`), by player and hand.
static HURTING: LazyLock<Mutex<HashMap<(u128, bool), u32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn effect(host: &mut dyn ServerHost, living: LivingRef, id: &str, duration: i32, amplifier: i32, ambient: bool, visible: bool) {
    if let Some(key) = host.effect_key(id) {
        // `new MobEffectInstance(effect, duration, amplifier, ambient, visible)`: the icon shows as
        // the particles do.
        let _ = living.add_effect(host, &ActiveEffect::new(key, duration, amplifier, ambient, visible, visible));
    }
}

fn is_tide(id: &str) -> bool {
    id.strip_prefix("iceandfire:tide_")
        .is_some_and(|rest| ["_helmet", "_chestplate", "_leggings", "_boots"].iter().any(|p| rest.ends_with(p)))
}

/// `Entity.isInWaterOrRain`: in water, or where rain falls on it.
fn in_water_or_rain(host: &dyn ServerHost, entity: EntityRef) -> bool {
    if entity.is_in_water(host).unwrap_or(false) {
        return true;
    }
    let (Some(level), Some(at), Some([_, h])) = (entity.level(host), entity.position(host), entity.dimensions(host)) else { return false };
    let feet = [at[0].floor() as i32, at[1].floor() as i32, at[2].floor() as i32];
    let head = [feet[0], (at[1] + h).floor() as i32, feet[2]];
    level.is_raining_at(host, feet).unwrap_or(false) || level.is_raining_at(host, head).unwrap_or(false)
}

fn tide_armor(host: &mut dyn ServerHost, player: PlayerRef, living: LivingRef) {
    let pieces = ARMOR_SLOTS
        .into_iter()
        .filter(|&s| living.equipment(&*host, s).is_some_and(|st| is_tide(&st.item().id(&*host))))
        .count() as i32;
    if pieces == 0 {
        return;
    }
    effect(host, living, "minecraft:water_breathing", 50, 0, false, false);
    if in_water_or_rain(&*host, player.entity()) {
        effect(host, living, "minecraft:strength", 50, pieces - 1, false, false);
    }
}

fn hydra_heart(host: &mut dyn ServerHost, player: PlayerRef, living: LivingRef) {
    let in_hotbar = player
        .inventory_slots(&*host)
        .unwrap_or_default()
        .iter()
        .any(|(slot, stack)| (*slot <= 8 || *slot == 40) && stack.item().id(&*host) == HYDRA_HEART);
    if !in_hotbar {
        return;
    }
    let (Some(health), Some(max)) = (living.health(&*host), living.max_health(&*host)) else { return };
    let share = health as f64 / (max as f64).max(1.0);
    if share >= 1.0 {
        return;
    }
    let level = if share < 0.25 {
        3
    } else if share < 0.5 {
        2
    } else if share < 0.75 {
        1
    } else {
        0
    };
    let Some(key) = host.effect_key("minecraft:regeneration") else { return };
    let current = living.effect(&*host, key).map(|e| e.amplifier);
    if current.is_none_or(|a| a < level) {
        effect(host, living, "minecraft:regeneration", 900, level, true, false);
    }
}

fn cyclops_eye(host: &mut dyn ServerHost, player: PlayerRef, living: LivingRef) {
    for (hand, slot) in [(Hand::Main, EquipmentSlot::MainHand), (Hand::Off, EquipmentSlot::OffHand)] {
        if !living.hand_item(&*host, hand).is_some_and(|s| s.item().id(&*host) == CYCLOPS_EYE) {
            continue;
        }
        let pe = player.entity();
        let (Some(level), Some(at)) = (pe.level(&*host), pe.position(&*host)) else { return };
        let r = 15.0;
        let mut weakened = false;
        for e in level.entities_in(&*host, [at[0] - r, at[1] - r, at[2] - r], [at[0] + r, at[1] + r, at[2] + r]).unwrap_or_default() {
            if e.id() == pe.id() {
                continue;
            }
            let Some(mob) = host.mob(e) else { continue };
            let Some(l) = host.living(e) else { continue };
            // `isAlliedTo`: a tamed mob of the holder's is spared.
            if l.owner(&*host) == Some(player.uuid()) {
                continue;
            }
            let targets = mob.target(&*host).is_some_and(|t| t.entity().id() == pe.id());
            let hurt_by = l.last_attacker(&*host).is_some_and(|t| t.id() == pe.id());
            let enemy = e.classification(&*host) == Some(MobCategory::Monster);
            if targets || hurt_by || enemy {
                effect(host, l, "minecraft:weakness", 10, 1, false, true);
                weakened = true;
            }
        }
        let key = (player.uuid(), hand == Hand::Main);
        let mut hurting = HURTING.lock().unwrap_or_else(|p| p.into_inner());
        let ticks = hurting.entry(key).or_insert(0);
        if weakened {
            *ticks += 1;
        }
        if *ticks > 120 {
            *ticks = 0;
            drop(hurting);
            let _ = living.hurt_and_break(host, slot, 1);
        }
    }
}

/// Each server tick, for every player.
pub fn tick(host: &mut dyn ServerHost) {
    for player in host.players().server_players() {
        let Some(living) = host.living(player.entity()) else { continue };
        if living.health(&*host).is_none_or(|h| h <= 0.0) {
            continue;
        }
        tide_armor(host, player, living);
        hydra_heart(host, player, living);
        cyclops_eye(host, player, living);
    }
}

/// Someone finished eating `item` (`ItemDragonFlesh.onFoodEaten`).
pub fn eaten(host: &mut dyn ServerHost, entity: EntityRef, item: &str) {
    match item {
        "iceandfire:fire_dragon_flesh" => {
            if entity.fire_ticks(&*host).unwrap_or(0) < 100 {
                let _ = entity.set_remaining_fire_ticks(host, 100);
            }
        }
        "iceandfire:lightning_dragon_flesh" => {
            if let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) {
                let _ = level.strike_lightning(host, at, false);
            }
        }
        _ => {}
    }
}

/// When the server stops.
pub fn forget_all() {
    HURTING.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// `ItemDragonSkull.inventoryTick`: a skull without data is stamped stage 4, 75 days.
struct SkullPart;

#[mod_api::horizon_part]
impl ItemPart for SkullPart {
    fn inventory_tick(&self, host: &mut dyn ServerHost, event: &mut InventoryTickEvent<'_>) {
        if crate::dragon::tools::custom_data(&*host, event.stack).is_some() {
            return;
        }
        // The slot by `player_inventory_slots`' numbers.
        let slot = match event.slot {
            s @ 0..=35 => s as u32,
            s @ 100..=103 => (s - 64) as u32,
            -106 => 40,
            _ => return,
        };
        let Some(player) = host.players().acting_player() else { return };
        let mut custom = Compound::new();
        custom.insert("Stage".into(), Tag::Int(4));
        custom.insert("DragonAge".into(), Tag::Int(75));
        let mut patch = Compound::new();
        patch.insert("minecraft:custom_data".into(), Tag::Compound(custom));
        let mut stamped = event.stack.clone();
        let _ = stamped.apply_components(&patch);
        let _ = player.set_inventory_slot(host, slot, Some(stamped));
    }
}

pub fn register(r: &mut dyn Registrar) {
    for id in ["iceandfire:dragon_skull_fire", "iceandfire:dragon_skull_ice", "iceandfire:dragon_skull_lightning"] {
        let key = r.item_key(id);
        r.attach_item_part(key, "dragon_skull", Arc::new(SkullPart));
    }
}
