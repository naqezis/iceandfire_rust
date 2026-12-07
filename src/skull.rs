//! Skulls set out as trophies (`ItemMobSkull`, `EntityMobSkull`, `RenderMobSkull`; the dragon
//! skull's `ItemDragonSkull.useOn`, `EntityDragonSkull`, `RenderDragonSkull`): a creature's skull,
//! or a dragon's at its stage and age, stands on a block or hangs on a wall. It never moves; any
//! harm turns it back into its item, and a sneaking click turns it to face the clicker.
//!
//! A skull copies the parrot, as a statue does: no AI, no gravity, silent, kept for good. What it
//! shows lives in a synced attachment (one per family, with the original's save keys), together
//! with whether it hangs on a wall (`isOnWall`, the block below is air), which the server keeps
//! for the renderer. A blow can't turn a skull into its item where the game tells of it (the
//! damage hook has no world to write), so it is stopped there and the skull goes at the end of
//! the server's tick; a player's blow goes at once.
use crate::models;
use crate::tabula;
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentHolder, AttachmentQueries, AttachmentType, BlockEntityDrawContext, ClientHost,
    Compound, EntityRenderState, EntityRenderer, Holder, InteractionResult, ItemPart, ItemStack, ModelPart, Registrar,
    ServerHost, Tag, UseOnEvent,
};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex};

pub const MOB_TYPE: &str = "iceandfire:mob_skull";
pub const DRAGON_TYPE: &str = "iceandfire:dragon_skull";

/// `EnumSkullType`, in its order: the skulls' names (`<name>_skull` items, `skull_<name>` skins).
pub const MOB_KINDS: [&str; 8] = ["hippogryph", "cyclops", "cockatrice", "stymphalian", "troll", "amphithere", "seaserpent", "hydra"];
/// `ItemDragonSkull`'s three items by `dragonType`: fire 0, ice 1, lightning 2.
pub const DRAGON_ITEMS: [&str; 3] = ["iceandfire:dragon_skull_fire", "iceandfire:dragon_skull_ice", "iceandfire:dragon_skull_lightning"];

/// What a skull shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SkullData {
    /// `SkullType` (a creature's, `EnumSkullType`'s ordinal) or `Type` (a dragon's).
    pub kind: i32,
    /// `SkullYaw` / `DragonYaw`: which way it faces.
    pub yaw: f32,
    /// A dragon's `Stage` and `DragonAge`.
    pub stage: i32,
    pub age: i32,
    /// `isOnWall`: the block below it is air.
    pub wall: bool,
}

fn int(c: &Compound, k: &str) -> i32 {
    match c.get(&k.into()) {
        Some(Tag::Int(v)) => *v,
        Some(Tag::Byte(v)) => *v as i32,
        Some(Tag::Short(v)) => *v as i32,
        Some(Tag::Long(v)) => *v as i32,
        _ => 0,
    }
}

fn float(c: &Compound, k: &str) -> f32 {
    match c.get(&k.into()) {
        Some(Tag::Float(v)) => f32::from_bits(*v),
        Some(Tag::Double(v)) => f64::from_bits(*v) as f32,
        Some(Tag::Int(v)) => *v as f32,
        _ => 0.0,
    }
}

fn encode_mob(d: &SkullData) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    c.insert("SkullType".into(), Tag::Int(d.kind));
    c.insert("SkullYaw".into(), Tag::Float(d.yaw.to_bits()));
    c.insert("OnWall".into(), Tag::Byte(d.wall as i8));
    Ok(c)
}

fn decode_mob(c: &Compound) -> Result<SkullData, AttachmentError> {
    Ok(SkullData { kind: int(c, "SkullType"), yaw: float(c, "SkullYaw"), stage: 0, age: 0, wall: int(c, "OnWall") != 0 })
}

fn encode_dragon(d: &SkullData) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    c.insert("Type".into(), Tag::Int(d.kind));
    c.insert("Stage".into(), Tag::Int(d.stage));
    c.insert("DragonAge".into(), Tag::Int(d.age));
    c.insert("DragonYaw".into(), Tag::Float(d.yaw.to_bits()));
    c.insert("OnWall".into(), Tag::Byte(d.wall as i8));
    Ok(c)
}

fn decode_dragon(c: &Compound) -> Result<SkullData, AttachmentError> {
    Ok(SkullData {
        kind: int(c, "Type"),
        yaw: float(c, "DragonYaw"),
        stage: int(c, "Stage"),
        age: int(c, "DragonAge"),
        wall: int(c, "OnWall") != 0,
    })
}

pub static MOB: AttachmentType<SkullData> = AttachmentType {
    namespace: "iceandfire",
    name: "mob_skull",
    default: SkullData::default,
    codec: Some(AttachmentCodec { encode: encode_mob, decode: decode_mob }),
    copy_on_death: false,
    sync: true,
};

pub static DRAGON: AttachmentType<SkullData> = AttachmentType {
    namespace: "iceandfire",
    name: "dragon_skull",
    default: SkullData::default,
    codec: Some(AttachmentCodec { encode: encode_dragon, decode: decode_dragon }),
    copy_on_death: false,
    sync: true,
};

fn attachment(kind: &str) -> Option<&'static AttachmentType<SkullData>> {
    match kind {
        MOB_TYPE => Some(&MOB),
        DRAGON_TYPE => Some(&DRAGON),
        _ => None,
    }
}

/// Whether `kind` is a skull's type.
pub fn is_type(kind: &str) -> bool {
    kind == MOB_TYPE || kind == DRAGON_TYPE
}

// ---- the server's skulls ---------------------------------------------------------------------------

/// Every skull the server knows, by id, with where it stands (nothing moves one).
static SKULLS: LazyLock<Mutex<HashMap<u32, [f64; 3]>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Skulls struck where no world can be written, to turn into items at the tick's end.
static STRUCK: LazyLock<Mutex<Vec<u32>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// Skulls already turned into their item (`isRemoved`): one item each.
static GONE: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// Whether `id` is a skull (`IDeadMob.isMobDead`): no creature takes it for prey.
pub fn is_skull(id: u32) -> bool {
    SKULLS.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&id)
}

/// A skull joins the level: it keeps still and silent and stays for good.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    if let Some(mob) = host.mob(entity) {
        let _ = mob.set_no_ai(host, true);
        let _ = mob.set_persistence_required(host);
    }
    let mut nbt = Compound::new();
    nbt.insert("Silent".into(), Tag::Byte(1));
    nbt.insert("NoGravity".into(), Tag::Byte(1));
    let _ = entity.merge_nbt(host, nbt);
    if let Some(at) = entity.position(&*host) {
        SKULLS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, at);
    }
}

/// Each tick: a nudge is undone (`isPushable` false, no gravity), and whether it hangs on a wall
/// is kept for the renderer when it changes.
pub fn tick(host: &mut dyn ServerHost, id: u32, kind: &str) {
    let Some(entity) = host.entity(id) else { return };
    let Some(at) = entity.position(&*host) else { return };
    let anchor = {
        let mut skulls = SKULLS.lock().unwrap_or_else(|p| p.into_inner());
        *skulls.entry(id).or_insert(at)
    };
    if (0..3).any(|i| (at[i] - anchor[i]).abs() > 1.0e-3) {
        let _ = entity.teleport_to(host, anchor, None);
        let _ = entity.set_velocity(host, [0.0; 3]);
    }
    let Some(kind) = attachment(kind) else { return };
    let Some(level) = entity.level(&*host) else { return };
    let below = [anchor[0].floor() as i32, anchor[1].floor() as i32 - 1, anchor[2].floor() as i32];
    let wall = level
        .block_state(&*host, below)
        .and_then(|s| host.block_state_string(s))
        .is_some_and(|s| s == "minecraft:air" || s == "minecraft:cave_air" || s == "minecraft:void_air");
    let mut data = kind.get(host, Holder::Entity(id)).unwrap_or_default();
    if data.wall != wall {
        data.wall = wall;
        let _ = kind.set(host, Holder::Entity(id), data);
    }
}

/// A blow the damage hook tells of: stopped there, the skull goes at the tick's end.
pub fn struck(id: u32) {
    STRUCK.lock().unwrap_or_else(|p| p.into_inner()).push(id);
}

/// The tick's end: the struck skulls turn into their items.
pub fn server_tick(host: &mut dyn ServerHost) {
    let struck: Vec<u32> = std::mem::take(&mut *STRUCK.lock().unwrap_or_else(|p| p.into_inner()));
    for id in struck {
        turn_into_item(host, id);
    }
}

/// `turnIntoItem`: the skull is gone, and its item (a dragon's with its stage and age) drops where
/// it stood. Once per skull.
pub fn turn_into_item(host: &mut dyn ServerHost, id: u32) {
    if !GONE.lock().unwrap_or_else(|p| p.into_inner()).insert(id) {
        return;
    }
    let Some(entity) = host.entity(id) else { return };
    let kind = entity.kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
    let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let stack = match kind.as_str() {
        MOB_TYPE => {
            let data = MOB.get(host, Holder::Entity(id)).unwrap_or_default();
            let name = MOB_KINDS[data.kind.clamp(0, MOB_KINDS.len() as i32 - 1) as usize];
            crate::creature::stack(&*host, &format!("iceandfire:{name}_skull"), 1)
        }
        DRAGON_TYPE => {
            let data = DRAGON.get(host, Holder::Entity(id)).unwrap_or_default();
            // `getDragonSkullItem`: fire for anything but 1 and 2.
            let item = match data.kind {
                1 => DRAGON_ITEMS[1],
                2 => DRAGON_ITEMS[2],
                _ => DRAGON_ITEMS[0],
            };
            crate::creature::stack(&*host, item, 1).map(|s| {
                let mut custom = Compound::new();
                custom.insert("Stage".into(), Tag::Int(data.stage));
                custom.insert("DragonAge".into(), Tag::Int(data.age));
                let mut patch = Compound::new();
                patch.insert("minecraft:custom_data".into(), Tag::Compound(custom));
                let mut s = s;
                let _ = s.apply_components(&patch);
                s
            })
        }
        _ => None,
    };
    let _ = entity.discard(host);
    SKULLS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    if let Some(stack) = stack {
        // `spawnAtLocation(stack, 0)`: where it stood, picked up after 10 ticks.
        let _ = level.spawn_item(host, at[0], at[1], at[2], stack, 10);
    }
}

/// `mobInteract`: a sneaking click turns the skull to face as the clicker does; the click goes on.
pub fn turn_to(host: &mut dyn ServerHost, id: u32, kind: &str) {
    let Some(kind) = attachment(kind) else { return };
    let Some(player) = host.players().acting_player() else { return };
    let pe = player.entity();
    if !pe.is_shift_key_down(&*host).unwrap_or(false) {
        return;
    }
    let Some([yaw, _]) = pe.rotation(&*host) else { return };
    let mut data = kind.get(host, Holder::Entity(id)).unwrap_or_default();
    data.yaw = yaw;
    let _ = kind.set(host, Holder::Entity(id), data);
}

/// Whether a click on skull `kind` with `stack` is the skull's to refuse: it is no parrot, to be
/// tamed or fed. A name tag names it and a lead ties it, as any animal (`Mob.interact`).
pub fn refuses(host: &dyn mod_api::Host, kind: &str, stack: Option<&ItemStack>) -> bool {
    is_type(kind)
        && !stack.is_some_and(|s| {
            let id = s.item().id(host);
            id == "minecraft:name_tag" || id == "minecraft:lead"
        })
}

/// When the server stops.
pub fn forget_all() {
    SKULLS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    STRUCK.lock().unwrap_or_else(|p| p.into_inner()).clear();
    GONE.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

// ---- the items ---------------------------------------------------------------------------------------

/// `useOn` of both skull items: the skull stands in the block beside the clicked face, at the
/// middle of its floor, turned as the player looks (or to the player's facing on a side), with the
/// stack's name. The stack shrinks outside creative.
fn place(host: &mut dyn ServerHost, event: &UseOnEvent<'_>, kind: &str, data: SkullData) {
    let Some(player) = host.player(event.player) else { return };
    let pe = player.entity();
    let Some(level) = pe.level(&*host) else { return };
    let Some([player_yaw, _]) = pe.rotation(&*host) else { return };
    let at = [
        (event.pos[0] + event.face[0]) as f64 + 0.5,
        (event.pos[1] + event.face[1]) as f64,
        (event.pos[2] + event.face[2]) as f64 + 0.5,
    ];
    // `getDirection().toYRot()` off the top face: south 0, west 90, north 180, east 270.
    let yaw = if event.face == [0, 1, 0] {
        player_yaw
    } else {
        (((player_yaw / 90.0 + 0.5).floor() as i32).rem_euclid(4) * 90) as f32
    };
    let mut nbt = Compound::new();
    nbt.insert("NoAI".into(), Tag::Byte(1));
    nbt.insert("NoGravity".into(), Tag::Byte(1));
    nbt.insert("Silent".into(), Tag::Byte(1));
    nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
    // `hasCustomHoverName`: a renamed skull names what it sets out.
    if let Some(item) = event.stack.to_nbt(&*host)
        && let Some(Tag::Compound(components)) = item.get(&"components".into())
        && let Some(name) = components.get(&"minecraft:custom_name".into())
    {
        nbt.insert("CustomName".into(), name.clone());
    }
    let dimension = level.dimension_id().to_string();
    let Some(id) = host.summon(&dimension, kind, at, nbt) else { return };
    if let Some(which) = attachment(kind) {
        let _ = which.set(host, Holder::Entity(id), SkullData { yaw, ..data });
    }
    join(host, id);
    if !player.is_creative(&*host).unwrap_or(false)
        && let Some(l) = host.living(pe)
    {
        let _ = l.set_hand_item(host, event.hand, event.stack.clone().shrink(1));
    }
}

/// `ItemMobSkull`: sets out its creature's skull.
struct MobSkullPart(i32);

#[mod_api::horizon_part]
impl ItemPart for MobSkullPart {
    fn use_on(&self, host: mod_api::HostSide, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        if let mod_api::HostSide::Server(host) = host {
            place(host, event, MOB_TYPE, SkullData { kind: self.0, ..SkullData::default() });
        }
        Some(InteractionResult::Success)
    }
}

/// `ItemDragonSkull.useOn`: a skull with its data (`Stage`, `DragonAge`) sets out the dragon's
/// skull; one without does nothing, and either way the click is taken.
struct DragonSkullPart(i32);

#[mod_api::horizon_part]
impl ItemPart for DragonSkullPart {
    fn use_on(&self, host: mod_api::HostSide, event: &mut UseOnEvent<'_>) -> Option<InteractionResult> {
        if let mod_api::HostSide::Server(host) = host
            && let Some(tag) = crate::dragon::tools::custom_data(&*host, event.stack)
        {
            let data = SkullData { kind: self.0, stage: int(&tag, "Stage"), age: int(&tag, "DragonAge"), ..SkullData::default() };
            place(host, event, DRAGON_TYPE, data);
        }
        Some(InteractionResult::Success)
    }
}

pub fn register(r: &mut dyn Registrar) {
    for (i, name) in MOB_KINDS.iter().enumerate() {
        let key = r.item_key(&format!("iceandfire:{name}_skull"));
        r.attach_item_part(key, "mob_skull", Arc::new(MobSkullPart(i as i32)));
    }
    for (i, id) in DRAGON_ITEMS.iter().enumerate() {
        let key = r.item_key(id);
        r.attach_item_part(key, "dragon_skull_place", Arc::new(DragonSkullPart(i as i32)));
    }
}

// ---- the client's copy and drawing ----------------------------------------------------------------

/// What each skull the client sees shows, by id: whether it is a dragon's, and its data.
static SEEN: LazyLock<Mutex<HashMap<u32, (bool, SkullData)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Each client tick: the skulls' synced data.
pub fn client_tick(host: &mut dyn ClientHost) {
    let mut seen = HashMap::new();
    for (dragon, which) in [(false, &MOB), (true, &DRAGON)] {
        let Ok(query) = host.query(which) else { continue };
        for row in query.iter().flatten() {
            if let AttachmentHolder::Entity(entity) = row.holder {
                seen.insert(entity.id(), (dragon, row.value.clone()));
            }
        }
    }
    *SEEN.lock().unwrap_or_else(|p| p.into_inner()) = seen;
}

/// The part named `name` under `root`, and the parts under it.
fn find(root: &ModelPart, name: &str) -> Option<ModelPart> {
    for (n, child) in root.children() {
        if n == name {
            return Some(child.clone());
        }
        if let Some(found) = find(child, name) {
            return Some(found);
        }
    }
    None
}

/// A creature's head as `RenderMobSkull` takes it: the model at rest, the head alone.
fn mob_head(kind: usize) -> Option<ModelPart> {
    use models::*;
    let (model, name) = match kind {
        0 => (tabula::build(&hippogryph::PARTS, &hippogryph::POSE, hippogryph::TEX[0], hippogryph::TEX[1]), "Head"),
        1 => (tabula::build(&cyclops::PARTS, &cyclops::POSE, cyclops::TEX[0], cyclops::TEX[1]), "Head"),
        2 => (tabula::build(&cockatrice::PARTS, &cockatrice::POSE, cockatrice::TEX[0], cockatrice::TEX[1]), "head"),
        3 => (tabula::build(&stymphalian_bird::PARTS, &stymphalian_bird::POSE, stymphalian_bird::TEX[0], stymphalian_bird::TEX[1]), "HeadBase"),
        4 => (tabula::build(&troll::PARTS, &troll::POSE, troll::TEX[0], troll::TEX[1]), "head"),
        5 => (tabula::build(&amphithere::PARTS, &amphithere::POSE, amphithere::TEX[0], amphithere::TEX[1]), "Head"),
        6 => (tabula::build(&sea_serpent::PARTS, &sea_serpent::POSES[sea_serpent::BASE], sea_serpent::TEX_W, sea_serpent::TEX_H), "Head"),
        7 => (tabula::build(&hydra_head::PARTS, &hydra_head::POSE, hydra_head::TEX[0], hydra_head::TEX[1]), "Head1"),
        _ => return None,
    };
    find(&model, name)
}

/// A dragon's head as `RenderDragonSkull` takes it: the model on the ground, the head alone.
fn dragon_head(kind: usize) -> Option<ModelPart> {
    use models::*;
    let model = match kind {
        1 => tabula::build(&ice_dragon::PARTS, &ice_dragon::POSES[ice_dragon::GROUND], ice_dragon::TEX_W, ice_dragon::TEX_H),
        2 => tabula::build(&lightning_dragon::PARTS, &lightning_dragon::POSES[lightning_dragon::GROUND], lightning_dragon::TEX_W, lightning_dragon::TEX_H),
        _ => tabula::build(&fire_dragon::PARTS, &fire_dragon::POSES[fire_dragon::GROUND], fire_dragon::TEX_W, fire_dragon::TEX_H),
    };
    find(&model, "Head")
}

/// `RenderDragonSkull`'s growth table: each stage's size from its first day to its last.
const GROWTH: [[f32; 2]; 5] = [[1.0, 3.0], [3.0, 7.0], [7.0, 12.5], [12.5, 20.0], [20.0, 30.0]];

/// `getRenderSize`: the size within the stage's range by the days past its start (the stage at
/// least 1, and at most 5 here, where the original would index past its table).
fn render_size(stage: i32, age: i32) -> f32 {
    let stage = stage.clamp(1, 5);
    let [a, b] = GROWTH[(stage - 1) as usize];
    let step = (b - a) / 25.0;
    if age > 125 {
        return a + step * 25.0;
    }
    let factor = if stage > 1 { age - 25 * (stage - 1) } else { age };
    a + step * factor as f32
}

/// `RenderMobSkull` and `RenderDragonSkull`.
pub struct SkullRenderer {
    dragon: bool,
    heads: Mutex<HashMap<usize, Option<ModelPart>>>,
}

impl SkullRenderer {
    pub fn new(dragon: bool) -> Self {
        SkullRenderer { dragon, heads: Mutex::new(HashMap::new()) }
    }
}

impl EntityRenderer for SkullRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some((dragon, data)) = SEEN.lock().ok().and_then(|s| s.get(&entity.id).cloned()) else { return Ok(()) };
        if dragon != self.dragon {
            return Ok(());
        }
        let mut heads = self.heads.lock().map_err(|_| "skull model lock poisoned".to_string())?;
        let wall = data.wall;
        let tilt = if wall { 50f32.to_radians() } else { 0.0 };
        draw.push();
        // `mulPose(Axis.XP.rotationDegrees(-180))`.
        draw.rotate_about([1.0, 0.0, 0.0], -180.0, [0.0; 3]);
        let (head, skin) = if self.dragon {
            let kind = data.kind.clamp(0, 2) as usize;
            let stage = data.stage.clamp(1, 5);
            // `Axis.YN.rotationDegrees(-180 - yaw)`.
            draw.rotate_about([0.0, 1.0, 0.0], 180.0 + data.yaw, [0.0; 3]);
            let size = render_size(data.stage, data.age) / 3.0;
            draw.scale([size, size, size]);
            draw.translate([0.0, if wall { -0.24 } else { -0.12 }, if wall { 0.4 } else { 0.5 }]);
            let head = heads.entry(kind).or_insert_with(|| dragon_head(kind)).clone();
            let skin = match kind {
                1 => format!("iceandfire:entity/icedragon/ice_skeleton_{stage}"),
                2 => format!("iceandfire:entity/lightningdragon/lightning_skeleton_{stage}"),
                _ => format!("iceandfire:entity/firedragon/fire_skeleton_{stage}"),
            };
            (head.map(|mut h| {
                h.x_rot = tilt;
                h.y_rot = 0.0;
                h.z_rot = 0.0;
                h
            }), skin)
        } else {
            let kind = data.kind.clamp(0, MOB_KINDS.len() as i32 - 1) as usize;
            // `Axis.YN.rotationDegrees(180 - yaw)`.
            draw.rotate_about([0.0, 1.0, 0.0], data.yaw - 180.0, [0.0; 3]);
            draw.translate([0.0, if wall { -0.24 } else { -0.12 }, 0.5]);
            // `renderForEnum`: each creature's own place, size and tilt.
            let rest = match kind {
                0 => {
                    draw.translate([0.0, 0.0, -0.2]);
                    draw.scale([1.2, 1.2, 1.2]);
                    (-5f32).to_radians()
                }
                1 => {
                    draw.translate([0.0, 1.8, -0.5]);
                    draw.scale([2.25, 2.25, 2.25]);
                    0.0
                }
                2 => {
                    if wall {
                        draw.translate([0.0, 0.0, 0.35]);
                    }
                    0.0
                }
                3 => {
                    if !wall {
                        draw.translate([0.0, 0.0, -0.35]);
                    }
                    0.0
                }
                4 => {
                    draw.translate([0.0, 1.0, -0.35]);
                    if wall {
                        draw.translate([0.0, 0.0, 0.35]);
                    }
                    (-20f32).to_radians()
                }
                5 => {
                    draw.translate([0.0, -0.2, 0.7]);
                    draw.scale([2.0, 2.0, 2.0]);
                    0.0
                }
                6 => {
                    draw.translate([0.0, -0.35, 0.8]);
                    draw.scale([2.5, 2.5, 2.5]);
                    0.0
                }
                _ => {
                    draw.translate([0.0, -0.2, -0.1]);
                    draw.scale([2.0, 2.0, 2.0]);
                    0.0
                }
            };
            let head = heads.entry(kind).or_insert_with(|| mob_head(kind)).clone();
            let skin = format!("iceandfire:entity/skulls/skull_{}", MOB_KINDS[kind]);
            (head.map(|mut h| {
                h.x_rot = if wall { tilt } else { rest };
                h.y_rot = 0.0;
                h.z_rot = 0.0;
                h
            }), skin)
        };
        let drawn = head.as_ref().is_some_and(|h| draw.model_part(h, &skin, 0xFFFFFF));
        draw.pop();
        if !drawn {
            return Err(format!("skull {skin} could not be drawn"));
        }
        Ok(())
    }
}
