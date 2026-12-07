//! Stone statues (`EntityStoneStatue`, `RenderStoneStatue`, `ItemStoneStatue`, `ItemGorgonHead`,
//! and the pickaxe of `ServerEvents.onPlayerAttack`): what a gorgon's gaze, or its severed
//! head, leaves of a living thing, its likeness in stone. Nothing harms one; a pickaxe cracks
//! it, and the tenth crack breaks it into cobblestone or, under silk touch, into a statue item
//! that stands it up again on a block.
//!
//! A statue copies the parrot, the one living template no mob hunts, without AI, silent and
//! kept for good. What it was is a [`StatueData`] attachment, synced for its renderer (kind,
//! size, scale, cracks), and the entity's own save in a second one the server keeps
//! (`StatueEntityTag`). A troll the sun turned stays a troll ([`super::troll`]); its statue
//! breaks the same way.
use super::{set_statue, stack, CREATURE};
use crate::models;
use crate::tabula;
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentHolder, AttachmentQueries, AttachmentType, BlockEntityDrawContext, ClientHost,
    Compound, EntityRef, EntityRenderState, EntityRenderer, EquipmentSlot, Hand, Holder, InteractionResult, ItemPart,
    ItemStack, ModelPart, Registrar, ReleaseUsingEvent, ServerHost, SoundSource, Tag, UseAnimation,
    UseAnimationEvent, UseDurationEvent, UseOnEvent,
};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

pub const TYPE: &str = "iceandfire:stone_statue";
pub const ITEM: &str = "iceandfire:stone_statue";
pub const GORGON_HEAD: &str = "iceandfire:gorgon_head";

/// What a statue was: its kind, its size and scale, its cracks; and, the port's own, how a
/// creature of the port's looked (a troll's kind).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StatueData {
    /// `StatueEntityType`: the kind it was (`minecraft:pig` until set).
    pub kind: String,
    /// `StatueWidth`, `StatueHeight`: its box.
    pub width: f32,
    pub height: f32,
    /// `StatueScale`: how large its model draws (`getScale`; a dragon's model scale).
    pub scale: f32,
    /// `CrackAmount`: pickaxe hits taken.
    pub crack: u8,
    /// A creature's kind within its species (a troll's), for its stone skin.
    pub variant: u8,
}

fn float(c: &Compound, k: &str) -> f32 {
    match c.get(&k.into()) {
        Some(Tag::Float(bits)) => f32::from_bits(*bits),
        Some(Tag::Double(bits)) => f64::from_bits(*bits) as f32,
        Some(Tag::Int(v)) => *v as f32,
        _ => 0.0,
    }
}

fn int(c: &Compound, k: &str) -> i32 {
    match c.get(&k.into()) {
        Some(Tag::Byte(v)) => *v as i32,
        Some(Tag::Short(v)) => *v as i32,
        Some(Tag::Int(v)) => *v,
        Some(Tag::Long(v)) => *v as i32,
        _ => 0,
    }
}

fn string(c: &Compound, k: &str) -> String {
    match c.get(&k.into()) {
        Some(Tag::String(s)) => s.to_string().unwrap_or_default(),
        _ => String::new(),
    }
}

/// The statue's fields as `addAdditionalSaveData` writes them (also into a statue item's tag).
fn write_fields(d: &StatueData, c: &mut Compound) {
    c.insert("StatueEntityType".into(), Tag::String(d.kind.as_str().into()));
    c.insert("StatueWidth".into(), Tag::Float(d.width.to_bits()));
    c.insert("StatueHeight".into(), Tag::Float(d.height.to_bits()));
    c.insert("StatueScale".into(), Tag::Float(d.scale.to_bits()));
    c.insert("CrackAmount".into(), Tag::Int(d.crack as i32));
    c.insert("IafStatueVariant".into(), Tag::Byte(d.variant as i8));
}

/// `readAdditionalSaveData`.
fn read_fields(c: &Compound) -> StatueData {
    let kind = string(c, "StatueEntityType");
    StatueData {
        kind: if kind.is_empty() { "minecraft:pig".to_string() } else { kind },
        width: float(c, "StatueWidth"),
        height: float(c, "StatueHeight"),
        scale: float(c, "StatueScale"),
        crack: int(c, "CrackAmount").clamp(0, 255) as u8,
        variant: int(c, "IafStatueVariant").clamp(0, 255) as u8,
    }
}

fn encode(d: &StatueData) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    write_fields(d, &mut c);
    Ok(c)
}

fn decode(c: &Compound) -> Result<StatueData, AttachmentError> {
    Ok(read_fields(c))
}

pub static STATUE: AttachmentType<StatueData> = AttachmentType {
    namespace: "iceandfire",
    name: "statue",
    default: StatueData::default,
    codec: Some(AttachmentCodec { encode, decode }),
    copy_on_death: false,
    sync: true,
};

/// `StatueEntityTag`: the save of what it was (none for a player), which only the server keeps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trapped(pub Compound);

fn encode_trapped(t: &Trapped) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    c.insert("StatueEntityTag".into(), Tag::Compound(t.0.clone()));
    Ok(c)
}

fn decode_trapped(c: &Compound) -> Result<Trapped, AttachmentError> {
    match c.get(&"StatueEntityTag".into()) {
        Some(Tag::Compound(t)) => Ok(Trapped(t.clone())),
        _ => Ok(Trapped::default()),
    }
}

pub static TRAPPED: AttachmentType<Trapped> = AttachmentType {
    namespace: "iceandfire",
    name: "statue_entity",
    default: Trapped::default,
    codec: Some(AttachmentCodec { encode: encode_trapped, decode: decode_trapped }),
    copy_on_death: false,
    sync: false,
};

/// Where each statue stands, by entity id: nothing pushes one (`push` does nothing), so a nudge
/// is undone.
static ANCHORS: LazyLock<Mutex<HashMap<u32, [f64; 3]>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Each statue's box (`StatueWidth`, `StatueHeight`), for the size hook, which can't read
/// attachments.
static SIZES: LazyLock<Mutex<HashMap<u32, [f32; 2]>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// A statue's size: what it was, its eyes at 0.85 of its height; half a block square until
/// it knows.
pub fn size(id: u32) -> [f32; 3] {
    let [w, h] = SIZES.lock().unwrap_or_else(|p| p.into_inner()).get(&id).copied().unwrap_or([0.5, 0.5]);
    [w, h, h * 0.85]
}

/// The box the client aims at is the parrot's (0.5 x 0.9) times the mob's scale: as large as
/// what it was, for a pickaxe to find it.
fn pick_scale(d: &StatueData) -> f64 {
    let w = if d.width > 0.0 { d.width } else { 0.5 };
    let h = if d.height > 0.0 { d.height } else { 0.5 };
    ((w / 0.5).max(h / 0.9) as f64).clamp(0.0625, 16.0)
}

/// A statue joined its level: it is stone, still, silent and kept, and stays where it stands.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    set_statue(id, true);
    let data = STATUE.get(host, Holder::Entity(id)).unwrap_or_default();
    if data.width > 0.0 && data.height > 0.0 {
        SIZES.lock().unwrap_or_else(|p| p.into_inner()).insert(id, [data.width.min(32.0), data.height.min(32.0)]);
    }
    if let Some(mob) = host.mob(entity) {
        let _ = mob.set_no_ai(host, true);
        let _ = mob.set_persistence_required(host);
    }
    if let Some(living) = host.living(entity) {
        let _ = living.set_attribute_base(host, "minecraft:scale", pick_scale(&data));
    }
    let mut nbt = Compound::new();
    nbt.insert("Silent".into(), Tag::Byte(1));
    nbt.insert("Invulnerable".into(), Tag::Byte(1));
    let _ = entity.merge_nbt(host, nbt);
    if let Some(at) = entity.position(&*host) {
        ANCHORS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, at);
    }
}

/// `EntityStoneStatue.tick`: it keeps its place; it may fall, as a body does.
pub fn tick(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let Some(at) = entity.position(&*host) else { return };
    let anchor = ANCHORS.lock().unwrap_or_else(|p| p.into_inner()).get(&id).copied();
    let Some(anchor) = anchor else {
        ANCHORS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, at);
        return;
    };
    if (at[0] - anchor[0]).abs() > 1.0e-3 || (at[2] - anchor[2]).abs() > 1.0e-3 {
        let _ = entity.teleport_to(host, [anchor[0], at[1], anchor[2]], None);
        let v = entity.velocity(&*host).unwrap_or([0.0; 3]);
        let _ = entity.set_velocity(host, [0.0, v[1], 0.0]);
    }
}

/// A statue is gone.
fn removed(id: u32) {
    ANCHORS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    SIZES.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    set_statue(id, false);
}

/// When the server stops.
pub fn forget_all() {
    ANCHORS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    SIZES.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn kind_of(host: &dyn mod_api::Host, e: EntityRef) -> String {
    e.kind(host).map(|k| k.id(host)).unwrap_or_default()
}

/// What `victim` would make as a statue (`buildStatueEntity`): its kind, box and scale, and its
/// save unless a player.
fn likeness(host: &mut dyn ServerHost, victim: EntityRef) -> (StatueData, Compound) {
    let kind = kind_of(&*host, victim);
    let [width, height] = victim.dimensions(&*host).map(|d| [d[0] as f32, d[1] as f32]).unwrap_or([0.6, 1.8]);
    let mut scale = 1.0f32;
    let mut variant = 0u8;
    if let Some(living) = host.living(victim) {
        let attr = living.attribute_value(&*host, "minecraft:scale").unwrap_or(1.0) as f32;
        let baby = living.baby(&*host).unwrap_or(false);
        scale = attr * if baby { 0.5 } else { 1.0 };
    }
    if crate::dragon::DragonKind::of_type(&kind).is_some() {
        if let Ok(d) = crate::dragon::DRAGON.get(host, Holder::Entity(victim.id())) {
            scale = d.render_size() / 3.0;
        }
    } else if kind.starts_with("iceandfire:") {
        if let Ok(c) = CREATURE.get(host, Holder::Entity(victim.id())) {
            variant = c.variant;
        }
        // The port's creatures draw at their model's size (the statue renderer's
        // `getScale` is 1 but for babies).
        scale = if scale < 0.75 { 0.5 } else { 1.0 };
    }
    let nbt = if kind == "minecraft:player" { Compound::new() } else { victim.nbt(host).unwrap_or_default() };
    (StatueData { kind, width, height, scale, crack: 0, variant }, nbt)
}

/// Stands a statue of what `data` says at `at`, turned to `yaw`.
fn stand(host: &mut dyn ServerHost, dimension: &str, at: [f64; 3], yaw: f32, data: StatueData, trapped: Compound) -> Option<u32> {
    let mut nbt = Compound::new();
    nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(yaw.to_bits()), Tag::Float(0f32.to_bits())]));
    nbt.insert("NoAI".into(), Tag::Byte(1));
    nbt.insert("Silent".into(), Tag::Byte(1));
    nbt.insert("Invulnerable".into(), Tag::Byte(1));
    nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
    let id = host.summon(dimension, TYPE, at, nbt)?;
    let _ = STATUE.set(host, Holder::Entity(id), data);
    let _ = TRAPPED.set(host, Holder::Entity(id), Trapped(trapped));
    join(host, id);
    Some(id)
}

/// `EntityStoneStatue.buildStatueEntity` and its placing where `victim` stands, turned as it
/// was. The statue's id.
pub fn build(host: &mut dyn ServerHost, victim: EntityRef) -> Option<u32> {
    let (level, at) = (victim.level(&*host)?, victim.position(&*host)?);
    let yaw = victim.rotation(&*host).map(|r| r[0]).unwrap_or(0.0);
    let (data, nbt) = likeness(host, victim);
    let dimension = level.dimension_id().to_string();
    stand(host, &dimension, at, yaw, data, nbt)
}

/// A player hits a statue, the stone kind or a troll the sun turned
/// (`ServerEvents.onPlayerAttack`): it rings of stone; a pickaxe cracks it, and its tenth crack
/// breaks it, into a statue item under silk touch, else into two to five cobblestone.
pub fn hit(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let Some(player) = host.players().acting_player() else { return };
    let Some(pl) = host.living(player.entity()) else { return };
    let tool = pl.equipment(&*host, EquipmentSlot::MainHand);
    let tool_id = tool.as_ref().map(|s| s.item().id(&*host)).unwrap_or_default();
    let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let seed = (id as u64) << 32 ^ entity.tick_count(&*host).unwrap_or(0) as u64;
    let r = |n: u64| mix(seed ^ n.wrapping_mul(0x9E37_79B9)) as f64 / u64::MAX as f64;
    let pitch = 0.5 + (r(1) - r(2)) as f32 * 0.2 + 0.5;
    let _ = level.play_sound(host, "minecraft:block.stone.break", at, SoundSource::Neutral, 2.0, pitch);
    if !tool_id.contains("pickaxe") {
        return;
    }
    let troll = kind_of(&*host, entity) == super::troll::TYPE;
    let crack = if troll {
        let Ok(mut c) = CREATURE.get(host, Holder::Entity(id)) else { return };
        c.crack = c.crack.saturating_add(1);
        let n = c.crack;
        let _ = CREATURE.set(host, Holder::Entity(id), c);
        n
    } else {
        let Ok(mut d) = STATUE.get(host, Holder::Entity(id)) else { return };
        d.crack = d.crack.saturating_add(1);
        let n = d.crack;
        let _ = STATUE.set(host, Holder::Entity(id), d);
        n
    };
    if crack <= 9 {
        return;
    }
    let silk = tool.as_ref().is_some_and(|s| enchantment_level(&*host, s, "minecraft:silk_touch") > 0);
    let pitch = (r(3) - r(4)) as f32 * 0.2 + 0.5;
    let _ = level.play_sound(host, "minecraft:block.stone.break", at, SoundSource::Neutral, 2.0, pitch);
    if silk {
        let (mut data, trapped) = if troll {
            let (mut d, nbt) = likeness(host, entity);
            d.scale = 1.0;
            (d, nbt)
        } else {
            (
                STATUE.get(host, Holder::Entity(id)).unwrap_or_default(),
                TRAPPED.get(host, Holder::Entity(id)).map(|t| t.0).unwrap_or_default(),
            )
        };
        data.crack = 0;
        if let Some(item) = statue_item(&*host, &data, trapped) {
            let _ = level.spawn_item(host, at[0], at[1] + 1.0, at[2], item, 10);
        }
    } else if let Some(cobble) = stack(&*host, "minecraft:cobblestone", 1) {
        // `spawnAtLocation(Blocks.COBBLESTONE.asItem(), 2 + nextInt(4))`: that number is how
        // high above it the one cobblestone appears, not how many.
        let up = 2.0 + ((r(5) * 4.0) as u32).min(3) as f64;
        let _ = level.spawn_item(host, at[0], at[1] + up, at[2], cobble, 10);
    }
    removed(id);
    let _ = entity.discard(host);
}

/// The level of enchantment `id` on `stack` (its `minecraft:enchantments`).
pub(crate) fn enchantment_level(host: &dyn ServerHost, stack: &ItemStack, id: &str) -> i32 {
    let Some(nbt) = stack.to_nbt(host) else { return 0 };
    let Some(Tag::Compound(components)) = nbt.get(&"components".into()) else { return 0 };
    let Some(Tag::Compound(ench)) = components.get(&"minecraft:enchantments".into()) else { return 0 };
    let levels = match ench.get(&"levels".into()) {
        Some(Tag::Compound(l)) => l,
        _ => ench,
    };
    int(levels, id)
}

/// The statue item of what `data` says (`ItemStoneStatue`'s tag: who it was, and the statue's
/// fields and save).
fn statue_item(host: &dyn ServerHost, data: &StatueData, trapped: Compound) -> Option<ItemStack> {
    let item = stack(host, ITEM, 1)?;
    let mut tag = Compound::new();
    tag.insert("IAFStoneStatuePlayerEntity".into(), Tag::Byte((data.kind == "minecraft:player") as i8));
    tag.insert("IAFStoneStatueEntityID".into(), Tag::String(data.kind.as_str().into()));
    write_fields(data, &mut tag);
    tag.insert("StatueEntityTag".into(), Tag::Compound(trapped));
    let mut patch = Compound::new();
    patch.insert("minecraft:custom_data".into(), Tag::Compound(tag));
    let mut out = item;
    out.apply_components(&patch).ok()?;
    Some(out)
}

// ---- the statue item and the gorgon's head ----------------------------------------------------

/// `ItemStoneStatue.useOn`: on a block's top, the statue it holds stands up there facing the
/// player, uncracked; one is used outside creative.
struct StatueItemPart;

#[mod_api::horizon_part]
impl ItemPart for StatueItemPart {
    fn use_on(&self, host: mod_api::HostSide, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        if event.face != [0, 1, 0] {
            return Some(InteractionResult::Fail);
        }
        let mod_api::HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
        let Some(tag) = crate::dragon::tools::custom_data(&*host, event.stack) else { return Some(InteractionResult::Success) };
        let Some(player) = host.player(event.player) else { return Some(InteractionResult::Success) };
        let pe = player.entity();
        let (Some(level), Some(pp)) = (pe.level(&*host), pe.position(&*host)) else { return Some(InteractionResult::Success) };
        let [x, y, z] = event.pos;
        let (dx, dz) = (pp[0] - (x as f64 + 0.5), pp[2] - (z as f64 + 0.5));
        let yaw = (dz.atan2(dx).to_degrees() - 90.0) as f32;
        let mut data = read_fields(&tag);
        let id = string(&tag, "IAFStoneStatueEntityID");
        if !id.is_empty() {
            data.kind = id;
        }
        data.crack = 0;
        let trapped = match tag.get(&"StatueEntityTag".into()) {
            Some(Tag::Compound(c)) => c.clone(),
            _ => Compound::new(),
        };
        let dimension = level.dimension_id().to_string();
        let _ = stand(host, &dimension, [x as f64 + 0.5, y as f64 + 1.0, z as f64 + 0.5], yaw, data, trapped);
        if !player.is_creative(&*host).unwrap_or(false)
            && let Some(l) = host.living(pe)
        {
            let _ = l.set_hand_item(host, event.hand, event.stack.clone().shrink(1));
        }
        Some(InteractionResult::Success)
    }
}

/// `ItemGorgonHead`: held up as a bow is drawn; let go, what the holder looks at within 32
/// blocks turns to stone (a player dies of it), unless blind or proof against it, and the head
/// is spent outside creative.
struct GorgonHeadPart;

#[mod_api::horizon_part]
impl ItemPart for GorgonHeadPart {
    fn use_duration(&self, _: &dyn mod_api::Host, event: &mut UseDurationEvent<'_>) {
        event.duration = 72_000;
    }

    fn use_animation(&self, _: &dyn ClientHost, event: &mut UseAnimationEvent<'_>) {
        *event.animation = UseAnimation::Bow;
    }

    fn release_using(&self, host: mod_api::HostSide, event: &mut ReleaseUsingEvent<'_>) {
        let mod_api::HostSide::Server(host) = host else { return };
        if event.entity.is_some() {
            return;
        }
        let Some(player) = host.players().acting_player() else { return };
        let pe = player.entity();
        // `isImmune`: stone-proof, of `iceandfire:immune_to_gorgon_stone` (the bosses, the
        // warden), or blind.
        let fits = |h: &dyn ServerHost, e: EntityRef| {
            crate::scepter::takeable(h, e) && !h.entity_type_in_tag(&kind_of(h, e), "iceandfire:immune_to_gorgon_stone")
        };
        let Some(target) = crate::scepter::pointed_by(&*host, pe, &fits) else { return };
        if kind_of(&*host, target) == "minecraft:player" {
            // `causeGorgonDamage(pointedEntity)`: the victim is its own source.
            let killed = target.hurt(host, "iceandfire:gorgon", i32::MAX as f32, Some(target), Some(target)) == Some(true);
            if killed {
                turned(host, target);
            }
        } else {
            turned(host, target);
            let _ = target.discard(host);
        }
        if !player.is_creative(&*host).unwrap_or(false) {
            let hand = if host.living(pe).and_then(|l| l.hand_item(&*host, Hand::Main)).is_some_and(|s| s.item().id(&*host) == GORGON_HEAD) {
                Hand::Main
            } else {
                Hand::Off
            };
            if let Some(l) = host.living(pe) {
                let held = l.hand_item(&*host, hand);
                let _ = l.set_hand_item(host, hand, held.and_then(|s| s.shrink(1)));
            }
        }
        event.used = true;
    }
}

/// The head's work on `target`: the sound of stone, and its statue.
fn turned(host: &mut dyn ServerHost, target: EntityRef) {
    if let (Some(level), Some(at)) = (target.level(&*host), target.position(&*host)) {
        let _ = level.play_sound(host, "iceandfire:turn_stone", at, SoundSource::Neutral, 1.0, 1.0);
    }
    let _ = build(host, target);
}

pub fn register(r: &mut dyn Registrar) {
    let key = r.item_key(ITEM);
    r.attach_item_part(key, "stone_statue", Arc::new(StatueItemPart));
    let key = r.item_key(GORGON_HEAD);
    r.attach_item_part(key, "gorgon_head", Arc::new(GorgonHeadPart));
}

/// Whether a click on statue `kind` with `stack` is the statue's to refuse: it is no parrot, to
/// be tamed, fed or leashed. A name tag still names it.
pub fn refuses(host: &dyn mod_api::Host, kind: &str, stack: Option<&ItemStack>) -> bool {
    kind == TYPE && !stack.is_some_and(|s| s.item().id(host) == "minecraft:name_tag")
}

// ---- the client's copy and drawing --------------------------------------------------------------

static SEEN: LazyLock<Mutex<HashMap<u32, StatueData>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Vanilla's models of the kinds statues show, baked once (`None`: the game has no such layer).
static BAKED: LazyLock<Mutex<HashMap<String, Option<ModelPart>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Each client tick: the statues' synced data, and the vanilla models they need.
pub fn client_tick(host: &mut dyn ClientHost) {
    let Ok(query) = host.query(&STATUE) else { return };
    let mut kinds = Vec::new();
    {
        let mut seen = SEEN.lock().unwrap_or_else(|p| p.into_inner());
        seen.clear();
        for row in query.iter().flatten() {
            if let AttachmentHolder::Entity(entity) = row.holder {
                if !row.value.kind.starts_with("iceandfire:") {
                    kinds.push(row.value.kind.clone());
                }
                seen.insert(entity.id(), row.value.clone());
            }
        }
    }
    let mut baked = BAKED.lock().unwrap_or_else(|p| p.into_inner());
    for kind in kinds {
        if baked.contains_key(&kind) {
            continue;
        }
        let layer = match kind.as_str() {
            "minecraft:player" => "minecraft:player#main".to_string(),
            k => format!("{k}#main"),
        };
        let mut model = host.bake_layer(&layer).or_else(|| host.bake_layer("minecraft:pig#main"));
        if let Some(m) = model.as_mut()
            && ZOMBIE_ARMS.contains(&kind.as_str())
        {
            zombie_arms(m);
        }
        baked.insert(kind, model);
    }
}

/// The kinds whose models raise their arms (`AbstractZombieModel`, `animateZombieArms`).
const ZOMBIE_ARMS: [&str; 5] = ["minecraft:zombie", "minecraft:husk", "minecraft:drowned", "minecraft:zombie_villager", "minecraft:giant"];

/// `RenderStoneStatue`'s `setupAnim(fake, 0, 0, -0.1, 0, 0)` for a zombie: its arms reach out
/// before it (`animateZombieArms`, not aggressive, then `bobArms` at age -0.1).
fn zombie_arms(root: &mut ModelPart) {
    let reach = -std::f32::consts::PI / 2.25;
    let bob = (-0.1f32 * 0.09).cos() * 0.05 + 0.05;
    let sway = (-0.1f32 * 0.067).sin() * 0.05;
    turn(root, "right_arm", [reach + sway, -0.1, bob]);
    turn(root, "left_arm", [reach - sway, 0.1, -bob]);
}

/// Turns the part named `name` under `root` to `rot`.
fn turn(root: &mut ModelPart, name: &str, rot: [f32; 3]) -> bool {
    for (n, child) in root.children_mut() {
        if n == name {
            child.x_rot = rot[0];
            child.y_rot = rot[1];
            child.z_rot = rot[2];
            return true;
        }
        if turn(child, name, rot) {
            return true;
        }
    }
    false
}

/// Which of the port's models a creature's statue draws, and its stone skin.
enum Own {
    Troll,
    Model(&'static [tabula::PartDef], &'static [tabula::Pose], [u32; 2]),
}

fn own_model(kind: &str) -> Option<Own> {
    use models::*;
    Some(match kind {
        "iceandfire:troll" => Own::Troll,
        "iceandfire:gorgon" => Own::Model(&gorgon::PARTS, &gorgon::POSE, gorgon::TEX),
        "iceandfire:cyclops" => Own::Model(&cyclops::PARTS, &cyclops::POSE, cyclops::TEX),
        "iceandfire:hippogryph" => Own::Model(&hippogryph::PARTS, &hippogryph::POSE, hippogryph::TEX),
        "iceandfire:cockatrice" => Own::Model(&cockatrice::PARTS, &cockatrice::POSE, cockatrice::TEX),
        "iceandfire:amphithere" => Own::Model(&amphithere::PARTS, &amphithere::POSE, amphithere::TEX),
        "iceandfire:dread_thrall" => Own::Model(&dread_thrall::PARTS, &dread_thrall::POSE, dread_thrall::TEX),
        "iceandfire:dread_ghoul" => Own::Model(&dread_ghoul::PARTS, &dread_ghoul::POSE, dread_ghoul::TEX),
        "iceandfire:dread_beast" => Own::Model(&dread_beast::PARTS, &dread_beast::POSE, dread_beast::TEX),
        "iceandfire:dread_scuttler" => Own::Model(&dread_scuttler::PARTS, &dread_scuttler::POSE, dread_scuttler::TEX),
        "iceandfire:dread_lich" => Own::Model(&dread_lich::PARTS, &dread_lich::POSE, dread_lich::TEX),
        "iceandfire:dread_knight" => Own::Model(&dread_knight::PARTS, &dread_knight::POSE, dread_knight::TEX),
        "iceandfire:fire_dragon" => Own::Model(&fire_dragon::PARTS, &fire_dragon::POSES[fire_dragon::GROUND], [fire_dragon::TEX_W, fire_dragon::TEX_H]),
        "iceandfire:ice_dragon" => Own::Model(&ice_dragon::PARTS, &ice_dragon::POSES[ice_dragon::GROUND], [ice_dragon::TEX_W, ice_dragon::TEX_H]),
        "iceandfire:lightning_dragon" => Own::Model(&lightning_dragon::PARTS, &lightning_dragon::POSES[lightning_dragon::GROUND], [lightning_dragon::TEX_W, lightning_dragon::TEX_H]),
        _ => return None,
    })
}

/// `RenderStoneStatue`: the model of what it was, at rest, in stone (a troll in its own stone
/// skin), turned as it stands and at its scale, its cracks drawn over it.
pub struct StatueRenderer {
    own: Mutex<HashMap<String, ModelPart>>,
}

impl StatueRenderer {
    pub fn new() -> Self {
        StatueRenderer { own: Mutex::new(HashMap::new()) }
    }
}

impl EntityRenderer for StatueRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(data) = SEEN.lock().ok().and_then(|s| s.get(&entity.id).cloned()) else { return Ok(()) };
        let yaw = entity.living.as_ref().map(|l| l.body_rot).unwrap_or(entity.yaw);
        let scale = if data.scale < 0.01 { 1.0 } else { data.scale };
        let mut own = self.own.lock().map_err(|_| "statue model lock poisoned".to_string())?;
        let baked = BAKED.lock().map_err(|_| "statue model lock poisoned".to_string())?;
        let (model, skin): (&ModelPart, String) = match own_model(&data.kind) {
            Some(which) => {
                let skin = match which {
                    Own::Troll => {
                        let kind = super::troll::KINDS[(data.variant as usize).min(2)];
                        format!("iceandfire:entity/troll/troll_{kind}_stone")
                    }
                    Own::Model(..) => "block/stone".to_string(),
                };
                let model = own.entry(data.kind.clone()).or_insert_with(|| match which {
                    Own::Troll => {
                        let mut m = tabula::build(&models::troll::PARTS, &models::troll::POSE, models::troll::TEX[0], models::troll::TEX[1]);
                        tabula::apply(&mut m, &super::troll::pose(0.0, 0.0, 0.0, 0.0, 0.0, 20.0, None));
                        // `renderStatue`: no weapon.
                        super::troll::show(&mut m, "log1", false);
                        m
                    }
                    Own::Model(parts, pose, [w, h]) => tabula::build(parts, pose, w, h),
                });
                (&*model, skin)
            }
            None => match baked.get(&data.kind) {
                Some(Some(m)) => (&*m, "block/stone".to_string()),
                _ => return Ok(()),
            },
        };
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - yaw, [0.0; 3]);
        draw.scale([-1.0, -1.0, 1.0]);
        draw.scale([scale, scale, scale]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = draw.model_part(model, &skin, 0xFFFFFF) || draw.model_part(model, "minecraft:block/stone", 0xFFFFFF);
        if data.crack >= 1 {
            let stage = (data.crack as i32 - 1).clamp(0, 9);
            draw.scale([1.002, 1.002, 1.002]);
            let _ = draw.model_part(model, &format!("block/destroy_stage_{stage}"), 0xFFFFFF)
                || draw.model_part(model, &format!("minecraft:block/destroy_stage_{stage}"), 0xFFFFFF);
        }
        draw.pop();
        if !drawn {
            return Err(format!("statue skin {skin} is missing"));
        }
        Ok(())
    }
}
