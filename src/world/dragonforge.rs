//! The dragonforge (`TileEntityDragonforge`, `TileEntityDragonforgeInput`, `BlockDragonforgeCore`,
//! `BlockDragonforgeInput`, `BlockDragonforgeBricks`, `ContainerDragonForge`, `GuiDragonForge`,
//! `DragonForgeRecipe`).
//!
//! A core of three slots (what to forge, a dragon's blood, the result) in the middle of a
//! 3 × 3 × 3 shell: dragon bone blocks at the corners above and below it, the kind's
//! dragonforge bricks on the sides above and below and right above and below it, bricks at
//! its own level's corners and on at least three of its sides, the fourth usually the aperture
//! (`input`). A dragon's breath on the aperture fires the core: each tick with fire adds one to
//! its cook time, and the core adds another while it smelts, so a dragon's steady fire forges
//! twice as fast as the core alone; without fire for 40 ticks the two cancel out and the work
//! stands still. What it forges by no recipe comes out as ash (dragon ice in an ice forge).
//! Tame dragons of the forge's kind come to breathe on an aperture whose forge can smelt.
use crate::dragon::DragonKind;
use mod_api::{
    BlockEntityPart, BlockEntityTickEvent, BlockUpdateFlags, ClientHost, ClipBlock, ClipFluid, Host, Identifier,
    InteractionResult, ItemStack, LevelRef, ModContainer, Registrar, Screen, ScreenDrawEvent, ScreenEvent, ServerHost,
    Tag, UseItemOnEvent,
};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

/// The core's block entity type (`IafTileEntityRegistry.DRAGONFORGE_CORE`), held by both forms of
/// each kind's core.
pub const CORE_TYPE: &str = "iceandfire:dragonforge_core";
/// The aperture's and the bricks' types (`DRAGONFORGE_INPUT`, `DRAGONFORGE_BRICK`): nothing of
/// their own here, but what Ice and Fire saved under them (the mausoleum's template has both)
/// loads into them.
const INPUT_TYPE: &str = "iceandfire:dragonforge_input";
const BRICK_TYPE: &str = "iceandfire:dragonforge_brick";
/// The menu its container opens (`data/iceandfire/horizon/menu/dragonforge.json`).
pub const MENU: &str = "iceandfire:dragonforge";
/// The three kinds, in Ice and Fire's order (`DragonType`: fire 0, ice 1, lightning 2).
pub const KINDS: [&str; 3] = ["fire", "ice", "lightning"];
/// North, east, south and west.
const HORIZONTALS: [[i32; 3]; 4] = [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]];
/// The six sides, `Direction.values()`'s order.
const SIDES: [[i32; 3]; 6] = [[0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]];
const BONE: &str = "iceandfire:dragon_bone_block";

fn core_block(kind: usize, lit: bool) -> String {
    format!("iceandfire:dragonforge_{}_core{}", KINDS[kind], if lit { "" } else { "_disabled" })
}
fn brick_block(kind: usize) -> String {
    format!("iceandfire:dragonforge_{}_brick", KINDS[kind])
}
fn input_block(kind: usize) -> String {
    format!("iceandfire:dragonforge_{}_input", KINDS[kind])
}

/// The kind of a core block (lit or dark), by its id.
pub fn kind_of(block: &str) -> Option<usize> {
    (0..3).find(|&k| block == core_block(k, true) || block == core_block(k, false))
}
fn input_kind(block: &str) -> Option<usize> {
    (0..3).find(|&k| block == input_block(k))
}
fn brick_kind(block: &str) -> Option<usize> {
    (0..3).find(|&k| block == brick_block(k))
}

/// A dragonforge recipe (`DragonForgeRecipe`), from Ice and Fire's
/// `data/iceandfire/recipes/dragonforge/`: what goes in (an item tag, Ice and Fire's
/// `forge:ingots/iron` being this game's `c:ingots/iron`), the blood, what comes out, and in
/// how many ticks, in a forge of `kind`.
struct Recipe {
    kind: usize,
    input_tag: &'static str,
    blood: &'static str,
    result: &'static str,
    cook_time: i32,
}

const RECIPES: [Recipe; 3] = [
    Recipe {
        kind: 0,
        input_tag: "c:ingots/iron",
        blood: "iceandfire:fire_dragon_blood",
        result: "iceandfire:dragonsteel_fire_ingot",
        cook_time: 1000,
    },
    Recipe {
        kind: 1,
        input_tag: "c:ingots/iron",
        blood: "iceandfire:ice_dragon_blood",
        result: "iceandfire:dragonsteel_ice_ingot",
        cook_time: 1000,
    },
    Recipe {
        kind: 2,
        input_tag: "c:ingots/iron",
        blood: "iceandfire:lightning_dragon_blood",
        result: "iceandfire:dragonsteel_lightning_ingot",
        cook_time: 1000,
    },
];

/// What a core keeps between ticks that Ice and Fire does not save (`prevAssembled`,
/// `lastDragonFlameTimer`), whether a breath fired it since its last tick (`transferPower`,
/// once a tick at most, as `canAddFlameAgain` lets it), and its cook slot as its last tick left
/// it: `setItem` resets the cook time when anything but its own smelting changes that slot.
#[derive(Default)]
struct Runtime {
    prev_assembled: bool,
    flame_timer: i32,
    flamed: bool,
    input: Option<Option<(String, u32)>>,
    /// Its slots have their full count (from its first tick until it changes form): its menu
    /// may open.
    sized: bool,
}

static RUNTIME: LazyLock<Mutex<HashMap<(String, [i32; 3]), Runtime>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// A core to change into its other form at the server tick's end, with what it held, which
/// falls out (`BlockDragonforgeCore.setState`, whose `onRemove` drops the contents).
struct Swap {
    dimension: String,
    pos: [i32; 3],
    block: String,
    drops: Vec<ItemStack>,
}

static SWAPS: LazyLock<Mutex<Vec<Swap>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// The apertures of forges that can smelt (`TileEntityDragonforgeInput.isAssembled`), by place:
/// their kind and the tick their core said so; and which dragon breathes on each.
type Lures = HashMap<(String, [i32; 3]), (usize, i64)>;
static LURES: LazyLock<Mutex<Lures>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static CLAIMS: LazyLock<Mutex<HashMap<(String, [i32; 3]), (u32, i64)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn add(p: [i32; 3], d: [i32; 3]) -> [i32; 3] {
    [p[0] + d[0], p[1] + d[1], p[2] + d[2]]
}

fn block_at(host: &dyn Host, level: LevelRef, pos: [i32; 3]) -> String {
    level
        .block_state(host, pos)
        .and_then(|s| host.block_state_string(s))
        .map(|s| s.split('[').next().unwrap_or("").to_owned())
        .unwrap_or_default()
}

fn stack(host: &dyn Host, id: &str, count: u32) -> Option<ItemStack> {
    ItemStack::new(host.item_key(&Identifier::parse(id).ok()?)?, count)
}

/// `TileEntityDragonforge.assembled`.
fn assembled(host: &dyn Host, level: LevelRef, pos: [i32; 3], kind: usize) -> bool {
    let brick = brick_block(kind);
    let is = |p: [i32; 3], block: &str| block_at(host, level, p) == block;
    let corners = [[1, 0, -1], [-1, 0, -1], [1, 0, 1], [-1, 0, 1]];
    let bone_corners = |p: [i32; 3]| corners.iter().all(|c| is(add(p, *c), BONE));
    let brick_corners = |p: [i32; 3]| corners.iter().all(|c| is(add(p, *c), &brick));
    let brick_sides = |p: [i32; 3]| HORIZONTALS.iter().all(|d| is(add(p, *d), &brick));
    let below = add(pos, [0, -1, 0]);
    let above = add(pos, [0, 1, 0]);
    bone_corners(below)
        && brick_sides(below)
        && brick_corners(pos)
        && HORIZONTALS.iter().filter(|d| is(add(pos, **d), &brick)).count() > 2
        && is(above, &brick)
        && is(below, &brick)
        && bone_corners(above)
        && brick_sides(above)
}

/// The recipe for what the cook and blood slots hold in a forge of `kind`
/// (`getCurrentRecipe`).
fn recipe(host: &dyn Host, kind: usize, input: Option<&ItemStack>, blood: Option<&ItemStack>) -> Option<&'static Recipe> {
    let input = input?;
    let blood_id = blood.map(|b| b.item().id(host)).unwrap_or_default();
    RECIPES.iter().find(|r| {
        r.kind == kind
            && blood_id == r.blood
            && Identifier::parse(r.input_tag)
                .ok()
                .and_then(|id| host.tags().key(&id))
                .and_then(|tag| host.tags().is_in_tag(input.item(), tag))
                .unwrap_or(false)
    })
}

/// What a smelting gives (`getCurrentResult`): the recipe's result, else ash, or dragon ice in
/// an ice forge (`getDefaultOutput`).
fn result(host: &dyn Host, kind: usize, recipe: Option<&Recipe>) -> Option<ItemStack> {
    let id = recipe.map(|r| r.result).unwrap_or(if kind == 1 { "iceandfire:dragon_ice" } else { "iceandfire:ash" });
    stack(host, id, 1)
}

/// `canSmelt`: something to cook, and room for what comes of it (all its results stack to 64).
fn can_smelt(items: &[Option<ItemStack>], out: Option<&ItemStack>) -> bool {
    if items[0].is_none() {
        return false;
    }
    let Some(out) = out else { return false };
    match &items[2] {
        None => true,
        Some(o) => o.same_item(out) && o.count() + out.count() <= 64,
    }
}

fn signature(host: &dyn Host, s: Option<&ItemStack>) -> Option<(String, u32)> {
    s.map(|s| (s.item().id(host), s.count()))
}

/// Its block entity types, the cores' container (`getSlotsForFace`: the result from below,
/// the cook and blood slots from above and the sides), the core's part, and the parts of the
/// aperture and the bricks, which open their core's menu.
pub fn register(r: &mut dyn Registrar) {
    let cores: Vec<String> = (0..3).flat_map(|k| [core_block(k, true), core_block(k, false)]).collect();
    let names: Vec<&str> = cores.iter().map(|s| s.as_str()).collect();
    let core = r.block_entity_type(CORE_TYPE).blocks(&names).build();
    let _ = r.block_entity_part(&core, ForgePart);
    let inputs: Vec<String> = (0..3).map(input_block).collect();
    let input_names: Vec<&str> = inputs.iter().map(|s| s.as_str()).collect();
    let _ = r.block_entity_type(INPUT_TYPE).blocks(&input_names).build();
    let bricks: Vec<String> = (0..3).map(brick_block).collect();
    let brick_names: Vec<&str> = bricks.iter().map(|s| s.as_str()).collect();
    let _ = r.block_entity_type(BRICK_TYPE).blocks(&brick_names).build();
    for block in &cores {
        let key = r.block_key(block);
        let side = vec![0, 1];
        r.block_container(
            &key,
            ModContainer {
                slots: 3,
                faces: [vec![2], side.clone(), side.clone(), side.clone(), side.clone(), side.clone()],
                inputs: vec![0, 1],
                outputs: vec![0, 1, 2],
                menu: Some(MENU.to_string()),
            },
        );
    }
    for block in inputs.iter().chain(bricks.iter()) {
        let key = r.block_key(block);
        r.attach_block_part(key, "dragonforge_shell", Arc::new(ShellPart));
    }
    // `TileEntityDragonforgeBrick.getCapability`: a brick next to a core hands a hopper (or a pipe)
    // that core's items, through the same side.
    for block in &bricks {
        let key = r.block_key(block);
        r.block_capability(&mod_api::ITEMS, &key, |host, at, _state, _be| {
            let core = SIDES.iter().map(|d| [at.pos[0] + d[0], at.pos[1] + d[1], at.pos[2] + d[2]]).find(|&p| {
                at.level.block_state(&*host, p).and_then(|s| host.block_state_string(s)).is_some_and(|b| kind_of(b.split('[').next().unwrap_or("")).is_some())
            })?;
            Some(Box::new(BrickHands { level: at.level, core, side: at.side }) as Box<dyn mod_api::ResourceHandler<mod_api::ItemResource>>)
        });
    }
}

/// The items of the core next to a brick, asked through the brick's side.
struct BrickHands {
    level: LevelRef,
    core: [i32; 3],
    side: Option<mod_api::Direction>,
}

impl BrickHands {
    fn core(&self, host: &mut dyn ServerHost) -> Option<mod_api::Capability<dyn mod_api::ResourceHandler<mod_api::ItemResource>>> {
        self.level.capability(host, &mod_api::ITEMS, self.core, self.side)
    }
}

impl mod_api::ResourceHandler<mod_api::ItemResource> for BrickHands {
    fn size(&self, host: &mut dyn ServerHost) -> usize {
        self.core(host).map_or(0, |c| c.size(host))
    }
    fn resource(&self, host: &mut dyn ServerHost, index: usize) -> Option<mod_api::ItemResource> {
        self.core(host).and_then(|c| c.resource(host, index))
    }
    fn amount(&self, host: &mut dyn ServerHost, index: usize) -> u32 {
        self.core(host).map_or(0, |c| c.amount(host, index))
    }
    fn capacity(&self, host: &mut dyn ServerHost, index: usize, resource: &mod_api::ItemResource) -> u32 {
        self.core(host).map_or(0, |c| c.capacity(host, index, resource))
    }
    fn is_valid(&self, host: &mut dyn ServerHost, index: usize, resource: &mod_api::ItemResource) -> bool {
        self.core(host).is_some_and(|c| c.is_valid(host, index, resource))
    }
    fn insert(&self, host: &mut dyn ServerHost, tx: &mod_api::Transaction, index: usize, resource: &mod_api::ItemResource, amount: u32) -> u32 {
        self.core(host).map_or(0, |c| c.insert(host, tx, index, resource, amount))
    }
    fn extract(&self, host: &mut dyn ServerHost, tx: &mod_api::Transaction, index: usize, resource: &mod_api::ItemResource, amount: u32) -> u32 {
        self.core(host).map_or(0, |c| c.extract(host, tx, index, resource, amount))
    }
}

/// Opens the core's menu at `pos` for the clicking player, once its first tick has given it
/// its slots (a menu opened on fewer would put the player's own slots out of place).
fn open_core(host: &mut dyn ServerHost, event: &UseItemOnEvent<'_>, level: LevelRef, pos: [i32; 3]) {
    let ready = RUNTIME
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .get(&(level.dimension_id().to_string(), pos))
        .is_some_and(|rt| rt.sized);
    if ready
        && let Some(player) = host.player(event.click.player)
        && let Some(entity) = host.block_entity(level, pos)
    {
        let _ = player.open_menu(host, entity);
    }
}

/// Opens the menu of the core of `kind` beside `pos` (any side) for the clicking player; false
/// when there is none.
fn open_core_beside(host: &mut dyn ServerHost, event: &UseItemOnEvent<'_>, kind: usize) -> bool {
    let click = event.click;
    let Some(level) = host.level(click.dimension.key().id()) else { return false };
    for d in SIDES {
        let p = add(click.pos, d);
        if kind_of(&block_at(&*host, level, p)) == Some(kind) {
            open_core(host, event, level, p);
            return true;
        }
    }
    false
}

/// The aperture and the bricks (`BlockDragonforgeInput.use`, `BlockDragonforgeBricks.use`): a
/// click opens the menu of the core of their kind beside them. The aperture takes the click
/// even without one; a brick lets it go (Ice and Fire's `FAIL`, after which the held item is
/// used: a block is placed against it).
struct ShellPart;

#[mod_api::horizon_part]
impl mod_api::BlockPart for ShellPart {
    fn use_item_on(&self, host: &mut dyn ServerHost, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let block = host.block_state_string(event.state).unwrap_or_default();
        let block = block.split('[').next().unwrap_or("");
        if let Some(kind) = input_kind(block) {
            open_core_beside(host, event, kind);
            return Some(InteractionResult::Success);
        }
        let kind = brick_kind(block)?;
        open_core_beside(host, event, kind).then_some(InteractionResult::Success)
    }
}

/// The core's part: its use, its tick, and its screen.
pub struct ForgePart;

#[mod_api::horizon_part]
impl mod_api::BlockPart for ForgePart {
    /// `BlockDragonforgeCore.use`: unless the player sneaks, the core's menu opens; sneaking,
    /// the click goes on to the held item (Ice and Fire's `FAIL`).
    fn use_item_on(&self, host: &mut dyn ServerHost, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let click = event.click;
        let sneaking = host.entity(click.player_entity_id as u32).and_then(|e| e.is_shift_key_down(&*host)).unwrap_or(false);
        if sneaking {
            return None;
        }
        if let Some(level) = host.level(click.dimension.key().id()) {
            open_core(host, event, level, click.pos);
        }
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for ForgePart {
    /// The cores tick (`BlockDragonforgeCore.getTicker`).
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut mod_api::BlockEntityTicksEvent<'_>) {
        if kind_of(event.block).is_some() {
            event.ticks = true;
        }
    }

    /// `TileEntityDragonforge.tick` (and `transferPower`, for the fire a breath brought since).
    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        let pos = event.pos;
        let Some(level) = host.level(host.dimension()) else { return };
        let dimension = level.dimension_id().to_string();
        let block = block_at(&*host, level, pos);
        let Some(kind) = kind_of(&block) else { return };
        let now = level.game_time(&*host).unwrap_or(0);
        // Its three slots and two data slots from its first tick: a menu that opens on a
        // shorter list would put the player's own slots out of place.
        if event.entity.items.len() < 3 {
            event.entity.items.resize(3, None);
        }
        if event.entity.data.len() < 2 {
            event.entity.data.resize(2, 0);
        }
        let sized = event.entity.items.len() >= 3;
        let mut cook = match event.entity.nbt.get(&"CookTime".into()) {
            Some(Tag::Int(v)) => *v,
            _ => 0,
        };
        let mut runtime = RUNTIME.lock().unwrap_or_else(|p| p.into_inner());
        let rt = runtime.entry((dimension.clone(), pos)).or_default();
        rt.sized = sized;
        // Something other than its smelting put another stack in the cook slot (`setItem`).
        let now_input = signature(&*host, event.entity.items[0].as_ref());
        if let Some(before) = &rt.input
            && *before != now_input
        {
            cook = 0;
        }
        let found = recipe(&*host, kind, event.entity.items[0].as_ref(), event.entity.items[1].as_ref());
        let max = found.map(|r| r.cook_time).unwrap_or(100);
        let out = result(&*host, kind, found);
        // `transferPower(1)`, from the dragon's tick before this one.
        if rt.flamed {
            rt.flamed = false;
            if can_smelt(&event.entity.items, out.as_ref()) {
                cook = (cook + 1).min(max + 1);
            } else {
                cook = 0;
            }
            rt.flame_timer = 40;
        }
        if rt.flame_timer > 0 {
            rt.flame_timer -= 1;
        }
        // Its shell: the bricks beside it show their grill while it is whole, and the core
        // changes form when that changes (in Ice and Fire's order: to its former state).
        let whole = assembled(&*host, level, pos, kind);
        let brick = brick_block(kind);
        for d in HORIZONTALS {
            let p = add(pos, d);
            let state = level.block_state(&*host, p).and_then(|s| host.block_state_string(s)).unwrap_or_default();
            if state.split('[').next() == Some(brick.as_str())
                && !state.contains(&format!("grill={whole}"))
                && let Some(id) = host.block_state_id(&format!("{brick}[grill={whole}]"))
            {
                let _ = level.set_block(host, p, id, BlockUpdateFlags::CLIENTS);
            }
        }
        if rt.prev_assembled != whole {
            let to = core_block(kind, rt.prev_assembled);
            if to != block {
                let drops: Vec<ItemStack> = event.entity.items.iter_mut().filter_map(|s| s.take()).collect();
                SWAPS.lock().unwrap_or_else(|p| p.into_inner()).push(Swap { dimension: dimension.clone(), pos, block: to, drops });
                // Its next form's slots are counted afresh by that one's first tick.
                rt.sized = false;
            }
        }
        rt.prev_assembled = whole;
        if whole {
            let items = &mut event.entity.items;
            let smeltable = can_smelt(items, out.as_ref());
            if cook > 0 && smeltable && rt.flame_timer == 0 {
                cook -= 1;
            }
            if items[0].is_none() {
                cook = 0;
            }
            if cook > 0 {
                if smeltable {
                    cook += 1;
                    if cook >= max {
                        cook = 0;
                        // `smeltItem`.
                        if let Some(out) = out.clone() {
                            match &mut items[2] {
                                Some(o) => {
                                    let _ = o.grow(out.count());
                                }
                                None => items[2] = Some(out),
                            }
                            items[0] = items[0].take().and_then(|s| s.shrink(1));
                            items[1] = items[1].take().and_then(|s| s.shrink(1));
                        }
                    }
                } else {
                    cook = 0;
                }
            }
            // Its apertures call dragons while it can smelt (`TileEntityDragonforgeInput.lureDragons`).
            let found = recipe(&*host, kind, items[0].as_ref(), items[1].as_ref());
            if can_smelt(items, result(&*host, kind, found).as_ref()) {
                let mut lures = LURES.lock().unwrap_or_else(|p| p.into_inner());
                for d in HORIZONTALS {
                    let p = add(pos, d);
                    if let Some(k) = input_kind(&block_at(&*host, level, p)) {
                        lures.insert((dimension.clone(), p), (k, now));
                    }
                }
            }
        }
        rt.input = Some(signature(&*host, event.entity.items[0].as_ref()));
        drop(runtime);
        event.entity.nbt.insert("CookTime".into(), Tag::Int(cook));
        if event.entity.data.len() >= 2 {
            event.entity.data[0] = cook;
            event.entity.data[1] = max;
        }
    }

    /// `ContainerDragonForge`'s slots and `GuiDragonForge`'s size; the screen draws its own
    /// background and labels.
    fn screen(&self, _host: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        kind_of(event.block)?;
        Some(Screen {
            width: 176.0,
            height: 166.0,
            slots: vec![Some([68.0, 34.0]), Some([86.0, 34.0]), Some([148.0, 35.0])],
            inventory_y: 84.0,
            inventory_x: 8.0,
            own_labels: true,
            own_background: true,
            recipe_book: None,
            recipe_book_toggle: None,
        })
    }

    /// `GuiDragonForge.renderBg` and `renderLabels`: the kind's background, the cook bar
    /// (126 pixels at the recipe's full time), the core's name centred and "Inventory".
    fn screen_draw(&self, host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        let Some(kind) = kind_of(event.block) else { return };
        let texture = format!("iceandfire:gui/dragonforge_{}", KINDS[kind]);
        let [x, y] = event.origin;
        let draw = &mut *event.draw;
        draw.sprite(&texture, [0.0, 0.0, 176.0, 166.0], [x, y, 176.0, 166.0], None);
        let (cook, max) = (event.data.first().copied().unwrap_or(0), event.data.get(1).copied().unwrap_or(100).max(1));
        let width = (cook.clamp(0, max) * 126 / max) as f32;
        if width > 0.0 {
            draw.sprite(&texture, [0.0, 166.0, width, 38.0], [x + 12.0, y + 23.0, width, 38.0], None);
        }
        let title = host.translate(&format!("block.iceandfire.dragonforge_{}_core", KINDS[kind])).unwrap_or_default();
        let w = draw.text_width(&title);
        draw.text(&title, [x + 88.0 - w / 2.0, y + 6.0], 0xFF40_4040, false);
        let inventory = host.translate("container.inventory").unwrap_or_else(|| "Inventory".to_string());
        draw.text(&inventory, [x + 8.0, y + 72.0], 0xFF40_4040, false);
    }
}

/// When the server stops: what the forges kept between ticks goes with it.
pub fn forget_all() {
    RUNTIME.lock().unwrap_or_else(|p| p.into_inner()).clear();
    SWAPS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    LURES.lock().unwrap_or_else(|p| p.into_inner()).clear();
    CLAIMS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// At the end of each server tick: cores that change form do so, their contents falling out;
/// stale calls to dragons are dropped.
pub fn tick_end(host: &mut dyn ServerHost) {
    let swaps = std::mem::take(&mut *SWAPS.lock().unwrap_or_else(|p| p.into_inner()));
    for swap in swaps {
        let Some(level) = host.level(&swap.dimension) else { continue };
        let [x, y, z] = swap.pos;
        for item in swap.drops {
            let _ = level.spawn_item(host, x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5, item, 10);
        }
        if let Some(id) = host.block_state_id(&swap.block) {
            let _ = level.set_block(host, swap.pos, id, BlockUpdateFlags::CLIENTS);
        }
    }
    let now = host.level(host.dimension()).and_then(|l| l.game_time(&*host)).unwrap_or(0);
    LURES.lock().unwrap_or_else(|p| p.into_inner()).retain(|_, (_, t)| now - *t <= 2);
    CLAIMS.lock().unwrap_or_else(|p| p.into_inner()).retain(|_, (_, t)| now - *t <= 2);
}

/// What a dragon's breath does to a dragonforge (`IafDragonDestructionManager`): every aperture
/// within a block of where the stream lands (two from stage 4, three from stage 5) fires the
/// core beside it, whatever its kind.
pub fn breath_hits(host: &dyn Host, level: LevelRef, at: [i32; 3], stage: i32) {
    let r = match stage {
        ..=3 => 1,
        4 => 2,
        _ => 3,
    };
    let dimension = level.dimension_id().to_string();
    for dx in -r..=r {
        for dy in -r..=r {
            for dz in -r..=r {
                let p = add(at, [dx, dy, dz]);
                if input_kind(&block_at(host, level, p)).is_none() {
                    continue;
                }
                // `TileEntityDragonforgeInput.getConnectedTileEntity`: a core beside it.
                if let Some(c) = HORIZONTALS.iter().map(|d| add(p, *d)).find(|c| kind_of(&block_at(host, level, *c)).is_some()) {
                    RUNTIME.lock().unwrap_or_else(|p| p.into_inner()).entry((dimension.clone(), c)).or_default().flamed = true;
                }
            }
        }
    }
}

/// `TileEntityDragonforgeInput.lureDragons` and `EntityDragonBase.updateBurnTarget`: the
/// aperture of a forge that can smelt, within 50 blocks, of the dragon's kind, which a tame
/// dragon sees from its head no further than 10 blocks and its width, is that one dragon's to
/// breathe on (the first to come keeps it); from stage 2, within √(115 × stage) blocks. The
/// aperture's centre, if this dragon has one.
#[allow(clippy::too_many_arguments)]
pub fn burn_target(host: &dyn Host, level: LevelRef, dragon: u32, kind: DragonKind, at: [f64; 3], head: [f64; 3], width: f64, stage: i32, now: i64) -> Option<[f64; 3]> {
    let k = match kind {
        DragonKind::Fire => 0,
        DragonKind::Ice => 1,
        DragonKind::Lightning => 2,
    };
    let dimension = level.dimension_id().to_string();
    let lures = LURES.lock().unwrap_or_else(|p| p.into_inner());
    let mut claims = CLAIMS.lock().unwrap_or_else(|p| p.into_inner());
    let mut best: Option<(f64, [i32; 3])> = None;
    for ((dim, p), (lk, _)) in lures.iter() {
        if *dim != dimension || *lk != k {
            continue;
        }
        let c = [p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5];
        if (0..3).any(|i| (at[i] - c[i]).abs() > 50.0) {
            continue;
        }
        if let Some((owner, t)) = claims.get(&(dim.clone(), *p))
            && *owner != dragon
            && now - *t <= 1
        {
            continue;
        }
        let d2 = (0..3).map(|i| (at[i] - c[i]).powi(2)).sum::<f64>();
        if d2 >= 115.0 * stage as f64 {
            continue;
        }
        // `canSeeInput`: what a ray from its head meets on the way is no further than 10
        // blocks and its width.
        let reach = |to: [f64; 3]| (0..3).map(|i| (head[i] - to[i]).powi(2)).sum::<f64>().sqrt();
        let seen = level
            .clip(host, head, c, ClipBlock::Collider, ClipFluid::None)
            .map(|h| if h.miss { reach(c) } else { reach(h.location) })
            .is_some_and(|d| d < 10.0 + width);
        if seen && best.is_none_or(|(b, _)| d2 < b) {
            best = Some((d2, *p));
        }
    }
    let (_, p) = best?;
    claims.insert((dimension, p), (dragon, now));
    Some([p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5])
}
