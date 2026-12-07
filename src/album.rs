//! The Weezer album over Alex (`PlayerRenderEvents.playerRender`): the player with Alex's UUID has
//! the blue album turning over his head, 1.25 times his height up, as an item on the ground
//! (`ItemDisplayContext.GROUND`), a turn of (tick − 1 + partial) / 20 radians about y. The capes
//! the same class lists for other players are commented out in 2.1.13 and draw nothing.
//!
//! The client knows a player's name, not his UUID: the server marks Alex with a synced attachment.
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentHolder, AttachmentQueries, AttachmentType, ClientHost, Compound, Holder,
    ItemDisplayContext, ItemStack, RenderLivingPostEvent, ServerHost, Tag,
};
use std::collections::HashSet;
use std::sync::{LazyLock, Mutex, OnceLock};

fn encode(on: &bool) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    c.insert("On".into(), Tag::Byte(*on as i8));
    Ok(c)
}

fn decode(c: &Compound) -> Result<bool, AttachmentError> {
    Ok(matches!(c.get(&"On".into()), Some(Tag::Byte(v)) if *v != 0))
}

fn off() -> bool {
    false
}

pub static ALBUM: AttachmentType<bool> = AttachmentType {
    namespace: "iceandfire",
    name: "album",
    default: off,
    codec: Some(AttachmentCodec { encode, decode }),
    copy_on_death: true,
    sync: true,
};

/// The players the server has looked at, by entity id.
static CHECKED: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// Each server tick: each player new to the server is marked if he is Alex, and unmarked if not.
pub fn tick(host: &mut dyn ServerHost) {
    for player in host.players().server_players() {
        let id = player.entity().id();
        if !CHECKED.lock().unwrap_or_else(|p| p.into_inner()).insert(id) {
            continue;
        }
        let alex = player.uuid() == crate::events::ALEX;
        let holder = Holder::Player(player.uuid());
        if ALBUM.get(host, holder).unwrap_or(false) != alex {
            let _ = ALBUM.set(host, holder, alex);
        }
    }
}

/// When the server stops.
pub fn forget_all() {
    CHECKED.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// The players the client sees marked, by entity id.
static SEEN: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
static STACK: OnceLock<Option<ItemStack>> = OnceLock::new();

/// Each client tick: who has the album.
pub fn client_tick(host: &mut dyn ClientHost) {
    let Ok(query) = host.query(&ALBUM) else { return };
    let mut seen = HashSet::new();
    for row in query.iter().flatten() {
        if !row.value {
            continue;
        }
        match row.holder {
            AttachmentHolder::Player(p) => {
                seen.insert(p.entity().id());
            }
            AttachmentHolder::Entity(e) => {
                seen.insert(e.id());
            }
            _ => {}
        }
    }
    *SEEN.lock().unwrap_or_else(|p| p.into_inner()) = seen;
}

/// After a player is drawn: the album, if he has it.
pub fn render(host: &dyn ClientHost, event: &mut RenderLivingPostEvent<'_>) {
    let entity = event.entity;
    if entity.kind != "minecraft:player" || !SEEN.lock().unwrap_or_else(|p| p.into_inner()).contains(&entity.id) {
        return;
    }
    let Some(stack) = STACK
        .get_or_init(|| {
            let id = mod_api::Identifier::parse("iceandfire:weezer_blue_album").ok()?;
            ItemStack::new(host.item_key(&id)?, 1)
        })
        .clone()
    else {
        return;
    };
    let draw = &mut *event.draw;
    let ticks = entity.age - 1.0;
    draw.push();
    // The event's pose stack stands at the feet, not turned with the body.
    draw.rotate_about([0.0, 1.0, 0.0], entity.body_yaw, [0.0; 3]);
    // `getBbHeight() * 1.25`: a standing player's 1.8.
    draw.translate([0.0, 1.8 * 1.25, 0.0]);
    draw.rotate_about([0.0, 1.0, 0.0], (ticks / 20.0).to_degrees(), [0.0; 3]);
    let _ = draw.item(&stack, ItemDisplayContext::Ground, None, 0);
    draw.pop();
}
