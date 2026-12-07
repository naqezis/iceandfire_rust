//! Baby dragons on their owner's shoulders (`EntityDragonBase.mobInteract`, `rideTick`,
//! `updateRiding`, `hurt`).
//!
//! Its owner's empty-handed click (not sneaking) puts a stage-1 dragon on the owner, up to three
//! (`startRiding(player)`; a fourth click fails). Each tick the dragon stands still and sits by the
//! carrier's passenger index `i`:
//! - `radius` 0.5, −0.2 for the third, 2 more while the carrier glides;
//! - `angle` the carrier's body yaw in radians plus 90 for the second and −90 for the first, added
//!   as radians, as Ice and Fire writes it (about +117° and −117°);
//! - x `radius · sin(π + angle)`, z `radius · cos(angle)`, y 1.4 up (1.2 while the carrier sneaks),
//!   0.4 more for the third; it faces where the carrier looks.
//! A carrier who sneaks (the dragon's dismount key) or glides without riding anything puts them all
//! down. A dragon on a shoulder takes no arrow and no harm from its carrier.
//!
//! Horizon lets nothing ride a player, so the dragon isn't a passenger: the server holds it in
//! place each tick (still, without gravity or physics, `NoAI`), and the client draws it at the carrier's
//! drawn position and body turn, so it moves with him between the server's updates.
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentHolder, AttachmentQueries, AttachmentType, ClientHost, Compound, EntityRef, Holder,
    PlayerRef, RenderLivingPostEvent, ServerHost, Tag,
};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// A dragon's seat: its carrier's entity id (−1 for none) and its place among his dragons.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seat {
    pub carrier: i32,
    pub index: u8,
}

fn none() -> Seat {
    Seat { carrier: -1, index: 0 }
}

fn encode(s: &Seat) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    c.insert("Carrier".into(), Tag::Int(s.carrier));
    c.insert("Index".into(), Tag::Byte(s.index as i8));
    Ok(c)
}

fn decode(c: &Compound) -> Result<Seat, AttachmentError> {
    let carrier = match c.get(&"Carrier".into()) {
        Some(Tag::Int(v)) => *v,
        _ => -1,
    };
    let index = match c.get(&"Index".into()) {
        Some(Tag::Byte(v)) => (*v).clamp(0, 2) as u8,
        _ => 0,
    };
    Ok(Seat { carrier, index })
}

/// On the dragon, synced and saved: a dragon saved on a shoulder is put down when it comes back.
pub static SEAT: AttachmentType<Seat> = AttachmentType {
    namespace: "iceandfire",
    name: "shoulder",
    default: none,
    codec: Some(AttachmentCodec { encode, decode }),
    copy_on_death: false,
    sync: true,
};

/// Each carrier's dragons in the order they got on, by the carrier's UUID.
static CARRIED: LazyLock<Mutex<HashMap<u128, Vec<u32>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Each carried dragon's carrier, by entity id, for the damage check (which has no host).
static CARRIER_OF: LazyLock<Mutex<HashMap<u32, u32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Whether this dragon sits on a shoulder: it neither sleeps nor goes for food there, as a rider is
/// never on the ground.
pub fn carried(id: u32) -> bool {
    CARRIER_OF.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&id)
}

/// Held on a shoulder: still, without gravity, and without physics (`noPhysics`), so it neither
/// pushes its carrier nor is pushed, as a passenger and its vehicle don't push each other.
fn hold(host: &mut dyn ServerHost, dragon: EntityRef, on: bool) {
    let mut nbt = Compound::new();
    nbt.insert("NoAI".into(), Tag::Byte(on as i8));
    nbt.insert("NoGravity".into(), Tag::Byte(on as i8));
    let _ = dragon.merge_nbt(host, nbt);
    let _ = dragon.set_no_physics(host, on);
    if on {
        let _ = dragon.set_velocity(host, [0.0; 3]);
    }
}

fn set_seat(host: &mut dyn ServerHost, dragon: u32, seat: Seat) {
    let holder = Holder::Entity(dragon);
    if SEAT.get(host, holder).map(|s| s != seat).unwrap_or(true) {
        let _ = SEAT.set(host, holder, seat);
    }
}

/// The owner's empty-handed click on his stage-1 dragon: on his shoulder, unless he carries three.
/// True when it got on.
pub fn mount(host: &mut dyn ServerHost, player: PlayerRef, dragon: EntityRef) -> bool {
    let id = dragon.id();
    if CARRIER_OF.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&id) {
        return false;
    }
    {
        let mut carried = CARRIED.lock().unwrap_or_else(|p| p.into_inner());
        let list = carried.entry(player.uuid()).or_default();
        if list.len() >= 3 {
            return false;
        }
        list.push(id);
    }
    let index = CARRIED.lock().unwrap_or_else(|p| p.into_inner()).get(&player.uuid()).map_or(0, |l| l.len().saturating_sub(1));
    CARRIER_OF.lock().unwrap_or_else(|p| p.into_inner()).insert(id, player.entity().id());
    hold(host, dragon, true);
    // Seated at once, so a dragon held still is always one the next load puts down.
    set_seat(host, id, Seat { carrier: player.entity().id() as i32, index: index as u8 });
    true
}

fn put_down(host: &mut dyn ServerHost, id: u32) {
    CARRIER_OF.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    if let Some(dragon) = host.entity(id) {
        hold(host, dragon, false);
        set_seat(host, id, none());
    }
}

/// `updateRiding`'s place for the dragon at `index` of a carrier at `at`, turned `body_yaw`.
pub fn seat_offset(index: usize, body_yaw: f32, sneaking: bool, gliding: bool) -> [f64; 3] {
    let radius = if index == 2 { -0.2f32 } else { 0.5 } + if gliding { 2.0 } else { 0.0 };
    let angle = 0.017_453_292_5f32 * body_yaw + if index == 1 { 90.0 } else if index == 0 { -90.0 } else { 0.0 };
    let x = radius * (std::f32::consts::PI + angle).sin();
    let z = radius * angle.cos();
    let y = if sneaking { 1.2 } else { 1.4 } + if index == 2 { 0.4 } else { 0.0 };
    [x as f64, y, z as f64]
}

/// Each server tick's end: the carried dragons sit in their places, or get down.
pub fn tick_end(host: &mut dyn ServerHost) {
    let carriers: Vec<(u128, Vec<u32>)> =
        CARRIED.lock().unwrap_or_else(|p| p.into_inner()).iter().map(|(u, l)| (*u, l.clone())).collect();
    for (uuid, list) in carriers {
        let player = host.player(uuid);
        let pe = player.map(|p| p.entity());
        let alive = pe.and_then(|e| host.living(e)).and_then(|l| l.alive(&*host)).unwrap_or(false);
        let gliding = pe.and_then(|e| host.living(e)).and_then(|l| l.is_gliding(&*host)).unwrap_or(false);
        let riding = pe.is_some_and(|e| e.vehicle(&*host).is_some());
        let sneaking = pe.and_then(|e| e.is_shift_key_down(&*host)).unwrap_or(false);
        let level = pe.and_then(|e| e.level(&*host)).map(|l| l.dimension_id().to_string());
        // Everyone gets down: the carrier is gone or dead, sneaks, or glides on his own.
        if !alive || sneaking || (gliding && !riding) {
            for id in &list {
                put_down(host, *id);
            }
            CARRIED.lock().unwrap_or_else(|p| p.into_inner()).remove(&uuid);
            continue;
        }
        let Some(pe) = pe else { continue };
        let (Some(at), Some([yaw, _])) = (pe.position(&*host), pe.rotation(&*host)) else { continue };
        // A player's body turn, or his look where the game keeps none for him.
        let body = pe.body_yaw(&*host).unwrap_or(yaw);
        let mut kept = Vec::new();
        for id in list {
            let Some(dragon) = host.entity(id) else {
                CARRIER_OF.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
                continue;
            };
            let dragon_alive = host.living(dragon).and_then(|l| l.alive(&*host)).unwrap_or(false);
            let same_level = dragon.level(&*host).map(|l| l.dimension_id().to_string()) == level;
            if !dragon_alive || !same_level {
                put_down(host, id);
                continue;
            }
            kept.push(id);
        }
        for (i, id) in kept.iter().enumerate() {
            let Some(dragon) = host.entity(*id) else { continue };
            let o = seat_offset(i, body, sneaking, gliding);
            let _ = dragon.teleport_to(host, [at[0] + o[0], at[1] + o[1], at[2] + o[2]], Some([yaw, 0.0]));
            let _ = dragon.set_velocity(host, [0.0; 3]);
            set_seat(host, *id, Seat { carrier: pe.id() as i32, index: i as u8 });
        }
        CARRIED.lock().unwrap_or_else(|p| p.into_inner()).insert(uuid, kept);
    }
}

/// `hurt`: a dragon on a shoulder takes no arrow and nothing from its carrier.
pub fn refuses(dragon: u32, damage_type: &str, causing: i32) -> bool {
    let Some(carrier) = CARRIER_OF.lock().unwrap_or_else(|p| p.into_inner()).get(&dragon).copied() else { return false };
    damage_type.contains("arrow") || (causing > 0 && causing as u32 == carrier)
}

/// A dragon comes back from the disk: if it was saved on a shoulder, it is put down.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    if SEAT.get(host, Holder::Entity(id)).is_ok_and(|s| s.carrier >= 0)
        && let Some(dragon) = host.entity(id)
    {
        hold(host, dragon, false);
        set_seat(host, id, none());
    }
}

/// When the server stops: everyone's dragons are put down (the next start's join does it from the
/// saved seat).
pub fn forget_all() {
    CARRIED.lock().unwrap_or_else(|p| p.into_inner()).clear();
    CARRIER_OF.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

// ---- the client --------------------------------------------------------------------------------

/// What the client keeps of a carried dragon and its carrier: their positions a tick ago and now.
#[derive(Clone, Copy)]
struct Track {
    carrier: u32,
    index: usize,
    dragon: [[f64; 3]; 2],
    carrier_at: [[f64; 3]; 2],
    yaw: f32,
    gliding: bool,
    /// The local player's sneaking, when he is the carrier (his body isn't drawn in first person).
    sneak: bool,
}

static TRACKS: LazyLock<Mutex<HashMap<u32, Track>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Each player's body turn and crouch as last drawn (`render_living_post`), by entity id.
static BODIES: LazyLock<Mutex<HashMap<u32, (f32, bool)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Each client tick: the seats, and where the carried dragons and their carriers are.
pub fn client_tick(host: &mut dyn ClientHost) {
    let Ok(query) = host.query(&SEAT) else { return };
    let mut seats = Vec::new();
    for row in query.iter().flatten() {
        if row.value.carrier < 0 {
            continue;
        }
        if let AttachmentHolder::Entity(e) = row.holder {
            seats.push((e.id(), row.value));
        }
    }
    let local = host.local_player().map(|p| p.entity());
    let local_sneak = local.and_then(|e| e.is_shift_key_down(&*host)).unwrap_or(false);
    let mut tracks = TRACKS.lock().unwrap_or_else(|p| p.into_inner());
    let mut next = HashMap::new();
    for (id, seat) in seats {
        let (Some(dragon), Some(carrier)) = (host.entity(id), host.entity(seat.carrier as u32)) else { continue };
        let (Some(d), Some(c)) = (dragon.position(&*host), carrier.position(&*host)) else { continue };
        let yaw = carrier.rotation(&*host).map(|r| r[0]).unwrap_or(0.0);
        let gliding = host.living(carrier).and_then(|l| l.is_gliding(&*host)).unwrap_or(false);
        let before = tracks.get(&id).filter(|t| t.carrier == seat.carrier as u32);
        let track = Track {
            carrier: seat.carrier as u32,
            index: seat.index as usize,
            dragon: [before.map_or(d, |t| t.dragon[1]), d],
            carrier_at: [before.map_or(c, |t| t.carrier_at[1]), c],
            yaw,
            gliding,
            sneak: local.is_some_and(|e| e.id() == seat.carrier as u32) && local_sneak,
        };
        next.insert(id, track);
    }
    *tracks = next;
}

/// After a player is drawn: his body turn and crouch, for the dragons he carries.
pub fn note_body(event: &RenderLivingPostEvent<'_>) {
    if event.entity.kind != "minecraft:player" {
        return;
    }
    let crouching = event
        .parts
        .and_then(|p| p.get(mod_api::HumanoidPart::Body))
        .is_some_and(|b| b.pose.y > 1.0);
    BODIES.lock().unwrap_or_else(|p| p.into_inner()).insert(event.entity.id, (event.entity.body_yaw, crouching));
}

/// For a carried dragon's draw: how far to move it from where it is drawn to its place on the
/// carrier as he is drawn, and the way to face (the carrier's look).
pub fn render_offset(dragon: u32, partial: f32) -> Option<([f64; 3], f32)> {
    let track = TRACKS.lock().ok()?.get(&dragon).copied()?;
    let (body, crouching) = BODIES.lock().ok()?.get(&track.carrier).copied().unwrap_or((track.yaw, track.sneak));
    let p = partial as f64;
    let lerp = |a: [f64; 3], b: [f64; 3]| [a[0] + (b[0] - a[0]) * p, a[1] + (b[1] - a[1]) * p, a[2] + (b[2] - a[2]) * p];
    let d = lerp(track.dragon[0], track.dragon[1]);
    let c = lerp(track.carrier_at[0], track.carrier_at[1]);
    let o = seat_offset(track.index, body, crouching, track.gliding);
    Some(([c[0] + o[0] - d[0], c[1] + o[1] - d[1], c[2] + o[2] - d[2]], track.yaw))
}
