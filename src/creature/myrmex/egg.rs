//! Myrmex eggs (`EntityMyrmexEgg`, `ItemMyrmexEgg`): laid by a queen or placed from the egg item,
//! they age under a roof and hatch after 35000 ticks into a larva of their caste. A hatching
//! queen founds a colony of her own, with the nearest player within 30 blocks its owner; the
//! others join their egg's colony, or the nearest within 400. Any blow but a wall's or a fall's
//! turns the egg back into its item.
//!
//! The egg copies the wolf as the dragon egg does, with no goals: `variant` its colour, `count`
//! its caste (`MyrmexCaste`, the item's `EggOrdinal`); its age and hive are the unsynced save.
use super::{hive, known, set_known, trades, Known, CREATURE, HATCH_TICKS, SAVE};
use mod_api::{BlockClick, Compound, Holder, ItemStack, LevelRef, ServerHost, SoundSource, Tag};
use std::sync::{LazyLock, Mutex};

pub const TYPE: &str = "iceandfire:myrmex_egg";

/// Eggs hit since the last tick end, to drop as their items (`spawnAtLocation(getItem())`), and
/// those to take away without one (a blow that passes invulnerability).
static POPS: LazyLock<Mutex<Vec<(u32, bool)>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// An egg of `jungle`'s colour and caste `ordinal` at `at` (`moveTo(..., 0, 0)`), of hive `hive`;
/// its id.
pub fn spawn(host: &mut dyn ServerHost, level: LevelRef, at: [f64; 3], jungle: bool, ordinal: i32, hive: Option<u128>) -> Option<u32> {
    let mut tags = vec![
        Tag::String(format!("iaf_variant_{}", jungle as u8).as_str().into()),
        Tag::String(format!("iaf_caste_{}", ordinal.clamp(0, 4)).as_str().into()),
    ];
    if let Some(h) = hive {
        tags.push(Tag::String(format!("iaf_hive_{h:032x}").as_str().into()));
    }
    let mut nbt = Compound::new();
    nbt.insert("Tags".into(), Tag::List(tags));
    nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
    host.summon(level.dimension_id(), TYPE, at, nbt)
}

/// `ItemMyrmexEgg.useOn`: an egg on the clicked face's block, its middle, with the item's name;
/// the item is spent, in creative too. True when it placed one.
pub fn place(host: &mut dyn ServerHost, click: &BlockClick<'_>) -> bool {
    let Some(stack) = click.stack else { return false };
    let id = stack.item().id(&*host);
    let jungle = match id.as_str() {
        "iceandfire:myrmex_desert_egg" => false,
        "iceandfire:myrmex_jungle_egg" => true,
        _ => return false,
    };
    let ordinal = crate::dragon::tools::custom_data(&*host, stack)
        .and_then(|c| match c.get(&"EggOrdinal".into()) {
            Some(Tag::Int(v)) => Some(*v),
            Some(Tag::Byte(v)) => Some(*v as i32),
            _ => None,
        })
        .unwrap_or(0);
    let face = click.hit.face;
    let at = [click.pos[0] + face[0], click.pos[1] + face[1], click.pos[2] + face[2]];
    let dimension = click.dimension.key().id();
    let tags = vec![
        Tag::String(format!("iaf_variant_{}", jungle as u8).as_str().into()),
        Tag::String(format!("iaf_caste_{}", ordinal.clamp(0, 4)).as_str().into()),
    ];
    let mut nbt = Compound::new();
    nbt.insert("Tags".into(), Tag::List(tags));
    nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
    // A renamed egg's name goes to the egg (`hasCustomName`).
    if let Some(item) = stack.to_nbt(&*host)
        && let Some(Tag::Compound(components)) = item.get(&"components".into())
        && let Some(name) = components.get(&"minecraft:custom_name".into())
    {
        nbt.insert("CustomName".into(), name.clone());
    }
    if host.summon(dimension, TYPE, [at[0] as f64 + 0.5, at[1] as f64, at[2] as f64 + 0.5], nbt).is_none() {
        return false;
    }
    if let Some(player) = host.player(click.player)
        && let Some(living) = host.living(player.entity())
    {
        let rest = stack.clone().shrink(1);
        let _ = living.set_hand_item(host, click.hand, rest);
    }
    true
}

/// An egg joined its level: its colour, caste and hive from its tags the first time; no goals.
/// A loaded egg that had no hive gets a random one that is no colony's (`EntityMyrmexEgg` writes
/// a new UUID for a missing one), so it hatches without a hive.
pub fn join(host: &mut dyn ServerHost, id: u32, loaded: bool) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    let mut save = SAVE.get(host, Holder::Entity(id)).unwrap_or_default();
    let fresh = data.ready == 0;
    if fresh {
        let tags = entity.tags(&*host).unwrap_or_default();
        let value = |prefix: &str| tags.iter().find_map(|t| t.strip_prefix(prefix).map(str::to_string));
        data.ready = 1;
        data.variant = value("iaf_variant_").and_then(|v| v.parse::<u8>().ok()).unwrap_or(0).min(1);
        data.count = value("iaf_caste_").and_then(|v| v.parse::<u8>().ok()).unwrap_or(0).min(4);
        save.growth = 0;
        save.hive = value("iaf_hive_").and_then(|h| u128::from_str_radix(&h, 16).ok()).unwrap_or(0);
        for t in tags.iter().filter(|t| t.starts_with("iaf_")) {
            let _ = entity.remove_tag(host, t);
        }
    } else if loaded && save.hive == 0 {
        let seed = (id as u128).wrapping_mul(0x9E37_79B9_7F4A_7C15_F39C_C060_5CED_C835) ^ 0x6E67_0000;
        save.hive = seed | 1;
    }
    super::super::set_goals(host, mob, &[], &[]);
    let _ = mob.set_persistence_required(host);
    let _ = living.set_attribute_base(host, "minecraft:max_health", 10.0);
    let _ = living.set_attribute_base(host, "minecraft:movement_speed", 0.0);
    let _ = living.set_attribute_base(host, "minecraft:scale", 0.75);
    // A new egg has its 10 health (the wolf it copies starts with 8).
    if fresh {
        let _ = living.set_health(host, 10.0);
    }
    set_known(id, Known { caste: None, stage: 0, jungle: data.variant == 1, hive: save.hive });
    let _ = CREATURE.set(host, Holder::Entity(id), data);
    let _ = SAVE.set(host, Holder::Entity(id), save);
}

/// One tick of an egg: under a roof it ages, and past 35000 it hatches.
pub fn tick(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let Ok(data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 {
        return;
    }
    let Ok(mut save) = SAVE.get(host, Holder::Entity(id)) else { return };
    let block = [pos[0].floor() as i32, pos[1].floor() as i32, pos[2].floor() as i32];
    if !super::can_see_sky(&*host, level, block) {
        save.growth += 1;
        let _ = SAVE.set(host, Holder::Entity(id), save.clone());
    }
    if save.growth > HATCH_TICKS {
        hatch(host, id, level, pos, block, data.variant == 1, data.count as i32, save.hive);
    }
}

#[allow(clippy::too_many_arguments)]
fn hatch(host: &mut dyn ServerHost, id: u32, level: LevelRef, pos: [f64; 3], block: [i32; 3], jungle: bool, ordinal: i32, egg_hive: u128) {
    let Some(entity) = host.entity(id) else { return };
    let _ = entity.discard(host);
    super::forget(id);
    let caste = super::Caste::from_ordinal(ordinal);
    let dimension = level.dimension_id().to_string();
    let mut tags = vec![
        Tag::String(format!("iaf_variant_{}", jungle as u8).as_str().into()),
        Tag::String("iaf_stage_0".into()),
    ];
    if caste == super::Caste::Queen {
        // A queen founds her colony where she hatched (`new MyrmexHive(level, blockPosition, 100)`),
        // the nearest player within 30 its owner.
        let uuid = {
            let seed = (pos[0].to_bits() as u128) << 64 | (pos[2].to_bits() as u128) ^ (id as u128) << 32;
            let mut z = seed as u64 ^ (seed >> 64) as u64 ^ 0x4D59_524D;
            let mut half = || {
                z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
                let mut x = z;
                x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
                x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
                x ^ (x >> 31)
            };
            ((half() as u128) << 64) | half() as u128
        };
        let mut h = hive::Hive::new(uuid, block, 100);
        let owner = level
            .online_players(&*host)
            .unwrap_or_default()
            .into_iter()
            .filter(|p| !p.is_spectator(&*host).unwrap_or(false))
            .filter_map(|p| p.entity().position(&*host).map(|at| ((at[0] - pos[0]).powi(2) + (at[1] - pos[1]).powi(2) + (at[2] - pos[2]).powi(2), p)))
            .filter(|(d, _)| *d <= 30.0 * 30.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, p)| p.uuid());
        h.owner = owner;
        hive::add(host, &dimension, h);
        if let Some(o) = owner {
            let _ = hive::modify_reputation(host, level, uuid, o, 100);
        }
        tags.push(Tag::String(format!("iaf_hive_{uuid:032x}").as_str().into()));
    } else {
        let found = if egg_hive == 0 {
            hive::nearest(host, &dimension, block, 400)
        } else {
            hive::get(host, &dimension, egg_hive).map(|h| h.uuid)
        };
        let near = found.and_then(|u| hive::get(host, &dimension, u)).filter(|h| {
            let c = h.center;
            ((c[0] as f64 - pos[0]).powi(2) + (c[1] as f64 - pos[1]).powi(2) + (c[2] as f64 - pos[2]).powi(2)).sqrt() < 2000.0
        });
        match near {
            Some(h) => tags.push(Tag::String(format!("iaf_hive_{:032x}", h.uuid).as_str().into())),
            None => tags.push(Tag::String("iaf_nohive".into())),
        }
    }
    let mut nbt = Compound::new();
    nbt.insert("Tags".into(), Tag::List(tags));
    let _ = host.summon(&dimension, caste.id(), pos, nbt);
    let _ = level.play_sound(host, "iceandfire:egg_hatch", [pos[0], pos[1] + 0.55 * 0.85, pos[2]], SoundSource::Neutral, 2.5, 1.0);
}

/// A blow on an egg (`hurt`): a wall's or a fall's does nothing; any other turns it into its
/// item, and one past invulnerability (`/kill`) takes it without. Cancel when true.
pub fn incoming(id: u32, damage_type: &str) -> bool {
    if matches!(damage_type, "minecraft:in_wall" | "minecraft:fall") {
        return true;
    }
    let bypasses = matches!(damage_type, "minecraft:generic_kill" | "minecraft:out_of_world");
    POPS.lock().unwrap_or_else(|p| p.into_inner()).push((id, !bypasses));
    !bypasses
}

/// The eggs hit since the last tick end, gone, their items where they were.
pub fn tick_end(host: &mut dyn ServerHost) {
    let pops = std::mem::take(&mut *POPS.lock().unwrap_or_else(|p| p.into_inner()));
    for (id, drops) in pops {
        let Some(entity) = host.entity(id) else { continue };
        if drops
            && let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host))
            && let Some(k) = known(id)
            && let Ok(data) = CREATURE.get(host, Holder::Entity(id))
        {
            let nbt = trades::egg_stack(k.jungle, data.count as i32, 1);
            if let Some(stack) = ItemStack::from_nbt(&*host, &nbt) {
                let _ = level.spawn_item(host, pos[0], pos[1], pos[2], stack, 10);
            }
        }
        let _ = entity.discard(host);
        super::forget(id);
    }
}

pub fn forget_all() {
    POPS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}
