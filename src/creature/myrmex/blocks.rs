//! The hives' blocks with behaviour: connected resin and its glass (`BlockMyrmexConnectedResin`),
//! which join their faces to neighbours of the same block; biolights (`BlockMyrmexBiolight`),
//! which hang from a ceiling or from each other and fall on a random tick once nothing holds
//! them; and cocoons (`BlockMyrmexCocoon`, `TileEntityMyrmexCocoon`), containers of 18 slots that
//! the workers fill. Plain and sticky resin are plain blocks: the sticky one's slowing
//! (`entityInside`) acts only on what is inside the full block.
use mod_api::{
    BlockEntityPart, BlockEntityTickEvent, BlockEntityTicksEvent, BlockPart, BlockState, CanSurviveEvent, ClientHost,
    Flow, Host, InteractionResult, LevelHost, LevelTicksHost, LevelWriteHost, ModContainer, RandomTickEvent,
    Registrar, Screen, ScreenDrawEvent, ScreenEvent, ServerHost, StateForPlacementEvent, Tag, UpdateShapeEvent,
    UseItemOnEvent,
};
use std::sync::{Arc, LazyLock, Mutex};

pub const CONNECTED: [&str; 4] = [
    "iceandfire:myrmex_desert_resin_block",
    "iceandfire:myrmex_jungle_resin_block",
    "iceandfire:myrmex_desert_resin_glass",
    "iceandfire:myrmex_jungle_resin_glass",
];
pub const BIOLIGHTS: [&str; 2] = ["iceandfire:myrmex_desert_biolight", "iceandfire:myrmex_jungle_biolight"];
pub const COCOONS: [&str; 2] = ["iceandfire:desert_myrmex_cocoon", "iceandfire:jungle_myrmex_cocoon"];
/// The cocoons' block entity type (`IafTileEntityRegistry.MYRMEX_COCOON`).
pub const COCOON_TYPE: &str = "iceandfire:myrmex_cocoon";
/// The cocoon's menu (`data/iceandfire/horizon/menu/myrmex_cocoon.json`).
pub const COCOON_MENU: &str = "iceandfire:myrmex_cocoon";
/// A cocoon's slots.
pub const SLOTS: usize = 18;

/// Biolights that lost their hold, to break with their drops at the server tick's end (a random
/// tick may only set blocks).
static FALLING: LazyLock<Mutex<Vec<(String, [i32; 3])>>> = LazyLock::new(|| Mutex::new(Vec::new()));
static RNG: LazyLock<Mutex<u64>> = LazyLock::new(|| Mutex::new(0x3C0C_0011_0E57_0001));

fn roll(bound: u64) -> u64 {
    let mut r = RNG.lock().unwrap_or_else(|p| p.into_inner());
    let mut z = r.wrapping_add(0x9E37_79B9_7F4A_7C15);
    *r = z;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (z ^ (z >> 31)) % bound.max(1)
}

const SIDES: [(&str, [i32; 3]); 6] =
    [("down", [0, -1, 0]), ("up", [0, 1, 0]), ("north", [0, 0, -1]), ("south", [0, 0, 1]), ("west", [-1, 0, 0]), ("east", [1, 0, 0])];

fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn block_at(level: &dyn LevelHost, pos: [i32; 3]) -> String {
    level
        .block_state(pos)
        .and_then(|s| level.state_block(s).map(str::to_string))
        .unwrap_or_default()
}

/// `BlockMyrmexConnectedResin`: each side is joined where the neighbour is this very block.
struct Connected;

#[mod_api::horizon_part]
impl BlockPart for Connected {
    fn state_for_placement(&self, level: &dyn LevelHost, event: &mut StateForPlacementEvent<'_>) -> Option<Option<BlockState>> {
        let name = level.state_block(event.state)?.to_string();
        let p = event.context.pos;
        let pos = [p.x, p.y, p.z];
        let mut state = event.state;
        for (side, d) in SIDES {
            let joined = block_at(level, add(pos, d)) == name;
            state = level.state_with_property(state, side, if joined { "true" } else { "false" })?;
        }
        Some(Some(state))
    }

    fn update_shape(&self, level: &mut dyn LevelTicksHost, event: &mut UpdateShapeEvent) -> Option<BlockState> {
        let name = level.state_block(event.state)?.to_string();
        let joined = level.state_block(event.neighbour).is_some_and(|b| b == name);
        let side = match event.direction {
            mod_api::Direction::Down => "down",
            mod_api::Direction::Up => "up",
            mod_api::Direction::North => "north",
            mod_api::Direction::South => "south",
            mod_api::Direction::West => "west",
            mod_api::Direction::East => "east",
        };
        level.state_with_property(event.state, side, if joined { "true" } else { "false" })
    }
}

/// Block tags whose blocks don't occlude (`noOcclusion`): what a biolight can't hang from.
const SEE_THROUGH: [&str; 7] = [
    "minecraft:leaves",
    "minecraft:impermeable",
    "minecraft:replaceable",
    "minecraft:flowers",
    "minecraft:saplings",
    "minecraft:crops",
    "minecraft:climbable",
];

/// Whether a biolight hangs at `pos`: the block above is this biolight or occludes
/// (`BlockMyrmexBiolight.canSurvive`). A block part reads no block's occlusion, so a block counts
/// as occluding unless it is air, a fluid or in a tag of see-through blocks.
fn holds(level: &dyn LevelHost, pos: [i32; 3], name: &str) -> bool {
    let above = add(pos, [0, 1, 0]);
    let block = block_at(level, above);
    if block == name {
        return true;
    }
    if block.is_empty() || block.ends_with("air") || block == "minecraft:water" || block == "minecraft:lava" {
        return false;
    }
    let Some(state) = level.block_state(above) else { return false };
    !SEE_THROUGH.iter().any(|t| level.block_in_tag(state.block(), t).unwrap_or(false))
}

/// `BlockMyrmexBiolight`: placed only under a ceiling or another of its kind; its `down` says
/// whether the block below is one of it (a chain); a random tick fixes `down` and lets go of
/// one nothing holds.
struct Biolight;

#[mod_api::horizon_part]
impl BlockPart for Biolight {
    fn can_survive(&self, level: &dyn LevelHost, event: &mut CanSurviveEvent) -> Option<bool> {
        let name = level.state_block(event.state)?.to_string();
        let p = event.pos;
        Some(holds(level, [p.x, p.y, p.z], &name))
    }

    fn update_shape(&self, level: &mut dyn LevelTicksHost, event: &mut UpdateShapeEvent) -> Option<BlockState> {
        if event.direction != mod_api::Direction::Down {
            return None;
        }
        let name = level.state_block(event.state)?.to_string();
        let chained = level.state_block(event.neighbour).is_some_and(|b| b == name);
        level.state_with_property(event.state, "down", if chained { "true" } else { "false" })
    }

    fn random_tick(&self, level: &mut dyn LevelWriteHost, event: &mut RandomTickEvent) -> Flow {
        let Some(name) = level.state_block(event.state).map(str::to_string) else { return Flow::Continue };
        let pos = [event.pos.x, event.pos.y, event.pos.z];
        let chained = block_at(&*level, add(pos, [0, -1, 0])) == name;
        let want = if chained { "true" } else { "false" };
        if level.state_string(event.state).is_some_and(|s| !s.contains(&format!("down={want}")))
            && let Some(next) = level.state_with_property(event.state, "down", want)
        {
            level.set_block(pos, next, mod_api::BlockUpdateFlags::NEIGHBORS | mod_api::BlockUpdateFlags::CLIENTS);
        }
        if !holds(&*level, pos, &name) {
            FALLING.lock().unwrap_or_else(|p| p.into_inner()).push((event.dimension.key().id().to_string(), pos));
        }
        Flow::Continue
    }
}

/// The biolights that lost their hold since the last tick end break, dropping themselves.
pub fn tick_end(host: &mut dyn ServerHost) {
    let falling = std::mem::take(&mut *FALLING.lock().unwrap_or_else(|p| p.into_inner()));
    for (dimension, pos) in falling {
        let Some(level) = host.level(&dimension) else { continue };
        let still = level.block(&*host, pos).is_some_and(|k| BIOLIGHTS.contains(&k.id(&*host).as_str()));
        if still {
            let _ = level.destroy_block(host, pos, true, None, false);
        }
    }
}

/// The cocoon: its block's clicks (open unless sneaking), 18 slots and its loot, and its menu.
struct Cocoon;

#[mod_api::horizon_part]
impl BlockPart for Cocoon {
    /// `BlockMyrmexCocoon.use`: open, unless the player sneaks.
    fn use_item_on(&self, host: &mut dyn ServerHost, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let click = event.click;
        let player = host.player(click.player)?;
        if player.entity().is_shift_key_down(&*host).unwrap_or(false) {
            return Some(InteractionResult::Fail);
        }
        let level = host.level(click.dimension.key().id())?;
        if let Some(cocoon) = host.block_entity(level, click.pos) {
            let _ = player.open_menu(host, cocoon);
        }
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for Cocoon {
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if COCOONS.contains(&event.block) {
            event.ticks = true;
        }
    }

    /// Its 18 slots from its first tick, what workers brought it, and its loot table, if it has one
    /// (a hive's cocoons), rolled into them at random (`RandomizableContainer.unpackLootTable`; here
    /// at once, not at the first look inside).
    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.items.len() < SLOTS {
            event.entity.items.resize(SLOTS, None);
        }
        // What workers brought it (`MyrmexAIStoreItems`).
        for stack in super::life::take_deposits(host.dimension(), event.pos) {
            super::life::deposit(&mut event.entity.items, stack, |s| host.max_stack_size(s.item()).unwrap_or(64));
        }
        let Some(Tag::String(table)) = event.entity.nbt.remove(&"LootTable".into()) else { return };
        event.entity.nbt.remove(&"LootTableSeed".into());
        let table = table.to_string().unwrap_or_default();
        let Some(level) = host.level(host.dimension()) else { return };
        let pos = event.pos;
        let origin = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
        let Ok(Some(loot)) = level.roll_loot(host, &table, origin, None, None) else { return };
        let mut free: Vec<usize> = (0..SLOTS).filter(|&i| event.entity.items[i].is_none()).collect();
        for i in (1..free.len()).rev() {
            free.swap(i, roll(i as u64 + 1) as usize);
        }
        for (stack, slot) in loot.into_iter().zip(free) {
            event.entity.items[slot] = Some(stack);
        }
    }

    /// `ChestMenu(GENERIC_9x2)`: two rows of nine, the player's inventory below.
    fn screen(&self, _host: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        if !COCOONS.contains(&event.block) {
            return None;
        }
        Some(Screen {
            width: 176.0,
            height: 150.0,
            slots: (0..SLOTS).map(|i| Some([8.0 + (i % 9) as f32 * 18.0, 18.0 + (i / 9) as f32 * 18.0])).collect(),
            inventory_y: 67.0,
            inventory_x: 8.0,
            own_labels: true,
            own_background: true,
            recipe_book: None,
            recipe_book_toggle: None,
        })
    }

    /// `ContainerScreen` of two rows: the chest panel cut to them, "Myrmex Cocoon" and "Inventory".
    fn screen_draw(&self, host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        if !COCOONS.contains(&event.block) {
            return;
        }
        let [x, y] = event.origin;
        let draw = &mut *event.draw;
        let texture = "gui/container/generic_54";
        let top = 2.0 * 18.0 + 17.0;
        draw.sprite(texture, [0.0, 0.0, 176.0, top], [x, y, 176.0, top], None);
        draw.sprite(texture, [0.0, 126.0, 176.0, 96.0], [x, y + top, 176.0, 96.0], None);
        let title = host.translate("container.myrmex_cocoon").unwrap_or_else(|| "Myrmex Cocoon".to_string());
        draw.text(&title, [x + 8.0, y + 6.0], 0xFF40_4040, false);
        let inventory = host.translate("container.inventory").unwrap_or_else(|| "Inventory".to_string());
        draw.text(&inventory, [x + 8.0, y + 150.0 - 94.0], 0xFF40_4040, false);
    }
}

pub fn register(r: &mut dyn Registrar) {
    let connected = Arc::new(Connected);
    for b in CONNECTED {
        let key = r.block_key(b);
        r.attach_block_part(key, "myrmex_connected_resin", connected.clone());
    }
    let biolight = Arc::new(Biolight);
    for b in BIOLIGHTS {
        let key = r.block_key(b);
        r.attach_block_part(key, "myrmex_biolight", biolight.clone());
    }
    // The cocoon's part is its block entity's, which also takes its block's clicks.
    let kind = r.block_entity_type(COCOON_TYPE).blocks(&COCOONS).build();
    let _ = r.block_entity_part(&kind, Cocoon);
    let all: Vec<usize> = (0..SLOTS).collect();
    for b in COCOONS {
        let key = r.block_key(b);
        r.block_container(
            &key,
            ModContainer {
                slots: SLOTS,
                faces: std::array::from_fn(|_| all.clone()),
                inputs: all.clone(),
                outputs: all.clone(),
                menu: Some(COCOON_MENU.to_string()),
            },
        );
    }
}

pub fn forget_all() {
    FALLING.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// `TileEntityMyrmexCocoon.isFull(held)`: no empty slot, and no slot of the same item with room
/// for all of it (`count + held < max`, strictly).
pub fn is_full(slots: &[Option<mod_api::ItemStack>], held: &mod_api::ItemStack, max_of: impl Fn(&mod_api::ItemStack) -> u32) -> bool {
    for s in slots {
        match s {
            None => return false,
            Some(stack) => {
                if stack.same_item(held) && stack.count() + held.count() < max_of(stack) {
                    return false;
                }
            }
        }
    }
    true
}
