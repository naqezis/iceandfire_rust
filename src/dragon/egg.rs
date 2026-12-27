//! Dragon eggs (`EntityDragonEgg`, `ItemDragonEgg`): placed from the egg item, incubated where
//! its kind needs (a fire egg in a flame, a lightning egg under rain), and hatched after Ice and
//! Fire's `dragonEggTime` into a tamed baby dragon of its colour, owned by the player who placed
//! it. An ice egg doesn't incubate itself: in a water block it freezes into the egg-in-ice block
//! (`crate::egg_in_ice`), which hatches it.
//!
//! The egg is a living type of the mod's content copying the wolf (`dragon_egg.json`), with no
//! AI and invulnerable, so a fire egg can sit in its fire; a player's hit breaks it back into
//! its item. Its colour, age and owner are an attachment, synced so the client draws the right
//! egg and wobbles it while it incubates.
use super::DragonKind;
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentType, BlockClick, Compound, EntityRef, Holder, Identifier, ItemStack, ServerHost, Tag,
};

/// The egg's entity type.
pub const EGG_TYPE: &str = "iceandfire:dragon_egg";
/// The twelve egg colours, in `EnumDragonEgg` order: four of each kind, fire, ice, lightning.
pub const COLOURS: [&str; 12] = [
    "red", "green", "bronze", "gray", "blue", "white", "sapphire", "silver", "electric", "amythest", "copper", "black",
];
/// Ticks of incubation an egg needs (`IafConfig.dragonEggTime`).
pub const HATCH_TICKS: i32 = 7200;

pub fn kind_of(colour: u8) -> (DragonKind, u8) {
    let kind = match colour / 4 {
        0 => DragonKind::Fire,
        1 => DragonKind::Ice,
        _ => DragonKind::Lightning,
    };
    (kind, colour % 4)
}

/// An egg: its colour, how long it has incubated, who placed it, and whether it is warm now.
#[derive(Clone, Debug, PartialEq)]
pub struct EggData {
    pub ready: u8,
    pub colour: u8,
    pub age: i32,
    pub owner: u128,
    pub warm: bool,
}

fn new_egg() -> EggData {
    EggData { ready: 0, colour: 0, age: 0, owner: 0, warm: false }
}

fn encode(d: &EggData) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    c.insert("ready".into(), Tag::Byte(d.ready as i8));
    c.insert("colour".into(), Tag::Byte(d.colour as i8));
    c.insert("age".into(), Tag::Int(d.age));
    c.insert("owner".into(), Tag::IntArray(uuid_ints(d.owner).to_vec()));
    c.insert("warm".into(), Tag::Byte(d.warm as i8));
    Ok(c)
}

fn decode(c: &Compound) -> Result<EggData, AttachmentError> {
    let int = |k: &str| match c.get(&k.into()) {
        Some(Tag::Int(v)) => *v,
        Some(Tag::Byte(v)) => *v as i32,
        _ => 0,
    };
    let owner = match c.get(&"owner".into()) {
        Some(Tag::IntArray(v)) if v.len() == 4 => ints_uuid([v[0], v[1], v[2], v[3]]),
        _ => 0,
    };
    Ok(EggData {
        ready: int("ready") as u8,
        colour: int("colour").clamp(0, 11) as u8,
        age: int("age").max(0),
        owner,
        warm: int("warm") != 0,
    })
}

pub static EGG: AttachmentType<EggData> = AttachmentType {
    namespace: "iceandfire",
    name: "dragon_egg",
    default: new_egg,
    codec: Some(AttachmentCodec { encode, decode }),
    copy_on_death: false,
    sync: true,
};

/// A UUID as the four ints Minecraft saves it as, most significant first.
pub fn uuid_ints(u: u128) -> [i32; 4] {
    [(u >> 96) as i32, (u >> 64) as i32, (u >> 32) as i32, u as i32]
}

fn ints_uuid(v: [i32; 4]) -> u128 {
    ((v[0] as u32 as u128) << 96) | ((v[1] as u32 as u128) << 64) | ((v[2] as u32 as u128) << 32) | (v[3] as u32 as u128)
}

fn item_id(host: &dyn ServerHost, stack: &ItemStack) -> String {
    stack.item().id(host)
}

/// A player used an item on a block: a dragon egg item places its egg on the clicked face
/// (`ItemDragonEgg.useOn`). True when it did, and the click is spent.
pub fn place(host: &mut dyn ServerHost, click: &BlockClick<'_>) -> bool {
    let Some(stack) = click.stack else { return false };
    let id = item_id(host, stack);
    let Some(colour) = id
        .strip_prefix("iceandfire:dragonegg_")
        .and_then(|c| COLOURS.iter().position(|x| *x == c))
    else {
        return false;
    };
    let face = click.hit.face;
    let at = [click.pos[0] + face[0], click.pos[1] + face[1], click.pos[2] + face[2]];
    let dimension = click.dimension.key().id();
    let Some(player) = host.player(click.player) else { return false };
    let Some(creative) = player.is_creative(&*host) else { return false };
    let centre = [at[0] as f64 + 0.5, at[1] as f64, at[2] as f64 + 0.5];
    let Some(id) = summon_egg(host, dimension, centre, colour as u8, click.player) else { return false };
    if !creative && !host.living(player.entity()).is_some_and(|living| {
        matches!(living.set_hand_item(host, click.hand, stack.clone().shrink(1)), Ok(true))
    }) {
        undo_spawn(host, id);
        return false;
    }
    true
}

/// Roll back a new entity when the corresponding block, item or attachment write fails.
pub(crate) fn undo_spawn(host: &mut dyn ServerHost, id: u32) {
    if let Some(entity) = host.entity(id) {
        let _ = entity.discard(host);
    }
}

/// An egg of `colour` owned by `owner` (0 for none) at `at`: still, invulnerable, silent, kept.
pub fn summon_egg(host: &mut dyn ServerHost, dimension: &str, at: [f64; 3], colour: u8, owner: u128) -> Option<u32> {
    let mut nbt = Compound::new();
    nbt.insert("NoAI".into(), Tag::Byte(1));
    nbt.insert("Invulnerable".into(), Tag::Byte(1));
    nbt.insert("Silent".into(), Tag::Byte(1));
    nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
    let egg = host.summon(dimension, EGG_TYPE, at, nbt)?;
    let data = EggData { ready: 1, colour: colour.min(11), age: 0, owner, warm: false };
    if EGG.set(host, Holder::Entity(egg), data).is_err() {
        undo_spawn(host, egg);
        return None;
    }
    Some(egg)
}

/// The first server tick rolls the hatchling's sex, independently of the nest location.
pub fn summon_baby(host: &mut dyn ServerHost, dimension: &str, at: [f64; 3], kind: DragonKind, variant: u8, owner: u128) -> Option<u32> {
    host.summon(dimension, kind.entity_type(), at, hatchling_nbt(variant, owner))
}

fn hatchling_nbt(variant: u8, owner: u128) -> Compound {
    let mut nbt = Compound::new();
    if owner != 0 {
        nbt.insert("Owner".into(), Tag::IntArray(uuid_ints(owner).to_vec()));
    }
    nbt.insert(
        "Tags".into(),
        Tag::List(vec![
            Tag::String(format!("iaf_variant_{variant}").as_str().into()),
            Tag::String("iaf_age_0".into()),
        ]),
    );
    nbt
}

/// One in 500 (`getRandom().nextInt(500) == 0`), from a small generator of its own.
fn one_in_500() -> bool {
    use std::sync::atomic::{AtomicU64, Ordering};
    static RNG: AtomicU64 = AtomicU64::new(0x2545_F491_4F6C_DD1D);
    let mut x = RNG.load(Ordering::Relaxed);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    RNG.store(x, Ordering::Relaxed);
    (x >> 11) % 500 == 0
}

/// Whether the block an egg of `kind` sits in keeps it warm. An ice egg never is: it freezes.
fn warm(host: &mut dyn ServerHost, entity: EntityRef, kind: DragonKind) -> bool {
    let Some(level) = entity.level(host) else { return false };
    let Some(pos) = entity.block_position(host) else { return false };
    let block = level
        .block_state(host, pos)
        .and_then(|s| host.block_state_string(s))
        .unwrap_or_default();
    let name = block.split('[').next().unwrap_or("");
    match kind {
        // BlockState.isBurning: a flame or lava around it.
        DragonKind::Fire => {
            matches!(name, "minecraft:fire" | "minecraft:soul_fire" | "minecraft:lava")
                || (matches!(name, "minecraft:campfire" | "minecraft:soul_campfire") && block.contains("lit=true"))
        }
        DragonKind::Ice => false,
        DragonKind::Lightning => {
            let above = [pos[0], pos[1] + 1, pos[2]];
            level.can_see_sky(host, above).unwrap_or(false)
                && (level.is_raining_at(host, pos).unwrap_or(false) || level.is_raining_at(host, above).unwrap_or(false))
        }
    }
}

/// One tick of an egg: incubate it, and hatch it when it is time.
pub fn tick(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let Ok(mut data) = EGG.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 {
        // An egg summoned by command: a red one with no owner.
        data.ready = 1;
        let _ = EGG.set(host, Holder::Entity(id), data.clone());
    }
    let (kind, variant) = kind_of(data.colour);
    if kind == DragonKind::Ice {
        // In a water block (not a waterlogged one), one chance in 500 to freeze into the block.
        if let (Some(level), Some(pos)) = (entity.level(host), entity.block_position(host)) {
            let block = level.block_state(host, pos).and_then(|s| host.block_state_string(s)).unwrap_or_default();
            if block.split('[').next() == Some("minecraft:water") && one_in_500()
                && crate::egg_in_ice::freeze(host, level, pos, data.colour, data.owner, entity)
            {
                return;
            }
        }
    }
    let is_warm = warm(host, entity, kind);
    let changed = is_warm != data.warm;
    data.warm = is_warm;
    if is_warm {
        data.age = data.age.saturating_add(1);
    }
    if data.age > HATCH_TICKS {
        hatch(host, entity, &data, kind, variant);
        return;
    }
    // Its age is its data: written every tick it incubates (a few eggs, small data).
    if changed || is_warm {
        let _ = EGG.set(host, Holder::Entity(id), data);
    }
}

fn hatch(host: &mut dyn ServerHost, egg: EntityRef, data: &EggData, kind: DragonKind, variant: u8) {
    let Some(pos) = egg.block_position(host) else { return };
    let Some(level) = egg.level(host) else { return };
    let dimension = level.dimension_id();
    let at = [pos[0] as f64 + 0.5, pos[1] as f64 + 1.0, pos[2] as f64 + 0.5];
    let Some(id) = summon_baby(host, dimension, at, kind, variant, data.owner) else { return };
    if !egg.discard(host) {
        undo_spawn(host, id);
        return;
    }
    let at_egg = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
    match kind {
        DragonKind::Lightning => {
            let _ = level.strike_lightning(host, at_egg, true);
        }
        DragonKind::Fire => {
            let _ = level.play_sound(host, "minecraft:block.fire.extinguish", at_egg, mod_api::SoundSource::Neutral, 2.5, 1.0);
        }
        DragonKind::Ice => {}
    }
    let _ = level.play_sound(host, "iceandfire:egg_hatch", at_egg, mod_api::SoundSource::Neutral, 2.5, 1.0);
}

/// A player hit an egg: it breaks back into its item (`EntityDragonEgg.hurt`).
pub fn break_egg(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let colour = EGG.get(host, Holder::Entity(id)).map(|d| d.colour).unwrap_or(0) as usize;
    let item = format!("iceandfire:dragonegg_{}", COLOURS[colour.min(11)]);
    if let (Some(level), Some(pos)) = (entity.level(host), entity.position(host))
        && let Ok(id) = Identifier::parse(&item)
        && let Some(key) = host.item_key(&id)
        && let Some(stack) = ItemStack::new(key, 1)
        && let Ok(Some(drop)) = level.spawn_item(host, pos[0], pos[1] + 0.2, pos[2], stack, 10)
    {
        if !entity.discard(host) {
            let _ = drop.discard(host);
        }
    }
}

// ---- drawing ----------------------------------------------------------------------------------

use crate::tabula::PartDef;

/// `ModelDragonEgg`: four boxes on a 64x32 texture, Egg1 the root at 19.6 texels.
pub static EGG_PARTS: [PartDef; 4] = [
    PartDef { name: "Egg1", parent: -1, tex: [0, 12], mirror: false, inflate: 0.0, origin: [-3.0, -2.8, -3.0], size: [6.0, 6.0, 6.0] },
    PartDef { name: "Egg3", parent: 0, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-2.5, -4.6, -2.5], size: [5.0, 5.0, 5.0] },
    PartDef { name: "Egg4", parent: 1, tex: [28, 16], mirror: false, inflate: 0.0, origin: [-2.0, -4.8, -2.0], size: [4.0, 4.0, 4.0] },
    PartDef { name: "Egg2", parent: 0, tex: [22, 2], mirror: false, inflate: 0.0, origin: [-2.5, -0.6, -2.5], size: [5.0, 5.0, 5.0] },
];
pub static EGG_POSE: [crate::tabula::Pose; 4] = [
    [0.0, 19.6, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, -0.9, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hatchlings_keep_their_variant_and_owner_but_roll_their_own_sex() {
        let owner = 0xf0f0_1234_5678_9000_aabb_ccdd_eeff_1122;
        let nbt = hatchling_nbt(3, owner);
        assert_eq!(nbt.get(&"Owner".into()), Some(&Tag::IntArray(uuid_ints(owner).to_vec())));
        let Some(Tag::List(tags)) = nbt.get(&"Tags".into()) else { panic!("missing hatchling tags") };
        assert!(tags.contains(&Tag::String("iaf_age_0".into())));
        assert!(tags.contains(&Tag::String("iaf_variant_3".into())));
        assert!(!tags.iter().any(|t| matches!(t, Tag::String(s) if s.to_string().is_ok_and(|s| s.starts_with("iaf_male_")))));
        assert!(!hatchling_nbt(0, 0).contains_key(&"Owner".into()));
    }
}
