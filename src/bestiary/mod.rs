//! The bestiary (`ItemBestiary`, `EnumBestiaryPages`): the kinds of pages a book holds in its
//! `custom_data` `Pages`, a new book's introduction, its tooltip and its screen; the lectern that
//! writes pages into it.
use mod_api::{
    ClientHost, Compound, HostSide, InteractionResult, InventoryTickEvent, ItemPart, ItemStack, Registrar, ServerHost,
    Tag, Text, TooltipEvent, UseItemEvent,
};
use std::sync::Arc;

pub mod lectern;
mod pages;
pub mod screen;

pub const BESTIARY: &str = "iceandfire:bestiary";
pub const MANUSCRIPT: &str = "iceandfire:manuscript";
pub const PAGE_SOUND: &str = "iceandfire:bestiary_page";

/// `EnumBestiaryPages`: each kind's name and its `pages`.
pub const KINDS: [(&str, i32); 27] = [
    ("introduction", 2),
    ("firedragon", 4),
    ("firedragonegg", 1),
    ("icedragon", 4),
    ("icedragonegg", 1),
    ("tameddragons", 3),
    ("materials", 2),
    ("alchemy", 1),
    ("dragonforge", 3),
    ("hippogryph", 1),
    ("gorgon", 1),
    ("pixie", 1),
    ("cyclops", 2),
    ("siren", 2),
    ("hippocampus", 2),
    ("deathworm", 3),
    ("cockatrice", 2),
    ("stymphalianbird", 1),
    ("troll", 2),
    ("myrmex", 4),
    ("amphithere", 2),
    ("seaserpent", 2),
    ("hydra", 2),
    ("dread_mobs", 1),
    ("lightningdragon", 5),
    ("lightningdragonegg", 1),
    ("ghost", 1),
];

/// A freshly crafted book can reach a lectern before its first inventory tick.
fn saved_pages(stack: &ItemStack) -> &[i32] {
    match crate::dragon::tools::custom_data_ref(stack).and_then(|data| data.get(&"Pages".into())) {
        Some(Tag::IntArray(v)) => v,
        _ => &[],
    }
}

fn pages_of(stack: &ItemStack) -> Vec<i32> {
    let mut pages = saved_pages(stack).to_vec();
    if !pages.contains(&0) {
        pages.insert(0, 0);
    }
    pages
}

/// The kinds a book's `Pages` name (`containedPages`), in the enum's order, each once.
pub fn kinds_of(pages: &[i32]) -> Vec<usize> {
    let mut kinds: Vec<usize> = pages.iter().filter_map(|&p| usize::try_from(p).ok()).filter(|&p| p < KINDS.len()).collect();
    kinds.sort_unstable();
    kinds.dedup();
    kinds
}

/// The stack with `pages` as its `Pages`.
fn with_pages(stack: &ItemStack, pages: Vec<i32>) -> Option<ItemStack> {
    let mut custom = crate::dragon::tools::custom_data_ref(stack).cloned().unwrap_or_default();
    custom.insert("Pages".into(), Tag::IntArray(pages));
    let mut patch = Compound::new();
    patch.insert("minecraft:custom_data".into(), Tag::Compound(custom));
    let mut out = stack.clone();
    out.apply_components(&patch).ok()?;
    Some(out)
}

/// `possiblePages`: the kinds the book doesn't have, in order.
fn missing(pages: &[i32]) -> Vec<i32> {
    (1..KINDS.len() as i32).filter(|i| !pages.contains(i)).collect()
}

struct BestiaryPart;

#[mod_api::horizon_part]
impl ItemPart for BestiaryPart {
    /// `inventoryTick`: add the introduction without discarding other pages or custom data.
    fn inventory_tick(&self, host: &mut dyn ServerHost, event: &mut InventoryTickEvent<'_>) {
        if saved_pages(event.stack).contains(&0) {
            return;
        }
        // The slot by `player_inventory_slots`' numbers.
        let slot = match event.slot {
            s @ 0..=35 => s as u32,
            s @ 100..=103 => (s - 64) as u32,
            -106 => 40,
            _ => return,
        };
        let Some(player) = host.players().acting_player() else { return };
        let Some(book) = with_pages(event.stack, pages_of(event.stack)) else { return };
        let _ = player.set_inventory_slot(host, slot, Some(book));
    }

    /// `use`: the book opens on the client; the click goes on (`PASS`).
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        if let HostSide::Client(client) = host {
            let pages = pages_of(event.stack);
            screen::open(client, kinds_of(&pages));
        }
        Some(InteractionResult::Pass)
    }

    /// `appendHoverText`: with shift down the kinds it holds, else how to see them.
    fn tooltip(&self, host: &dyn ClientHost, event: &mut TooltipEvent<'_>) {
        let pages = pages_of(event.stack);
        // `ChatFormatting.GRAY` as the tooltip's packed colour (opaque).
        const GRAY: u32 = 0xFFAA_AAAA;
        // `Screen.hasShiftDown`: GLFW's shift bit.
        if host.modifiers().bits & 1 != 0 {
            event.lines.push((Text::translate("bestiary.contains", Vec::new()), GRAY));
            for kind in kinds_of(&pages) {
                // `ChatFormatting.WHITE + "-"`: the dash white, the name grey.
                let line = Text::literal("\u{a7}f-").append(Text::translate(&format!("bestiary.{}", KINDS[kind].0), Vec::new()));
                event.lines.push((line, GRAY));
            }
        } else {
            event.lines.push((Text::translate("bestiary.hold_shift", Vec::new()), GRAY));
        }
    }
}

/// `IafVillagerRegistry`: the scribe, whose workstation (`SCRIBE_POI`) is the lectern in any of
/// its states, with the librarian's work sound and its trades as data
/// (`trade_set/scribe/level_1` to `level_5`).
pub fn scribe(event: &mut mod_api::RegisterVillagerProfessionsEvent<'_>) {
    use mod_api::{Identifier, PoiKey, ProfessionDefinition, ProfessionKey, ProfessionWorkstation, TradeSetKey};
    let id = |s: &str| Identifier::parse(s).ok();
    let (Some(key), Some(poi), Some(block), Some(sound)) =
        (id("iceandfire:scribe"), id("iceandfire:scribe"), id(lectern::LECTERN), id("minecraft:entity.villager.work_librarian"))
    else {
        return;
    };
    let trades = (1u8..=5).filter_map(|l| id(&format!("iceandfire:scribe/level_{l}")).map(|i| (l, TradeSetKey(i)))).collect();
    event.professions.register(ProfessionDefinition {
        key: ProfessionKey(key),
        workstations: vec![ProfessionWorkstation { poi: PoiKey(poi.clone()), block, properties: Vec::new() }],
        held_poi: vec![PoiKey(poi.clone())],
        acquirable_poi: vec![PoiKey(poi)],
        requested_items: Vec::new(),
        secondary_blocks: Vec::new(),
        work_sound: Some(sound),
        trades,
    });
}

pub fn register(r: &mut dyn Registrar) {
    let key = r.item_key(BESTIARY);
    r.attach_item_part(key, "bestiary", Arc::new(BestiaryPart));
    lectern::register(r);
}
