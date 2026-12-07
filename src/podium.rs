//! The podium (`BlockPodium`, `TileEntityPodium`, `ContainerPodium`, `GuiPodium`, `RenderPodium`):
//! one slot shown on top of the block, in six woods. A dragon egg or a myrmex egg stands on it as
//! its egg model; anything else hangs above it.
//!
//! The original's podium never ticks (`BlockPodium` has no ticker), so its `ticksExisted` stays 0
//! and what it shows stands still at 1.85 without turning; so here. Nothing goes in or out by
//! hopper (`canPlaceItem` is false, `canTakeItemThroughFace` false). The client's copy holds no
//! items: the server keeps the shown stack's save in the block entity (`Shown`) and syncs the block
//! when it changes (the original's `MessageUpdatePodium`); an empty slot is sent as an empty tag.
use crate::dragon::egg;
use crate::tabula;
use mod_api::{
    BlockEntityPart, BlockEntityRenderBoundingBoxEvent, BlockEntitySubmitEvent, BlockEntityTickEvent, BlockEntityTickReply,
    BlockEntityTicksEvent, BlockEntityUpdateTagEvent, BlockPart, ClientHost, Compound, Host, InteractionResult,
    ItemDisplayContext, ItemStack, ModContainer, ModelPart, Registrar, Screen, ScreenDrawEvent, ScreenEvent, ServerHost, Tag,
    UseItemOnEvent,
};
use std::sync::{LazyLock, Mutex};

/// The six podiums.
pub const PODIUMS: [&str; 6] = [
    "iceandfire:podium_oak",
    "iceandfire:podium_spruce",
    "iceandfire:podium_birch",
    "iceandfire:podium_jungle",
    "iceandfire:podium_acacia",
    "iceandfire:podium_dark_oak",
];
const KIND: &str = "iceandfire:podium";
const MENU: &str = "iceandfire:podium";
const GUI: &str = "iceandfire:gui/podium";
/// `GuiPodium`'s labels' colour (4210752), opaque.
const LABEL: u32 = 0xFF40_4040;

fn is_podium(block: &str) -> bool {
    PODIUMS.contains(&block)
}

pub fn register(r: &mut dyn Registrar) {
    let kind = r.block_entity_type(KIND).blocks(&PODIUMS).build();
    let _ = r.block_entity_part(&kind, PodiumPart);
    for id in PODIUMS {
        let block = r.block_key(id);
        r.block_container(
            &block,
            ModContainer {
                slots: 1,
                faces: [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()],
                inputs: Vec::new(),
                outputs: Vec::new(),
                menu: Some(MENU.to_string()),
            },
        );
    }
}

/// The egg model as `ModelDragonEgg.renderPodium` poses it: Egg1 turned −180° about x.
static EGG: LazyLock<Mutex<Option<ModelPart>>> = LazyLock::new(|| Mutex::new(None));

struct PodiumPart;

#[mod_api::horizon_part]
impl BlockPart for PodiumPart {
    /// `BlockPodium.use`: the menu opens, unless the player sneaks (`FAIL`; the game asks only with
    /// empty hands then).
    fn use_item_on(&self, host: &mut dyn ServerHost, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let click = event.click;
        let player = host.player(click.player)?;
        if player.entity().is_shift_key_down(&*host).unwrap_or(false) {
            return Some(InteractionResult::Fail);
        }
        let level = host.level(click.dimension.key().id())?;
        if let Some(podium) = host.block_entity(level, click.pos) {
            let _ = player.open_menu(host, podium);
        }
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for PodiumPart {
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if is_podium(event.block) {
            event.ticks = true;
        }
    }

    /// What the slot shows is kept as `Shown`, and the block synced when it changes.
    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.items.is_empty() {
            event.entity.items.resize(1, None);
        }
        let shown = event.entity.items[0].as_ref().and_then(|s| s.to_nbt(&*host)).unwrap_or_default();
        let before = match event.entity.nbt.get(&"Shown".into()) {
            Some(Tag::Compound(c)) => Some(c.clone()),
            _ => None,
        };
        if before.as_ref() == Some(&shown) {
            *event.reply = BlockEntityTickReply::Unchanged;
            return;
        }
        event.entity.nbt.insert("Shown".into(), Tag::Compound(shown));
        host.block_entity_sync(event.pos);
    }

    /// `getUpdateTag`: the shown stack, or an empty tag for none.
    fn block_entity_update_tag(&self, event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        let shown = match event.entity.nbt.get(&"Shown".into()) {
            Some(Tag::Compound(c)) => c.clone(),
            _ => Compound::new(),
        };
        let mut tag = Compound::new();
        tag.insert("Shown".into(), Tag::Compound(shown));
        Some(tag)
    }

    /// `ContainerPodium` in `GuiPodium`'s panel: 176 × 133, the slot at (80, 20), the inventory
    /// from (8, 51).
    fn screen(&self, _host: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        if !is_podium(event.block) {
            return None;
        }
        Some(Screen {
            width: 176.0,
            height: 133.0,
            slots: vec![Some([80.0, 20.0])],
            inventory_y: 51.0,
            inventory_x: 8.0,
            own_labels: true,
            own_background: true,
            recipe_book: None,
            recipe_book_toggle: None,
        })
    }

    /// `GuiPodium.renderBg` and `renderLabels`: the panel; the podium's name centred on top and
    /// the inventory's at (8, 39), dark grey without shadow.
    fn screen_draw(&self, host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        if !is_podium(event.block) {
            return;
        }
        let [x, y] = event.origin;
        let draw = &mut *event.draw;
        let _ = draw.sprite(GUI, [0.0, 0.0, 176.0, 133.0], [x, y, 176.0, 133.0], None);
        let title = host.translate("block.iceandfire.podium").unwrap_or_else(|| "Podium".to_string());
        let w = draw.text_width(&title);
        draw.text(&title, [x + 88.0 - (w / 2.0).floor(), y + 6.0], LABEL, false);
        let inventory = host.translate("container.inventory").unwrap_or_else(|| "Inventory".to_string());
        draw.text(&inventory, [x + 8.0, y + 39.0], LABEL, false);
    }

    /// `RenderPodium`: an egg stands on the podium as its model; anything else hangs above it,
    /// as `ItemDisplayContext.FIXED`.
    fn block_entity_submit(&self, host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        let Some(Tag::Compound(shown)) = event.entity.nbt.get(&"Shown".into()) else { return };
        if shown.is_empty() {
            return;
        }
        let Some(stack) = ItemStack::from_nbt(host, shown) else { return };
        let id = stack.item().id(host);
        let draw = &mut *event.draw;
        let skin = if let Some(colour) = id.strip_prefix("iceandfire:dragonegg_") {
            egg::COLOURS.contains(&colour).then(|| format!("iceandfire:entity/dragon_egg/egg_{colour}"))
        } else if id == "iceandfire:myrmex_desert_egg" || id == "iceandfire:myrmex_jungle_egg" {
            Some(format!("iceandfire:entity/myrmex/{}", id.trim_start_matches("iceandfire:")))
        } else {
            None
        };
        if let Some(skin) = skin {
            let mut model = EGG.lock().unwrap_or_else(|p| p.into_inner());
            let model = model.get_or_insert_with(|| {
                let mut pose = egg::EGG_POSE.to_vec();
                pose[0][3] = -std::f32::consts::PI;
                tabula::build(&egg::EGG_PARTS, &pose, 64, 32)
            });
            draw.push();
            draw.translate([0.5, 0.475, 0.5]);
            let _ = draw.model_part(model, &skin, 0xFFFFFF);
            draw.pop();
            return;
        }
        // `ticksExisted` 0: 1.55 + sin(0) · 0.1 + 0.1, no turn, then 0.2 up and 0.65 large.
        draw.push();
        draw.translate([0.5, 1.85, 0.5]);
        draw.scale([0.65, 0.65, 0.65]);
        let _ = draw.item(&stack, ItemDisplayContext::Fixed, None, 0);
        draw.pop();
    }

    /// `getRenderBoundingBox`: three blocks high.
    fn block_entity_render_bounding_box(&self, _host: &dyn ClientHost, event: &mut BlockEntityRenderBoundingBoxEvent<'_>) {
        if is_podium(event.block) {
            event.bounds[4] = event.bounds[4].max(3.0);
        }
    }
}
