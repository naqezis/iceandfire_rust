//! The ice dragon's egg frozen in ice (`BlockEggInIce`, `TileEntityEggInIce`, `RenderEggInIce`).
//!
//! An ice egg left in a water block freezes into the block `egginice` (one chance in 500 a tick,
//! `EntityDragonEgg.updateEggCondition`), which keeps the egg's colour and owner. The block counts
//! its age each tick and, at `dragonEggTime`, lets out a tamed baby ice dragon above it and melts
//! to water. A player who breaks it gets the egg back as an egg entity where it stood; the block
//! itself drops nothing.
//!
//! The block is ice (`block/ice`, see-through); the egg inside is the egg model, turned over and
//! rocking (`ModelDragonEgg.renderFrozen`), drawn by the block entity.
use crate::dragon::egg::{self, COLOURS, HATCH_TICKS};
use crate::dragon::DragonKind;
use crate::tabula;
use mod_api::{
    BlockEntityPart, BlockEntitySubmitEvent, BlockEntityTickEvent, BlockEntityTickReply, BlockEntityTicksEvent,
    BlockEntityUpdateTagEvent, BlockPart, BlockUpdateFlags, ClientHost, Compound, Host, ModelPart, OnDestroyedByPlayerEvent,
    Registrar, ServerHost, Tag,
};
use std::sync::{LazyLock, Mutex};

/// The block.
pub const BLOCK: &str = "iceandfire:egginice";
/// Its block entity's type (`IafTileEntityRegistry.EGG_IN_ICE`).
const KIND: &str = "iceandfire:egg_in_ice";

pub fn register(r: &mut dyn Registrar) {
    let kind = r.block_entity_type(KIND).blocks(&[BLOCK]).build();
    let _ = r.block_entity_part(&kind, EggInIce);
}

/// An egg frozen at `pos` of `dimension`, set by [`freeze`] once the block is there.
fn data(colour: u8, owner: u128) -> Compound {
    let mut c = Compound::new();
    c.insert("Color".into(), Tag::Byte(colour as i8));
    c.insert("Age".into(), Tag::Int(0));
    if owner != 0 {
        c.insert("OwnerUUID".into(), Tag::IntArray(egg::uuid_ints(owner).to_vec()));
    }
    c
}

fn int(c: &Compound, key: &str) -> i32 {
    match c.get(&key.into()) {
        Some(Tag::Int(v)) => *v,
        Some(Tag::Byte(v)) => *v as i32,
        Some(Tag::Short(v)) => *v as i32,
        _ => 0,
    }
}

fn owner_of(c: &Compound) -> u128 {
    match c.get(&"OwnerUUID".into()) {
        Some(Tag::IntArray(v)) if v.len() == 4 => {
            ((v[0] as u32 as u128) << 96) | ((v[1] as u32 as u128) << 64) | ((v[2] as u32 as u128) << 32) | (v[3] as u32 as u128)
        }
        _ => 0,
    }
}

/// `updateEggCondition` for an ice egg in a water block: the block takes the egg's place, with its
/// colour and owner. True when it did (the caller removes the egg).
pub fn freeze(host: &mut dyn ServerHost, dimension: &str, pos: [i32; 3], colour: u8, owner: u128) -> bool {
    let Some(level) = host.level(dimension) else { return false };
    let Some(id) = host.block_state_id(BLOCK) else { return false };
    if level.set_block(host, pos, id, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS).is_err() {
        return false;
    }
    if let Some(be) = host.block_entity(level, pos) {
        let _ = be.merge_data(host, data(colour, owner));
    }
    true
}

/// Hatchings due, done at the end of the tick: the block entity's tick can't change its level.
static HATCHING: LazyLock<Mutex<Vec<(String, [i32; 3], u8, u128)>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// Each server tick's end: the eggs that came of age hatch.
pub fn tick_end(host: &mut dyn ServerHost) {
    let due = std::mem::take(&mut *HATCHING.lock().unwrap_or_else(|p| p.into_inner()));
    for (dimension, pos, colour, owner) in due {
        let Some(level) = host.level(&dimension) else { continue };
        let at = [pos[0] as f64 + 0.5, pos[1] as f64 + 1.0, pos[2] as f64 + 0.5];
        // `EnumDragonEgg` 4 to 7 are the ice colours, the dragon's variants 0 to 3.
        let variant = colour.saturating_sub(4).min(3);
        let male = (pos[0].wrapping_mul(31) ^ pos[2].wrapping_mul(17) ^ pos[1]) & 1 == 0;
        egg::summon_baby(host, &dimension, at, DragonKind::Ice, variant, owner, male);
        // `level.destroyBlock(pos, false)`: the ice breaks without drops, then water.
        let _ = level.destroy_block(host, pos, false, None, false);
        if let Some(water) = host.block_state_id("minecraft:water") {
            let _ = level.set_block(host, pos, water, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
        }
    }
}

/// When the server stops.
pub fn forget_all() {
    HATCHING.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// The egg model as `renderFrozen` leaves Egg1 before its rocking: turned over.
static MODEL: LazyLock<Mutex<Option<ModelPart>>> = LazyLock::new(|| Mutex::new(None));

struct EggInIce;

#[mod_api::horizon_part]
impl BlockPart for EggInIce {
    /// `playerWillDestroy`: the egg comes back out above the block, with its owner.
    fn on_destroyed_by_player(&self, host: &mut dyn ServerHost, event: &mut OnDestroyedByPlayerEvent<'_>) -> Option<bool> {
        let dimension = host.dimension().to_string();
        let level = host.level(&dimension)?;
        let be = host.block_entity(level, event.pos)?;
        let nbt = be.data(&*host)?;
        if nbt.get(&"Color".into()).is_none() {
            return None;
        }
        let colour = int(&nbt, "Color").clamp(0, 11) as u8;
        let owner = owner_of(&nbt);
        // `spawnEgg` puts it one block up, and it falls into the place the block leaves. The
        // port's egg has no gravity (`NoAI`), so it is put where it lands.
        let at = [event.pos[0] as f64 + 0.5, event.pos[1] as f64, event.pos[2] as f64 + 0.5];
        egg::summon_egg(host, &dimension, at, colour, owner);
        None
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for EggInIce {
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if event.block == BLOCK {
            event.ticks = true;
        }
    }

    /// `tickEgg`: a tick older; at `dragonEggTime` with a colour, the hatching.
    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let nbt = &mut event.entity.nbt;
        let age = int(nbt, "Age") + 1;
        nbt.insert("Age".into(), Tag::Int(age));
        let has_colour = nbt.get(&"Color".into()).is_some();
        if age >= HATCH_TICKS && has_colour && int(nbt, "Hatched") == 0 {
            nbt.insert("Hatched".into(), Tag::Byte(1));
            let colour = int(nbt, "Color").clamp(0, 11) as u8;
            let owner = owner_of(nbt);
            let dimension = host.dimension().to_string();
            HATCHING.lock().unwrap_or_else(|p| p.into_inner()).push((dimension, event.pos, colour, owner));
        }
        // The client draws the colour: synced when the block first ticks with one.
        if has_colour && int(nbt, "Shown") == 0 {
            nbt.insert("Shown".into(), Tag::Byte(1));
            host.block_entity_sync(event.pos);
        }
        *event.reply = BlockEntityTickReply::Changed;
    }

    /// `getUpdateTag`: the colour the client draws.
    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        let mut tag = Compound::new();
        if let Some(c) = event.entity.nbt.get(&"Color".into()) {
            tag.insert("Color".into(), c.clone());
        }
        Some(tag)
    }

    /// `RenderEggInIce`: the egg of its colour, 0.8 down from the block's corner moved to its middle,
    /// turned over and rocking (`walk` and `flap`, speed 0.3, degree 0.1, over the ticks).
    fn block_entity_submit(&self, _host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        let Some(Tag::Byte(colour)) = event.entity.nbt.get(&"Color".into()) else { return };
        let colour = (*colour as i32).clamp(0, 11) as usize;
        let draw = &mut *event.draw;
        // In f64: the world's time is too big for an f32 to keep the fraction.
        let t = draw.game_time() as f64 + draw.partial() as f64;
        let mut model = MODEL.lock().unwrap_or_else(|p| p.into_inner());
        let model = model.get_or_insert_with(|| tabula::build(&egg::EGG_PARTS, &egg::EGG_POSE, 64, 32));
        let mut pose = egg::EGG_POSE.to_vec();
        // walk(Egg1, 0.3, 0.1, invert, offset 1) and flap(Egg1, 0.3, 0.1, offset 0) on top of −180°.
        pose[0][3] = -std::f32::consts::PI - ((t * 0.3 + 1.0).cos() * 0.1) as f32;
        pose[0][5] = ((t * 0.3).cos() * 0.1) as f32;
        tabula::apply(model, &pose);
        draw.push();
        draw.translate([0.5, -0.8, 0.5]);
        let _ = draw.model_part(model, &format!("iceandfire:entity/dragon_egg/egg_{}", COLOURS[colour]), 0xFFFFFF);
        draw.pop();
    }
}
