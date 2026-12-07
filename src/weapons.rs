//! Weapons with powers, as their hits land (`Item.hurtEnemy`):
//! - the dragonbone alchemy swords (`ItemAlchemySword`): fire sets aflame and hurts ice dragons,
//!   ice freezes, slows and hurts fire dragons, lightning calls a bolt and hurts both;
//! - silver, myrmex chitin and dragonsteel tools (`DragonSteelOverrides` of the `ItemMod*` sword,
//!   axe, pickaxe, shovel and hoe): silver hurts the undead more, chitin all but arthropods (and
//!   death worms twice), dragonsteel burns, freezes or calls lightning, harder than dragonbone;
//! - the hippogryph sword sweeps round its target (`ItemHippogryphSword`), the hippocampus slapper
//!   slows and dizzies (`ItemHippocampusSlapper`), the macuahuitl blows its target up and away
//!   (`ItemAmphithereMacuahuitl`).
//!
//! Every fire, ice and lightning weapon also throws its target back. Their lightning spares the
//! one who swung and the loot on the ground (`ServerEvents.onLightningHit`). What a weapon's bolt
//! kills, or a player with a lightning weapon in hand, drops loot that doesn't burn
//! (`ServerEvents.makeItemDropsFireImmune`): here the dropped items are invulnerable while they
//! lie, as Horizon has no fire immunity of their own for item entities.
use crate::dragon::{breath::knockback, DragonKind};
use mod_api::{ActiveEffect, EntityRef, ItemPart, LivingRef, Registrar, ServerHost};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

const ALCHEMY: [&str; 3] = ["iceandfire:dragonbone_sword_fire", "iceandfire:dragonbone_sword_ice", "iceandfire:dragonbone_sword_lightning"];
const TOOLS: [&str; 5] = ["sword", "axe", "pickaxe", "shovel", "hoe"];
const HIPPOGRYPH_SWORD: &str = "iceandfire:hippogryph_sword";
const SLAPPER: &str = "iceandfire:hippocampus_slapper";
const MACUAHUITL: &str = "iceandfire:amphithere_macuahuitl";

/// What a weapon does when it hits.
#[derive(Clone, Copy, PartialEq)]
enum Power {
    Fire { sword: bool },
    Ice { sword: bool },
    Lightning { sword: bool },
    Silver,
    Chitin,
    HippogryphSweep,
    Slapper,
    Macuahuitl,
}

fn power_of(id: &str) -> Option<Power> {
    match id {
        "iceandfire:dragonbone_sword_fire" => return Some(Power::Fire { sword: true }),
        "iceandfire:dragonbone_sword_ice" => return Some(Power::Ice { sword: true }),
        "iceandfire:dragonbone_sword_lightning" => return Some(Power::Lightning { sword: true }),
        HIPPOGRYPH_SWORD => return Some(Power::HippogryphSweep),
        SLAPPER => return Some(Power::Slapper),
        MACUAHUITL => return Some(Power::Macuahuitl),
        _ => {}
    }
    let path = id.strip_prefix("iceandfire:")?;
    let tool = TOOLS.iter().any(|t| path.ends_with(&format!("_{t}")) || path.ends_with("_sword_venom"));
    if !tool {
        return None;
    }
    if path.starts_with("silver_") {
        Some(Power::Silver)
    } else if path.starts_with("myrmex_desert_") || path.starts_with("myrmex_jungle_") {
        Some(Power::Chitin)
    } else if path.starts_with("dragonsteel_fire_") {
        Some(Power::Fire { sword: false })
    } else if path.starts_with("dragonsteel_ice_") {
        Some(Power::Ice { sword: false })
    } else if path.starts_with("dragonsteel_lightning_") {
        Some(Power::Lightning { sword: false })
    } else {
        None
    }
}

/// Every weapon with a power, by id.
fn weapons() -> Vec<String> {
    let mut ids: Vec<String> = ALCHEMY.iter().map(|s| s.to_string()).collect();
    ids.extend([HIPPOGRYPH_SWORD, SLAPPER, MACUAHUITL].iter().map(|s| s.to_string()));
    for t in TOOLS {
        ids.push(format!("iceandfire:silver_{t}"));
        for hive in ["desert", "jungle"] {
            ids.push(format!("iceandfire:myrmex_{hive}_{t}"));
        }
        for kind in ["fire", "ice", "lightning"] {
            ids.push(format!("iceandfire:dragonsteel_{kind}_{t}"));
        }
    }
    ids.push("iceandfire:myrmex_desert_sword_venom".into());
    ids.push("iceandfire:myrmex_jungle_sword_venom".into());
    ids
}

static RNG: AtomicU64 = AtomicU64::new(0x1234_5678_9ABC_DEF1);
static TICK: AtomicU64 = AtomicU64::new(0);
/// When each player last landed a hit, as their swing (`attackAnim`) stands for it.
static LAST_HIT: LazyLock<Mutex<HashMap<u128, u64>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Lightning the weapons called and no strike has been heard of yet: where, for whom, until when
/// (`BOLT_DONT_DESTROY_LOOT` and the swinger's UUID in the bolt's tags).
static BOLTS: LazyLock<Mutex<Vec<([f64; 3], u128, u64)>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// The bolts known to be a weapon's, by entity id: for whom, until when. A bolt strikes again on
/// each of its one to three flashes, up to about 35 ticks after it fell.
static WEAPON_BOLTS: LazyLock<Mutex<HashMap<u32, (u128, u64)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// How long a weapon's bolt is remembered after its first strike.
const BOLT_LIFE: u64 = 60;
/// What a weapon's bolt struck last, by entity id: until when it counts as struck by one.
static STRUCK: LazyLock<Mutex<HashMap<u32, u64>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Drops this tick that don't burn: where they appear, the item and count.
static FIREPROOF: LazyLock<Mutex<Vec<([f64; 3], String, u32)>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// Item entities of those drops, made invulnerable at the tick's end.
static INVULNERABLE: LazyLock<Mutex<Vec<u32>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// `IafItemTags.MAKE_ITEM_DROPS_FIREIMMUNE` (`make_item_drops_fireimmune.json`).
const FIREPROOFING: [&str; 6] = [
    "iceandfire:dragonsteel_lightning_sword",
    "iceandfire:dragonbone_sword_lightning",
    "iceandfire:dragonsteel_lightning_pickaxe",
    "iceandfire:dragonsteel_lightning_axe",
    "iceandfire:dragonsteel_lightning_shovel",
    "iceandfire:dragonsteel_lightning_hoe",
];

fn effect(host: &mut dyn ServerHost, living: LivingRef, id: &str, duration: i32, amplifier: i32) {
    if let Some(key) = host.effect_key(id) {
        let _ = living.add_effect(host, &ActiveEffect::new(key, duration, amplifier, false, true, true));
    }
}

/// `setSecondsOnFire`: never shortens a fire burning longer.
fn set_on_fire(host: &mut dyn ServerHost, target: EntityRef, seconds: i32) {
    let ticks = seconds * 20;
    if target.fire_ticks(&*host).unwrap_or(0) < ticks {
        let _ = target.set_remaining_fire_ticks(host, ticks);
    }
}

/// `target.knockback(1, attacker.x - target.x, attacker.z - target.z)`.
fn push_back(host: &mut dyn ServerHost, attacker: EntityRef, target: EntityRef) {
    if let (Some(a), Some(t)) = (attacker.position(&*host), target.position(&*host)) {
        knockback(host, target, 1.0, a[0] - t[0], a[2] - t[2]);
    }
}

/// The weapon's own attack damage (`getAttackDamage`): the modifier it grants its wielder.
fn attack_damage(host: &dyn ServerHost, attacker: LivingRef) -> f32 {
    attacker
        .attribute_modifiers(host, "minecraft:attack_damage")
        .unwrap_or_default()
        .iter()
        .find(|m| m.id.to_string() == "minecraft:base_attack_damage")
        .map_or(0.0, |m| m.amount as f32)
}

/// A bolt at the target, unless the swinger is mid-swing (`attackAnim > 0.2`: a swing of 6
/// ticks begun 2 to 5 ticks before).
fn call_lightning(host: &mut dyn ServerHost, attacker: EntityRef, uuid: u128, target: EntityRef, swing_age: u64) {
    if (2..6).contains(&swing_age) {
        return;
    }
    let (Some(level), Some(at)) = (target.level(&*host), target.position(&*host)) else { return };
    let now = TICK.load(Ordering::Relaxed);
    BOLTS.lock().unwrap_or_else(|p| p.into_inner()).push((at, uuid, now + 5));
    let _ = level.strike_lightning(host, at, false);
    let _ = attacker;
}

/// A lightning bolt is about to strike `entity`: one a weapon called spares its swinger and
/// the items and experience on the ground. The first strike of a new bolt takes a call made in
/// the last few ticks near what it strikes (a bolt hits within 3 blocks of where it falls; its own
/// position doesn't reach this hook), and the bolt keeps that owner for all its flashes.
pub fn spare_from_lightning(host: &mut dyn ServerHost, bolt: u32, entity: u32) -> bool {
    let Some(e) = host.entity(entity) else { return false };
    let now = TICK.load(Ordering::Relaxed);
    let known = WEAPON_BOLTS.lock().unwrap_or_else(|p| p.into_inner()).get(&bolt).map(|(u, _)| *u);
    let owner = match known {
        Some(owner) => owner,
        None => {
            let at = host.entity(bolt).and_then(|b| b.position(&*host)).or_else(|| e.position(&*host));
            let mut called = BOLTS.lock().unwrap_or_else(|p| p.into_inner());
            let Some(i) = called
                .iter()
                .position(|(p, _, _)| at.is_none_or(|a| (p[0] - a[0]).powi(2) + (p[2] - a[2]).powi(2) < 4.5 * 4.5))
            else {
                return false;
            };
            let (_, owner, _) = called.remove(i);
            WEAPON_BOLTS.lock().unwrap_or_else(|p| p.into_inner()).insert(bolt, (owner, now + BOLT_LIFE));
            owner
        }
    };
    let kind = e.kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
    let spared = kind == "minecraft:item" || kind == "minecraft:experience_orb" || e.uuid(host) == Some(owner);
    if !spared {
        STRUCK.lock().unwrap_or_else(|p| p.into_inner()).insert(entity, now + 2);
    }
    spared
}

/// `makeItemDropsFireImmune`: `entity` dies and drops `drops`. Killed by a weapon's bolt, or by a
/// player with a lightning weapon in the hand he uses (the main one), its drops won't burn.
pub fn drops(host: &mut dyn ServerHost, entity: u32, source: &mod_api::HurtSource<'_>, drops: &[mod_api::ItemDrop]) {
    let now = TICK.load(Ordering::Relaxed);
    let bolt = source.damage_type == "minecraft:lightning_bolt"
        && STRUCK.lock().unwrap_or_else(|p| p.into_inner()).get(&entity).is_some_and(|until| *until >= now);
    // `getEntity() instanceof Player`: only a player's weapon counts, not a mob's that picked one up.
    let killer = (source.causing > 0).then(|| host.entity(source.causing as u32)).flatten();
    let weapon = !bolt
        && killer.is_some_and(|e| e.kind(&*host).map(|k| k.id(&*host)).as_deref() == Some("minecraft:player"))
        && killer
            .and_then(|e| host.living(e))
            .and_then(|l| l.hand_item(&*host, mod_api::Hand::Main))
            .is_some_and(|s| FIREPROOFING.contains(&s.item().id(&*host).as_str()));
    if !(bolt || weapon) {
        return;
    }
    let mut fireproof = FIREPROOF.lock().unwrap_or_else(|p| p.into_inner());
    for d in drops {
        fireproof.push((d.position, d.stack.item().id(&*host), d.stack.count()));
    }
}

/// An item entity joins its level: one of this tick's fireproof drops becomes invulnerable.
pub fn item_joined(host: &mut dyn ServerHost, id: u32, pos: [f64; 3]) {
    let mut fireproof = FIREPROOF.lock().unwrap_or_else(|p| p.into_inner());
    if fireproof.is_empty() {
        return;
    }
    let Some(entity) = host.entity(id) else { return };
    let Some(stack) = host.item_entity(entity).and_then(|i| i.stack(&*host)) else { return };
    let item = stack.item().id(&*host);
    let count = stack.count();
    let near = |p: &[f64; 3]| (0..3).all(|k| (p[k] - pos[k]).abs() < 1.0e-3);
    if let Some(i) = fireproof.iter().position(|(p, it, n)| near(p) && *it == item && *n == count) {
        fireproof.swap_remove(i);
        INVULNERABLE.lock().unwrap_or_else(|p| p.into_inner()).push(id);
    }
}

/// Each server tick's end: the fireproof drops made invulnerable, the rest forgotten.
pub fn tick_end(host: &mut dyn ServerHost) {
    FIREPROOF.lock().unwrap_or_else(|p| p.into_inner()).clear();
    let ids = std::mem::take(&mut *INVULNERABLE.lock().unwrap_or_else(|p| p.into_inner()));
    for id in ids {
        if let Some(e) = host.entity(id) {
            let _ = e.set_invulnerable(host, true);
        }
    }
}

/// Each server tick: old bolts forgotten.
pub fn tick() {
    let now = TICK.fetch_add(1, Ordering::Relaxed) + 1;
    BOLTS.lock().unwrap_or_else(|p| p.into_inner()).retain(|(_, _, until)| *until >= now);
    WEAPON_BOLTS.lock().unwrap_or_else(|p| p.into_inner()).retain(|_, (_, until)| *until >= now);
    STRUCK.lock().unwrap_or_else(|p| p.into_inner()).retain(|_, until| *until >= now);
}

/// When the server stops.
pub fn forget_all() {
    BOLTS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    WEAPON_BOLTS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    LAST_HIT.lock().unwrap_or_else(|p| p.into_inner()).clear();
    STRUCK.lock().unwrap_or_else(|p| p.into_inner()).clear();
    FIREPROOF.lock().unwrap_or_else(|p| p.into_inner()).clear();
    INVULNERABLE.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

fn dragon_kind(host: &dyn ServerHost, target: EntityRef) -> Option<DragonKind> {
    target.kind(host).and_then(|k| DragonKind::of_type(&k.id(host)))
}

/// A player's hit landed on `target` with the weapon `item`.
fn hit(host: &mut dyn ServerHost, item: &str, target: EntityRef) {
    let Some(power) = power_of(item) else { return };
    let Some(player) = host.players().acting_player() else { return };
    let attacker = player.entity();
    let uuid = player.uuid();
    let now = TICK.load(Ordering::Relaxed);
    let swing_age = {
        let mut last = LAST_HIT.lock().unwrap_or_else(|p| p.into_inner());
        let age = last.get(&uuid).map_or(u64::MAX, |t| now.saturating_sub(*t));
        last.insert(uuid, now);
        age
    };
    let (Some(target_living), Some(attacker_living)) = (host.living(target), host.living(attacker)) else { return };
    let kind = target.kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
    match power {
        Power::Fire { sword } => {
            if sword && dragon_kind(&*host, target) == Some(DragonKind::Ice) {
                let _ = target.hurt(host, "minecraft:in_fire", 13.5, None, None);
            }
            set_on_fire(host, target, if sword { 5 } else { 15 });
            push_back(host, attacker, target);
        }
        Power::Ice { sword } => {
            if sword && dragon_kind(&*host, target) == Some(DragonKind::Fire) {
                let _ = target.hurt(host, "minecraft:drown", 13.5, None, None);
            }
            if sword {
                crate::frozen::freeze(host, target, 200);
                effect(host, target_living, "minecraft:slowness", 100, 2);
                effect(host, target_living, "minecraft:mining_fatigue", 100, 2);
            } else {
                crate::frozen::freeze(host, target, 300);
                effect(host, target_living, "minecraft:slowness", 300, 2);
            }
            push_back(host, attacker, target);
        }
        Power::Lightning { sword } => {
            call_lightning(host, attacker, uuid, target, swing_age);
            if sword && matches!(dragon_kind(&*host, target), Some(DragonKind::Fire | DragonKind::Ice)) {
                let _ = target.hurt(host, "minecraft:lightning_bolt", 9.5, None, None);
            }
            push_back(host, attacker, target);
        }
        Power::Silver => {
            if host.entity_type_in_tag(&kind, "minecraft:undead") {
                let damage = attack_damage(&*host, attacker_living) + 3.0;
                let _ = target.hurt(host, "minecraft:magic", damage, None, None);
            }
        }
        Power::Chitin => {
            let damage = attack_damage(&*host, attacker_living) + 5.0;
            if !host.entity_type_in_tag(&kind, "minecraft:arthropod") {
                let _ = target.hurt(host, "minecraft:generic", damage, None, None);
            }
            if kind == "iceandfire:deathworm" {
                let _ = target.hurt(host, "minecraft:generic", damage, None, None);
            }
        }
        Power::HippogryphSweep => sweep(host, attacker, attacker_living, target),
        Power::Slapper => {
            effect(host, target_living, "minecraft:slowness", 100, 2);
            effect(host, target_living, "minecraft:nausea", 100, 2);
            let _ = target.play_sound(host, "minecraft:entity.guardian.flop", 3.0, 1.0);
        }
        Power::Macuahuitl => {
            let _ = target.play_sound(host, "iceandfire:amphithere_gust", 1.0, 1.0);
            let _ = target.play_sound(host, "minecraft:item.shield.block", 1.0, 1.0);
            let yaw = attacker.rotation(&*host).map_or(0.0, |[y, _]| y as f64).to_radians();
            let (x, z) = (-yaw.sin(), yaw.cos());
            let f = (x * x + z * z).sqrt().max(1e-9);
            let v = target.velocity(&*host).unwrap_or([0.0; 3]);
            let _ = target.set_velocity(host, [v[0] / 2.0 + x / f * 0.6, 0.8, v[2] / 2.0 + z / f * 0.6]);
        }
    }
    let _ = RNG.load(Ordering::Relaxed);
}

/// `ItemHippogryphSword.hurtEnemy`: every other living creature by the target, in 3 blocks of the
/// swinger, is thrown along the swing and takes 1 and the sweeping share of the swinger's
/// attack, with the sweep's sound and sweep.
fn sweep(host: &mut dyn ServerHost, attacker: EntityRef, attacker_living: LivingRef, target: EntityRef) {
    let (Some(level), Some(at), Some([w, h]), Some(me)) =
        (target.level(&*host), target.position(&*host), target.dimensions(&*host), attacker.position(&*host))
    else {
        return;
    };
    let f = attacker_living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(1.0) as f32;
    let ratio = attacker_living.attribute_value(&*host, "minecraft:sweeping_damage_ratio").unwrap_or(0.0) as f32;
    let damage = 1.0 + ratio * f;
    let yaw = attacker.rotation(&*host).map_or(0.0, |[y, _]| y as f64).to_radians();
    let lo = [at[0] - w / 2.0 - 1.0, at[1] - 0.25, at[2] - w / 2.0 - 1.0];
    let hi = [at[0] + w / 2.0 + 1.0, at[1] + h + 0.25, at[2] + w / 2.0 + 1.0];
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if e.id() == attacker.id() || e.id() == target.id() || host.living(e).is_none() {
            continue;
        }
        let Some(p) = e.position(&*host) else { continue };
        if (p[0] - me[0]).powi(2) + (p[1] - me[1]).powi(2) + (p[2] - me[2]).powi(2) >= 9.0 {
            continue;
        }
        knockback(host, e, 0.4, yaw.sin(), -yaw.cos());
        let _ = e.hurt(host, "minecraft:player_attack", damage, Some(attacker), Some(attacker));
    }
    let _ = level.play_sound(host, "minecraft:entity.player.attack.sweep", me, mod_api::SoundSource::Players, 1.0, 1.0);
    // `Player.sweepAttack`: the sweep a little in front of the swinger.
    if let Some(key) = SWEEP.get() {
        let (dx, dz) = (-yaw.sin(), yaw.cos());
        let options = mod_api::ParticleOptions::simple(*key);
        let height = attacker.dimensions(&*host).map_or(1.8, |[_, h]| h);
        let _ = level.send_particles(host, &options, None, [me[0] + dx, me[1] + height * 0.5, me[2] + dz], [dx, 0.0, dz], 0.0, 0);
    }
}

/// The sweep particle, asked for at registration.
pub static SWEEP: std::sync::OnceLock<mod_api::ParticleKey> = std::sync::OnceLock::new();

struct WeaponPart;

#[mod_api::horizon_part]
impl ItemPart for WeaponPart {
    fn hurt_enemy(&self, host: &mut dyn ServerHost, event: &mut mod_api::HurtEnemyEvent<'_>) {
        let item = event.stack.item().id(&*host);
        if let Some(target) = host.entity(event.entity as u32) {
            hit(host, &item, target);
        }
    }
}

/// At load: the weapons' part.
pub fn register(r: &mut dyn Registrar) {
    let _ = SWEEP.set(r.particle_key("minecraft:sweep_attack"));
    let part = Arc::new(WeaponPart);
    for id in weapons() {
        let key = r.item_key(&id);
        r.attach_item_part(key, "weapon", part.clone());
    }
}

/// `ItemTrollWeapon.onLeftClickEntity`: a blow with a troll weapon at a charge under 0.95 does
/// nothing (a swing under way is always one: the weapon charges for 40 ticks, a swing lasts 6).
pub fn troll_blow_refused(host: &mut dyn ServerHost) -> bool {
    let Some(player) = host.players().acting_player() else { return false };
    let Some(living) = host.living(player.entity()) else { return false };
    let held = living.hand_item(&*host, mod_api::Hand::Main).map(|s| s.item().id(&*host)).unwrap_or_default();
    held.starts_with("iceandfire:troll_weapon_") && player.attack_strength_scale(&*host, 0.0).is_some_and(|s| s < 0.95)
}

