//! A dragon's banner and armour (`EntityDragonBase.dragonInventory`, `ContainerDragon`,
//! `ItemDragonArmor`): five places the owner fills from a menu opened with an empty hand while
//! sneaking.
//!
//! Ice and Fire keeps them in a five-slot container that `getItemBySlot` reads as the dragon's
//! off hand (the banner) and its four armour slots (head, neck, body, tail as head, chest, legs,
//! feet). The port keeps them in those equipment slots themselves: the game saves them with the
//! dragon and, when it dies, drops each with vanilla's chance, which is what the original's
//! container gives in practice (its `dropArmor` does nothing).
//!
//! Horizon f1bb66f shows a content mod's menu type only through a block that owns it, so the
//! menu is the game's one-row chest menu with its slots backed by the dragon's own handler
//! (the four slots past the fifth take nothing), and the client draws the dragon and the
//! original's lines beside it.
use super::DragonKind;
use mod_api::{
    ClientHost, EntityRef, EquipmentSlot, GuiEntity, GuiEntityLook, GuiEntityView, ItemPlace,
    ItemResource, PlayerRef, Registrar, ResourceHandler, ScreenRenderPostEvent, ServerHost, Text, Transaction,
    ENTITY_ITEMS,
};

/// `ItemDragonArmor.DragonArmorType` in order: an armour's ordinal is its index plus one.
pub const ARMOR_TYPES: [&str; 8] = ["iron", "gold", "diamond", "silver", "fire", "ice", "copper", "lightning"];
/// `ItemDragonArmor.getNameForSlot`: the four armour pieces.
pub const PARTS: [&str; 4] = ["head", "neck", "body", "tail"];
/// The equipment slot each place is: the banner, then the armour from head to tail.
pub const SLOTS: [EquipmentSlot; 5] =
    [EquipmentSlot::OffHand, EquipmentSlot::Head, EquipmentSlot::Chest, EquipmentSlot::Legs, EquipmentSlot::Feet];
/// The chest menu's slots: the five places and four that take nothing.
const MENU_SLOTS: usize = 9;

/// `iceandfire:dragonarmor_<type>_<piece>` as its piece (0 head .. 3 tail) and ordinal (1..8).
pub fn armor_of(id: &str) -> Option<(usize, u8)> {
    let rest = id.strip_prefix("iceandfire:dragonarmor_")?;
    let (kind, piece) = rest.rsplit_once('_')?;
    let piece = PARTS.iter().position(|p| *p == piece)?;
    let ordinal = ARMOR_TYPES.iter().position(|t| *t == kind)? as u8 + 1;
    Some((piece, ordinal))
}

/// A vanilla banner item (`BannerItem`).
pub fn is_banner(id: &str) -> bool {
    id.strip_prefix("minecraft:").is_some_and(|p| p.ends_with("_banner") && !p.ends_with("_wall_banner"))
}

/// `EntityDragonBase.calculateArmorModifier`: 1, plus each piece's worth by its ordinal.
pub fn armor_bonus(armor: &[u8; 4]) -> f64 {
    1.0 + armor
        .iter()
        .map(|o| match o {
            1 => 2.0,
            2 | 4 => 3.0,
            3 => 5.0,
            5 | 6 | 8 => 10.0,
            7 => 1.5,
            _ => 0.0,
        })
        .sum::<f64>()
}

/// The dragon's places as the menu and other mods reach them (`ENTITY_ITEMS`).
struct DragonItems {
    entity: EntityRef,
}

impl DragonItems {
    fn place(&self, index: usize) -> Option<ItemPlace> {
        SLOTS.get(index).map(|&slot| ItemPlace::Equipment { entity: self.entity.id(), slot })
    }

    /// What place `index` holds of `resource` at most (`ContainerDragon`'s `mayPlace`): the
    /// banner place a stack of banners, each armour place one piece made for it.
    fn limit(&self, host: &mut dyn ServerHost, index: usize, resource: &ItemResource) -> u32 {
        let id = resource.item().id(&*host);
        match index {
            0 if is_banner(&id) => host.max_stack_size(resource.item()).unwrap_or(16),
            1..=4 if armor_of(&id).is_some_and(|(piece, _)| piece == index - 1) => 1,
            _ => 0,
        }
    }
}

impl ResourceHandler<ItemResource> for DragonItems {
    fn size(&self, _: &mut dyn ServerHost) -> usize {
        MENU_SLOTS
    }
    fn resource(&self, host: &mut dyn ServerHost, index: usize) -> Option<ItemResource> {
        self.place(index)?.resource(host)
    }
    fn amount(&self, host: &mut dyn ServerHost, index: usize) -> u32 {
        self.place(index).map_or(0, |p| p.amount(host))
    }
    fn capacity(&self, host: &mut dyn ServerHost, index: usize, resource: &ItemResource) -> u32 {
        self.limit(host, index, resource)
    }
    fn insert(&self, host: &mut dyn ServerHost, tx: &Transaction, index: usize, resource: &ItemResource, amount: u32) -> u32 {
        let Some(place) = self.place(index) else { return 0 };
        let limit = self.limit(host, index, resource);
        if limit == 0 {
            return 0;
        }
        let held = match place.stack(host) {
            Some(stack) if !resource.matches(&stack) => return 0,
            Some(stack) => stack.count(),
            None => 0,
        };
        let n = amount.min(limit.saturating_sub(held));
        if n == 0 {
            return 0;
        }
        place.insert(host, tx, resource, n)
    }
    fn extract(&self, host: &mut dyn ServerHost, tx: &Transaction, index: usize, resource: &ItemResource, amount: u32) -> u32 {
        self.place(index).map_or(0, |p| p.extract(host, tx, resource, amount))
    }
}

/// At load: the dragons' places as their menu and other mods reach them.
pub fn register(r: &mut dyn Registrar) {
    for kind in DragonKind::ALL {
        r.entity_capability_before_game(&ENTITY_ITEMS, kind.entity_type(), |_, entity, ()| {
            Some(Box::new(DragonItems { entity }) as Box<dyn ResourceHandler<ItemResource>>)
        });
    }
}

/// `EntityDragonBase.openInventory`: the dragon's menu for `player`, titled with its name.
pub fn open(host: &mut dyn ServerHost, player: PlayerRef, dragon: EntityRef, kind: DragonKind) {
    let title = match dragon.name(&*host) {
        Some(name) if !name.is_empty() => Text::literal(name),
        _ => Text::translate(format!("entity.{}", kind.entity_type().replace(':', ".")), vec![]),
    };
    crate::menu::open(host, player, dragon, crate::menu::Kind::Dragon, title);
}

/// On the client, after the dragon's menu drew: beside it, the dragon turning with the mouse
/// and the lines `GuiDragon` writes under it.
pub fn draw_panel(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>, dragon: u32, owner_name: &str) {
    let Some(entity) = host.entity(dragon) else { return };
    let Some(data) = super::client::seen_data(dragon) else { return };
    let [x, y, w, _h] = event.screen.rect;
    let draw = &mut *event.draw;
    // A panel to the left of the chest's, as wide as the lines need.
    let tr = |key: &str| host.translate(key).unwrap_or_else(|| key.to_string());
    // The client reads no mob's health: the dragon's data keeps it, and its age its maximum.
    let living = host.living(entity);
    let (health, max) = (data.health, data.max_health());
    let name = match entity.name(host) {
        Some(n) if !n.is_empty() => format!("{} {}", tr("dragon.name"), n),
        _ => tr("dragon.unnamed"),
    };
    // Only its owner opens the menu, so the owner is the player looking at it.
    let tamed = living.and_then(|l| l.is_tamed(host)).unwrap_or(true);
    let owner = if tamed { format!("{}{}", tr("dragon.owner"), owner_name) } else { tr("dragon.untamed") };
    let lines = [
        name,
        // Java writes a double with its point: "212.0".
        format!("{} {:.1} / {:.1}", tr("dragon.health"), health.min(max).floor(), max),
        format!(
            "{}{}",
            tr("dragon.gender"),
            tr(if data.male { "dragon.gender.male" } else { "dragon.gender.female" })
        ),
        format!("{}{}/100", tr("dragon.hunger"), data.hunger),
        format!(
            "{} {} {}{} {}",
            tr("dragon.stage"),
            data.stage(),
            tr("dragon.days.front"),
            data.age_days(),
            tr("dragon.days.back")
        ),
        owner,
    ];
    let width = lines.iter().map(|l| draw.text_width(l)).fold(120.0f32, f32::max) + 12.0;
    // Beside the chest's panel, on the left where it fits, else on the right, else over the
    // window's left edge.
    let [screen_w, _] = draw.size();
    let left = x - width - 4.0;
    let px = if left >= 2.0 {
        left
    } else if x + w + 4.0 + width <= screen_w - 2.0 {
        x + w + 4.0
    } else {
        2.0
    };
    let panel = [px, y, width, 150.0];
    draw.fill([panel[0], panel[1], panel[2], panel[3]], 0xC0101010);
    // The dragon, turning with the mouse as `GuiDragon` turns it.
    let size = 23.0 / data.render_size().max(0.0001) * 3.0;
    let view = GuiEntityView::new(
        [panel[0] + 4.0, panel[1] + 4.0, panel[0] + panel[2] - 4.0, panel[1] + 86.0],
        size.clamp(4.0, 40.0),
        0.0,
        GuiEntityLook::At(event.screen.mouse),
    );
    let _ = draw.entity(&GuiEntity::existing(entity), view);
    for (i, line) in lines.iter().enumerate() {
        let lw = draw.text_width(line);
        draw.text(line, [panel[0] + (panel[2] - lw) / 2.0, panel[1] + 92.0 + 9.0 * i as f32], 0xFFFFFFFF, false);
    }
}
