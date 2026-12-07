//! What the myrmex trade (`MyrmexTrades`): per caste and colour five offers of the first level
//! and three of the second (`EntityMyrmexBase.populateTradeData`), priced in their colour's resin.
use super::Caste;
use mod_api::{Compound, Tag};

/// Who pays what: `Resin` is the myrmex's own resin, `Desert` always the desert one (the jungle
/// queen's emerald and diamond, `ItemsForDesertResinTrade` in the jungle list).
#[derive(Clone, Copy)]
enum Price {
    Resin,
    Desert,
}

/// One listing.
#[derive(Clone, Copy)]
enum Listing {
    /// `*ResinForItemsTrade(item, count, maxUses, xp)`: `count` of `item` for one resin.
    ResinFor(&'static str, i32, i32, i32),
    /// `ItemsFor*ResinTrade(item, price, count, maxUses, xp)`: `count` of `item` for `price` resin.
    ItemsFor(&'static str, i32, i32, i32, i32, Price),
    /// `ItemsFor*ResinTrade(createEgg(colour, ordinal), price, 1, maxUses, xp)`: an egg.
    Egg(i32, i32, i32, i32),
}

use Listing::{Egg, ItemsFor, ResinFor};
use Price::{Desert, Resin};

/// (first level, second level) of a caste and colour.
fn lists(caste: Caste, jungle: bool) -> (Vec<Listing>, Vec<Listing>) {
    match (caste, jungle) {
        (Caste::Worker, false) => (
            vec![
                ResinFor("minecraft:dirt", 64, 1, 5),
                ResinFor("minecraft:sand", 64, 1, 5),
                ItemsFor("minecraft:dead_bush", 2, 8, 5, 2, Resin),
                ResinFor("minecraft:bone", 10, 1, 1),
            ],
            vec![
                ItemsFor("minecraft:iron_ore", 1, 6, 3, 2, Resin),
                ResinFor("minecraft:sugar", 15, 2, 1),
                ItemsFor("minecraft:stick", 1, 64, 5, 2, Resin),
                ItemsFor("minecraft:copper_nugget", 1, 4, 12, 10, Resin),
            ],
        ),
        (Caste::Worker, true) => (
            vec![
                ResinFor("minecraft:dirt", 64, 1, 5),
                ItemsFor("minecraft:melon_slice", 1, 20, 3, 1, Resin),
                ItemsFor("minecraft:jungle_leaves", 1, 64, 5, 1, Resin),
                ResinFor("minecraft:bone", 10, 1, 5),
            ],
            vec![
                ItemsFor("minecraft:gold_ore", 2, 15, 3, 2, Resin),
                ResinFor("minecraft:sugar", 15, 2, 3),
                ItemsFor("minecraft:stick", 1, 64, 5, 2, Resin),
                ItemsFor("minecraft:copper_nugget", 1, 4, 12, 10, Resin),
            ],
        ),
        (Caste::Soldier, jungle) => (
            vec![
                ResinFor("minecraft:bone", 7, 1, 3),
                ResinFor("minecraft:feather", 16, 3, 3),
                ResinFor("minecraft:gunpowder", 5, 1, 4),
                if jungle {
                    ItemsFor("minecraft:egg", 1, 4, 6, 2, Resin)
                } else {
                    ItemsFor("minecraft:rabbit", 1, 3, 6, 2, Resin)
                },
                ResinFor("minecraft:iron_nugget", 4, 1, 4),
                ItemsFor("minecraft:chicken", 2, 2, 12, 7, Resin),
                if jungle {
                    ItemsFor("iceandfire:silver_nugget", 1, 4, 12, 15, Resin)
                } else {
                    ItemsFor("iceandfire:silver_nugget", 4, 1, 12, 15, Resin)
                },
            ],
            vec![
                if jungle {
                    ItemsFor("minecraft:rotten_flesh", 1, 15, 6, 2, Resin)
                } else {
                    ItemsFor("minecraft:cactus", 1, 15, 6, 2, Resin)
                },
                ItemsFor("minecraft:gold_nugget", 1, 4, 6, 2, Resin),
                ItemsFor("iceandfire:troll_tusk", 6, 1, 4, 2, Resin),
                ResinFor("iceandfire:dragonbone", 6, 2, 3),
            ],
        ),
        (Caste::Sentinel, _) => (
            vec![
                ResinFor("minecraft:spider_eye", 10, 2, 3),
                ResinFor("minecraft:poisonous_potato", 2, 1, 2),
                ResinFor("minecraft:pufferfish", 4, 2, 4),
            ],
            vec![
                ItemsFor("minecraft:redstone", 2, 5, 5, 1, Resin),
                ItemsFor("minecraft:porkchop", 2, 3, 12, 4, Resin),
                ItemsFor("minecraft:beef", 2, 3, 12, 4, Resin),
                ItemsFor("minecraft:mutton", 2, 3, 12, 4, Resin),
                ItemsFor("minecraft:skeleton_skull", 15, 1, 2, 1, Resin),
            ],
        ),
        (Caste::Royal, _) => (
            vec![
                ItemsFor("iceandfire:manuscript", 1, 3, 5, 1, Resin),
                ItemsFor("iceandfire:wither_shard", 3, 1, 3, 1, Resin),
                ItemsFor("minecraft:emerald", 10, 1, 3, 1, Resin),
                ItemsFor("minecraft:quartz", 2, 4, 3, 1, Resin),
            ],
            vec![
                ItemsFor("minecraft:golden_carrot", 3, 1, 2, 1, Resin),
                ItemsFor("minecraft:magma_cream", 5, 1, 3, 1, Resin),
                ItemsFor("minecraft:gold_ingot", 3, 1, 5, 1, Resin),
                ItemsFor("iceandfire:silver_ingot", 3, 1, 5, 1, Resin),
                ItemsFor("minecraft:copper_ingot", 2, 2, 3, 1, Resin),
                ItemsFor("minecraft:ender_pearl", 8, 1, 5, 1, Resin),
                ItemsFor("minecraft:rabbit_foot", 3, 1, 5, 1, Resin),
            ],
        ),
        (Caste::Queen, jungle) => (
            vec![Egg(0, 10, 10, 1), Egg(1, 20, 8, 1), Egg(2, 30, 5, 1), Egg(3, 40, 3, 1)],
            vec![
                Egg(4, 60, 2, 1),
                ItemsFor("minecraft:emerald", 15, 1, 9, 1, if jungle { Desert } else { Resin }),
                ItemsFor("minecraft:diamond", 25, 1, 9, 1, if jungle { Desert } else { Resin }),
            ],
        ),
    }
}

fn resin(jungle: bool) -> &'static str {
    if jungle { "iceandfire:myrmex_jungle_resin" } else { "iceandfire:myrmex_desert_resin" }
}

fn stack(id: &str, count: i32) -> Compound {
    let mut c = Compound::new();
    c.insert("id".into(), Tag::String(id.into()));
    c.insert("count".into(), Tag::Int(count));
    c
}

/// A myrmex egg of `jungle`'s colour hatching caste `ordinal` (`createEgg`): its `EggOrdinal`, and
/// the queen's glint (`ItemMyrmexEgg.isFoil`).
pub fn egg_stack(jungle: bool, ordinal: i32, count: i32) -> Compound {
    let id = if jungle { "iceandfire:myrmex_jungle_egg" } else { "iceandfire:myrmex_desert_egg" };
    let mut c = stack(id, count);
    let mut components = Compound::new();
    let mut data = Compound::new();
    data.insert("EggOrdinal".into(), Tag::Int(ordinal));
    components.insert("minecraft:custom_data".into(), Tag::Compound(data));
    if ordinal == 4 {
        components.insert("minecraft:enchantment_glint_override".into(), Tag::Byte(1));
    }
    c.insert("components".into(), Tag::Compound(components));
    c
}

/// `new MerchantOffer(buy, sell, maxUses, xp, 0.05F)` as the merchant's `Offers` keep it.
fn offer(buy: Compound, sell: Compound, max_uses: i32, xp: i32) -> Tag {
    let mut o = Compound::new();
    o.insert("buy".into(), Tag::Compound(buy));
    o.insert("sell".into(), Tag::Compound(sell));
    o.insert("uses".into(), Tag::Int(0));
    o.insert("maxUses".into(), Tag::Int(max_uses));
    o.insert("rewardExp".into(), Tag::Byte(1));
    o.insert("xp".into(), Tag::Int(xp));
    o.insert("priceMultiplier".into(), Tag::Float(0.05f32.to_bits()));
    o.insert("specialPrice".into(), Tag::Int(0));
    o.insert("demand".into(), Tag::Int(0));
    Tag::Compound(o)
}

fn make(l: Listing, jungle: bool) -> Tag {
    match l {
        ResinFor(item, count, max_uses, xp) => offer(stack(item, count), stack(resin(jungle), 1), max_uses, xp),
        ItemsFor(item, price, count, max_uses, xp, p) => {
            let currency = match p {
                Resin => resin(jungle),
                Desert => resin(false),
            };
            offer(stack(currency, price), stack(item, count), max_uses, xp)
        }
        Egg(ordinal, price, max_uses, xp) => offer(stack(resin(jungle), price), egg_stack(jungle, ordinal, 1), max_uses, xp),
    }
}

/// `populateTradeData`: five different first-level offers (all when there are no more than five)
/// in ascending order, then three different second-level ones in the order drawn. `next` draws
/// `nextInt(bound)`.
pub fn roll(caste: Caste, jungle: bool, next: &mut dyn FnMut(i32) -> i32) -> Compound {
    let (first, second) = lists(caste, jungle);
    let mut recipes = Vec::new();
    if first.len() > 5 {
        let mut picked: Vec<usize> = Vec::new();
        while picked.len() < 5 {
            let i = next(first.len() as i32) as usize;
            if !picked.contains(&i) {
                picked.push(i);
            }
        }
        picked.sort_unstable();
        recipes.extend(picked.into_iter().map(|i| make(first[i], jungle)));
    } else {
        recipes.extend(first.iter().map(|l| make(*l, jungle)));
    }
    let n = second.len() as i32;
    let i = next(n);
    let mut j = next(n);
    let mut tries = 0;
    while j == i && tries < 100 {
        j = next(n);
        tries += 1;
    }
    let mut k = next(n);
    tries = 0;
    while (k == i || k == j) && tries < 100 {
        k = next(n);
        tries += 1;
    }
    for x in [i, j, k] {
        recipes.push(make(second[x as usize], jungle));
    }
    let mut offers = Compound::new();
    offers.insert("Recipes".into(), Tag::List(recipes));
    offers
}
