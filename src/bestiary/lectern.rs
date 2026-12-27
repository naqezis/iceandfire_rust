//! The lectern (`BlockLectern`, `TileEntityLectern`, `ContainerLectern`, `GuiLectern`,
//! `RenderLectern`): a bestiary and manuscripts in its two slots offer three pages the book lacks,
//! one of which three manuscripts write into the book; an open book flutters on top.
//!
//! The pages it offers go to the client as the menu's data: the three kinds (−1 for none), the
//! manuscripts it holds and whether a bestiary lies in it.
use super::{missing, pages_of, saved_pages, with_pages, KINDS, PAGE_SOUND};
use mod_api::{
    BlockEntityClientTickEvent, BlockEntityClientTicksEvent, BlockEntityPart, BlockEntitySubmitEvent, BlockEntityTickEvent,
    BlockEntityTicksEvent, BlockEntityUpdateTagEvent, BlockPart, Compound, ItemPart, OnBlockPlacedByEvent, ClientHost, Host, HostBlockStates, InteractionResult, ItemKey, MenuButtonEvent,
    LegacyRandom, MenuContainer, MenuPart, MenuSlotRulesEvent, ModContainer, ModelPart, RandomSource, Registrar, Screen, ScreenClickEvent,
    ScreenDrawEvent, ScreenEvent, ServerHost, SoundSource, Tag, UseItemOnEvent,
};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

pub const LECTERN: &str = "iceandfire:lectern";
const MENU: &str = "iceandfire:lectern";
const GUI: &str = "iceandfire:gui/lectern";
/// `textures/models/lectern_book.png` of the original, where the game finds entity textures.
const BOOK: &str = "iceandfire:entity/lectern_book";
/// A page's price in manuscripts (`int i = 3`).
const COST: u32 = 3;

static KEYS: OnceLock<(ItemKey, ItemKey)> = OnceLock::new();

fn is_bestiary(stack: Option<&mod_api::ItemStack>) -> bool {
    KEYS.get().is_some_and(|(b, _)| stack.is_some_and(|s| s.item() == *b))
}

fn is_manuscript(stack: Option<&mod_api::ItemStack>) -> bool {
    KEYS.get().is_some_and(|(_, m)| stack.is_some_and(|s| s.item() == *m))
}

pub fn register(r: &mut dyn Registrar) {
    let _ = KEYS.set((r.item_key(super::BESTIARY), r.item_key(super::MANUSCRIPT)));
    let kind = r.block_entity_type(LECTERN).blocks(&[LECTERN]).build();
    let _ = r.block_entity_part(&kind, LecternPart);
    let block = r.block_key(LECTERN);
    // `getSlotsForFace`: the book from above and below, the manuscripts from the sides; nothing
    // comes out (`canTakeItemThroughFace` false).
    r.block_container(
        &block,
        ModContainer {
            slots: 2,
            faces: [vec![0], vec![0], vec![1], vec![1], vec![1], vec![1]],
            inputs: vec![0, 1],
            outputs: Vec::new(),
            menu: Some(MENU.to_string()),
        },
    );
    r.attach_menu_part(MENU, "lectern", Arc::new(LecternMenu));
    let item = r.item_key(LECTERN);
    r.attach_item_part(item, "lectern", Arc::new(LecternItem));
}

/// The client's flutter per lectern (`pageFlip`, `pageFlipPrev`, `pageHelp1`, `pageHelp2`).
#[derive(Clone, Copy, Default)]
struct Flutter {
    flip: f32,
    prev: f32,
    help1: f32,
    help2: f32,
    rng: u64,
}

/// The mouse at the last frame (`screen_render_post`), for the rows' highlight.
static MOUSE: Mutex<[f32; 2]> = Mutex::new([-1.0, -1.0]);

/// The screen was drawn with the mouse at `at`.
pub fn mouse(at: [f32; 2]) {
    *MOUSE.lock().unwrap_or_else(|p| p.into_inner()) = at;
}

static FLUTTER: LazyLock<Mutex<HashMap<[i32; 3], Flutter>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static BOOK_MODEL: LazyLock<Mutex<Option<Option<ModelPart>>>> = LazyLock::new(|| Mutex::new(None));

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// The slots' look, to tell when they change (`setItem` with a different stack).
fn signature(items: &[Option<mod_api::ItemStack>]) -> i64 {
    let mut h: u64 = 0x5EED;
    for (i, s) in items.iter().enumerate().take(2) {
        h = mix(h ^ i as u64);
        if let Some(s) = s {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            s.item().hash(&mut hasher);
            h = mix(h ^ hasher.finish() ^ (s.count() as u64) << 32);
            if i == 0 {
                for &p in saved_pages(s) {
                    h = mix(h ^ p as u64);
                }
            }
        }
    }
    h as i64
}

/// TileEntityLectern uses Collections.shuffle with a java.util.Random seeded by game time.
fn offers(known: &[i32], time: i64) -> [i32; 3] {
    let mut possible = missing(known);
    let mut rng = LegacyRandom::new(time);
    for i in (1..possible.len()).rev() {
        let j = rng.next_int_bound((i + 1) as i32).expect("positive page count");
        possible.swap(i, j as usize);
    }
    let mut chosen = [-1; 3];
    for (slot, page) in chosen.iter_mut().zip(possible) {
        *slot = page;
    }
    chosen
}

fn randomize(items: &[Option<mod_api::ItemStack>], time: i64) -> [i32; 3] {
    let book = items.first().and_then(Option::as_ref).filter(|s| is_bestiary(Some(s)));
    let manuscripts = items.get(1).and_then(Option::as_ref);
    match book {
        Some(book) if is_manuscript(manuscripts) => offers(saved_pages(book), time),
        _ => [-1; 3],
    }
}

/// The data the screen reads: the pages, the manuscripts and whether a bestiary lies in it.
fn counts(items: &[Option<mod_api::ItemStack>]) -> [i32; 2] {
    let book = items.first().and_then(|s| s.as_ref());
    let manuscripts = items.get(1).and_then(|s| s.as_ref());
    let count = if is_manuscript(manuscripts) { manuscripts.map_or(0, |s| s.count() as i32) } else { 0 };
    [count, is_bestiary(book) as i32]
}

struct LecternPart;

#[mod_api::horizon_part]
impl BlockPart for LecternPart {
    /// `BlockLectern.use`: its menu opens.
    fn use_item_on(&self, host: &mut dyn ServerHost, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let click = event.click;
        let level = host.level(click.dimension.key().id())?;
        if let (Some(player), Some(lectern)) = (host.player(click.player), host.block_entity(level, click.pos)) {
            let _ = player.open_menu(host, lectern);
        }
        Some(InteractionResult::Success)
    }
}

#[mod_api::horizon_part]
impl BlockEntityPart for LecternPart {
    fn block_entity_ticks(&self, _host: &dyn Host, event: &mut BlockEntityTicksEvent<'_>) {
        if event.block == LECTERN {
            event.ticks = true;
        }
    }

    /// Two slots and five data from the first tick; a change in the slots picks new pages.
    fn block_entity_tick(&self, host: &mut dyn ServerHost, event: &mut BlockEntityTickEvent<'_>) {
        if event.entity.items.len() < 2 {
            event.entity.items.resize(2, None);
        }
        if event.entity.data.len() < 5 {
            event.entity.data.resize(5, -1);
        }
        let seen = match event.entity.nbt.get(&"Seen".into()) {
            Some(Tag::Long(v)) => Some(*v),
            _ => None,
        };
        let now = signature(&event.entity.items);
        if seen != Some(now) {
            event.entity.nbt.insert("Seen".into(), Tag::Long(now));
            let time = host.level(host.dimension()).and_then(|l| l.game_time(&*host)).unwrap_or(0);
            let chosen = randomize(&event.entity.items, time);
            event.entity.data[..3].copy_from_slice(&chosen);
        }
        let status = counts(&event.entity.items);
        if event.entity.data[3..5] != status {
            event.entity.data[3..5].copy_from_slice(&status);
        }
    }

    /// `getUpdateTag`: the client has the lectern too, for the book on top.
    fn block_entity_update_tag(&self, _event: &mut BlockEntityUpdateTagEvent<'_>) -> Option<Compound> {
        let mut tag = Compound::new();
        tag.insert("Lectern".into(), Tag::Byte(1));
        Some(tag)
    }

    /// `ContainerLectern.clickMenuButton` and the page the client sends (`MessageUpdateLectern`):
    /// with a bestiary in it and three manuscripts (or in creative) the offered page goes into
    /// the book, three manuscripts are used, new pages are offered and a page turns.
    fn menu_button(&self, host: &mut dyn ServerHost, event: &mut MenuButtonEvent<'_>) {
        let id = event.context.id;
        if !(0..3).contains(&id) {
            return;
        }
        let creative = host.player(event.context.player).is_some_and(|p| p.is_creative(&*host).unwrap_or(false));
        let entity = &mut event.entity;
        if entity.items.len() < 2 || entity.data.len() < 5 {
            return;
        }
        let page = entity.data[id as usize];
        let manuscripts = entity.items[1].as_ref().filter(|s| is_manuscript(Some(s))).map_or(0, |s| s.count());
        let Some(book) = entity.items[0].clone().filter(|b| is_bestiary(Some(b))) else { return };
        if !(1..KINDS.len() as i32).contains(&page) || (!creative && manuscripts < COST) {
            return;
        }
        let mut pages = pages_of(&book);
        if pages.contains(&page) {
            return;
        }
        pages.push(page);
        let Some(updated) = with_pages(&book, pages) else { return };
        entity.items[0] = Some(updated);
        if !creative {
            entity.items[1] = entity.items[1].take().and_then(|s| s.shrink(COST));
        }
        let time = host.level(host.dimension()).and_then(|l| l.game_time(&*host)).unwrap_or(0);
        let chosen = randomize(&entity.items, time);
        let status = counts(&entity.items);
        entity.data[..3].copy_from_slice(&chosen);
        entity.data[3..5].copy_from_slice(&status);
        let now = signature(&entity.items);
        entity.nbt.insert("Seen".into(), Tag::Long(now));
        if let Some(player) = host.player(event.context.player)
            && let Some(level) = player.entity().level(&*host)
            && let Some(at) = player.entity().position(&*host)
        {
            let pitch = 0.9 + (mix(time as u64) % 1000) as f32 / 10_000.0;
            let _ = level.play_sound(host, PAGE_SOUND, [at[0].floor() + 0.5, at[1].floor() + 0.5, at[2].floor() + 0.5], SoundSource::Blocks, 1.0, pitch);
        }
    }

    /// `ContainerLectern`: the book at (15, 47), the manuscripts at (35, 47), the inventory at
    /// (8, 84); the screen draws its own panel and labels.
    fn screen(&self, _host: &dyn Host, event: &mut ScreenEvent<'_>) -> Option<Screen> {
        if event.block != LECTERN {
            return None;
        }
        Some(Screen {
            width: 176.0,
            height: 166.0,
            slots: vec![Some([15.0, 47.0]), Some([35.0, 47.0])],
            inventory_y: 84.0,
            inventory_x: 8.0,
            own_labels: true,
            own_background: true,
            recipe_book: None,
            recipe_book_toggle: None,
        })
    }

    /// `GuiLectern.renderBg` and `renderLabels`: the panel, the three rows with the pages on
    /// offer, their names and the price; the open book the original draws in it is left out.
    fn screen_draw(&self, host: &dyn ClientHost, event: &mut ScreenDrawEvent<'_>) {
        if event.block != LECTERN {
            return;
        }
        let [x, y] = event.origin;
        let data = event.data;
        let get = |i: usize| data.get(i).copied().unwrap_or(-1);
        let mouse = *MOUSE.lock().unwrap_or_else(|p| p.into_inner());
        let draw = &mut *event.draw;
        let _ = draw.sprite(GUI, [0.0, 0.0, 176.0, 166.0], [x, y, 176.0, 166.0], None);
        let has_book = get(4) == 1;
        for k in 0..3usize {
            let row = [x + 60.0, y + 14.0 + 19.0 * k as f32];
            let page = get(k);
            if page < 0 || page as usize >= KINDS.len() {
                let _ = draw.sprite(GUI, [0.0, 185.0, 108.0, 19.0], [row[0], row[1], 108.0, 19.0], None);
                continue;
            }
            if !has_book {
                let _ = draw.sprite(GUI, [0.0, 185.0, 108.0, 19.0], [row[0], row[1], 108.0, 19.0], None);
                let _ = draw.sprite(GUI, [16.0 * k as f32, 239.0, 16.0, 16.0], [row[0] + 1.0, row[1] + 1.0, 16.0, 16.0], None);
                continue;
            }
            let hovered = mouse[0] >= row[0] && mouse[1] >= row[1] && mouse[0] < row[0] + 108.0 && mouse[1] < row[1] + 19.0;
            let (v, ink) = if hovered { (204.0, 0xFF82_310D) } else { (166.0, 0xFF55_4834) };
            let _ = draw.sprite(GUI, [0.0, v, 108.0, 19.0], [row[0], row[1], 108.0, 19.0], None);
            let _ = draw.sprite(GUI, [16.0 * k as f32, 223.0, 16.0, 16.0], [row[0] + 1.0, row[1] + 1.0, 16.0, 16.0], None);
            let name = host.translate(&format!("bestiary.{}", KINDS[page as usize].0)).unwrap_or_default();
            let cost = COST.to_string();
            let cost_x = row[0] + 104.0 - draw.text_width(&cost);
            let name_x = row[0] + 18.0;
            let width = (cost_x - name_x - 2.0).min(80.0);
            let scale = (width / draw.text_width(&name).max(1.0)).clamp(0.0, 1.0);
            let top = row[1] + 6.0;
            draw.text_scaled(&name, [name_x, top + 4.0 * (1.0 - scale)], ink, false, scale);
            draw.text(&cost, [cost_x, top], ink, false);
        }
        let title = host.translate("block.iceandfire.lectern").unwrap_or_else(|| "Lectern".to_string());
        draw.text(&title, [x + 12.0, y + 4.0], 0xFF40_4040, false);
        let inventory = host.translate("container.inventory").unwrap_or_else(|| "Inventory".to_string());
        draw.text(&inventory, [x + 8.0, y + 166.0 - 96.0 + 2.0], 0xFF40_4040, false);
    }

    /// `GuiLectern.mouseClicked`: a row with a page on offer is its button, when the client
    /// sees the book, the page and enough manuscripts (the server checks again).
    fn screen_click(&self, host: &dyn ClientHost, event: &mut ScreenClickEvent<'_>) -> Option<i32> {
        if event.block != LECTERN || event.right {
            return None;
        }
        let get = |i: usize| event.data.get(i).copied().unwrap_or(-1);
        let _ = host;
        for k in 0..3 {
            let (dx, dy) = (event.at[0] - 60.0, event.at[1] - (14.0 + 19.0 * k as f32));
            if dx >= 0.0 && dy >= 0.0 && dx < 108.0 && dy < 19.0 {
                // The client can't tell creative here; the server checks the manuscripts.
                return (get(k) > 0 && get(4) == 1).then_some(k as i32);
            }
        }
        None
    }

    fn block_entity_client_ticks(&self, _host: &dyn ClientHost, event: &mut BlockEntityClientTicksEvent<'_>) {
        event.ticks = true;
    }

    /// `bookAnimationTick`: the pages drift towards a target that keeps moving by −3 to 3.
    fn block_entity_client_tick(&self, _host: &mut dyn ClientHost, event: &mut BlockEntityClientTickEvent<'_>) {
        let mut all = FLUTTER.lock().unwrap_or_else(|p| p.into_inner());
        let f = all.entry(event.pos).or_insert_with(|| Flutter {
            rng: mix((event.pos[0] as u64).wrapping_mul(31) ^ (event.pos[1] as u64) << 20 ^ (event.pos[2] as u64) << 40) | 1,
            ..Default::default()
        });
        let before = f.help1;
        loop {
            f.rng = mix(f.rng);
            let a = (f.rng % 4) as f32;
            f.rng = mix(f.rng);
            let b = (f.rng % 4) as f32;
            f.help1 += a - b;
            if f.help1 != before {
                break;
            }
        }
        f.prev = f.flip;
        let pull = ((f.help1 - f.flip) * 0.04).clamp(-0.02, 0.02);
        f.help2 += (pull - f.help2) * 0.9;
        f.flip += f.help2;
    }

    /// `RenderLectern`: the book 1.1 over the block at 0.8, turned with the block and tipped
    /// 112°, its pages at the flutter's two points, open 1.29.
    fn block_entity_submit(&self, host: &dyn ClientHost, event: &mut BlockEntitySubmitEvent<'_>) {
        let states = host.block_states();
        let facing = event.state.property(&states, "facing").ok().flatten().unwrap_or("north").to_string();
        let turn = match facing.as_str() {
            "east" => 90.0,
            "west" => -90.0,
            "south" => 0.0,
            _ => 180.0,
        };
        let draw = &mut *event.draw;
        let partial = draw.partial();
        let (flip, prev) = FLUTTER.lock().unwrap_or_else(|p| p.into_inner()).get(&event.pos).map_or((0.0, 0.0), |f| (f.flip, f.prev));
        let at = prev + (flip - prev) * partial;
        let page = |o: f32| {
            let v = at + o;
            ((v - v.floor()) * 1.6 - 0.3).clamp(0.0, 1.0)
        };
        let (right, left) = (page(0.25), page(0.75));
        let mut cached = BOOK_MODEL.lock().unwrap_or_else(|p| p.into_inner());
        let base = cached.get_or_insert_with(|| host.bake_layer("minecraft:book#main"));
        let Some(base) = base.as_ref() else { return };
        let mut model = base.clone();
        // `BookModel.setupAnim(time, right, left, open)` from the baked pose.
        let open = 1.29f32;
        let f = ((partial * 0.02).sin() * 0.1 + 1.25) * open;
        let set = |m: &mut ModelPart, name: &str, y_rot: f32, x: Option<f32>| {
            if let Some(p) = m.get_child_mut(name) {
                p.y_rot = y_rot;
                if let Some(x) = x {
                    p.x = x;
                }
            }
        };
        set(&mut model, "left_lid", std::f32::consts::PI + f, None);
        set(&mut model, "right_lid", -f, None);
        set(&mut model, "left_pages", f, Some(f.sin()));
        set(&mut model, "right_pages", -f, Some(f.sin()));
        set(&mut model, "flip_page1", f - f * 2.0 * right, Some(f.sin()));
        set(&mut model, "flip_page2", f - f * 2.0 * left, Some(f.sin()));
        draw.push();
        draw.translate([0.5, 1.1, 0.5]);
        draw.scale([0.8, 0.8, 0.8]);
        draw.rotate_about([0.0, 1.0, 0.0], turn, [0.0; 3]);
        draw.rotate_about([1.0, 0.0, 0.0], 112.0, [0.0; 3]);
        draw.rotate_about([0.0, 1.0, 0.0], 90.0, [0.0; 3]);
        let _ = draw.model_part(&model, BOOK, 0xFFFFFF);
        draw.pop();
    }
}

/// The lectern's block item: where the block lands it is turned to face the placer.
struct LecternItem;

#[mod_api::horizon_part]
impl ItemPart for LecternItem {
    /// `getStateForPlacement`: it faces the placer (`getHorizontalDirection().getOpposite()`).
    /// The template's own placement doesn't follow the placer here, and answering
    /// `state_for_placement` kept the block from being placed at all, so the facing is set
    /// as the block lands.
    fn on_block_placed_by(&self, host: &mut dyn ServerHost, event: &mut OnBlockPlacedByEvent<'_>) {
        let Some(player) = event.placer else { return };
        let Some([yaw, _]) = player.entity().rotation(&*host) else { return };
        // The yaw's quarter: south, west, north, east; the lectern faces the opposite way.
        let quarter = ((yaw / 90.0 + 0.5).floor() as i32).rem_euclid(4);
        let facing = ["north", "east", "south", "west"][quarter as usize];
        let Some(level) = player.entity().level(&*host) else { return };
        if let Some(id) = host.block_state_id(&format!("{LECTERN}[facing={facing}]")) {
            let _ = level.set_block(host, event.pos, id, mod_api::BlockUpdateFlags::CLIENTS);
        }
    }
}

/// `ContainerLectern`'s slots: a bestiary in the first, manuscripts in the second.
struct LecternMenu;

#[mod_api::horizon_part]
impl MenuPart for LecternMenu {
    fn menu_slot_rules(&self, _host: &dyn Host, event: &mut MenuSlotRulesEvent<'_>) {
        if event.container != MenuContainer::Main {
            return;
        }
        match event.slot {
            0 => event.may_place = event.may_place && is_bestiary(Some(event.stack)),
            1 => event.may_place = event.may_place && is_manuscript(Some(event.stack)),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lectern_matches_java_collections_shuffle() {
        // Computed with Java 25 Collections.shuffle(List, new Random(gameTime)).
        assert_eq!(offers(&[0], 0), [22, 10, 13]);
        assert_eq!(offers(&[0, 1, 7, 18], 6000), [17, 9, 20]);
        assert_eq!(offers(&[], 0xABCDEF123), [15, 12, 22]);
    }

    #[test]
    fn never_sells_the_intro_or_a_page_already_in_the_book() {
        let mut known: Vec<i32> = (1..KINDS.len() as i32).collect();
        assert_eq!(offers(&known, 12), [-1; 3]);
        known.retain(|p| *p != 7);
        assert_eq!(offers(&known, 1200), [7, -1, -1]);
    }
}
