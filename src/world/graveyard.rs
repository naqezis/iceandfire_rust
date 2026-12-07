//! The graveyard's blocks: graveyard soil (`BlockGraveyardSoil`), from which ghosts rise at night,
//! and the ghost chest (`BlockGhostChest`, `TileEntityGhostChest`), a trapped chest that lets a
//! ghost out at whoever opens it. The graveyard itself is data (`write_graveyard` in
//! tools/build_content.py).
//!
//! Horizon f1bb66f keeps a chest's slots and opens its menu only for vanilla's chest blocks (by
//! name, not template), so the ghost chest is a container of the mod's own: 27 slots open to
//! hoppers on every side, its block entity `iceandfire:ghost_chest` (Ice and Fire's own id, so a
//! graveyard's chest loads with its loot table), and a menu laid out and drawn as the game's
//! three-row chest.
use crate::creature::ghost;
use mod_api::{
    BlockEntityPart, BlockEntityTickEvent, BlockEntityTicksEvent, BlockPart, ClientHost, Flow, Host,
    InteractionResult, LevelRef, LevelWriteHost, ModContainer, RandomTickEvent, Registrar, Screen, ScreenDrawEvent,
    ScreenEvent, ServerHost, SoundSource, Tag, UseItemOnEvent,
};
use std::sync::{Arc, LazyLock, Mutex};

pub const SOIL: &str = "iceandfire:graveyard_soil";
pub const CHEST: &str = "iceandfire:ghost_chest";
/// The chest's block entity type (`IafTileEntityRegistry.GHOST_CHEST`).
pub const CHEST_TYPE: &str = "iceandfire:ghost_chest";
/// The chest's menu (`data/iceandfire/horizon/menu/ghost_chest.json`).
pub const CHEST_MENU: &str = "iceandfire:ghost_chest";
/// A chest's slots.
const SLOTS: usize = 27;

/// Soil that took a random tick, to try for a ghost at the end of the server tick (the random tick
/// sees no entities).
static RISING: LazyLock<Mutex<Vec<[i32; 3]>>> = LazyLock::new(|| Mutex::new(Vec::new()));
static RNG: LazyLock<Mutex<u64>> = LazyLock::new(|| Mutex::new(0x6EA7_E9A2_D501_1001));

fn roll(bound: u64) -> u64 {
    let mut r = RNG.lock().unwrap_or_else(|p| p.into_inner());
    let mut z = r.wrapping_add(0x9E37_79B9_7F4A_7C15);
    *r = z;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    (z ^ (z >> 31)) % bound.max(1)
}

pub fn register(r: &mut dyn Registrar) {
    let soil = r.block_key(SOIL);
    r.attach_block_part(soil, "graveyard_soil", Arc::new(SoilPart));
    // The chest's part is its block entity's, which also takes its block's clicks.
    let kind = r.block_entity_type(CHEST_TYPE).blocks(&[CHEST]).build();
    let _ = r.block_entity_part(&kind, ChestPart);
    let all: Vec<usize> = (0..SLOTS).collect();
    let chest = r.block_key(CHEST);
    r.block_container(
        &chest,
        ModContainer {
            slots: SLOTS,
            faces: std::array::from_fn(|_| all.clone()),
            inputs: all.clone(),
            outputs: all,
            menu: Some(CHEST_MENU.to_string()),
        },
    );
}

pub fn forget_all() {
    RISING.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

struct SoilPart;

#[mod_api::horizon_part]
impl BlockPart for SoilPart {
    /// `BlockGraveyardSoil.tick`: one random tick in nine is a try for a ghost.
    fn random_tick(&self, _level: &mut dyn LevelWriteHost, event: &mut RandomTickEvent) -> Flow {
        if roll(9) == 0 {
            RISING.lock().unwrap_or_else(|p| p.into_inner()).push([event.pos.x, event.pos.y, event.pos.z]);
        }
        Flow::Continue
    }
}

/// The end of a server tick: the ghosts the soil lets out. At night, with nothing whole on the
/// soil, not in peace, and fewer than ten ghosts within 32 blocks: a ghost a block above the
/// soil, shrieking, kept within 16 blocks of it.
pub fn tick_end(host: &mut dyn ServerHost) {
    let rising: Vec<[i32; 3]> = std::mem::take(&mut *RISING.lock().unwrap_or_else(|p| p.into_inner()));
    for pos in rising {
        // The soil's level: the one where it stands (the random tick names none).
        let Some(level) = ["minecraft:overworld", "minecraft:the_nether", "minecraft:the_end"]
            .iter()
            .filter_map(|d| host.level(d))
            .find(|l| block_id(&*host, *l, pos) == SOIL)
        else {
            continue;
        };
        if level.get_sky_darken(&*host).is_none_or(|d| d < 4) || level.difficulty(&*host) == Some("peaceful") {
            continue;
        }
        if whole(&*host, level, [pos[0], pos[1] + 1, pos[2]]) {
            continue;
        }
        let centre = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
        let lo = [pos[0] as f64 - 32.0, pos[1] as f64 - 32.0, pos[2] as f64 - 32.0];
        let hi = [pos[0] as f64 + 33.0, pos[1] as f64 + 33.0, pos[2] as f64 + 33.0];
        let ghosts = level
            .entities_in(&*host, lo, hi)
            .unwrap_or_default()
            .into_iter()
            .filter(|e| e.kind(&*host).is_some_and(|k| k.id(&*host) == ghost::TYPE))
            .count();
        if ghosts >= 10 {
            continue;
        }
        let dimension = level.dimension_id().to_string();
        let yaw = roll(360) as f32;
        let _ = ghost::summon(host, &dimension, centre, "iaf_ghost_soil", yaw);
    }
}

/// A whole block that hides what is behind it (`canOcclude`, `isRedstoneConductor`): not glass,
/// ice or leaves.
fn whole(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level.block_state(host, pos).is_some_and(|s| {
        let name = host.block_state_string(s).unwrap_or_default();
        let see_through = ["glass", "ice", "leaves", "barrier"].iter().any(|w| name.contains(w));
        !see_through
            && level
                .block_shape(host, s, pos, mod_api::BlockShapeKind::Collision)
                .is_some_and(|b| b.len() == 1 && b[0] == [0.0, 0.0, 0.0, 1.0, 1.0, 1.0])
    })
}

fn block_id(host: &dyn ServerHost, level: mod_api::LevelRef, pos: [i32; 3]) -> String {
    level
        .block_state(host, pos)
        .and_then(|s| host.block_state_string(s))
        .map(|s| s.split('[').next().unwrap_or("").to_owned())
        .unwrap_or_default()
}

/// The ghost chest: its block's clicks, a chest's slots and its loot, and its menu's screen.
struct ChestPart;

#[mod_api::horizon_part]
impl BlockPart for ChestPart {
    /// `ChestBlock.useWithoutItem`: the chest opens, unless a whole block lies on its lid
    /// (`isChestBlockedAt`).
    fn use_item_on(&self, host: &mut dyn ServerHost, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let click = event.click;
        let level = host.level(click.dimension.key().id())?;
        let pos = click.pos;
        if whole(&*host, level, [pos[0], pos[1] + 1, pos[2]]) {
            return Some(InteractionResult::Success);
        }
        if let (Some(player), Some(chest)) = (host.player(click.player), host.block_entity(level, pos)) {
            let _ = player.open_menu(host, chest);
        }
        Some(InteractionResult::Success)
    }
}

/// A player opened a ghost chest's menu (`TileEntityGhostChest.startOpen`): the lid's sound, and
/// unless the world is at peace a ghost out of the chest (shrieking, kept within 4 blocks of it,
/// never by day, leaving no loot), after whoever opened it if they aren't in creative.
pub fn chest_opened(host: &mut dyn ServerHost, uuid: u128, dimension: &str, pos: [i32; 3]) {
    let Some(level) = host.level(dimension) else { return };
    let at = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
    let pitch = 0.9 + roll(1000) as f32 / 10_000.0;
    let _ = level.play_sound(host, "minecraft:block.chest.open", at, SoundSource::Blocks, 0.5, pitch);
    if level.difficulty(&*host) == Some("peaceful") {
        return;
    }
    let dimension = level.dimension_id().to_string();
    let Some(id) = ghost::summon(host, &dimension, at, "iaf_ghost_chest", roll(360) as f32) else { return };
    if let Some(player) = host.player(uuid)
        && !player.is_creative(&*host).unwrap_or(false)
        && let Some(mob) = host.entity(id).and_then(|e| host.mob(e))
        && let Some(target) = host.living(player.entity())
    {
        let _ = mob.set_target(host, Some(target));
    }
}

/// A player closed a ghost chest's menu: the lid's sound.
pub fn chest_closed(host: &mut dyn ServerHost, dimension: &str, pos: [i32; 3]) {
    let Some(level) = host.level(dimension) else { return };
    let at = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
    let pitch = 0.9 + roll(1000) as f32 / 10_000.0;
    let _ = level.play_sound(host, "minecraft:block.chest.close", at, SoundSource::Blocks, 0.5, pitch);
}

#[mod_api::horizon_part]
impl BlockEntityPart for ChestPart {
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if event.block == CHEST {
            event.ticks = true;
        }
    }

    /// Its 27 slots from its first tick (a menu opened on fewer would put the player's own
    /// slots out of place), and its loot table, if it has one, rolled into them at random
    /// (`RandomizableContainer.unpackLootTable`; here at once, not at the first look inside).
    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.items.len() < SLOTS {
            event.entity.items.resize(SLOTS, None);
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

    /// `ChestMenu.threeRows` and `ContainerScreen`: three rows of nine, the player's inventory
    /// below; the screen draws its own background and labels.
    fn screen(&self, _host: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        if event.block != CHEST {
            return None;
        }
        Some(Screen {
            width: 176.0,
            height: 168.0,
            slots: (0..SLOTS).map(|i| Some([8.0 + (i % 9) as f32 * 18.0, 18.0 + (i / 9) as f32 * 18.0])).collect(),
            inventory_y: 85.0,
            inventory_x: 8.0,
            own_labels: true,
            own_background: true,
            recipe_book: None,
            recipe_book_toggle: None,
        })
    }

    /// `ContainerScreen.renderBg` and `renderLabels`: the chest panel in two parts (its rows, then
    /// the inventory), "Chest" and "Inventory".
    fn screen_draw(&self, host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        if event.block != CHEST {
            return;
        }
        let [x, y] = event.origin;
        let draw = &mut *event.draw;
        let texture = "gui/container/generic_54";
        let top = 3.0 * 18.0 + 17.0;
        draw.sprite(texture, [0.0, 0.0, 176.0, top], [x, y, 176.0, top], None);
        draw.sprite(texture, [0.0, 126.0, 176.0, 96.0], [x, y + top, 176.0, 96.0], None);
        let title = host.translate("container.chest").unwrap_or_else(|| "Chest".to_string());
        draw.text(&title, [x + 8.0, y + 6.0], 0xFF40_4040, false);
        let inventory = host.translate("container.inventory").unwrap_or_else(|| "Inventory".to_string());
        draw.text(&inventory, [x + 8.0, y + 168.0 - 94.0], 0xFF40_4040, false);
    }
}
