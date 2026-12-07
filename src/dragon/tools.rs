//! The dragon's tools:
//! - the dragon flute (`ItemDragonFlute`): its player's flying dragons and hippogryphs within 64
//!   blocks (256 up and down) land, and tame amphitheres in the air fall (`IDragonFlute`); a
//!   60-tick cooldown;
//! - the dragon horn (`ItemDragonHorn`): its owner's dragon goes in (its whole save), and comes
//!   out on the top of a block, the same dragon with the same UUID;
//! - the summoning crystals (`ItemSummoningCrystal`): one of a dragon's kind binds its owner's
//!   dragon, and used on a block brings it there, if it is loaded in the player's dimension (Ice
//!   and Fire's chunk loading for it never runs).
use super::{DragonKind, DRAGON};
use crate::creature::{amphithere, hippogryph};
use mod_api::{
    Compound, EntityRef, EntityUuid, Hand, Holder, HostSide, InteractionResult, ItemPart, ItemStack, PlayerRef,
    Registrar, ServerHost, SoundSource, Tag, Text, UseItemEvent, UseOnEvent,
};
use std::sync::Arc;

pub const FLUTE: &str = "iceandfire:dragon_flute";
pub const HORN: &str = "iceandfire:dragon_horn";

/// The kind of dragon a summoning crystal is for.
pub fn crystal_kind(item: &str) -> Option<DragonKind> {
    match item {
        "iceandfire:summoning_crystal_fire" => Some(DragonKind::Fire),
        "iceandfire:summoning_crystal_ice" => Some(DragonKind::Ice),
        "iceandfire:summoning_crystal_lightning" => Some(DragonKind::Lightning),
        _ => None,
    }
}

/// The stack's `minecraft:custom_data` (Ice and Fire's item tag).
pub(crate) fn custom_data(host: &dyn mod_api::Host, stack: &ItemStack) -> Option<Compound> {
    let nbt = stack.to_nbt(host)?;
    let Some(Tag::Compound(components)) = nbt.get(&"components".into()) else { return None };
    match components.get(&"minecraft:custom_data".into()) {
        Some(Tag::Compound(c)) => Some(c.clone()),
        _ => None,
    }
}

/// `stack` with `custom` as its custom data; an emptied tag stays, empty, as Ice and Fire leaves
/// it (`setTag(new CompoundTag())`).
fn with_custom_data(stack: &ItemStack, custom: Compound) -> ItemStack {
    let mut out = stack.clone();
    let mut patch = Compound::new();
    patch.insert("minecraft:custom_data".into(), Tag::Compound(custom));
    let _ = out.apply_components(&patch);
    out
}

fn string(c: &Compound, key: &str) -> String {
    match c.get(&key.into()) {
        Some(Tag::String(s)) => s.to_string().unwrap_or_default(),
        _ => String::new(),
    }
}

/// A UUID saved as four ints (`putUUID`).
fn uuid_of(tag: Option<&Tag>) -> Option<u128> {
    let Some(Tag::IntArray(v)) = tag else { return None };
    if v.len() != 4 {
        return None;
    }
    Some(v.iter().fold(0u128, |acc, i| acc << 32 | (*i as u32) as u128))
}

/// The name an entity carries in its save (`CustomName`), as plain text.
pub(crate) fn saved_name(nbt: &Compound) -> Option<String> {
    match nbt.get(&"CustomName".into())? {
        Tag::String(s) => s.to_string().ok().filter(|s| !s.is_empty()),
        Tag::Compound(c) => Some(string(c, "text")).filter(|s| !s.is_empty()),
        _ => None,
    }
}

fn put_in_hand(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand, stack: ItemStack) {
    if let Some(l) = host.living(player.entity()) {
        let _ = l.set_hand_item(host, hand, Some(stack));
    }
}

fn swing(host: &mut dyn ServerHost, player: PlayerRef, hand: Hand) {
    if let Some(l) = host.living(player.entity()) {
        let _ = l.swing(host, hand, true);
    }
}

fn sound_at(host: &mut dyn ServerHost, entity: EntityRef, sound: &str, source: SoundSource, volume: f32, pitch: f32) {
    if let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) {
        let _ = level.play_sound(host, sound, at, source, volume, pitch);
    }
}

// ---- the flute ----

fn flute(host: &mut dyn ServerHost, player: PlayerRef) {
    let pe = player.entity();
    let (Some(level), Some(at)) = (pe.level(&*host), pe.position(&*host)) else { return };
    let _ = player.set_item_cooldown(host, FLUTE, 60);
    // `IafConfig.dragonFluteDistance` (4) chunks around, 256 up and down.
    let r = 16.0 * 4.0;
    let lo = [at[0] - r, at[1] - 256.0, at[2] - r];
    let hi = [at[0] + 1.0 + r, at[1] + 1.0 + 256.0, at[2] + 1.0 + r];
    let mut heard: Vec<(f64, EntityRef)> = level
        .entities_in(&*host, lo, hi)
        .unwrap_or_default()
        .into_iter()
        .filter(|e| e.id() != pe.id())
        .filter_map(|e| e.position(&*host).map(|p| ((p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2), e)))
        .collect();
    heard.sort_by(|a, b| a.0.total_cmp(&b.0));
    let uuid = player.uuid();
    for (_, e) in heard {
        let kind = e.kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
        if DragonKind::of_type(&kind).is_some() {
            super::server::hear_flute(host, e, uuid);
        } else if kind == hippogryph::TYPE {
            hippogryph::hear_flute(host, e, uuid);
        } else if kind == amphithere::TYPE {
            amphithere::hear_flute(host, e);
        }
    }
    let block = [at[0].floor() + 0.5, at[1].floor() + 0.5, at[2].floor() + 0.5];
    let _ = level.play_sound(host, "iceandfire:dragonflute", block, SoundSource::Neutral, 1.0, 1.75);
}

struct FlutePart;

#[mod_api::horizon_part]
impl ItemPart for FlutePart {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        if let HostSide::Server(host) = host
            && let Some(player) = host.player(event.player)
        {
            flute(host, player);
        }
        Some(InteractionResult::Success)
    }
}

// ---- the horn ----

/// Its owner takes `dragon` into the empty horn `stack` in the main hand.
pub fn capture(host: &mut dyn ServerHost, player: PlayerRef, dragon: EntityRef, stack: &ItemStack, hand: Hand) {
    if hand != Hand::Main {
        return;
    }
    let mut custom = custom_data(&*host, stack).unwrap_or_default();
    if matches!(custom.get(&"EntityTag".into()), Some(Tag::Compound(c)) if !c.is_empty()) {
        return;
    }
    let Some(kind) = dragon.kind(&*host).map(|k| k.id(&*host)) else { return };
    let Some(nbt) = dragon.nbt(host) else { return };
    custom.insert("EntityTag".into(), Tag::Compound(nbt));
    custom.insert("DragonHornEntityID".into(), Tag::String(kind.as_str().into()));
    // Its Ice and Fire data beside its save, for the dragon that comes out.
    if let Ok(data) = DRAGON.get(host, Holder::Entity(dragon.id()))
        && let Ok(encoded) = super::encode(&data)
    {
        custom.insert("IafDragon".into(), Tag::Compound(encoded));
    }
    put_in_hand(host, player, hand, with_custom_data(stack, custom));
    swing(host, player, hand);
    sound_at(host, player.entity(), "minecraft:entity.zombie_villager.converted", SoundSource::Neutral, 3.0, 0.75);
    let _ = dragon.discard(host);
}

/// The dragon in the horn comes out on the top of the block at `pos`, facing away from the player.
fn release(host: &mut dyn ServerHost, player: u128, stack: &ItemStack, hand: Hand, pos: [i32; 3]) {
    let Some(player) = host.player(player) else { return };
    let Some(mut custom) = custom_data(&*host, stack) else { return };
    let kind = string(&custom, "DragonHornEntityID");
    if kind.is_empty() {
        return;
    }
    let Some(Tag::Compound(saved)) = custom.get(&"EntityTag".into()).cloned() else { return };
    let pe = player.entity();
    let Some(level) = pe.level(&*host) else { return };
    // `180 + getHorizontalDirection().toYRot()`: the player's facing, to the quarter.
    let yaw = pe.rotation(&*host).map_or(0.0, |r| r[0]);
    let facing = (((yaw / 90.0 + 0.5).floor() as i32) & 3) as f32 * 90.0;
    let mut nbt = saved;
    nbt.remove(&"Pos".into());
    nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float((180.0 + facing).to_bits()), Tag::Float(0f32.to_bits())]));
    let at = [pos[0] as f64 + 0.5, pos[1] as f64 + 1.0, pos[2] as f64 + 0.5];
    let dimension = level.dimension_id().to_string();
    let Some(id) = host.summon(&dimension, &kind, at, nbt) else { return };
    if let Some(Tag::Compound(d)) = custom.get(&"IafDragon".into())
        && let Ok(data) = super::decode(d)
    {
        let _ = DRAGON.set(host, Holder::Entity(id), data);
    }
    for key in ["DragonHornEntityID", "EntityTag", "EntityUUID", "IafDragon"] {
        custom.remove(&key.into());
    }
    put_in_hand(host, player, hand, with_custom_data(stack, custom));
}

struct HornPart;

#[mod_api::horizon_part]
impl ItemPart for HornPart {
    fn use_on(&self, host: HostSide, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        if event.face != [0, 1, 0] {
            return Some(InteractionResult::Fail);
        }
        if let HostSide::Server(host) = host {
            release(host, event.player, event.stack, event.hand, event.pos);
        }
        Some(InteractionResult::Success)
    }
}

// ---- the summoning crystals ----

/// Whether a crystal holds a dragon (`hasDragon`: any key of its tag with "Dragon" in it).
pub fn bound(host: &dyn ServerHost, stack: &ItemStack) -> bool {
    custom_data(host, stack).is_some_and(|c| c.keys().any(|k| k.to_string().is_ok_and(|k| k.contains("Dragon"))))
}

/// Its owner binds `dragon` to the unbound crystal `stack` (`EntityDragonBase.mobInteract`).
pub fn bind(host: &mut dyn ServerHost, player: PlayerRef, dragon: EntityRef, stack: &ItemStack, hand: Hand) {
    let Some(uuid) = dragon.uuid(host) else { return };
    let mut tag = Compound::new();
    tag.insert("DragonUUID".into(), Tag::IntArray(super::egg::uuid_ints(uuid).to_vec()));
    if let Some(name) = dragon.nbt(host).as_ref().and_then(saved_name) {
        tag.insert("CustomName".into(), Tag::String(name.as_str().into()));
    }
    let mut custom = custom_data(&*host, stack).unwrap_or_default();
    custom.insert("Dragon".into(), Tag::Compound(tag));
    put_in_hand(host, player, hand, with_custom_data(stack, custom));
    sound_at(host, dragon, "minecraft:item.bottle.fill_dragonbreath", SoundSource::Neutral, 1.0, 1.0);
    swing(host, player, hand);
}

/// The crystal used on the block at `pos`: its dragons come to the block beside the face clicked.
fn summon(host: &mut dyn ServerHost, player: u128, stack: &ItemStack, hand: Hand, pos: [i32; 3], face: [i32; 3]) {
    let Some(player) = host.player(player) else { return };
    let Some(custom) = custom_data(&*host, stack) else { return };
    let pe = player.entity();
    let Some(level) = pe.level(&*host) else { return };
    let dimension = level.dimension_id().to_string();
    let yaw = pe.rotation(&*host).map_or(0.0, |r| r[0]);
    let at = [
        (pos[0] + face[0]) as f64 + 0.5,
        (pos[1] + face[1]) as f64 + 0.5,
        (pos[2] + face[2]) as f64 + 0.5,
    ];
    let mut moved = false;
    for (key, value) in custom.iter() {
        if !key.to_string().is_ok_and(|k| k.contains("Dragon")) {
            continue;
        }
        let Tag::Compound(tag) = value else { continue };
        let Some(uuid) = uuid_of(tag.get(&"DragonUUID".into())) else { continue };
        let Some(dragon) = host.entity_by_uuid(EntityUuid(uuid)) else { continue };
        if dragon.level(&*host).map(|l| l.dimension_id().to_string()) != Some(dimension.clone()) {
            continue;
        }
        let _ = dragon.teleport_to(host, at, Some([yaw, 0.0]));
        moved = true;
    }
    if moved {
        sound_at(host, pe, "minecraft:entity.enderman.teleport", SoundSource::Players, 1.0, 1.0);
        sound_at(host, pe, "minecraft:block.glass.break", SoundSource::Players, 1.0, 1.0);
        swing(host, player, hand);
        let _ = player.action_bar(host, Text::translate("message.iceandfire.dragonTeleport", Vec::new()));
        put_in_hand(host, player, hand, with_custom_data(stack, Compound::new()));
    }
}

struct CrystalPart;

#[mod_api::horizon_part]
impl ItemPart for CrystalPart {
    fn use_on(&self, host: HostSide, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        if let HostSide::Server(host) = host {
            summon(host, event.player, event.stack, event.hand, event.pos, event.face);
        }
        Some(InteractionResult::Pass)
    }
}

pub fn register(r: &mut dyn Registrar) {
    let key = r.item_key(FLUTE);
    r.attach_item_part(key, "dragon_flute", Arc::new(FlutePart));
    let key = r.item_key(HORN);
    r.attach_item_part(key, "dragon_horn", Arc::new(HornPart));
    for id in ["iceandfire:summoning_crystal_fire", "iceandfire:summoning_crystal_ice", "iceandfire:summoning_crystal_lightning"] {
        let key = r.item_key(id);
        r.attach_item_part(key, "summoning_crystal", Arc::new(CrystalPart));
    }
}
