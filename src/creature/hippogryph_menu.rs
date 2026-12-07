//! A hippogryph's or hippocampus's saddle, chest, armour and fifteen chest slots
//! (`EntityHippogryph`'s `hippogryphInventory`, `ContainerHippogryph`, `GuiHippogryph`;
//! `EntityHippocampus`'s `inventory`, `HippocampusContainerMenu`, `GuiHippocampus`, laid out
//! alike): its owner opens them from a menu while sneaking with an empty hand, unless someone else
//! rides it. A hippocampus wears horse armour.
//!
//! The eighteen slots are kept in an attachment (Horizon's `AttachedItems`, saved and undone
//! with its transactions). What the hippogryph wears follows them (`refreshInventory`): a saddle
//! in the first, a chest in the second, armour in the third. Taking the chest away drops what the
//! fifteen held, and the hippogryph drops all eighteen when it dies.
//!
//! The menu is the game's three-row chest menu, which is as big as Ice and Fire's screen and has
//! its slots where Ice and Fire's are: the saddle, chest and armour down the first column and the
//! chest's fifteen in the last five; the three columns between take nothing, and the client
//! draws the hippogryph over them as Ice and Fire's screen does.
use super::hippogryph::{self, gear, ARMOR_ITEMS};
use super::{seen, CreatureData};
use mod_api::{
    AttachedItems, AttachmentType, ClientHost, EntityRef, GuiEntity, GuiEntityLook, GuiEntityView, Holder,
    ItemResource, LivingRef, PlayerRef, Registrar, ResourceHandler, ScreenRenderPostEvent, ServerHost, StackList,
    Text, Transaction, ENTITY_ITEMS, ITEM_STACKS,
};

/// The eighteen slots.
pub static ITEMS: AttachmentType<StackList<ItemResource>> = AttachmentType {
    namespace: "iceandfire",
    name: "hippogryph_items",
    default: Vec::new,
    codec: Some(ITEM_STACKS),
    copy_on_death: false,
    sync: false,
};
const SIZE: usize = 18;
/// The armour a hippocampus wears (`getIntFromArmor`): the horse's.
pub const HORSE_ARMOR: [&str; 3] = ["minecraft:iron_horse_armor", "minecraft:golden_horse_armor", "minecraft:diamond_horse_armor"];

/// The armour `entity` takes in its third slot.
fn armor_items(host: &dyn ServerHost, entity: EntityRef) -> &'static [&'static str; 3] {
    if entity.kind(host).map(|k| k.id(host)).as_deref() == Some(super::hippocampus::TYPE) {
        &HORSE_ARMOR
    } else {
        &ARMOR_ITEMS
    }
}
const SADDLE: usize = 0;
const CHEST: usize = 1;
const ARMOR: usize = 2;
/// The chest menu's slots: three rows of nine.
const MENU_SLOTS: usize = 27;

/// Menu slot `i` as the hippogryph's slot: column 0 holds the saddle, chest and armour, columns
/// 4 to 8 the chest's fifteen (`ContainerHippogryph`: 8,18 / 8,36 / 8,52 and 80 + l*18, 18 + k*18).
fn slot_of(i: usize) -> Option<usize> {
    let (row, col) = (i / 9, i % 9);
    match col {
        0 => Some(row),
        4..=8 => Some(3 + (col - 4) + row * 5),
        _ => None,
    }
}

fn store(entity: EntityRef) -> Option<AttachedItems> {
    AttachedItems::new(&ITEMS, Holder::Entity(entity.id()), SIZE, 64, |_| true)
}

/// The item a slot of `list` holds.
fn item_at(host: &dyn ServerHost, list: &StackList<ItemResource>, slot: usize) -> String {
    list.get(slot).and_then(|s| s.as_ref()).map(|(r, _)| r.item().id(host)).unwrap_or_default()
}

/// The hippogryph's places as its menu and other mods reach them, in the menu's order.
struct HippogryphItems {
    entity: EntityRef,
}

impl HippogryphItems {
    /// What slot `index` takes of `resource` at most (`ContainerHippogryph`'s `mayPlace`): a
    /// saddle or a chest (a stack of them) into its empty slot, one armour, and anything into
    /// the chest's slots while it has one.
    fn limit(&self, host: &mut dyn ServerHost, index: usize, resource: &ItemResource) -> u32 {
        let Some(slot) = slot_of(index) else { return 0 };
        let Some(store) = store(self.entity) else { return 0 };
        let id = resource.item().id(&*host);
        let empty = store.amount(host, slot) == 0;
        let max = host.max_stack_size(resource.item()).unwrap_or(64);
        match slot {
            SADDLE if id == "minecraft:saddle" && empty => max,
            CHEST if id == "minecraft:chest" && empty => max,
            ARMOR if armor_items(&*host, self.entity).contains(&id.as_str()) => 1,
            // A shift-click tries the slots in the menu's order, where the chest's come before the
            // armour's: armour goes to its own empty slot first, as `quickMoveStack` puts it.
            s if s > ARMOR && store.resource(host, CHEST).is_some_and(|r| r.item().id(&*host) == "minecraft:chest") => {
                if armor_items(&*host, self.entity).contains(&id.as_str()) && store.amount(host, ARMOR) == 0 { 0 } else { max }
            }
            _ => 0,
        }
    }
}

impl ResourceHandler<ItemResource> for HippogryphItems {
    fn size(&self, _: &mut dyn ServerHost) -> usize {
        MENU_SLOTS
    }
    fn resource(&self, host: &mut dyn ServerHost, index: usize) -> Option<ItemResource> {
        store(self.entity)?.resource(host, slot_of(index)?)
    }
    fn amount(&self, host: &mut dyn ServerHost, index: usize) -> u32 {
        match (store(self.entity), slot_of(index)) {
            (Some(store), Some(slot)) => store.amount(host, slot),
            _ => 0,
        }
    }
    fn capacity(&self, host: &mut dyn ServerHost, index: usize, resource: &ItemResource) -> u32 {
        self.limit(host, index, resource)
    }
    fn insert(&self, host: &mut dyn ServerHost, tx: &Transaction, index: usize, resource: &ItemResource, amount: u32) -> u32 {
        let (Some(store), Some(slot)) = (store(self.entity), slot_of(index)) else { return 0 };
        let limit = self.limit(host, index, resource);
        if limit == 0 {
            return 0;
        }
        let held = store.amount(host, slot);
        if held > 0 && store.resource(host, slot).as_ref() != Some(resource) {
            return 0;
        }
        let n = amount.min(limit.saturating_sub(held));
        if n == 0 {
            return 0;
        }
        store.insert(host, tx, slot, resource, n)
    }
    fn extract(&self, host: &mut dyn ServerHost, tx: &Transaction, index: usize, resource: &ItemResource, amount: u32) -> u32 {
        match (store(self.entity), slot_of(index)) {
            (Some(store), Some(slot)) => store.extract(host, tx, slot, resource, amount),
            _ => 0,
        }
    }
}

/// At load: the hippogryph's and hippocampus's places.
pub fn register(r: &mut dyn Registrar) {
    for kind in [hippogryph::TYPE, super::hippocampus::TYPE] {
        r.entity_capability_before_game(&ENTITY_ITEMS, kind, |_, entity, ()| {
            Some(Box::new(HippogryphItems { entity }) as Box<dyn ResourceHandler<ItemResource>>)
        });
    }
}

/// `openGUI`: the menu for `player`, unless someone else rides it.
pub fn open(host: &mut dyn ServerHost, player: PlayerRef, entity: EntityRef) {
    let riders = entity.passengers(&*host).unwrap_or_default();
    if !riders.is_empty() && !riders.iter().any(|r| r.id() == player.entity().id()) {
        return;
    }
    let kind = entity.kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
    let title = match entity.name(&*host) {
        Some(name) if !name.is_empty() => Text::literal(name),
        _ => Text::translate(format!("entity.{}", kind.replace(':', ".")), vec![]),
    };
    crate::menu::open(host, player, entity, crate::menu::Kind::Hippogryph, title);
}

/// What it wears, from its slots (`refreshInventory`), set when it changed. A hippogryph from
/// before it had slots first gets the ones its gear says. Taking the chest away drops what the
/// chest held (`hasChestVarChanged`).
pub fn refresh(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, data: &mut CreatureData) {
    let holder = Holder::Entity(entity.id());
    let mut list = ITEMS.get(host, holder).unwrap_or_default();
    if list.is_empty() && data.gear != 0 {
        let stack = |host: &dyn ServerHost, id: &str| {
            let id = mod_api::Identifier::parse(id).ok()?;
            mod_api::ItemStack::new(host.item_key(&id)?, 1).map(|s| (ItemResource::of(&s), 1))
        };
        list = vec![None; SIZE];
        if data.gear & gear::SADDLE != 0 {
            list[SADDLE] = stack(&*host, "minecraft:saddle");
        }
        if data.gear & gear::CHEST != 0 {
            list[CHEST] = stack(&*host, "minecraft:chest");
        }
        let armor = gear::armor(data.gear);
        if armor > 0 {
            list[ARMOR] = stack(&*host, armor_items(&*host, entity)[armor as usize - 1]);
        }
        let _ = ITEMS.set(host, holder, list.clone());
    }
    let mut now = 0;
    if item_at(&*host, &list, SADDLE) == "minecraft:saddle" {
        now |= gear::SADDLE;
    }
    let chested = item_at(&*host, &list, CHEST) == "minecraft:chest";
    if chested {
        now |= gear::CHEST;
    }
    let armor = armor_items(&*host, entity).iter().position(|a| *a == item_at(&*host, &list, ARMOR)).map_or(0, |i| i as u8 + 1);
    now = gear::with_armor(now, armor);
    if now == data.gear {
        return;
    }
    if data.gear & gear::CHEST != 0 && !chested {
        let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) else { return };
        let mut emptied = false;
        for slot in ARMOR + 1..list.len().min(SIZE) {
            if let Some((resource, count)) = list[slot].take()
                && let Some(stack) = resource.to_stack(count)
            {
                let _ = level.spawn_item(host, at[0], at[1] + 1.0, at[2], stack, 10);
                emptied = true;
            }
        }
        if emptied {
            let _ = ITEMS.set(host, holder, list);
        }
    }
    data.gear = now;
    hippogryph::apply_armor(host, living, now);
}

/// `die`: all eighteen slots fall out.
pub fn drop_all(host: &mut dyn ServerHost, entity: EntityRef) {
    let holder = Holder::Entity(entity.id());
    let list = ITEMS.get(host, holder).unwrap_or_default();
    let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) else { return };
    for (resource, count) in list.into_iter().flatten() {
        if let Some(stack) = resource.to_stack(count) {
            let _ = level.spawn_item(host, at[0], at[1], at[2], stack, 10);
        }
    }
    let _ = ITEMS.set(host, holder, Vec::new());
}

/// On the client, after the hippogryph's menu drew: over the three columns between its gear and
/// its chest, the hippogryph turning with the mouse (`GuiHippogryph`, at 51,60 and 17 pixels a
/// block); the chest's slots show only while it has a chest.
pub fn draw(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>, id: u32) {
    const PANEL: u32 = 0xFFC6C6C6;
    let [x, y, _, _] = event.screen.rect;
    let mouse = event.screen.mouse;
    let draw = &mut *event.draw;
    draw.fill([x + 25.0, y + 17.0, 54.0, 54.0], PANEL);
    let chested = seen(id).is_some_and(|d| d.gear & gear::CHEST != 0);
    if !chested {
        draw.fill([x + 79.0, y + 17.0, 90.0, 54.0], PANEL);
    }
    if let Some(entity) = host.entity(id) {
        let view = GuiEntityView::new([x + 26.0, y + 18.0, x + 76.0, y + 69.0], 17.0, 0.0, GuiEntityLook::At(mouse));
        let _ = draw.entity(&GuiEntity::existing(entity), view);
    }
}
