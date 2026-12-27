//! The myrmex staff (`ItemMyrmexStaff`) and its two screens (`GuiMyrmexStaff`, `GuiMyrmexAddRoom`).
//!
//! A right click on a myrmex of a colony that trusts the player (75, or any in creative) binds
//! the staff to that colony (`HiveUUID`). Used, a bound staff opens the colony's screen: its name,
//! the player's standing, its rooms five to a page with their delete buttons, the page buttons and
//! the breeding toggle; used sneaking on a block, the screen that makes that block a room or an
//! entrance. The colony goes to the client, and what the screens change back to the server, on
//! the payload channel `iceandfire:myrmex_hive` (the original's `MessageGetMyrmexHive`); the
//! server checks each edit against the staff and the screen it opened.
use super::*;
use std::time::{Duration, Instant};
use mod_api::{
    ClientHost, IPayloadContext, IPayloadHandler, PayloadBytes, PayloadHandleError, PayloadId, ScreenClosingEvent, ScreenMouseButtonPressedPreEvent,
    ScreenRenderPostEvent, Text,
};

pub const STAFFS: [&str; 2] = ["iceandfire:myrmex_desert_staff", "iceandfire:myrmex_jungle_staff"];
pub const CHANNEL: &str = "iceandfire:myrmex_hive";
const MOD: &str = crate::MOD_ID;
const W: f32 = 248.0;
const H: f32 = 166.0;
const PER_PAGE: usize = 5;

fn channel() -> PayloadId {
    PayloadId(CHANNEL.to_string())
}

fn uuid_of(c: &Compound, key: &str) -> u128 {
    match c.get(&key.into()) {
        Some(Tag::IntArray(v)) if v.len() == 4 => ((v[0] as u32 as u128) << 96) | ((v[1] as u32 as u128) << 64) | ((v[2] as u32 as u128) << 32) | (v[3] as u32 as u128),
        _ => 0,
    }
}

/// The colony a staff is bound to (`HiveUUID`), 0 for none.
pub fn bound(host: &dyn mod_api::Host, stack: &ItemStack) -> u128 {
    crate::dragon::tools::custom_data(host, stack).map(|c| uuid_of(&c, "HiveUUID")).unwrap_or(0)
}

pub fn is_staff(id: &str) -> bool {
    STAFFS.contains(&id)
}

/// `EntityMyrmexBase.onStaffInteract`: with standing 75 (or in creative) the staff in `hand` is
/// bound to the myrmex's colony, the action bar saying which (its queen's name, its middle on the
/// ground); a colony it is bound to already, or none, is said too.
pub fn bind(host: &mut dyn ServerHost, myrmex: EntityRef, hive: u128, hand: Hand) {
    let Some(p) = host.players().acting_player() else { return };
    let Some(living) = host.living(p.entity()) else { return };
    let Some(stack) = living.hand_item(&*host, hand) else { return };
    let creative = p.is_creative(&*host).unwrap_or(false);
    let Some(level) = myrmex.level(&*host) else { return };
    let dimension = level.dimension_id().to_string();
    let colony = (hive != 0).then(|| hive::get(host, &dimension, hive)).flatten();
    if colony.as_ref().is_some_and(|h| !can_manage(h.reputation_of(p.uuid()), creative)) {
        return;
    }
    let Some(colony) = colony else {
        let _ = p.action_bar(host, Text::translate("myrmex.message.null_hive", vec![]));
        return;
    };
    if bound(&*host, &stack) == hive {
        let _ = p.action_bar(host, Text::translate("myrmex.message.staff_already_set", vec![]));
        return;
    }
    let ground = grounded(&*host, level, colony.center);
    let at = ground.map(|v| Text::literal(v.to_string()));
    let queen = queen_name(host, hive);
    let message = match queen {
        Some(name) => Text::translate("myrmex.message.staff_set_named", vec![Text::literal(name), at[0].clone(), at[1].clone(), at[2].clone()]),
        None => Text::translate("myrmex.message.staff_set_unnamed", at.to_vec()),
    };
    let _ = p.action_bar(host, message);
    let mut custom = crate::dragon::tools::custom_data(&*host, &stack).unwrap_or_default();
    custom.insert("HiveUUID".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(hive).to_vec()));
    let mut patch = Compound::new();
    patch.insert("minecraft:custom_data".into(), Tag::Compound(custom));
    let mut bound_stack = stack.clone();
    let _ = bound_stack.apply_components(&patch);
    let _ = living.set_hand_item(host, hand, Some(bound_stack));
}

/// `getQueen`: the name of the colony's queen, if one is here and named.
fn queen_name(host: &mut dyn ServerHost, hive: u128) -> Option<String> {
    let queens: Vec<u32> = KNOWN
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .filter(|(_, k)| k.caste == Some(Caste::Queen) && k.hive == hive)
        .map(|(id, _)| *id)
        .collect();
    let first = queens.into_iter().find_map(|id| host.entity(id))?;
    custom_name(host, first)
}

/// `MyrmexHive.getGroundedPos`.
fn grounded(host: &dyn ServerHost, level: LevelRef, p: [i32; 3]) -> [i32; 3] {
    let mut q = p;
    while q[1] > 0 && block_id(host, level, [q[0], q[1] - 1, q[2]]).ends_with("air") {
        q[1] -= 1;
    }
    q
}

// ---- the wire ----------------------------------------------------------------------------------

fn can_manage(opinion: i32, creative: bool) -> bool {
    creative || opinion >= 75
}

/// One edit per screen. Bind it to the player and block observed by the server,
/// keeping only the public room data needed to identify removals on close.
struct Edit {
    entity: u32,
    dimension: String,
    mode: Mode,
    opened: Instant,
    shown: View,
    max_bytes: usize,
}

const EDIT_LIFETIME: Duration = Duration::from_secs(600);
static EDITS: LazyLock<Mutex<HashMap<u128, Edit>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn apply_removals(h: &mut hive::Hive, shown: &View, submitted: &View) {
    // Other staff holders may have added or removed rooms while this screen was open.
    // A normal staff screen can delete entries, never create or move them.
    fn remove<T: Eq + std::hash::Hash>(current: &mut Vec<T>, before: &[T], after: &[T]) {
        let mut deleted: std::collections::HashSet<&T> = before.iter().collect();
        for entry in after {
            deleted.remove(entry);
        }
        current.retain(|entry| !deleted.contains(entry));
    }
    remove(&mut h.food, &shown.food, &submitted.food);
    remove(&mut h.nursery, &shown.nursery, &submitted.nursery);
    remove(&mut h.misc, &shown.misc, &submitted.misc);
    remove(&mut h.entrances, &shown.entrances, &submitted.entrances);
    remove(&mut h.bottoms, &shown.bottoms, &submitted.bottoms);
    if submitted.breed != shown.breed {
        h.reproduces = submitted.breed;
    }
}

/// The colony as the client keeps it (`ClientProxy.referedClientHive`).
#[derive(Clone, Debug, Default)]
struct View {
    uuid: u128,
    name: String,
    breed: bool,
    opinion: i32,
    food: Vec<[i32; 3]>,
    nursery: Vec<[i32; 3]>,
    misc: Vec<[i32; 3]>,
    entrances: Vec<([i32; 3], u8)>,
    bottoms: Vec<([i32; 3], u8)>,
}

fn nums<const N: usize>(parts: &[&str]) -> Option<[i32; N]> {
    let mut out = [0; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = parts.get(i)?.parse().ok()?;
    }
    Some(out)
}

fn read_view(text: &str) -> Option<View> {
    let mut v = View::default();
    for line in text.lines() {
        let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
        let parts: Vec<&str> = rest.split_whitespace().collect();
        match key {
            "hive" => v.uuid = u128::from_str_radix(rest.trim(), 16).ok()?,
            "name" => v.name = rest.to_string(),
            "breed" => v.breed = rest.trim() == "1",
            "opinion" => v.opinion = rest.trim().parse().unwrap_or(0),
            "food" | "nursery" | "misc" => {
                let p = nums::<3>(&parts)?;
                match key {
                    "food" => v.food.push(p),
                    "nursery" => v.nursery.push(p),
                    _ => v.misc.push(p),
                }
            }
            "entrance" | "bottom" => {
                let p = nums::<4>(&parts)?;
                let e = ([p[0], p[1], p[2]], p[3] as u8);
                if key == "entrance" {
                    v.entrances.push(e);
                } else {
                    v.bottoms.push(e);
                }
            }
            _ => {}
        }
    }
    (v.uuid != 0).then_some(v)
}

/// The server's side: which screen, and the colony, to a player.
fn send_hive(host: &mut dyn ServerHost, player: mod_api::PlayerRef, dimension: &str, hive: u128, mode: Mode, jungle: bool) {
    let mut body = match mode {
        Mode::Staff => format!("mode staff {}\n", jungle as u8),
        Mode::AddRoom { pos, facing } => format!("mode add {} {} {} {} {facing}\n", jungle as u8, pos[0], pos[1], pos[2]),
    };
    let uuid = player.uuid();
    EDITS.lock().unwrap_or_else(|p| p.into_inner())
        .retain(|id, edit| *id != uuid && edit.opened.elapsed() < EDIT_LIFETIME);
    let Some(h) = hive::get(host, dimension, hive) else {
        body.push_str("none\n");
        let _ = player.send_payload(host, &channel(), PayloadBytes(body.into_bytes()));
        return;
    };
    let opinion = h.reputation_of(uuid);
    if !can_manage(opinion, player.is_creative(&*host).unwrap_or(false)) {
        return;
    }
    let shown = View {
        uuid: h.uuid, name: h.colony_name, breed: h.reproduces, opinion,
        food: h.food, nursery: h.nursery, misc: h.misc,
        entrances: h.entrances, bottoms: h.bottoms,
    };
    body.push_str(&format!("hive {hive:032x}\nname {}\nopinion {opinion}\n", shown.name.replace(['\n', '\r'], " ")));
    body.push_str(&write_view(&shown));
    let max_bytes = body.len().max(128);
    if player.send_payload(host, &channel(), PayloadBytes(body.into_bytes())).is_ok() {
        let edit = Edit {
            entity: player.entity().id(), dimension: dimension.to_string(), mode,
            opened: Instant::now(), shown, max_bytes,
        };
        EDITS.lock().unwrap_or_else(|p| p.into_inner()).insert(uuid, edit);
    }
}

/// The server takes what a screen changed: `set` (the staff's screen closed: its rooms, entrances
/// and breeding) or `add` (a room or an entrance made from a block, with the chat line saying so).
struct ServerSide;

impl IPayloadHandler for ServerSide {
    fn handle(&self, payload: PayloadBytes, context: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        let player = context.player().map_err(|e| PayloadHandleError::Failed(format!("{e:?}")))?;
        let host = context.server_host().map_err(|e| PayloadHandleError::Failed(format!("{e:?}")))?;
        let Some(edit) = EDITS.lock().unwrap_or_else(|p| p.into_inner()).remove(&player.uuid()) else { return Ok(()) };
        let Some(level) = player.entity().level(&*host) else { return Ok(()) };
        let dimension = level.dimension_id().to_string();
        if edit.entity != player.entity().id() || edit.dimension != dimension
            || edit.opened.elapsed() >= EDIT_LIFETIME || payload.0.len() > edit.max_bytes
        {
            return Ok(());
        }
        let uuid = edit.shown.uuid;
        let Some(living) = host.living(player.entity()) else { return Ok(()) };
        if !Hand::BOTH.into_iter().any(|hand| {
            living.hand_item(&*host, hand).is_some_and(|s| is_staff(&s.item().id(&*host)) && bound(&*host, &s) == uuid)
        }) {
            return Ok(());
        }
        let Some(opinion) = hive::reputation(host, &dimension, uuid, player.uuid()) else { return Ok(()) };
        if !can_manage(opinion, player.is_creative(&*host).unwrap_or(false)) {
            return Ok(());
        }
        let Ok(text) = std::str::from_utf8(&payload.0) else { return Ok(()) };
        let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
        let words: Vec<&str> = first.split_whitespace().collect();
        if words.get(1).and_then(|s| u128::from_str_radix(s, 16).ok()) != Some(uuid) {
            return Ok(());
        }
        match (edit.mode, words.as_slice()) {
            (Mode::Staff, ["set", _]) => {
                let Some(view) = read_view(&format!("hive {uuid:032x}\n{rest}")) else { return Ok(()) };
                if write_view(&view) != rest || write_view(&edit.shown) == rest {
                    return Ok(());
                }
                let _ = hive::update(host, &dimension, uuid, |h| apply_removals(h, &edit.shown, &view));
            }
            (Mode::AddRoom { pos, facing }, ["add", _, kind, x, y, z, f]) => {
                if nums::<4>(&[x, y, z, f]) != Some([pos[0], pos[1], pos[2], i32::from(facing)]) || !rest.is_empty() {
                    return Ok(());
                }
                let added = hive::update(host, &dimension, uuid, |h| {
                    let dupe = h.center == pos || h.food.contains(&pos) || h.nursery.contains(&pos) || h.misc.contains(&pos)
                        || h.entrances.iter().chain(&h.bottoms).any(|(p, _)| *p == pos);
                    match *kind {
                        "food" if !dupe => h.food.push(pos),
                        "nursery" if !dupe => h.nursery.push(pos),
                        "misc" if !dupe => h.misc.push(pos),
                        "entrance" if !dupe => h.entrances.push((pos, facing)),
                        "bottom" if !dupe => h.bottoms.push((pos, facing)),
                        _ => return None,
                    }
                    Some(match *kind {
                        "food" => "myrmex.message.added_food_room",
                        "nursery" => "myrmex.message.added_nursery_room",
                        "misc" => "myrmex.message.added_misc_room",
                        "entrance" => "myrmex.message.added_enterance_surface",
                        _ => "myrmex.message.added_enterance_bottom",
                    })
                });
                if let Some(key) = added {
                    let key = key.unwrap_or("myrmex.message.dupe_room");
                    let args = pos.iter().map(|v| Text::literal(v.to_string())).collect();
                    let _ = player.tell(host, Text::translate(key, args));
                }
            }
            _ => {}
        }
        Ok(())
    }
}

/// The client's side: the screen the server opens, with the colony (none for an unknown one).
struct ClientSide;

impl IPayloadHandler for ClientSide {
    fn handle(&self, payload: PayloadBytes, context: &mut dyn IPayloadContext) -> Result<(), PayloadHandleError> {
        let text = String::from_utf8(payload.0).map_err(|e| PayloadHandleError::Failed(e.to_string()))?;
        let (first, rest) = text.split_once('\n').unwrap_or((text.as_str(), ""));
        let words: Vec<&str> = first.split_whitespace().collect();
        let (mode, jungle) = match words.as_slice() {
            ["mode", "staff", j] => (Mode::Staff, *j == "1"),
            ["mode", "add", j, x, y, z, f] => match nums::<4>(&[x, y, z, f]) {
                Some(p) => (Mode::AddRoom { pos: [p[0], p[1], p[2]], facing: p[3] as u8 }, *j == "1"),
                None => return Ok(()),
            },
            _ => return Ok(()),
        };
        let host = context.client_host().map_err(|e| PayloadHandleError::Failed(format!("{e:?}")))?;
        open(host, mode, jungle);
        *VIEW.lock().unwrap_or_else(|p| p.into_inner()) = read_view(rest);
        Ok(())
    }
}

/// At load: the channel and the staffs' parts.
pub fn register(r: &mut dyn mod_api::Registrar) {
    {
        let mut event = r.payload_handlers();
        let mut reg = event.registrar("1");
        reg.play_bidirectional(channel(), std::sync::Arc::new(ServerSide), Some(std::sync::Arc::new(ClientSide)));
    }
    for staff in STAFFS {
        let key = r.item_key(staff);
        r.attach_item_part(key, "myrmex_staff", std::sync::Arc::new(StaffPart));
    }
}

// ---- the item ----------------------------------------------------------------------------------

/// `ItemMyrmexStaff.use` and `useOn`.
pub struct StaffPart;

#[mod_api::horizon_part]
impl mod_api::ItemPart for StaffPart {
    fn use_item(&self, host: mod_api::HostSide, event: &mut mod_api::UseItemEvent<'_>) -> Option<InteractionResult> {
        let jungle = event.stack.item().id(host_ref(&host)).contains("jungle");
        match host {
            mod_api::HostSide::Server(host) => {
                let player = host.player(event.player)?;
                if player.entity().is_shift_key_down(&*host).unwrap_or(false) {
                    return None;
                }
                let level = player.entity().level(&*host)?;
                let dimension = level.dimension_id().to_string();
                // The client opens the colony's screen for a bound staff (`HiveUUID` not 0).
                let hive = bound(&*host, event.stack);
                if hive != 0 {
                    send_hive(host, player, &dimension, hive, Mode::Staff, jungle);
                }
                Some(InteractionResult::Success)
            }
            mod_api::HostSide::Client(_) => Some(InteractionResult::Success),
        }
    }

    fn use_on(&self, host: mod_api::HostSide, event: &mut mod_api::UseOnEvent<'_>) -> Option<InteractionResult> {
        let jungle = event.stack.item().id(host_ref(&host)).contains("jungle");
        match host {
            mod_api::HostSide::Server(host) => {
                let player = host.player(event.player)?;
                if !player.entity().is_shift_key_down(&*host).unwrap_or(false) {
                    return None;
                }
                let hive = bound(&*host, event.stack);
                if hive == 0 {
                    return None;
                }
                let level = player.entity().level(&*host)?;
                let dimension = level.dimension_id().to_string();
                // `player.getDirection()`: its horizontal facing (`get2DDataValue`).
                let yaw = player.entity().rotation(&*host).map(|r| r[0]).unwrap_or(0.0);
                let facing = (((yaw / 90.0) + 0.5).floor() as i32 & 3) as u8;
                send_hive(host, player, &dimension, hive, Mode::AddRoom { pos: event.pos, facing }, jungle);
                Some(InteractionResult::Success)
            }
            mod_api::HostSide::Client(_) => None,
        }
    }
}

fn host_ref<'a>(host: &'a mod_api::HostSide<'_>) -> &'a dyn mod_api::Host {
    match host {
        mod_api::HostSide::Server(h) => &**h,
        mod_api::HostSide::Client(h) => &**h,
    }
}

// ---- the screens -------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Staff,
    AddRoom { pos: [i32; 3], facing: u8 },
}

#[derive(Clone, Copy, Debug)]
struct Open {
    mode: Mode,
    jungle: bool,
    page: usize,
    /// `ticksSinceDeleted`, counted down a frame at a time.
    deleted: i32,
}

static SCREEN: LazyLock<Mutex<Option<Open>>> = LazyLock::new(|| Mutex::new(None));
/// The GUI's size at the last frame, for the clicks.
static SIZE: LazyLock<Mutex<[f32; 2]>> = LazyLock::new(|| Mutex::new([W, H]));
static VIEW: LazyLock<Mutex<Option<View>>> = LazyLock::new(|| Mutex::new(None));

fn open(host: &mut dyn ClientHost, mode: Mode, jungle: bool) {
    *VIEW.lock().unwrap_or_else(|p| p.into_inner()) = None;
    *SCREEN.lock().unwrap_or_else(|p| p.into_inner()) = Some(Open { mode, jungle, page: 0, deleted: 0 });
    let _ = host.mod_screen_open(MOD);
}

fn ours(host: &dyn ClientHost) -> bool {
    host.mod_screen() == Some(MOD)
}

/// `I18n.get(key, args)`: the client's text with `%s` (and `%n$s`) filled in.
fn tr(host: &dyn ClientHost, key: &str, args: &[String]) -> String {
    let pattern = host.translate(key).unwrap_or_else(|| key.to_string());
    let mut out = String::new();
    let mut next = 0;
    let mut chars = pattern.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let mut digits = String::new();
        while let Some(d) = chars.peek().copied().filter(|d| d.is_ascii_digit()) {
            digits.push(d);
            chars.next();
        }
        match chars.next() {
            Some('s') | Some('d') => {
                out.push_str(args.get(next).map(String::as_str).unwrap_or(""));
                next += 1;
            }
            Some('$') => {
                let n: usize = digits.parse().unwrap_or(1);
                chars.next();
                out.push_str(args.get(n.saturating_sub(1)).map(String::as_str).unwrap_or(""));
            }
            Some('%') => out.push('%'),
            Some(o) => {
                out.push('%');
                out.push_str(&digits);
                out.push(o);
            }
            None => out.push('%'),
        }
    }
    out
}

/// The rooms as `GuiMyrmexStaff.populateRoomMap` lists them: food, nursery and misc rooms, then
/// the surface entrances and the bottoms.
fn rooms(v: &View) -> Vec<([i32; 3], &'static str)> {
    let mut out: Vec<([i32; 3], &'static str)> = Vec::new();
    out.extend(v.food.iter().map(|p| (*p, "food")));
    out.extend(v.nursery.iter().map(|p| (*p, "nursery")));
    out.extend(v.misc.iter().map(|p| (*p, "misc")));
    out.extend(v.entrances.iter().map(|(p, _)| (*p, "enterance_surface")));
    out.extend(v.bottoms.iter().map(|(p, _)| (*p, "enterance_bottom")));
    out
}

fn origin(size: [f32; 2]) -> [f32; 2] {
    [((size[0] - W) / 2.0).floor(), ((size[1] - H) / 2.0).floor()]
}

fn inside(m: [f32; 2], r: [f32; 4]) -> bool {
    m[0] >= r[0] && m[1] >= r[1] && m[0] < r[0] + r[2] && m[1] < r[1] + r[3]
}

/// The screens' frame: the dimmed world, the staff's panel, and the text (the buttons are not
/// drawn, as written).
pub fn render(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    if !ours(host) {
        return;
    }
    let mut screen = SCREEN.lock().unwrap_or_else(|p| p.into_inner());
    let Some(open) = screen.as_mut() else { return };
    let view = VIEW.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let draw = &mut *event.draw;
    let size = draw.size();
    *SIZE.lock().unwrap_or_else(|p| p.into_inner()) = size;
    let [i0, j0] = origin(size);
    draw.fill_gradient([0.0, 0.0, size[0], size[1]], 0xC010_1010, 0xD010_1010);
    let texture = if open.jungle { "iceandfire:gui/myrmex_staff_jungle" } else { "iceandfire:gui/myrmex_staff_desert" };
    draw.sprite(texture, [0.0, 0.0, W, H], [i0, j0, W, H], None);
    let colour = 0xFF00_0000 | if open.jungle { 0x35EA15 } else { 0xFFBF00 };
    let (i, j) = (i0 + 10.0, j0 + 8.0);
    if open.deleted > 0 {
        open.deleted -= 1;
    }
    let Some(v) = view else { return };
    if open.mode == Mode::Staff {
        let list = rooms(&v);
        if list.len() <= PER_PAGE * open.page && open.page > 0 {
            open.page -= 1;
        }
        for (row, (p, kind)) in list.iter().skip(PER_PAGE * open.page).take(PER_PAGE).enumerate() {
            let line = tr(host, &format!("myrmex.message.room.{kind}"), &[p[0].to_string(), p[1].to_string(), p[2].to_string()]);
            draw.text(&line, [i, j + 36.0 + row as f32 * 22.0], colour, false);
        }
    }
    if !v.name.is_empty() {
        let title = tr(host, "myrmex.message.colony_named", std::slice::from_ref(&v.name));
        draw.text(&title, [i + 40.0 - (title.chars().count() / 2) as f32, j - 3.0], colour, false);
    } else {
        draw.text(&tr(host, "myrmex.message.colony", &[]), [i + 80.0, j - 3.0], colour, false);
    }
    match open.mode {
        Mode::Staff => {
            draw.text(&tr(host, "myrmex.message.hive_opinion", &[v.opinion.to_string()]), [i, j + 12.0], colour, false);
            draw.text(&tr(host, "myrmex.message.rooms", &[]), [i, j + 25.0], colour, false);
        }
        Mode::AddRoom { pos, .. } => {
            let line = tr(host, "myrmex.message.create_new_room", &[pos[0].to_string(), pos[1].to_string(), pos[2].to_string()]);
            draw.text(&line, [i + 30.0, j + 6.0], colour, false);
        }
    }
}

/// A click on the screens' (undrawn) buttons.
pub fn click(host: &dyn ClientHost, event: &mut ScreenMouseButtonPressedPreEvent<'_>) -> mod_api::Flow {
    if !ours(host) || event.button != 0 {
        return mod_api::Flow::Continue;
    }
    let mut screen = SCREEN.lock().unwrap_or_else(|p| p.into_inner());
    let Some(open) = screen.as_mut() else { return mod_api::Flow::Continue };
    let mut view_lock = VIEW.lock().unwrap_or_else(|p| p.into_inner());
    let Some(v) = view_lock.as_mut() else { return mod_api::Flow::Cancel };
    let m = event.screen.mouse;
    let [i0, j0] = origin(*SIZE.lock().unwrap_or_else(|p| p.into_inner()));
    match open.mode {
        Mode::Staff => {
            if inside(m, [i0 + 124.0, j0 + 15.0, 120.0, 20.0]) {
                v.breed = !v.breed;
                return mod_api::Flow::Cancel;
            }
            let total = rooms(v).len();
            if inside(m, [i0 + 5.0, j0 + 150.0, 23.0, 10.0]) {
                if open.page > 0 {
                    open.page -= 1;
                }
                return mod_api::Flow::Cancel;
            }
            if inside(m, [i0 + 225.0, j0 + 150.0, 23.0, 10.0]) {
                if open.page < total / PER_PAGE {
                    open.page += 1;
                }
                return mod_api::Flow::Cancel;
            }
            for row in 0..PER_PAGE {
                let index = PER_PAGE * open.page + row;
                if index >= total {
                    break;
                }
                if inside(m, [i0 + 193.0, j0 + 37.0 + row as f32 * 22.0, 50.0, 20.0]) {
                    if open.deleted <= 0 {
                        let (p, _) = rooms(v)[index];
                        v.food.retain(|q| *q != p);
                        v.nursery.retain(|q| *q != p);
                        v.misc.retain(|q| *q != p);
                        v.entrances.retain(|(q, _)| *q != p);
                        v.bottoms.retain(|(q, _)| *q != p);
                        open.deleted = 5;
                    }
                    return mod_api::Flow::Cancel;
                }
            }
        }
        Mode::AddRoom { pos, facing } => {
            let kinds = ["food", "nursery", "entrance", "bottom", "misc"];
            for (n, kind) in kinds.iter().enumerate() {
                if inside(m, [i0 + 50.0, j0 + 35.0 + n as f32 * 25.0, 150.0, 20.0]) {
                    let body = format!("add {:032x} {kind} {} {} {} {facing}\n", v.uuid, pos[0], pos[1], pos[2]);
                    PENDING.lock().unwrap_or_else(|p| p.into_inner()).push(body);
                    CLOSE.store(true, Ordering::SeqCst);
                    return mod_api::Flow::Cancel;
                }
            }
        }
    }
    mod_api::Flow::Cancel
}

/// What the screens send, sent from the client's tick (the click hooks may not write).
static PENDING: LazyLock<Mutex<Vec<String>>> = LazyLock::new(|| Mutex::new(Vec::new()));
static CLOSE: AtomicBool = AtomicBool::new(false);

/// The staff's screen closing (`removed`): its colony goes back to the server.
pub fn closing(host: &dyn ClientHost, _event: &mut ScreenClosingEvent<'_>) {
    if !ours(host) {
        return;
    }
    let open = SCREEN.lock().unwrap_or_else(|p| p.into_inner()).take();
    if let Some(Open { mode: Mode::Staff, .. }) = open
        && let Some(v) = VIEW.lock().unwrap_or_else(|p| p.into_inner()).clone()
    {
        let mut body = format!("set {:032x}\n", v.uuid);
        let rest = write_view(&v);
        body.push_str(&rest);
        PENDING.lock().unwrap_or_else(|p| p.into_inner()).push(body);
    }
}

fn write_view(v: &View) -> String {
    let mut s = format!("breed {}\n", v.breed as u8);
    for (kind, list) in [("food", &v.food), ("nursery", &v.nursery), ("misc", &v.misc)] {
        for p in list {
            s.push_str(&format!("{kind} {} {} {}\n", p[0], p[1], p[2]));
        }
    }
    for (kind, list) in [("entrance", &v.entrances), ("bottom", &v.bottoms)] {
        for (p, f) in list {
            s.push_str(&format!("{kind} {} {} {} {f}\n", p[0], p[1], p[2]));
        }
    }
    s
}

/// Each client tick: an add-room click closes its screen; what waits goes to the server.
pub fn client_tick(host: &mut dyn ClientHost) {
    if CLOSE.swap(false, Ordering::SeqCst) {
        SCREEN.lock().unwrap_or_else(|p| p.into_inner()).take();
        host.mod_screen_close(MOD);
    }
    let pending = std::mem::take(&mut *PENDING.lock().unwrap_or_else(|p| p.into_inner()));
    for body in pending {
        let _ = host.send_payload_to_server(&channel(), PayloadBytes(body.into_bytes()));
    }
}

pub fn logged_out(player: u128) {
    EDITS.lock().unwrap_or_else(|p| p.into_inner()).remove(&player);
}

pub fn forget_all() {
    EDITS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    CLOSE.store(false, Ordering::SeqCst);
    SCREEN.lock().unwrap_or_else(|p| p.into_inner()).take();
    VIEW.lock().unwrap_or_else(|p| p.into_inner()).take();
    PENDING.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staff_requires_trust_or_creative() {
        assert!(!can_manage(74, false));
        assert!(can_manage(75, false));
        assert!(can_manage(0, true));
    }

    #[test]
    fn staff_close_preserves_concurrent_changes_and_cannot_add_rooms() {
        let mut hive = hive::Hive::new(1, [0; 3], 12);
        let shown = View {
            uuid: 1, breed: true, food: vec![[1; 3], [2; 3]], entrances: vec![([4; 3], 1)],
            ..View::default()
        };
        // Another player removed room 2, added 3 and disabled breeding.
        hive.food = vec![[1; 3], [3; 3]];
        hive.entrances = shown.entrances.clone();
        hive.reproduces = false;
        let submitted = View {
            food: vec![[2; 3]], nursery: vec![[5; 3]], entrances: vec![],
            ..shown.clone()
        };
        let wire = format!("hive {:032x}\n{}", hive.uuid, write_view(&submitted));
        apply_removals(&mut hive, &shown, &read_view(&wire).unwrap());
        assert_eq!(hive.food, [[3; 3]]);
        assert!(hive.entrances.is_empty());
        assert!(hive.nursery.is_empty());
        assert!(!hive.reproduces);
    }
}
