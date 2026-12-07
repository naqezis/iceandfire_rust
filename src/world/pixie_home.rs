//! Pixie jars and pixie houses (`BlockJar`, `TileEntityJar`, `RenderJar`, `BlockPixieHouse`,
//! `TileEntityPixieHouse`, `RenderPixieHouse`, `ModelPixieHouse`). A jar holds the pixie an empty
//! jar caught: once a day of its own ticking it has made pixie dust, which a click takes out;
//! broken, it lets the pixie go and leaves an empty jar. A house takes in a pixie that flies to
//! it and lets it out again, one tick in a hundred, or when it is broken. Both draw the pixie
//! inside them; the house also draws itself (its block model is empty).
//!
//! Their saved data is Ice and Fire's: `HasPixie`, `PixieType`, `HasProduced`, `TamedPixie`,
//! `PixieOwnerUUID`, `TicksExisted` (a jar) and `HouseType`, `Item` (a house).
use crate::creature::pixie;
use crate::models::{pixie as pixie_model, pixie_house as house_model};
use crate::tabula;
use mod_api::{
    BlockEntityClientTickEvent, BlockEntityClientTicksEvent, BlockEntityPart, BlockEntitySubmitEvent, BlockEntityTickEvent,
    BlockEntityTicksEvent, BlockEntityUpdateTagEvent, BlockPart, ClientHost, Compound, Host, InteractionResult, ItemStack,
    LevelRandomHost, ModelPart, PreRemoveSideEffectsEvent, Registrar, ServerHost, SoundPlay, SoundSource, Tag,
    UseItemOnEvent,
};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

pub const JARS: [&str; 5] =
    ["iceandfire:pixie_jar_0", "iceandfire:pixie_jar_1", "iceandfire:pixie_jar_2", "iceandfire:pixie_jar_3", "iceandfire:pixie_jar_4"];
/// The houses and their `HouseType` (`getHouseTypeFromBlock`), the skin they draw with.
pub const HOUSES: [(&str, u8); 6] = [
    ("iceandfire:pixie_house_mushroom_red", 1),
    ("iceandfire:pixie_house_mushroom_brown", 0),
    ("iceandfire:pixie_house_oak", 3),
    ("iceandfire:pixie_house_birch", 2),
    ("iceandfire:pixie_house_spruce", 5),
    ("iceandfire:pixie_house_dark_oak", 4),
];
const DUST: &str = "iceandfire:pixie_dust";

/// A pixie to let out at the end of the tick: where, and what it was.
struct Release {
    dimension: String,
    pos: [i32; 3],
    color: u8,
    owner: Option<u128>,
    item: Option<Compound>,
}

/// Each jar's and house's dimension, as its last tick saw it (the removal hook knows no level).
static PLACES: LazyLock<Mutex<HashMap<[i32; 3], String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static RELEASES: LazyLock<Mutex<Vec<Release>>> = LazyLock::new(|| Mutex::new(Vec::new()));
static RNG: LazyLock<Mutex<u64>> = LazyLock::new(|| Mutex::new(0x51A7_E5ED_C0FF_EE01));

fn roll(bound: u64) -> u64 {
    let mut r = RNG.lock().unwrap_or_else(|p| p.into_inner());
    let mut z = r.wrapping_add(0x9E37_79B9_7F4A_7C15);
    *r = z;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (z ^ (z >> 31)) % bound.max(1)
}

pub fn register(r: &mut dyn Registrar) {
    let jar = r.block_entity_type("iceandfire:pixie_jar").blocks(&JARS).build();
    let _ = r.block_entity_part(&jar, JarPart);
    let names: Vec<&str> = HOUSES.iter().map(|(n, _)| *n).collect();
    let house = r.block_entity_type("iceandfire:pixie_house").blocks(&names).build();
    let _ = r.block_entity_part(&house, HousePart);
}

pub fn forget_all() {
    PLACES.lock().unwrap_or_else(|p| p.into_inner()).clear();
    RELEASES.lock().unwrap_or_else(|p| p.into_inner()).clear();
    CLIENT.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

fn flag(nbt: &Compound, key: &str, default: bool) -> bool {
    match nbt.get(&key.into()) {
        Some(Tag::Byte(b)) => *b != 0,
        Some(Tag::Int(i)) => *i != 0,
        _ => default,
    }
}

fn int(nbt: &Compound, key: &str) -> Option<i32> {
    match nbt.get(&key.into()) {
        Some(Tag::Int(i)) => Some(*i),
        Some(Tag::Byte(b)) => Some(*b as i32),
        Some(Tag::Short(s)) => Some(*s as i32),
        _ => None,
    }
}

fn owner(nbt: &Compound) -> Option<u128> {
    match nbt.get(&"PixieOwnerUUID".into()) {
        Some(Tag::IntArray(a)) if a.len() == 4 => {
            Some(a.iter().fold(0u128, |acc, &w| (acc << 32) | (w as u32 as u128))).filter(|&u| u != 0)
        }
        _ => None,
    }
}

fn block_id(host: &dyn Host, level: mod_api::LevelRef, pos: [i32; 3]) -> String {
    level
        .block_state(host, pos)
        .and_then(|s| host.block_state_string(s))
        .map(|s| s.split('[').next().unwrap_or("").to_owned())
        .unwrap_or_default()
}

/// A jar's colour from its block (`pixie_jar_<n>`).
fn jar_color(block: &str) -> Option<u8> {
    JARS.iter().position(|j| *j == block).map(|i| i as u8)
}

/// A house's `HouseType` from its block.
fn house_type(block: &str) -> Option<u8> {
    HOUSES.iter().find(|(n, _)| *n == block).map(|(_, t)| *t)
}

/// What clients are sent: whether a pixie is in it, its colour, the jar's dust, the house's look.
fn update_tag(nbt: &Compound) -> Compound {
    let mut tag = Compound::new();
    for key in ["HasPixie", "HasProduced"] {
        if let Some(v) = nbt.get(&key.into()) {
            tag.insert(key.into(), v.clone());
        }
    }
    for key in ["PixieType", "HouseType"] {
        if let Some(v) = int(nbt, key) {
            tag.insert(key.into(), Tag::Int(v));
        }
    }
    tag
}

/// `releasePixie`: the pixie out, a block above, turned at random, with what it held and its
/// owner, its house goal waiting 500 ticks.
fn queue_release(dimension: String, pos: [i32; 3], nbt: &Compound) {
    let color = int(nbt, "PixieType").unwrap_or(0).clamp(0, 4) as u8;
    let item = match nbt.get(&"Item".into()) {
        Some(Tag::Compound(c)) if !c.is_empty() => Some(c.clone()),
        _ => None,
    };
    let owner = if flag(nbt, "TamedPixie", false) { owner(nbt) } else { None };
    RELEASES.lock().unwrap_or_else(|p| p.into_inner()).push(Release { dimension, pos, color, owner, item });
}

/// The end of a server tick: the pixies the jars and houses let go.
pub fn tick_end(host: &mut dyn ServerHost) {
    let releases: Vec<Release> = std::mem::take(&mut *RELEASES.lock().unwrap_or_else(|p| p.into_inner()));
    for r in releases {
        let mut nbt = Compound::new();
        nbt.insert(
            "Tags".into(),
            Tag::List(vec![Tag::String(format!("iaf_variant_{}", r.color).as_str().into()), Tag::String("iaf_house_wait".into())]),
        );
        let yaw = roll(360) as f32;
        nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(yaw.to_bits()), Tag::Float(0f32.to_bits())]));
        if let Some(uuid) = r.owner {
            nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(uuid).to_vec()));
        }
        let at = [r.pos[0] as f64 + 0.5, r.pos[1] as f64 + 1.0, r.pos[2] as f64 + 0.5];
        let Some(id) = host.summon(&r.dimension, pixie::TYPE, at, nbt) else { continue };
        if let Some(item) = r.item.as_ref().and_then(|c| ItemStack::from_nbt(&*host, c))
            && let Some(living) = host.entity(id).and_then(|e| host.living(e))
        {
            let _ = living.set_equipment(host, mod_api::EquipmentSlot::MainHand, Some(item));
        }
    }
}

// ---- the jar -----------------------------------------------------------------------------------

/// The jar's part.
pub struct JarPart;

#[mod_api::horizon_part]
impl BlockPart for JarPart {
    /// `BlockJar.use`: a jar whose pixie has made dust gives it up at a click: pixie dust at
    /// the jar, and the pixie's cry.
    fn use_item_on(&self, host: &mut dyn ServerHost, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let click = event.click;
        let level = host.level(click.dimension.key().id())?;
        let entity = host.block_entity(level, click.pos)?;
        let data = entity.data(&*host)?;
        if !(flag(&data, "HasPixie", true) && flag(&data, "HasProduced", false)) {
            return None;
        }
        let mut change = Compound::new();
        change.insert("HasProduced".into(), Tag::Byte(0));
        let _ = entity.merge_data(host, change);
        let at = [click.pos[0] as f64 + 0.5, click.pos[1] as f64 + 0.5, click.pos[2] as f64 + 0.5];
        if let Some(dust) = crate::creature::stack(&*host, DUST, 1) {
            let _ = level.spawn_item(host, at[0], at[1], at[2], dust, 10);
        }
        let _ = level.play_sound(host, "iceandfire:pixie_hurt", at, SoundSource::Neutral, 1.0, 1.0);
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for JarPart {
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    /// `TileEntityJar.tick` on the server: its colour from its block the first time
    /// (`setPlacedBy`), and every 24 000 of its ticks dust, if it has none.
    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let pos = event.pos;
        let Some(level) = host.level(host.dimension()) else { return };
        PLACES.lock().unwrap_or_else(|p| p.into_inner()).insert(pos, level.dimension_id().to_string());
        let nbt = &mut event.entity.nbt;
        let mut sync = false;
        if int(nbt, "PixieType").is_none() {
            let color = jar_color(&block_id(&*host, level, pos)).unwrap_or(0);
            nbt.insert("PixieType".into(), Tag::Int(color as i32));
            nbt.insert("HasPixie".into(), Tag::Byte(1));
            sync = true;
        }
        let ticks = int(nbt, "TicksExisted").unwrap_or(0).wrapping_add(1);
        nbt.insert("TicksExisted".into(), Tag::Int(ticks));
        if ticks % 24000 == 0 && flag(nbt, "HasPixie", true) && !flag(nbt, "HasProduced", false) {
            nbt.insert("HasProduced".into(), Tag::Byte(1));
            sync = true;
        }
        if sync {
            host.block_entity_sync(pos);
        }
    }

    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        Some(update_tag(&event.entity.nbt))
    }

    /// `BlockJar.onRemove`: the pixie goes free (the jar drops empty, as its loot says).
    fn pre_remove_side_effects(&self, _level: &mut dyn LevelRandomHost, event: &mut PreRemoveSideEffectsEvent<'_>) {
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let nbt = &event.entity.nbt;
        if !flag(nbt, "HasPixie", true) {
            return;
        }
        let Some(dimension) = PLACES.lock().unwrap_or_else(|p| p.into_inner()).remove(&pos) else { return };
        queue_release(dimension, pos, nbt);
    }

    fn block_entity_client_ticks(&self, _host: &dyn ClientHost, event: &mut BlockEntityClientTicksEvent<'_>) {
        event.ticks = true;
    }

    /// `TileEntityJar.tick` on the client: its dust, its turning, its sounds.
    fn block_entity_client_tick(&self, host: &mut dyn ClientHost, event: &mut BlockEntityClientTickEvent<'_>) {
        let nbt = &event.entity.nbt;
        let has = flag(nbt, "HasPixie", true);
        let produced = flag(nbt, "HasProduced", false);
        let color = int(nbt, "PixieType").unwrap_or(0).clamp(0, 4) as usize;
        let pos = event.pos;
        let centre = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
        let (ticks, sound) = {
            let mut client = CLIENT.lock().unwrap_or_else(|p| p.into_inner());
            let look = client.entry(pos).or_insert_with(|| Look { produced, ..Look::default() });
            look.ticks += 1;
            look.prev_yaw = look.yaw;
            if roll(30) == 0 {
                look.yaw = (roll(10_000) as f32 / 10_000.0) * 360.0 - 180.0;
            }
            let mut sound = None;
            if has && look.produced != produced && look.ticks > 5 {
                sound = Some("iceandfire:pixie_hurt");
            } else if has && look.ticks % 40 == 0 && roll(6) == 0 {
                sound = Some("iceandfire:pixie_idle");
            }
            look.produced = produced;
            (look.ticks, sound)
        };
        let _ = ticks;
        if let Some(sound) = sound {
            let _ = host.play_local_sound(&SoundPlay::at(sound, SoundSource::Blocks, centre), 0);
        }
        if has {
            dust(host, pos, color, 0.3, 0.6);
        }
    }

    /// `RenderJar`: the pixie stands in the jar, turning now and then, or sits at its foot by
    /// the dust it made, alight.
    fn block_entity_submit(&self, _host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        let nbt = &event.entity.nbt;
        if !flag(nbt, "HasPixie", true) {
            return;
        }
        let produced = flag(nbt, "HasProduced", false);
        let color = int(nbt, "PixieType").unwrap_or(0).clamp(0, 4);
        let draw = &mut *event.draw;
        let partial = draw.partial();
        let (ticks, yaw) = {
            let client = CLIENT.lock().unwrap_or_else(|p| p.into_inner());
            client.get(&event.pos).map(|l| (l.ticks as f32, lerp_yaw(l.prev_yaw, l.yaw, partial))).unwrap_or((0.0, 0.0))
        };
        let pose = pixie::pose(0.0, 0.0, ticks + partial, 0.0, 0.0, false, produced);
        draw.push();
        draw.translate([0.5, 1.501, 0.5]);
        draw.rotate_about([1.0, 0.0, 0.0], 180.0, [0.0; 3]);
        draw.translate([0.0, if produced { 0.90 } else { 0.60 }, 0.0]);
        draw.rotate_about([0.0, 1.0, 0.0], yaw, [0.0; 3]);
        draw.scale([0.5, 0.5, 0.5]);
        draw_pixie(draw, &pose, color);
        draw.pop();
    }
}

/// `interpolateRotation`.
fn lerp_yaw(prev: f32, now: f32, partial: f32) -> f32 {
    let mut f = now - prev;
    while f < -180.0 {
        f += 360.0;
    }
    while f >= 180.0 {
        f -= 360.0;
    }
    prev + partial * f
}

/// What the client keeps of each jar: its own count of ticks, its turning, whether it last had
/// dust.
#[derive(Default)]
struct Look {
    ticks: u32,
    yaw: f32,
    prev_yaw: f32,
    produced: bool,
}

static CLIENT: LazyLock<Mutex<HashMap<[i32; 3], Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// `ParticlePixieDust` about the block: a mote of the pixie's colour.
fn dust(host: &mut dyn ClientHost, pos: [i32; 3], color: usize, width: f64, height: f64) {
    let Some(&key) = pixie::PARTICLE.get() else { return };
    let mut options = mod_api::ParticleOptions::simple(key);
    let [r, g, b] = pixie::RGB[color.min(4)];
    options.color = [r, g, b, 1.0];
    options.scale = 0.75;
    let u = |n: u64| roll(n) as f64 / n as f64;
    let at = [
        pos[0] as f64 + 0.5 + u(10_000) * width * 2.0 - width,
        pos[1] as f64 + u(10_000) * height,
        pos[2] as f64 + 0.5 + u(10_000) * width * 2.0 - width,
    ];
    let _ = host.add_particle(&options, at, [0.0, 0.0, 0.0]);
}

static PIXIE_MODEL: LazyLock<Mutex<ModelPart>> = LazyLock::new(|| {
    Mutex::new(tabula::build(&pixie_model::PARTS, &pixie_model::POSE, pixie_model::TEX[0], pixie_model::TEX[1]))
});
static HOUSE_MODEL: LazyLock<Mutex<ModelPart>> = LazyLock::new(|| {
    Mutex::new(tabula::build(&house_model::PARTS, &house_model::POSE, house_model::TEX[0], house_model::TEX[1]))
});

/// The pixie's model in `pose`, in its colour's skin, alight (`RenderType.eyes` over it).
fn draw_pixie(draw: &mut dyn mod_api::BlockEntityDrawContext, pose: &[tabula::Pose], color: i32) {
    let skin = format!("iceandfire:entity/pixie/pixie_{color}");
    let light = draw.light();
    let mut model = PIXIE_MODEL.lock().unwrap_or_else(|p| p.into_inner());
    tabula::apply(&mut model, pose);
    draw.set_light(0xF0F0);
    draw.model_part(&model, &skin, 0xFFFFFF);
    draw.set_light(light);
}

// ---- the house ---------------------------------------------------------------------------------

/// The house's part.
pub struct HousePart;

#[mod_api::horizon_part]
impl BlockPart for HousePart {}

#[mod_api::horizon_part]
impl BlockEntityPart for HousePart {
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        event.ticks = true;
    }

    /// `TileEntityPixieHouse.tickServer`: its look from its block the first time; the pixie that
    /// flew in moves in; one tick in a hundred the pixie in it goes out.
    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let pos = event.pos;
        let Some(level) = host.level(host.dimension()) else { return };
        let dimension = level.dimension_id().to_string();
        let now = level.game_time(&*host).unwrap_or(0);
        PLACES.lock().unwrap_or_else(|p| p.into_inner()).insert(pos, dimension.clone());
        let nbt = &mut event.entity.nbt;
        let mut sync = false;
        if int(nbt, "HouseType").is_none() {
            let kind = house_type(&block_id(&*host, level, pos)).unwrap_or(0);
            nbt.insert("HouseType".into(), Tag::Int(kind as i32));
            sync = true;
        }
        let key = (dimension.clone(), pos);
        if let Some((color, item, owner)) = pixie::ENTERING.lock().unwrap_or_else(|p| p.into_inner()).remove(&key) {
            nbt.insert("HasPixie".into(), Tag::Byte(1));
            nbt.insert("PixieType".into(), Tag::Int(color as i32));
            nbt.insert("TamedPixie".into(), Tag::Byte((owner != 0) as i8));
            if owner != 0 {
                nbt.insert("PixieOwnerUUID".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(owner).to_vec()));
            } else {
                nbt.remove(&"PixieOwnerUUID".into());
            }
            match item.and_then(|s| s.to_nbt(&*host)) {
                Some(c) => {
                    nbt.insert("Item".into(), Tag::Compound(c));
                }
                None => {
                    nbt.remove(&"Item".into());
                }
            }
            sync = true;
        } else if flag(nbt, "HasPixie", false) && roll(100) == 0 {
            queue_release(dimension.clone(), pos, nbt);
            nbt.insert("HasPixie".into(), Tag::Byte(0));
            nbt.insert("PixieType".into(), Tag::Int(0));
            nbt.insert("TamedPixie".into(), Tag::Byte(0));
            nbt.remove(&"PixieOwnerUUID".into());
            nbt.remove(&"Item".into());
            sync = true;
        }
        pixie::HOUSES.lock().unwrap_or_else(|p| p.into_inner()).insert(key, (flag(nbt, "HasPixie", false), now));
        if sync {
            host.block_entity_sync(pos);
        }
    }

    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        Some(update_tag(&event.entity.nbt))
    }

    /// `BlockPixieHouse.onRemove`: the pixie in it goes free.
    fn pre_remove_side_effects(&self, _level: &mut dyn LevelRandomHost, event: &mut PreRemoveSideEffectsEvent<'_>) {
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let Some(dimension) = PLACES.lock().unwrap_or_else(|p| p.into_inner()).remove(&pos) else { return };
        pixie::HOUSES.lock().unwrap_or_else(|p| p.into_inner()).remove(&(dimension.clone(), pos));
        let nbt = &event.entity.nbt;
        if flag(nbt, "HasPixie", false) {
            queue_release(dimension, pos, nbt);
        }
    }

    fn block_entity_client_ticks(&self, _host: &dyn ClientHost, event: &mut BlockEntityClientTicksEvent<'_>) {
        event.ticks = true;
    }

    /// `TileEntityPixieHouse.tickClient`: dust about a house with a pixie in it.
    fn block_entity_client_tick(&self, host: &mut dyn ClientHost, event: &mut BlockEntityClientTickEvent<'_>) {
        let nbt = &event.entity.nbt;
        if flag(nbt, "HasPixie", false) {
            let color = int(nbt, "PixieType").unwrap_or(0).clamp(0, 4) as usize;
            dust(host, event.pos, color, 0.3, 0.6);
        }
    }

    /// `RenderPixieHouse`: the house, turned to face where it was placed from, and the pixie
    /// sitting in its door.
    fn block_entity_submit(&self, host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        let nbt = &event.entity.nbt;
        let kind = int(nbt, "HouseType")
            .or_else(|| house_type(event.block).map(|t| t as i32))
            .unwrap_or(0)
            .clamp(0, 5);
        let facing = host.block_state_string(event.state).unwrap_or_default();
        let rotation = if facing.contains("facing=north") {
            180.0
        } else if facing.contains("facing=east") {
            -90.0
        } else if facing.contains("facing=west") {
            90.0
        } else {
            0.0
        };
        let has = flag(nbt, "HasPixie", false);
        let color = int(nbt, "PixieType").unwrap_or(0).clamp(0, 4);
        let draw = &mut *event.draw;
        draw.push();
        draw.translate([0.5, 1.501, 0.5]);
        draw.rotate_about([1.0, 0.0, 0.0], 180.0, [0.0; 3]);
        draw.rotate_about([0.0, 1.0, 0.0], rotation, [0.0; 3]);
        if has {
            let pose = pixie::pose(0.0, 0.0, 0.0, 0.0, 0.0, false, true);
            draw.push();
            draw.translate([0.0, 0.95, 0.0]);
            draw.scale([0.55, 0.55, 0.55]);
            draw_pixie(draw, &pose, color);
            draw.pop();
        }
        {
            let mut model = HOUSE_MODEL.lock().unwrap_or_else(|p| p.into_inner());
            tabula::apply(&mut model, &house_model::POSE);
            draw.model_part(&model, &format!("iceandfire:entity/pixie/house/pixie_house_{kind}"), 0xFFFFFF);
        }
        draw.pop();
    }
}
