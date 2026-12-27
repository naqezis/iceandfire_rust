//! The three dragons: fire, ice and lightning (`EntityDragonBase` and its subclasses).
//!
//! A dragon is a living type of the mod's content (`data/iceandfire/horizon/entity_type/`)
//! copying the wolf, so it keeps a tameable mob's owner, sitting and following. What makes it a
//! dragon lives in [`DragonData`], an attachment saved with the entity and synced to the
//! clients that see it: its colour, sex, age and what it is doing. [`server`] runs its growth
//! and flight; [`controls`] carries its rider's keys; [`client`] draws it with Ice and Fire's own
//! Tabula models.
pub mod breath;
mod breeding;
pub mod camera;
pub mod client;
pub mod controls;
pub mod egg;
pub mod grief;
pub mod anim;
pub mod charge;
pub mod corpse;
pub mod inventory;
pub mod life;
pub mod melee;
pub mod server;
pub mod shoulder;
pub mod tools;

use mod_api::{AttachmentCodec, AttachmentError, AttachmentType, Compound, Tag};

/// Which dragon.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragonKind {
    Fire,
    Ice,
    Lightning,
}

impl DragonKind {
    pub const ALL: [DragonKind; 3] = [DragonKind::Fire, DragonKind::Ice, DragonKind::Lightning];

    /// The entity type id.
    pub fn entity_type(self) -> &'static str {
        match self {
            DragonKind::Fire => "iceandfire:fire_dragon",
            DragonKind::Ice => "iceandfire:ice_dragon",
            DragonKind::Lightning => "iceandfire:lightning_dragon",
        }
    }

    pub fn of_type(id: &str) -> Option<DragonKind> {
        DragonKind::ALL.into_iter().find(|k| k.entity_type() == id)
    }

    /// The folder of its textures under `textures/entity/` (Ice and Fire keeps them in `textures/models/`).
    pub fn texture_folder(self) -> &'static str {
        match self {
            DragonKind::Fire => "firedragon",
            DragonKind::Ice => "icedragon",
            DragonKind::Lightning => "lightningdragon",
        }
    }

    /// Its four colours, in Ice and Fire's variant order (`EnumDragonTextures`).
    pub fn variants(self) -> [&'static str; 4] {
        match self {
            DragonKind::Fire => ["red", "green", "bronze", "gray"],
            DragonKind::Ice => ["blue", "white", "sapphire", "silver"],
            // Ice and Fire spells the purple one "amythest" in its texture names.
            DragonKind::Lightning => ["electric", "amythest", "copper", "black"],
        }
    }

    /// Its item names' word (`fire_dragon_blood`, `ice_dragon_heart`...).
    pub fn prefix(self) -> &'static str {
        match self {
            DragonKind::Fire => "fire",
            DragonKind::Ice => "ice",
            DragonKind::Lightning => "lightning",
        }
    }

    /// 0 fire, 1 ice, 2 lightning (Ice and Fire's `dragonType`).
    pub fn index(self) -> usize {
        match self {
            DragonKind::Fire => 0,
            DragonKind::Ice => 1,
            DragonKind::Lightning => 2,
        }
    }

    /// The sound prefix of its `sounds.json` events.
    pub fn sound_prefix(self) -> &'static str {
        match self {
            DragonKind::Fire => "iceandfire:firedragon",
            DragonKind::Ice => "iceandfire:icedragon",
            DragonKind::Lightning => "iceandfire:lightningdragon",
        }
    }
}

/// Ticks in a dragon's day of age (`EntityDragonBase.getAgeInDays`: AGE_TICKS / 24000).
pub const TICKS_PER_DAY: i32 = 24_000;
/// A dragon's size at the start and end of each of its five stages (`growth_stage_1..5`).
pub const GROWTH_STAGES: [[f32; 2]; 5] = [[1.0, 3.0], [3.0, 7.0], [7.0, 12.5], [12.5, 20.0], [20.0, 30.0]];

/// Bits of [`DragonData::flags`].
pub mod flag {
    pub const FLYING: u8 = 1;
    pub const HOVERING: u8 = 2;
    pub const SLEEPING: u8 = 4;
    pub const BREATHING: u8 = 8;
    pub const SITTING: u8 = 16;
    /// It has a home: its roost's, or one its owner gave it with the dragon staff.
    pub const HOME: u8 = 32;
    /// It doesn't age (`isAgingDisabled`): a roost's dragon, or one fed a sickly dragon meal.
    pub const AGELESS: u8 = 64;
    /// It dives at its target in the air (`isTackling`), which its renderer shows.
    pub const TACKLING: u8 = 128;
}

/// What the dragon is: saved with it and synced to the clients that track it.
#[derive(Clone, Debug, PartialEq)]
pub struct DragonData {
    /// 0 until the server first sets it up, then 1.
    pub ready: u8,
    /// 0 to 3, an index into [`DragonKind::variants`].
    pub variant: u8,
    pub male: bool,
    /// Age in ticks (`AGE_TICKS`).
    pub age_ticks: i32,
    /// [`flag`] bits.
    pub flags: u8,
    /// Where it lives: it flies back towards it and lands near it.
    pub home: [i32; 3],
    /// Its owner's order from the dragon staff (`getCommand`): 0 stand, 1 sit, 2 escort.
    pub command: u8,
    /// Its health when last saved: loading a wild one resets the wolf it copies to 8 health
    /// (`setTame(false, true)`), and this gives it back.
    pub health: f32,
    /// 0 to 100 (`getHunger`): 50 when it is made, one less every 3000 ticks, more as it eats.
    pub hunger: u8,
    /// Game time deadlines, so clients need no per-tick breeding updates.
    pub love_until: i64,
    pub breed_again_at: i64,
    /// Its armour pieces' ordinals, head, neck, body, tail (`getArmorOrdinal`, 0 for none):
    /// what its renderer draws over it.
    pub armor: [u8; 4],
    /// The banner it carries (`OFFHAND`), as the stack's saved data, for its renderer.
    pub banner: Option<Compound>,
    /// Its one-shot animation ([`anim`]; 0 for none), and a serial that changes with each new one so
    /// the client starts it over.
    pub anim: u8,
    pub anim_serial: u8,
    /// A dead dragon's body (`isModelDead`): 1, or 2 for its first 40 ticks (it lies down); and how
    /// far it is harvested (`getDeathStage`).
    pub dead: u8,
    pub death_stage: u8,
}

impl DragonData {
    pub fn age_days(&self) -> i32 {
        self.age_ticks / TICKS_PER_DAY
    }

    /// `EntityDragonBase.growDragon(1)` advances to the next whole day.
    fn grow_day(&mut self) {
        if !self.has(flag::AGELESS) {
            self.age_ticks = (self.age_days() + 1).saturating_mul(TICKS_PER_DAY);
        }
    }

    /// 1 to 5 (`getDragonStage`).
    pub fn stage(&self) -> i32 {
        match self.age_days() {
            d if d >= 100 => 5,
            d if d >= 75 => 4,
            d if d >= 50 => 3,
            d if d >= 25 => 2,
            _ => 1,
        }
    }

    /// Its size (`getRenderSize`): the model draws at a third of it.
    pub fn render_size(&self) -> f32 {
        let stage = (self.stage() - 1) as usize;
        let [lo, hi] = GROWTH_STAGES[stage];
        let step = (hi - lo) / 25.0;
        let days = self.age_days();
        if days > 125 {
            return lo + step * 25.0;
        }
        let factor = if stage > 0 { days - 25 * stage as i32 } else { days };
        lo + step * factor as f32
    }

    /// Its hitbox scale (`getScale`).
    pub fn hitbox_scale(&self) -> f32 {
        (self.render_size() * 0.35).min(7.0)
    }

    /// Its max health for its age (`updateAttributes`: 20 to 500 over 125 days, rounded).
    pub fn max_health(&self) -> f32 {
        let age = self.age_days().min(125) as f32;
        let (min, max) = (500.0 * 0.04, 500.0);
        (min + (max - min) / 125.0 * age).round()
    }

    pub fn has(&self, bit: u8) -> bool {
        self.flags & bit != 0
    }

    pub fn set(&mut self, bit: u8, on: bool) {
        if on {
            self.flags |= bit;
        } else {
            self.flags &= !bit;
        }
    }
}

fn new_data() -> DragonData {
    DragonData {
        ready: 0,
        variant: 0,
        male: false,
        age_ticks: 0,
        flags: 0,
        home: [0, 0, 0],
        command: 0,
        health: 0.0,
        hunger: 50,
        love_until: 0,
        breed_again_at: 0,
        armor: [0; 4],
        banner: None,
        anim: 0,
        anim_serial: 0,
        dead: 0,
        death_stage: 0,
    }
}

fn int(data: &Compound, key: &str) -> Option<i32> {
    match data.get(&key.into()) {
        Some(Tag::Int(v)) => Some(*v),
        Some(Tag::Byte(v)) => Some(*v as i32),
        _ => None,
    }
}

pub(crate) fn encode(d: &DragonData) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    c.insert("ready".into(), Tag::Byte(d.ready as i8));
    c.insert("variant".into(), Tag::Byte(d.variant as i8));
    c.insert("male".into(), Tag::Byte(d.male as i8));
    c.insert("age".into(), Tag::Int(d.age_ticks));
    c.insert("flags".into(), Tag::Byte(d.flags as i8));
    c.insert("home".into(), Tag::IntArray(d.home.to_vec()));
    c.insert("command".into(), Tag::Byte(d.command as i8));
    c.insert("health".into(), Tag::Float(d.health.to_bits()));
    c.insert("hunger".into(), Tag::Byte(d.hunger as i8));
    if d.love_until != 0 {
        c.insert("love_until".into(), Tag::Long(d.love_until));
    }
    if d.breed_again_at != 0 {
        c.insert("breed_again_at".into(), Tag::Long(d.breed_again_at));
    }
    c.insert("armor".into(), Tag::ByteArray(d.armor.to_vec()));
    if let Some(banner) = &d.banner {
        c.insert("banner".into(), Tag::Compound(banner.clone()));
    }
    if d.anim != 0 {
        c.insert("anim".into(), Tag::Byte(d.anim as i8));
    }
    c.insert("anim_n".into(), Tag::Byte(d.anim_serial as i8));
    if d.dead != 0 {
        c.insert("dead".into(), Tag::Byte(d.dead as i8));
        c.insert("death_stage".into(), Tag::Byte(d.death_stage as i8));
    }
    Ok(c)
}

pub(crate) fn decode(c: &Compound) -> Result<DragonData, AttachmentError> {
    let deadline = |key: &str| match c.get(&key.into()) {
        Some(Tag::Long(t)) => (*t).max(0),
        _ => 0,
    };
    let home = match c.get(&"home".into()) {
        Some(Tag::IntArray(v)) if v.len() == 3 => [v[0], v[1], v[2]],
        _ => [0, 0, 0],
    };
    Ok(DragonData {
        ready: int(c, "ready").unwrap_or(0) as u8,
        variant: (int(c, "variant").unwrap_or(0).clamp(0, 3)) as u8,
        male: int(c, "male").unwrap_or(0) != 0,
        age_ticks: int(c, "age").unwrap_or(0).max(0),
        flags: int(c, "flags").unwrap_or(0) as u8,
        home,
        command: int(c, "command").unwrap_or(0).clamp(0, 2) as u8,
        health: match c.get(&"health".into()) {
            Some(Tag::Float(bits)) => f32::from_bits(*bits),
            _ => 0.0,
        },
        // A dragon saved before it had hunger: as hungry as a new one.
        hunger: int(c, "hunger").unwrap_or(50).clamp(0, 100) as u8,
        love_until: deadline("love_until"),
        breed_again_at: deadline("breed_again_at"),
        armor: match c.get(&"armor".into()) {
            Some(Tag::ByteArray(v)) if v.len() == 4 => [v[0], v[1], v[2], v[3]].map(|o| o.min(8)),
            _ => [0; 4],
        },
        banner: match c.get(&"banner".into()) {
            Some(Tag::Compound(b)) => Some(b.clone()),
            _ => None,
        },
        anim: int(c, "anim").unwrap_or(0) as u8,
        anim_serial: int(c, "anim_n").unwrap_or(0) as u8,
        dead: int(c, "dead").unwrap_or(0).clamp(0, 2) as u8,
        death_stage: int(c, "death_stage").unwrap_or(0).clamp(0, 127) as u8,
    })
}

/// The dragon's data on its entity.
pub static DRAGON: AttachmentType<DragonData> = AttachmentType {
    namespace: "iceandfire",
    name: "dragon",
    default: new_data,
    codec: Some(AttachmentCodec { encode, decode }),
    copy_on_death: false,
    sync: true,
};
