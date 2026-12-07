//! Creatures' menus (`ContainerDragon`, `ContainerHippogryph`): the owner opens a creature's
//! own places from a menu while sneaking with an empty hand.
//!
//! Horizon f1bb66f shows a content mod's menu type only through a block that owns it, so these
//! menus are the game's chest menus (one row for a dragon, three for a hippogryph, the size of
//! Ice and Fire's own screen), their slots backed by the creature's `ENTITY_ITEMS` handler. The
//! client is told which creature it shows and draws over the chest's panel what Ice and Fire's
//! screen draws: the creature and its lines.
use crate::creature::hippogryph_menu;
use crate::dragon::inventory as dragon_menu;
use mod_api::{
    ClientHost, EntityRef, MenuReplace, MenuSlotPlace, PayloadId, PlayerRef, Registrar, ScreenRenderPostEvent,
    ServerHost, Text, ToClient,
};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex, OnceLock};

/// Whose menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Dragon,
    Hippogryph,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Dragon => "dragon",
            Kind::Hippogryph => "hippogryph",
        }
    }
    fn parse(s: &str) -> Option<Self> {
        match s {
            "dragon" => Some(Kind::Dragon),
            "hippogryph" => Some(Kind::Hippogryph),
            _ => None,
        }
    }
    /// The chest menu's rows.
    fn rows(self) -> u8 {
        match self {
            Kind::Dragon => 1,
            Kind::Hippogryph => 3,
        }
    }
    /// The chest menu type, as the client names an open one.
    fn chest_menu(self) -> &'static str {
        match self {
            Kind::Dragon => "minecraft:generic_9x1",
            Kind::Hippogryph => "minecraft:generic_9x3",
        }
    }
}

/// The menus' `stillValid`: they close past this distance.
const REACH: f64 = 8.0;

/// The creature menu each player has open: its window, the creature's id, and whose it is.
static OPEN: LazyLock<Mutex<HashMap<u128, (i32, u32, Kind)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Menus opened this tick, their slots not backed yet: player, window, creature, kind, tries.
static PENDING: Mutex<Vec<(u128, i32, u32, Kind, u8)>> = Mutex::new(Vec::new());
/// Tells a client which creature its menu shows: "<kind> <id> <owner's name>".
static TOKEN: OnceLock<ToClient<String>> = OnceLock::new();
/// On the client: the creature of the menu the player has open, and its owner's name.
static SHOWN: Mutex<Option<(Kind, u32, String)>> = Mutex::new(None);

/// At load: the payload that names a menu's creature to its client.
pub fn register(r: &mut dyn Registrar) {
    let token = r.payload_handlers().registrar("1").play_to_client_typed::<String>(
        PayloadId("iceandfire:creature_menu".into()),
        |line, _| {
            let mut parts = line.splitn(3, ' ');
            let (Some(kind), Some(id)) = (parts.next().and_then(Kind::parse), parts.next().and_then(|i| i.parse().ok())) else {
                return Ok(());
            };
            let owner = parts.next().unwrap_or("").to_string();
            *SHOWN.lock().unwrap_or_else(|p| p.into_inner()) = Some((kind, id, owner));
            Ok(())
        },
    );
    let _ = TOKEN.set(token);
}

/// Opens `kind`'s menu of `creature` for `player`, titled `title`.
pub fn open(host: &mut dyn ServerHost, player: PlayerRef, creature: EntityRef, kind: Kind, title: Text) {
    let uuid = player.uuid();
    let Ok(Some(window)) = host.open_menu(uuid, kind.rows(), title, Vec::new(), MenuReplace::CloseFirst) else { return };
    // The menu is the player's open one only once the click is over: its slots are backed at
    // the tick's end.
    PENDING.lock().unwrap_or_else(|p| p.into_inner()).push((uuid, window, creature.id(), kind, 0));
}

/// Backs the slots of the menus opened this tick with their creatures' places.
fn back_pending(host: &mut dyn ServerHost) {
    let pending = std::mem::take(&mut *PENDING.lock().unwrap_or_else(|p| p.into_inner()));
    for (uuid, window, id, kind, tries) in pending {
        let (Some(player), Some(entity)) = (host.player(uuid), host.entity(id)) else { continue };
        let slots = kind.rows() as usize * 9;
        let places = (0..slots).map(|slot| MenuSlotPlace::EntityItems { entity, slot }).collect();
        match player.back_mod_menu_slots(host, window, places) {
            Ok(()) => {
                OPEN.lock().unwrap_or_else(|p| p.into_inner()).insert(uuid, (window, id, kind));
                if let Some(token) = TOKEN.get() {
                    let owner = player.name(&*host).unwrap_or_default();
                    let _ = token.send(host, player, &format!("{} {id} {owner}", kind.name()));
                }
            }
            Err(_) if tries < 3 => {
                PENDING.lock().unwrap_or_else(|p| p.into_inner()).push((uuid, window, id, kind, tries + 1));
            }
            Err(_) => host.close_menu(uuid),
        }
    }
}

/// Each server tick: menus opened last tick get their slots; a menu closes once its creature is
/// gone or dead, or its player has gone 8 blocks or more from it (the containers' `stillValid`).
pub fn tick(host: &mut dyn ServerHost) {
    back_pending(host);
    let open: Vec<(u128, u32)> = OPEN.lock().unwrap_or_else(|p| p.into_inner()).iter().map(|(u, (_, id, _))| (*u, *id)).collect();
    for (uuid, id) in open {
        let near = (|| {
            let player = host.player(uuid)?;
            let entity = host.entity(id)?;
            let alive = host.living(entity)?.health(&*host)? > 0.0;
            let (a, b) = (player.entity().position(&*host)?, entity.position(&*host)?);
            let d2 = (0..3).map(|i| (a[i] - b[i]).powi(2)).sum::<f64>();
            Some(alive && d2 < REACH * REACH)
        })()
        .unwrap_or(false);
        if !near {
            host.close_menu(uuid);
            OPEN.lock().unwrap_or_else(|p| p.into_inner()).remove(&uuid);
        }
    }
}

/// A menu closed: if it was a creature's, it is no longer open.
pub fn closed(uuid: u128, window: i32) {
    let mut open = OPEN.lock().unwrap_or_else(|p| p.into_inner());
    if open.get(&uuid).is_some_and(|(w, _, _)| *w == window) {
        open.remove(&uuid);
    }
}

/// When the server stops.
pub fn forget_all() {
    OPEN.lock().unwrap_or_else(|p| p.into_inner()).clear();
    PENDING.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// On the client, when a screen closes: no creature menu is shown any more.
pub fn screen_closing() {
    *SHOWN.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

/// On the client, after a screen drew: over the creature's chest menu, what Ice and Fire's screen
/// for it draws. The client reads no menu's window, so a creature's menu is the chest menu of its
/// size shown after its server named it, until a screen closes.
pub fn screen_render_post(host: &dyn ClientHost, event: &mut ScreenRenderPostEvent<'_>) {
    let shown = SHOWN.lock().unwrap_or_else(|p| p.into_inner()).clone();
    let Some((kind, id, owner)) = shown else { return };
    if event.screen.menu != Some(kind.chest_menu()) {
        return;
    }
    match kind {
        Kind::Dragon => dragon_menu::draw_panel(host, event, id, &owner),
        Kind::Hippogryph => hippogryph_menu::draw(host, event, id),
    }
}
