//! Chains (`ChainData`, `ItemChain`, `EntityChainTie`, `RenderChain`, the chain parts of
//! `ServerEvents`). A chain used on a living creature chains it to the player; the sticky chain
//! instead moves the player's chained creatures onto it, or, sneaking, frees it of every chain.
//! Right-clicking a wall ties the player's chained creatures within 30 blocks to it; clicking a
//! wall they are tied to with none in hand frees them. A chained creature further than 7 blocks
//! from what holds it is pulled back. The holder clicking it takes the chain back; a creature
//! that dies drops its chains, and so do those tied to a wall that is gone.
//!
//! Ice and Fire ties chains to a wall with a hanging entity (`EntityChainTie`); Horizon lets no
//! mod type copy a hanging entity, so a tie here is the wall's position in the chained
//! creature's data, and its knot is drawn with the creature's chain.
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentHolder, AttachmentQueries, AttachmentType, BlockEntityDrawContext,
    ClientHost, Compound, EntityRef, EntityUuid, Hand, Holder, InteractionResult, ItemStack, LevelRef,
    RenderLivingPostEvent, ServerHost, Tag,
};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

/// One chain: to an entity (its UUID, and its id as the server last found it), or to a wall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Link {
    Entity { uuid: u128, id: u32 },
    Wall([i32; 3]),
}

fn uuid_ints(uuid: u128) -> Vec<i32> {
    (0..4).map(|i| (uuid >> (96 - 32 * i)) as u32 as i32).collect()
}

fn ints_uuid(ints: &[i32]) -> Option<u128> {
    (ints.len() == 4).then(|| ints.iter().fold(0u128, |u, &i| (u << 32) | i as u32 as u128))
}

fn encode(links: &Vec<Link>) -> Result<Compound, AttachmentError> {
    let (mut entities, mut walls) = (Vec::new(), Vec::new());
    for link in links {
        match *link {
            Link::Entity { uuid, id } => {
                let mut e = Compound::new();
                e.insert("uuid".into(), Tag::IntArray(uuid_ints(uuid)));
                e.insert("id".into(), Tag::Int(id as i32));
                entities.push(Tag::Compound(e));
            }
            Link::Wall(pos) => walls.push(Tag::IntArray(pos.to_vec())),
        }
    }
    let mut c = Compound::new();
    c.insert("entities".into(), Tag::List(entities));
    c.insert("walls".into(), Tag::List(walls));
    Ok(c)
}

fn decode(c: &Compound) -> Result<Vec<Link>, AttachmentError> {
    let mut links = Vec::new();
    if let Some(Tag::List(entities)) = c.get(&"entities".into()) {
        for e in entities {
            let Tag::Compound(e) = e else { continue };
            let uuid = match e.get(&"uuid".into()) {
                Some(Tag::IntArray(ints)) => ints_uuid(ints),
                _ => None,
            };
            let id = match e.get(&"id".into()) {
                Some(Tag::Int(id)) => *id as u32,
                _ => 0,
            };
            if let Some(uuid) = uuid {
                links.push(Link::Entity { uuid, id });
            }
        }
    }
    if let Some(Tag::List(walls)) = c.get(&"walls".into()) {
        for w in walls {
            if let Tag::IntArray(p) = w
                && p.len() == 3
            {
                links.push(Link::Wall([p[0], p[1], p[2]]));
            }
        }
    }
    Ok(links)
}

fn none() -> Vec<Link> {
    Vec::new()
}

/// What a living entity is chained to: saved with it, and synced for its chains to be drawn.
pub static CHAINS: AttachmentType<Vec<Link>> = AttachmentType {
    namespace: "iceandfire",
    name: "chains",
    default: none,
    codec: Some(AttachmentCodec { encode, decode }),
    copy_on_death: false,
    sync: true,
};

const CHAIN: &str = "iceandfire:chain";
const STICKY: &str = "iceandfire:chain_sticky";
/// How far a player's chained creatures are found for a wall or a sticky chain.
const WALL_REACH: f64 = 30.0;
const STICKY_REACH: f64 = 60.0;
/// The slack before a chain pulls.
const SLACK: f64 = 7.0;
const SOUND: &str = "minecraft:item.armor.equip_chain";

/// The chained creatures the server pulls.
static TRACKED: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
static TICKS: Mutex<u64> = Mutex::new(0);
/// The last click handled (player, creature, server tick): the game tells a click on a creature
/// twice (its `interact_at` and `interact`), and a chain is put on or taken off once.
static LAST_CLICK: Mutex<Option<(u128, u32, u64)>> = Mutex::new(None);
/// The last wall click handled (player, wall, server tick, whether it freed the tied): the game
/// tells a block click once a hand, and the click is one.
static LAST_WALL: Mutex<Option<(u128, [i32; 3], u64, bool)>> = Mutex::new(None);

fn links(host: &mut dyn ServerHost, id: u32) -> Vec<Link> {
    CHAINS.get(host, Holder::Entity(id)).unwrap_or_default()
}

fn set_links(host: &mut dyn ServerHost, id: u32, links: Vec<Link>) {
    let empty = links.is_empty();
    let _ = CHAINS.set(host, Holder::Entity(id), links);
    let mut tracked = TRACKED.lock().unwrap_or_else(|p| p.into_inner());
    if empty {
        tracked.remove(&id);
    } else {
        tracked.insert(id);
    }
}

fn chained_to(links: &[Link], uuid: u128) -> Option<usize> {
    links.iter().position(|l| matches!(l, Link::Entity { uuid: u, .. } if *u == uuid))
}

/// `attachChain`: once only.
fn attach(links: &mut Vec<Link>, link: Link) {
    let same = |l: &Link| match (l, &link) {
        (Link::Entity { uuid: a, .. }, Link::Entity { uuid: b, .. }) => a == b,
        (a, b) => a == b,
    };
    if !links.iter().any(same) {
        links.push(link);
    }
}

fn chain_stack(host: &dyn ServerHost, count: u32) -> Option<ItemStack> {
    let id = mod_api::Identifier::parse(CHAIN).ok()?;
    ItemStack::new(host.item_key(&id)?, count)
}

/// `count` chains dropped at `at`, with the usual pickup delay.
fn drop_chains(host: &mut dyn ServerHost, level: LevelRef, at: [f64; 3], count: u32) {
    if count > 0
        && let Some(stack) = chain_stack(&*host, count)
    {
        let _ = level.spawn_item(host, at[0], at[1], at[2], stack, 10);
    }
}

fn living_within(host: &mut dyn ServerHost, level: LevelRef, at: [f64; 3], reach: f64) -> Vec<EntityRef> {
    let lo = [at[0] - reach, at[1] - reach, at[2] - reach];
    let hi = [at[0] + reach, at[1] + reach, at[2] + reach];
    level.entities_in(&*host, lo, hi).unwrap_or_default().into_iter().filter(|e| host.living(*e).is_some()).collect()
}

/// A player clicks a living creature (`ServerEvents.onEntityInteract`, then
/// `ItemChain.interactLivingEntity`): a creature chained to them is freed and the chain given
/// back; with a chain in hand it is chained.
pub fn interact(host: &mut dyn ServerHost, target: u32, stack: Option<&ItemStack>, hand: Hand) -> Option<InteractionResult> {
    // The main hand's click only: the client, not knowing of chains, sends the other hand's too,
    // sometimes a tick later.
    if hand != Hand::Main {
        return None;
    }
    let player = host.players().acting_player()?;
    let target_ref = host.entity(target)?;
    host.living(target_ref)?;
    let puuid = player.uuid();
    let now = *TICKS.lock().unwrap_or_else(|p| p.into_inner());
    let mut last = LAST_CLICK.lock().unwrap_or_else(|p| p.into_inner());
    if *last == Some((puuid, target, now)) {
        return Some(InteractionResult::Success);
    }
    let mut tl = links(host, target);
    let holds_chain = stack.is_some_and(|s| matches!(s.item().id(&*host).as_str(), CHAIN | STICKY));
    if chained_to(&tl, puuid).is_some() || holds_chain {
        *last = Some((puuid, target, now));
    }
    drop(last);
    if let Some(i) = chained_to(&tl, puuid) {
        tl.remove(i);
        set_links(host, target, tl);
        if let (Some(level), Some(at)) = (target_ref.level(&*host), target_ref.position(&*host)) {
            drop_chains(host, level, [at[0], at[1] + 1.0, at[2]], 1);
        }
        return Some(InteractionResult::Success);
    }
    let sticky = match stack.map(|s| s.item().id(&*host)).as_deref() {
        Some(CHAIN) => false,
        Some(STICKY) => true,
        _ => return None,
    };
    let pe = player.entity();
    let plink = Link::Entity { uuid: puuid, id: pe.id() };
    if sticky {
        let (Some(level), Some(at)) = (pe.level(&*host), pe.position(&*host)) else { return Some(InteractionResult::Success) };
        let nearby = living_within(host, level, at, STICKY_REACH);
        let tuuid = target_ref.uuid(host).unwrap_or(0);
        if pe.is_shift_key_down(&*host).unwrap_or(false) {
            // Freed of every chain, and nothing stays chained to it; no chain is used.
            set_links(host, target, Vec::new());
            for n in nearby {
                let mut nl = links(host, n.id());
                if let Some(i) = chained_to(&nl, tuuid) {
                    nl.remove(i);
                    set_links(host, n.id(), nl);
                }
            }
            return Some(InteractionResult::Success);
        }
        let mut moved = false;
        for n in nearby {
            if n.id() == target {
                continue;
            }
            let mut nl = links(host, n.id());
            if let Some(i) = chained_to(&nl, puuid) {
                nl.remove(i);
                attach(&mut nl, Link::Entity { uuid: tuuid, id: target });
                set_links(host, n.id(), nl);
                moved = true;
            }
        }
        if !moved {
            attach(&mut tl, plink);
            set_links(host, target, tl);
        }
    } else {
        attach(&mut tl, plink);
        set_links(host, target, tl);
    }
    if !player.is_creative(&*host).unwrap_or(false)
        && let (Some(s), Some(l)) = (stack, host.living(pe))
    {
        let _ = l.set_hand_item(host, hand, s.clone().shrink(1));
    }
    Some(InteractionResult::Success)
}

/// Whether the block at `pos` is a wall (`WallBlock`).
fn is_wall(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level.block(&*host, pos).is_some_and(|b| host.block_in_tag(b, "minecraft:walls") == Some(true))
}

/// A player right-clicks a block (`ServerEvents.onPlayerRightClick`, `ItemChain.useOn`,
/// `EntityChainTie.interact`): at a wall, their chained creatures within 30 blocks are tied to
/// it; with none, the creatures tied there are freed and drop their chains. True when it freed
/// them: Ice and Fire's tie took that click, not the wall.
pub fn block_clicked(host: &mut dyn ServerHost, player: u128, pos: [i32; 3], hand: Hand) -> bool {
    if hand != Hand::Main {
        return false;
    }
    let now = *TICKS.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((who, at, tick, freed)) = *LAST_WALL.lock().unwrap_or_else(|p| p.into_inner())
        && who == player
        && at == pos
        && tick == now
    {
        return freed;
    }
    let freed = wall_click(host, player, pos);
    *LAST_WALL.lock().unwrap_or_else(|p| p.into_inner()) = Some((player, pos, now, freed));
    freed
}

fn wall_click(host: &mut dyn ServerHost, player: u128, pos: [i32; 3]) -> bool {
    let Some(p) = host.player(player) else { return false };
    let Some(level) = p.entity().level(&*host) else { return false };
    if !is_wall(host, level, pos) {
        return false;
    }
    let center = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
    let nearby = living_within(host, level, center, WALL_REACH);
    let tied_before = nearby.iter().any(|e| links(host, e.id()).contains(&Link::Wall(pos)));
    let mut moved = false;
    for e in &nearby {
        let mut l = links(host, e.id());
        if let Some(i) = chained_to(&l, player) {
            l.remove(i);
            attach(&mut l, Link::Wall(pos));
            set_links(host, e.id(), l);
            moved = true;
        }
    }
    if moved {
        if !tied_before {
            let _ = level.play_sound(host, SOUND, center, mod_api::SoundSource::Neutral, 1.0, 1.0);
        }
        return false;
    }
    if tied_before {
        release_wall(host, level, pos);
        return true;
    }
    false
}

/// The tie at `pos` is gone (`EntityChainTie.remove`): every creature within 30 blocks tied
/// there is freed and drops a chain where the tie was.
fn release_wall(host: &mut dyn ServerHost, level: LevelRef, pos: [i32; 3]) {
    let center = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
    let _ = level.play_sound(host, SOUND, center, mod_api::SoundSource::Neutral, 1.0, 1.0);
    for e in living_within(host, level, center, WALL_REACH) {
        let mut l = links(host, e.id());
        if let Some(i) = l.iter().position(|x| *x == Link::Wall(pos)) {
            l.remove(i);
            set_links(host, e.id(), l);
            drop_chains(host, level, [center[0], center[1] + 1.0, center[2]], 1);
        }
    }
}

/// A player broke a block: a wall with ties lets them go.
pub fn block_broken(host: &mut dyn ServerHost, pos: [i32; 3]) {
    let Some(p) = host.players().acting_player() else { return };
    let Some(level) = p.entity().level(&*host) else { return };
    let center = [pos[0] as f64 + 0.5, pos[1] as f64 + 0.5, pos[2] as f64 + 0.5];
    if living_within(host, level, center, WALL_REACH).iter().any(|e| links(host, e.id()).contains(&Link::Wall(pos))) {
        release_wall(host, level, pos);
    }
}

/// A living entity joined its level: one saved chained is pulled again.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    if !links(host, id).is_empty() {
        TRACKED.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
    }
}

/// `onEntityDie`: its chains fall a block above it.
pub fn died(host: &mut dyn ServerHost, id: u32) {
    let l = links(host, id);
    if l.is_empty() {
        return;
    }
    set_links(host, id, Vec::new());
    if let Some(e) = host.entity(id)
        && let (Some(level), Some(at)) = (e.level(&*host), e.position(&*host))
    {
        drop_chains(host, level, [at[0], at[1] + 1.0, at[2]], l.len() as u32);
    }
}

/// Where a link holds: an entity's position (found again by its UUID when its id went stale),
/// or the tie's middle.
fn holder_position(host: &mut dyn ServerHost, link: &mut Link) -> Option<[f64; 3]> {
    match link {
        Link::Wall(p) => Some([p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5]),
        Link::Entity { uuid, id } => {
            let current = host.entity(*id).filter(|e| e.uuid(host) == Some(*uuid));
            let e = match current {
                Some(e) => e,
                None => {
                    let e = host.entity_by_uuid(EntityUuid(*uuid))?;
                    *id = e.id();
                    e
                }
            };
            e.position(&*host)
        }
    }
}

/// Each server tick (`ChainData.tickChain`): a creature further than 7 blocks from what holds
/// its chain is pulled toward it; every 100 ticks a tie whose wall is gone lets go
/// (`HangingEntity`'s check).
pub fn tick(host: &mut dyn ServerHost) {
    let ticks = {
        let mut t = TICKS.lock().unwrap_or_else(|p| p.into_inner());
        *t += 1;
        *t
    };
    let tracked: Vec<u32> = TRACKED.lock().unwrap_or_else(|p| p.into_inner()).iter().copied().collect();
    for id in tracked {
        let Some(e) = host.entity(id) else {
            TRACKED.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            continue;
        };
        let mut l = links(host, id);
        if l.is_empty() {
            TRACKED.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            continue;
        }
        let before = l.clone();
        let Some(at) = e.position(&*host) else { continue };
        let mut push = [0.0f64; 3];
        for link in l.iter_mut() {
            let Some(h) = holder_position(host, link) else { continue };
            let d = [h[0] - at[0], h[1] - at[1], h[2] - at[2]];
            let distance = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if distance > SLACK {
                let (x, y, z) = (d[0] / distance, d[1] / distance, d[2] / distance);
                push[0] += x * x.abs() * 0.4;
                push[1] += y * y.abs() * 0.2;
                push[2] += z * z.abs() * 0.4;
            }
        }
        if push != [0.0; 3]
            && let Some(v) = e.velocity(&*host)
        {
            let _ = e.set_velocity(host, [v[0] + push[0], v[1] + push[1], v[2] + push[2]]);
        }
        if l != before {
            set_links(host, id, l.clone());
        }
        if ticks % 100 == 0
            && let Some(level) = e.level(&*host)
        {
            for link in &l {
                if let Link::Wall(pos) = *link
                    && level.is_loaded(&*host, pos)
                    && !is_wall(host, level, pos)
                {
                    release_wall(host, level, pos);
                }
            }
        }
    }
}

/// When the server stops.
pub fn forget_all() {
    TRACKED.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

// ---- The client: chains and ties drawn (`RenderChain`, `RenderChainTie`) ----

/// The chained entities this client sees and their links.
static SEEN: LazyLock<Mutex<HashMap<u32, Vec<Link>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Where each entity a chain touches stood the last two client ticks, to draw both ends of a
/// chain where the frame puts them.
static TRACK: LazyLock<Mutex<HashMap<u32, ([f64; 3], [f64; 3], f64)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Each client tick: who is chained, and where the entities at both ends stand.
pub fn client_tick(host: &mut dyn ClientHost) {
    let Ok(query) = host.query(&CHAINS) else { return };
    let mut seen = HashMap::new();
    for row in query.iter().flatten() {
        if let AttachmentHolder::Entity(entity) = row.holder
            && !row.value.is_empty()
        {
            seen.insert(entity.id(), row.value.clone());
        }
    }
    let mut ids: HashSet<u32> = seen.keys().copied().collect();
    for links in seen.values() {
        for link in links {
            if let Link::Entity { id, .. } = link {
                ids.insert(*id);
            }
        }
    }
    let mut track = TRACK.lock().unwrap_or_else(|p| p.into_inner());
    track.retain(|id, _| ids.contains(id));
    for id in ids {
        let Some(e) = host.entity(id) else { continue };
        let (Some(at), height) = (e.position(host), e.dimensions(host).map_or(0.0, |[_, h]| h)) else { continue };
        let entry = track.entry(id).or_insert((at, at, height));
        *entry = (entry.1, at, height);
    }
    *SEEN.lock().unwrap_or_else(|p| p.into_inner()) = seen;
}

fn lerp(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t]
}

const LINK_SPRITE: &str = "iceandfire:entity/misc/chain_link";
const TIE_SPRITE: &str = "iceandfire:entity/misc/chain_tie";

/// A band from `a` to `b` across `[x, z]` offsets `p` and `q` (blocks) of the band's own frame,
/// its texture running one repeat a block from `v0` (`RenderChain`'s quads, both sides).
#[allow(clippy::too_many_arguments)]
fn band(draw: &mut dyn BlockEntityDrawContext, a: [f32; 3], axis: [f32; 3], side: [f32; 3], length: f32, v0: f32) {
    let at = |t: f32, s: f32| [a[0] + axis[0] * t + side[0] * s, a[1] + axis[1] * t + side[1] * s, a[2] + axis[2] * t + side[2] * s];
    let mut t = 0.0f32;
    while t < length {
        let v = v0 + t;
        let next = (v.floor() + 1.0 - v0).min(length);
        let (va, vb) = ((v - v.floor()) * 16.0, (v0 + next - v.floor()) * 16.0);
        // Corner order: along the chain first (v), then across it (u); then the back.
        let c = [at(t, 1.0), at(next, 1.0), at(next, -1.0), at(t, -1.0)];
        let _ = draw.quad(LINK_SPRITE, c, [8.0, va, 0.0, vb], 0xFFFFFF);
        let _ = draw.quad(LINK_SPRITE, [c[3], c[2], c[1], c[0]], [0.0, va, 8.0, vb], 0xFFFFFF);
        t = next;
    }
}

/// The knot round a wall's post (`ModelChainTie`: a box of 8 by 12 by 8 grown by one, from a
/// 32 by 32 texture), its middle at `c`, its foot a sixteenth above the wall's.
fn knot(draw: &mut dyn BlockEntityDrawContext, c: [f32; 3]) {
    let (r, y0, y1) = (5.0 / 16.0, c[1] + 1.0 / 16.0, c[1] + 15.0 / 16.0);
    let (x0, x1, z0, z1) = (c[0] - r, c[0] + r, c[2] - r, c[2] + r);
    // Each face seen from outside: top left, bottom left, bottom right, top right; its part of
    // the texture in sixteenths of the texture's side (8 of its 32 pixels are 4).
    let faces: [([[f32; 3]; 4], [f32; 4]); 6] = [
        // North, south, west, east.
        ([[x1, y1, z0], [x1, y0, z0], [x0, y0, z0], [x0, y1, z0]], [4.0, 4.0, 8.0, 10.0]),
        ([[x0, y1, z1], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1]], [12.0, 4.0, 16.0, 10.0]),
        ([[x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]], [0.0, 4.0, 4.0, 10.0]),
        ([[x1, y1, z1], [x1, y0, z1], [x1, y0, z0], [x1, y1, z0]], [8.0, 4.0, 12.0, 10.0]),
        // Top, bottom.
        ([[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]], [4.0, 0.0, 8.0, 4.0]),
        ([[x1, y0, z0], [x1, y0, z1], [x0, y0, z1], [x0, y0, z0]], [8.0, 0.0, 12.0, 4.0]),
    ];
    for (corners, uv) in faces {
        let _ = draw.quad(TIE_SPRITE, corners, uv, 0xFFFFFF);
    }
}

/// After a chained creature is drawn: a chain from its middle (two fifths up) to the middle of
/// what holds it, as two crossed bands of chain links, and the knot of each wall it is tied to.
pub fn render(_host: &dyn ClientHost, event: &mut RenderLivingPostEvent<'_>) {
    let id = event.entity.id;
    let Some(links) = SEEN.lock().ok().and_then(|s| s.get(&id).cloned()) else { return };
    let track = TRACK.lock().unwrap_or_else(|p| p.into_inner());
    let Some(&(prev, cur, height)) = track.get(&id) else { return };
    let t = event.entity.partial as f64;
    let me = lerp(prev, cur, t);
    let start = [0.0f64, height * 0.4, 0.0];
    let draw: &mut dyn BlockEntityDrawContext = &mut *event.draw;
    draw.push();
    draw.rotate_about([0.0, 1.0, 0.0], event.entity.body_yaw, [0.0, 0.0, 0.0]);
    for link in links {
        let end = match link {
            Link::Entity { id: holder, .. } => {
                let Some(&(hp, hc, hh)) = track.get(&holder) else { continue };
                let h = lerp(hp, hc, t);
                [h[0] - me[0], h[1] + hh * 0.5 - me[1], h[2] - me[2]]
            }
            Link::Wall(p) => {
                let c = [p[0] as f64 + 0.5 - me[0], p[1] as f64 - me[1], p[2] as f64 + 0.5 - me[2]];
                knot(draw, [c[0] as f32, c[1] as f32, c[2] as f32]);
                [c[0], c[1] + 0.9375, c[2]]
            }
        };
        let d = [end[0] - start[0], end[1] - start[1], end[2] - start[2]];
        let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if length < 1e-3 {
            continue;
        }
        let axis = [d[0] / length, d[1] / length, d[2] / length];
        // Two directions across the chain, a radian apart (Ice and Fire's two quads).
        let up = if axis[1].abs() > 0.99 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let norm = |a: [f64; 3]| {
            let l = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt().max(1e-9);
            [a[0] / l, a[1] / l, a[2] / l]
        };
        let e1 = norm(cross(axis, up));
        let e2 = cross(axis, e1);
        let (s, c) = (1.0f64.sin(), 1.0f64.cos());
        let w = 0.2;
        let side1 = [e1[0] * w, e1[1] * w, e1[2] * w];
        let side2 = [(e1[0] * c + e2[0] * s) * w, (e1[1] * c + e2[1] * s) * w, (e1[2] * c + e2[2] * s) * w];
        let f = |a: [f64; 3]| [a[0] as f32, a[1] as f32, a[2] as f32];
        band(draw, f(start), f(axis), f(side1), length as f32, 0.0);
        band(draw, f(start), f(axis), f(side2), length as f32, 0.75);
    }
    draw.pop();
}
