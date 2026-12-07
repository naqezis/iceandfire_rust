//! Items' own tooltip lines (`Item.appendHoverText`), in their place after the name and before
//! the components' lines. The lines that need no stack data come from `tooltip_table.rs`, which
//! the content build writes from Ice and Fire's classes; these read the stack:
//! - a dragon skull: its kind, and its stage once it carries data (`ItemDragonSkull`);
//! - a hippogryph egg: the hippogryph it hatches (`ItemHippogryphEgg`, `EggOrdinal`);
//! - a myrmex egg: its caste, a queen's in light purple (`ItemMyrmexEgg`, `EggOrdinal`);
//! - a stone statue: what it was (`ItemStoneStatue`);
//! - earplugs on the first of April (`ItemModArmor`);
//! - a summoning crystal: the dragon bound to it, or how to bind one (`ItemSummoningCrystal`);
//! - a dragon horn with a dragon in it: its kind in its colour, its name, sex, stage and days
//!   (`ItemDragonHorn`).
use crate::tooltip_table::LINES;
use mod_api::{ClientHost, Compound, ItemPart, ItemStack, Registrar, Tag, Text, TooltipEvent};
use std::sync::Arc;

const GRAY: u32 = 0xAAAAAA;
const GREEN: u32 = 0x55FF55;
const LIGHT_PURPLE: u32 = 0xFF55FF;

/// `EnumHippogryphTypes`, in order.
const HIPPOGRYPHS: [&str; 10] = ["black", "brown", "gray", "chestnut", "creamy", "dark_brown", "white", "raptor", "alex", "dodo"];

/// `0xRRGGBB` as the tooltip's `rgba` packs it, opaque.
fn packed(rgb: u32) -> u32 {
    0xFF00_0000 | (rgb & 0xFF) << 16 | (rgb & 0xFF00) | (rgb >> 16 & 0xFF)
}

fn line(key: &str, rgb: u32) -> (Text, u32) {
    (Text::translate(key, Vec::new()), packed(rgb))
}

/// The stack's `minecraft:custom_data` (Ice and Fire's tag), if it has one.
fn custom_data(host: &dyn ClientHost, stack: &ItemStack) -> Option<Compound> {
    let nbt = stack.to_nbt(host)?;
    let Some(Tag::Compound(components)) = nbt.get(&"components".into()) else { return None };
    match components.get(&"minecraft:custom_data".into()) {
        Some(Tag::Compound(c)) => Some(c.clone()),
        _ => None,
    }
}

/// `CompoundTag.getInt`: 0 when missing or not a number.
fn int(data: &Compound, key: &str) -> i32 {
    match data.get(&key.into()) {
        Some(Tag::Int(v)) => *v,
        Some(Tag::Byte(v)) => *v as i32,
        Some(Tag::Short(v)) => *v as i32,
        Some(Tag::Long(v)) => *v as i32,
        _ => 0,
    }
}

/// `CompoundTag.getString`: empty when missing.
fn string(data: &Compound, key: &str) -> String {
    match data.get(&key.into()) {
        Some(Tag::String(s)) => s.to_string().unwrap_or_default(),
        _ => String::new(),
    }
}

/// Whether today is the first of April (UTC; Ice and Fire reads the local calendar).
fn april_first() -> bool {
    let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) else { return false };
    // Days since 1970 to a civil date (Howard Hinnant's `civil_from_days`).
    let z = (now.as_secs() / 86_400) as i64 + 719_468;
    let doe = z - z.div_euclid(146_097) * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    month == 4 && day == 1
}

/// Lines that need no stack data.
struct Lines(&'static [(&'static str, u32)]);

#[mod_api::horizon_part]
impl ItemPart for Lines {
    fn tooltip(&self, _: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        event.lines.extend(self.0.iter().map(|&(key, rgb)| line(key, rgb)));
    }
}

#[derive(Clone, Copy)]
enum Reads {
    /// A dragon skull of `fire`, `ice` or `lightning`.
    Skull(&'static str),
    HippogryphEgg,
    MyrmexEgg,
    Statue,
    Earplugs,
    /// A summoning crystal, with the name of its kind of dragon.
    Crystal(&'static str),
    Horn,
}

#[mod_api::horizon_part]
impl ItemPart for Reads {
    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        let data = custom_data(host, event.stack);
        let lines = &mut *event.lines;
        match *self {
            Reads::Skull(kind) => {
                lines.push(line(&format!("dragon.{kind}"), GRAY));
                if let Some(data) = &data {
                    let stage = Text::translate("dragon.stage", Vec::new()).append(Text::literal(format!(" {}", int(data, "Stage"))));
                    lines.push((stage, packed(GRAY)));
                }
            }
            Reads::HippogryphEgg => {
                let ordinal = data.as_ref().map_or(0, |d| int(d, "EggOrdinal")).clamp(0, HIPPOGRYPHS.len() as i32 - 1);
                lines.push(line(&format!("entity.iceandfire.hippogryph.{}", HIPPOGRYPHS[ordinal as usize]), GRAY));
            }
            Reads::MyrmexEgg => {
                let ordinal = data.as_ref().map_or(0, |d| int(d, "EggOrdinal"));
                let caste = match ordinal {
                    1 => "soldier",
                    2 => "royal",
                    3 => "sentinel",
                    4 => "queen",
                    _ => "worker",
                };
                lines.push(line(&format!("myrmex.caste_{caste}.name"), if ordinal == 4 { LIGHT_PURPLE } else { GRAY }));
            }
            Reads::Statue => {
                let Some(data) = &data else { return };
                let id = string(data, "IAFStoneStatueEntityID");
                let Some((ns, path)) = id.split_once(':') else { return };
                let key = if int(data, "IAFStoneStatuePlayerEntity") != 0 {
                    "entity.minecraft.player".to_string()
                } else {
                    format!("entity.{ns}.{}", path.replace('/', "."))
                };
                lines.push(line(&key, GRAY));
            }
            Reads::Earplugs => {
                if april_first() {
                    lines.push(line("item.iceandfire.air_pods.desc", GREEN));
                }
            }
            Reads::Horn => {
                let Some(data) = &data else { return };
                let Some(Tag::Compound(entity)) = data.get(&"EntityTag".into()) else { return };
                if entity.is_empty() {
                    return;
                }
                let (key, rgb) = match string(data, "DragonHornEntityID").as_str() {
                    "iceandfire:fire_dragon" => ("entity.iceandfire.fire_dragon", 0xAA0000),
                    "iceandfire:ice_dragon" => ("entity.iceandfire.ice_dragon", 0x5555FF),
                    "iceandfire:lightning_dragon" => ("entity.iceandfire.lightning_dragon", 0xAA00AA),
                    _ => return,
                };
                lines.push(line(key, rgb));
                let name = match crate::dragon::tools::saved_name(entity) {
                    Some(n) => Text::literal(n),
                    None => Text::translate("dragon.unnamed", Vec::new()),
                };
                lines.push((name, packed(GRAY)));
                // Its sex and age are the port's dragon data, which the horn keeps beside its save.
                let dragon = match data.get(&"IafDragon".into()) {
                    Some(Tag::Compound(d)) => Some(d.clone()),
                    _ => None,
                };
                let male = dragon.as_ref().is_some_and(|d| int(d, "male") != 0);
                let gender = Text::translate("dragon.gender", Vec::new())
                    .append(Text::literal(" "))
                    .append(Text::translate(if male { "dragon.gender.male" } else { "dragon.gender.female" }, Vec::new()));
                lines.push((gender, packed(GRAY)));
                let days = dragon.as_ref().map_or(0, |d| int(d, "age")) / 24000;
                let stage = match days {
                    d if d >= 100 => 5,
                    d if d >= 75 => 4,
                    d if d >= 50 => 3,
                    d if d >= 25 => 2,
                    _ => 1,
                };
                let age = Text::translate("dragon.stage", Vec::new())
                    .append(Text::literal(format!(" {stage} ")))
                    .append(Text::translate("dragon.days.front", Vec::new()))
                    .append(Text::literal(format!("{days} ")))
                    .append(Text::translate("dragon.days.back", Vec::new()));
                lines.push((age, packed(GRAY)));
            }
            Reads::Crystal(kind) => {
                let mut bound = false;
                if let Some(data) = &data {
                    for (key, value) in data.iter() {
                        if !key.to_string().is_ok_and(|k| k.contains("Dragon")) {
                            continue;
                        }
                        let Tag::Compound(dragon) = value else { continue };
                        let custom = string(dragon, "CustomName");
                        let name = if custom.is_empty() { Text::translate(format!("entity.iceandfire.{kind}_dragon"), Vec::new()) } else { Text::literal(custom) };
                        lines.push((Text::translate("item.iceandfire.summoning_crystal.bound", vec![name]), packed(GRAY)));
                        bound = true;
                    }
                }
                if !bound {
                    lines.push(line("item.iceandfire.summoning_crystal.desc_0", GRAY));
                    lines.push(line("item.iceandfire.summoning_crystal.desc_1", GRAY));
                }
            }
        }
    }
}

pub fn register(r: &mut dyn Registrar) {
    for &(id, lines) in LINES {
        let key = r.item_key(id);
        r.attach_item_part(key, "tooltip", Arc::new(Lines(lines)));
    }
    let reads = [
        ("iceandfire:dragon_skull_fire", Reads::Skull("fire")),
        ("iceandfire:dragon_skull_ice", Reads::Skull("ice")),
        ("iceandfire:dragon_skull_lightning", Reads::Skull("lightning")),
        ("iceandfire:hippogryph_egg", Reads::HippogryphEgg),
        ("iceandfire:myrmex_desert_egg", Reads::MyrmexEgg),
        ("iceandfire:myrmex_jungle_egg", Reads::MyrmexEgg),
        ("iceandfire:stone_statue", Reads::Statue),
        ("iceandfire:earplugs", Reads::Earplugs),
        ("iceandfire:summoning_crystal_fire", Reads::Crystal("fire")),
        ("iceandfire:summoning_crystal_ice", Reads::Crystal("ice")),
        ("iceandfire:summoning_crystal_lightning", Reads::Crystal("lightning")),
        ("iceandfire:dragon_horn", Reads::Horn),
    ];
    for (id, part) in reads {
        let key = r.item_key(id);
        r.attach_item_part(key, "tooltip", Arc::new(part));
    }
}
