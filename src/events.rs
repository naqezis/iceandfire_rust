//! Ice and Fire's server events that need no creature of their own (`ServerEvents`): troll armour
//! against arrows and scale or dragonsteel armour against dragons, the witherbone and Weezer
//! drops, wild dragons roused by a chest opened or a hoard broken near them, a leaving player's
//! passengers getting off, no fall damage after getting off a dragon, a rider looking straight
//! down using what they hold on their dragon, and an arrow sparing a tame creature that rides
//! its shooter.
use crate::creature::amphithere;
use crate::dragon::{camera, DragonKind};
use mod_api::{DamageContainer, EntityRef, EquipmentSlot, Hand, ItemDrop, ItemStack, PlayerRef, ServerHost};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

/// The four armour places, and the share of a hit each takes off with the right armour in it.
const ARMOR_SLOTS: [EquipmentSlot; 4] = [EquipmentSlot::Head, EquipmentSlot::Chest, EquipmentSlot::Legs, EquipmentSlot::Feet];
const SHARE: [f32; 4] = [0.1, 0.3, 0.2, 0.1];

/// `#minecraft:is_projectile` in 26.3.
const PROJECTILE_DAMAGE: [&str; 8] = [
    "minecraft:arrow",
    "minecraft:trident",
    "minecraft:mob_projectile",
    "minecraft:unattributed_fireball",
    "minecraft:fireball",
    "minecraft:wither_skull",
    "minecraft:thrown",
    "minecraft:wind_charge",
];
const DRAGON_DAMAGE: [&str; 3] = ["iceandfire:dragon_fire", "iceandfire:dragon_ice", "iceandfire:dragon_lightning"];
/// The dragons' twelve colours, as their scale armours are named (`EnumDragonArmor`).
const SCALE_COLOURS: [&str; 12] =
    ["red", "bronze", "green", "gray", "blue", "white", "sapphire", "silver", "electric", "amythest", "copper", "black"];
const PIECES: [&str; 4] = ["helmet", "chestplate", "leggings", "boots"];

/// What each living entity wears of these armours: bit `n` for troll armour in armour place
/// `n` (head, chest, legs, feet), bit `4 + n` for dragon scale or dragonsteel armour. The
/// damage hook can't read equipment: players are read each tick, mobs when theirs changes.
static WORN: LazyLock<Mutex<HashMap<u32, u8>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Players who got off a dragon (or an untamed amphithere) with sneak and haven't landed since.
static DISMOUNTED: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

static RNG: AtomicU64 = AtomicU64::new(0x4F1B_BCDC_BFA5_3E0B);

/// Server ticks, to know a click told twice in one tick.
static TICK: AtomicU64 = AtomicU64::new(0);
/// The last click on an entity that was answered: who, on what, with which hand, when, and
/// the answer.
static LAST_CLICK: Mutex<Option<((u128, u32, bool), u64, mod_api::InteractionResult)>> = Mutex::new(None);

/// Who clicks `entity` with `hand`.
pub fn click_key(host: &mut dyn ServerHost, entity: u32, hand: Hand) -> Option<(u128, u32, bool)> {
    let player = host.players().acting_player()?;
    Some((player.uuid(), entity, hand == Hand::Main))
}

/// The answer to the same click earlier this tick.
pub fn repeated_click(key: Option<(u128, u32, bool)>) -> Option<mod_api::InteractionResult> {
    let key = key?;
    let last = LAST_CLICK.lock().unwrap_or_else(|p| p.into_inner());
    match *last {
        Some((k, t, answer)) if k == key && t == TICK.load(Ordering::Relaxed) => Some(answer),
        _ => None,
    }
}

/// A click was answered.
pub fn note_click(key: Option<(u128, u32, bool)>, answer: mod_api::InteractionResult) {
    if let Some(key) = key {
        *LAST_CLICK.lock().unwrap_or_else(|p| p.into_inner()) = Some((key, TICK.load(Ordering::Relaxed), answer));
    }
}

fn rand() -> f64 {
    let mut x = RNG.load(Ordering::Relaxed);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    RNG.store(x, Ordering::Relaxed);
    (x >> 11) as f64 / (1u64 << 53) as f64
}

/// 1 for a troll armour piece (`ItemTrollArmor`), 2 for a dragon scale (`ItemScaleArmor`) or
/// dragonsteel (`ItemDragonsteelArmor`) one, 0 for anything else.
fn armor_kind(id: &str) -> u8 {
    let Some(path) = id.strip_prefix("iceandfire:") else { return 0 };
    let Some((name, piece)) = path.rsplit_once('_') else { return 0 };
    if !PIECES.contains(&piece) {
        return 0;
    }
    if matches!(name, "forest_troll_leather" | "frost_troll_leather" | "mountain_troll_leather") {
        return 1;
    }
    let scale = name.strip_prefix("armor_").is_some_and(|c| SCALE_COLOURS.contains(&c));
    let steel = matches!(name, "dragonsteel_fire" | "dragonsteel_ice" | "dragonsteel_lightning");
    if scale || steel { 2 } else { 0 }
}

/// Reads what `entity` wears into [`WORN`].
fn refresh(host: &mut dyn ServerHost, entity: EntityRef) {
    let Some(living) = host.living(entity) else { return };
    let mut mask = 0u8;
    let mut ids: [String; 4] = Default::default();
    for (n, slot) in ARMOR_SLOTS.into_iter().enumerate() {
        let id = living.equipment(host, slot).map(|s| s.item().id(host)).unwrap_or_default();
        match armor_kind(&id) {
            1 => mask |= 1 << n,
            2 => mask |= 1 << (4 + n),
            _ => {}
        }
        ids[n] = id;
    }
    // The pieces drawn in 3D go to the clients.
    crate::armour3d::sync(host, entity, ids);
    let mut worn = WORN.lock().unwrap_or_else(|p| p.into_inner());
    if mask == 0 {
        worn.remove(&entity.id());
    } else {
        worn.insert(entity.id(), mask);
    }
}

/// Each server tick: the players' armour.
pub fn tick(host: &mut dyn ServerHost) {
    TICK.fetch_add(1, Ordering::Relaxed);
    for player in host.players().server_players() {
        refresh(host, player.entity());
    }
}

/// A mob's (or armor stand's) equipment changed.
pub fn equipment_changed(host: &mut dyn ServerHost, entity: u32, slot: &str) {
    if matches!(slot, "head" | "chest" | "legs" | "feet")
        && let Some(e) = host.entity(entity)
    {
        refresh(host, e);
    }
}

/// `onEntityDamage`, before armour as `LivingHurtEvent` is: troll armour takes its share off an
/// arrow (or any projectile), scale and dragonsteel armour theirs off a dragon's breath.
pub fn scale_damage(entity: i32, damage_type: &str, container: &mut DamageContainer) {
    let mask = WORN.lock().unwrap_or_else(|p| p.into_inner()).get(&(entity as u32)).copied().unwrap_or(0);
    if mask == 0 {
        return;
    }
    let shift = if PROJECTILE_DAMAGE.contains(&damage_type) {
        0
    } else if DRAGON_DAMAGE.contains(&damage_type) {
        4
    } else {
        return;
    };
    let mut multi = 1.0f32;
    for (n, share) in SHARE.iter().enumerate() {
        if mask & (1 << (shift + n)) != 0 {
            multi -= share;
        }
    }
    container.set_new_damage(container.new_damage() * multi);
}

/// Alex's UUID (`ServerEvents.ALEX_UUID`).
pub(crate) const ALEX: u128 = 0x71363abe_fd03_49c9_940d_aae8b8209b7c;

fn item(host: &dyn ServerHost, id: &str, count: u32) -> Option<ItemStack> {
    let id = mod_api::Identifier::parse(id).ok()?;
    ItemStack::new(host.item_key(&id)?, count)
}

/// `ItemEntity`'s own throw: a little sideways and up.
fn toss() -> [f64; 3] {
    [rand() * 0.2 - 0.1, 0.2, rand() * 0.2 - 0.1]
}

/// `onEntityDrop` and the Weezer album of `onEntityDie`: a wither skeleton drops a witherbone
/// half the time; Alex drops the album.
pub fn drops(host: &mut dyn ServerHost, entity: u32, kind: &str, drops: &mut Vec<ItemDrop>) {
    let Some(e) = host.entity(entity) else { return };
    let Some(at) = e.position(host) else { return };
    if kind == "minecraft:wither_skeleton"
        && rand() < 0.5
        && let Some(stack) = item(host, "iceandfire:witherbone", 1)
    {
        drops.push(ItemDrop::new(stack, at, toss(), 0));
    }
    if e.uuid(host) == Some(ALEX)
        && let Some(stack) = item(host, "iceandfire:weezer_blue_album", 1)
    {
        drops.push(ItemDrop::new(stack, [at[0], at[1] + 1.0, at[2]], toss(), 10));
    }
}

/// How far round a player chests and hoards rouse wild dragons (`dragonGoldSearchLength`).
const ROUSE: f64 = 30.0;
const HOARDS: [&str; 3] = ["iceandfire:gold_pile", "iceandfire:silver_pile", "iceandfire:copper_pile"];

/// `AbstractChestBlock`: chests, trapped and ender chests, the copper chests and the ghost chest.
fn is_chest(name: &str) -> bool {
    matches!(name, "minecraft:chest" | "minecraft:trapped_chest" | "minecraft:ender_chest" | "iceandfire:ghost_chest")
        || (name.starts_with("minecraft:") && name.ends_with("copper_chest"))
}

/// The wild dragons round `player` (their box grown by [`ROUSE`]) wake and go for them, unless
/// the player is in creative.
fn rouse(host: &mut dyn ServerHost, player: PlayerRef) {
    if player.is_creative(host).unwrap_or(false) {
        return;
    }
    let pe = player.entity();
    let (Some(level), Some(at), Some([w, h])) = (pe.level(host), pe.position(host), pe.dimensions(host)) else { return };
    let r = w / 2.0 + ROUSE;
    let lo = [at[0] - r, at[1] - ROUSE, at[2] - r];
    let hi = [at[0] + r, at[1] + h + ROUSE, at[2] + r];
    for e in level.entities_in(host, lo, hi).unwrap_or_default() {
        let is_dragon = e.kind(host).is_some_and(|k| DragonKind::of_type(&k.id(host)).is_some());
        if !is_dragon {
            continue;
        }
        let Some(living) = host.living(e) else { continue };
        if living.owner(host).is_none() && living.health(host).is_some_and(|h| h > 0.0) {
            crate::dragon::server::provoke(host, e, pe);
        }
    }
}

/// `onPlayerRightClick`: a player opens (or tries) a chest.
pub fn block_clicked(host: &mut dyn ServerHost, player: u128, pos: [i32; 3]) {
    let Some(p) = host.player(player) else { return };
    let Some(level) = p.entity().level(host) else { return };
    let Some(state) = level.block_state(host, pos) else { return };
    let name = host.block_state_string(state).unwrap_or_default();
    if is_chest(name.split('[').next().unwrap_or("")) {
        rouse(host, p);
    }
}

/// `onBreakBlock`: a player breaks a chest or a hoard.
pub fn block_broken(host: &mut dyn ServerHost, state: mod_api::BlockState) {
    let name = host.block_state_string(state).unwrap_or_default();
    let name = name.split('[').next().unwrap_or("");
    if (is_chest(name) || HOARDS.contains(&name))
        && let Some(p) = host.players().acting_player()
    {
        rouse(host, p);
    }
}

/// `onPlayerLeaveEvent`: whatever rode the player gets off.
pub fn logged_out(host: &mut dyn ServerHost, player: u128) {
    let Some(p) = host.player(player) else { return };
    for e in p.entity().passengers(host).unwrap_or_default() {
        let _ = e.stop_riding(host);
    }
}

/// An entity got on or off a vehicle. A player getting on or off their own dragon has their
/// camera told; one getting off a dragon, or an untamed amphithere, takes no damage from their
/// next fall (`MiscData.hasDismounted`, which Ice and Fire sets when its rider sneaks off).
pub fn mount(host: &mut dyn ServerHost, entity: u32, kind: &str, vehicle: u32, vehicle_kind: &str, mounting: bool) {
    if kind != "minecraft:player" {
        return;
    }
    let dragon = DragonKind::of_type(vehicle_kind).is_some();
    let (Some(e), Some(v)) = (host.entity(entity), host.entity(vehicle)) else { return };
    let owner = host.living(v).and_then(|l| l.owner(host));
    if dragon
        && let Some(uuid) = e.uuid(host)
        && owner == Some(uuid)
        && let Some(player) = host.player(uuid)
    {
        camera::send(host, player, mounting.then_some(vehicle));
    }
    // The game hears the sneak that gets a rider off before the rider's own keys reach the mod,
    // so any getting off a living mount by a living player counts as Ice and Fire's.
    let alive = |host: &mut dyn ServerHost, x: EntityRef| host.living(x).and_then(|l| l.health(host)).is_some_and(|h| h > 0.0);
    if mounting || !alive(host, e) || !alive(host, v) {
        return;
    }
    if dragon || (vehicle_kind == amphithere::TYPE && owner.is_none()) {
        DISMOUNTED.lock().unwrap_or_else(|p| p.into_inner()).insert(entity);
    }
}

/// `onEntityFall`: the first landing after such a dismount hurts nothing. The client's
/// prediction of the landing hears it too (first, in single player) and leaves the mark for
/// the server's, which takes it away.
pub fn fall(entity: u32, kind: &str, server: bool, multiplier: &mut f32) {
    if kind != "minecraft:player" {
        return;
    }
    let mut dismounted = DISMOUNTED.lock().unwrap_or_else(|p| p.into_inner());
    let flagged = if server { dismounted.remove(&entity) } else { dismounted.contains(&entity) };
    if flagged {
        *multiplier = 0.0;
    }
}

/// `onEntityUseItem`: a rider looking straight down (pitch over 87) who uses what they hold uses
/// it on their dragon, as clicking it would.
pub fn rider_used_item(host: &mut dyn ServerHost, player: u128, stack: &ItemStack, hand: Hand) {
    let Some(p) = host.player(player) else { return };
    let pe = p.entity();
    if !pe.rotation(host).is_some_and(|[_, pitch]| pitch > 87.0) {
        return;
    }
    let Some(v) = pe.vehicle(host) else { return };
    if v.kind(host).is_some_and(|k| DragonKind::of_type(&k.id(host)).is_some()) {
        crate::dragon::server::interact(host, v.id(), Some(stack), hand);
    }
}

/// Whether `target` rides `first`, or rides something that does.
fn rides(host: &mut dyn ServerHost, first: EntityRef, target: u32) -> bool {
    for p in first.passengers(host).unwrap_or_default() {
        if p.id() == target || rides(host, p, target) {
            return true;
        }
    }
    false
}

/// `onArrowCollide`: an arrow (the ghost sword's blade is one) whose shooter carries the tame
/// creature it hits, and is its owner (or allied with it), misses it.
pub fn arrow_spares(host: &mut dyn ServerHost, kind: &str, owner: u32, hit: Option<u32>) -> bool {
    let arrow = kind == "minecraft:trident" || kind.ends_with("arrow") || kind == crate::creature::ghost_sword::TYPE;
    let (true, Some(hit)) = (arrow && owner > 0, hit) else { return false };
    let Some(shooter) = host.entity(owner) else { return false };
    if host.living(shooter).is_none() || !rides(host, shooter, hit) {
        return false;
    }
    let Some(tamer) = host.entity(hit).and_then(|e| host.living(e)).and_then(|l| l.owner(host)) else { return false };
    shooter.uuid(host) == Some(tamer) || host.living(shooter).and_then(|l| l.owner(host)) == Some(tamer)
}

/// When the server stops.
pub fn forget_all() {
    WORN.lock().unwrap_or_else(|p| p.into_inner()).clear();
    DISMOUNTED.lock().unwrap_or_else(|p| p.into_inner()).clear();
}
