//! Frozen in ice (`FrozenData`, `RenderFrozenState`): an ice dragon's breath, an iced dragonbone
//! sword or ice dragonsteel freezes what it hits for a while. A frozen creature barely moves (a
//! quarter of its sideways speed, pulled down faster in the air), sits in a box of frosted ice
//! that cracks as it thaws, and thaws when its time runs out, when it burns (the fire goes out
//! with it), when it dies, or at once if it is an ice dragon. A player in creative moves freely.
use crate::dragon::DragonKind;
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentHolder, AttachmentQueries, AttachmentType, BlockEntityDrawContext,
    ClientHost, Compound, EntityRef, Holder, ParticleKey, ParticleOptions, RenderLivingPostEvent,
    ServerHost, Tag,
};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, OnceLock};

fn encode(ticks: &u32) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    c.insert("frozenTicks".into(), Tag::Int(*ticks as i32));
    Ok(c)
}

fn decode(c: &Compound) -> Result<u32, AttachmentError> {
    Ok(match c.get(&"frozenTicks".into()) {
        Some(Tag::Int(v)) => (*v).max(0) as u32,
        _ => 0,
    })
}

fn none() -> u32 {
    0
}

/// The ticks a creature stays frozen, 0 when it isn't: saved with it and synced for its ice.
pub static FROZEN: AttachmentType<u32> = AttachmentType {
    namespace: "iceandfire",
    name: "frozen",
    default: none,
    codec: Some(AttachmentCodec { encode, decode }),
    copy_on_death: false,
    sync: true,
};

/// The frozen creatures the server ticks.
static ACTIVE: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
/// The thaw's particle (`minecraft:block`), asked for at registration.
pub static BLOCK_PARTICLE: OnceLock<ParticleKey> = OnceLock::new();

/// `setFrozen`: `target` is frozen for `ticks` (a glass sound when it wasn't already).
pub fn freeze(host: &mut dyn ServerHost, target: EntityRef, ticks: u32) {
    if host.living(target).is_none() {
        return;
    }
    let holder = Holder::Entity(target.id());
    if FROZEN.get(host, holder).unwrap_or(0) == 0 {
        let _ = target.play_sound(host, "minecraft:block.glass.place", 1.0, 1.0);
    }
    let _ = FROZEN.set(host, holder, ticks);
    ACTIVE.lock().unwrap_or_else(|p| p.into_inner()).insert(target.id());
}

/// `clearFrozen`: the ice breaks (15 pieces of dragon ice, a glass sound) and the creature is free.
fn thaw(host: &mut dyn ServerHost, entity: EntityRef) {
    let _ = FROZEN.set(host, Holder::Entity(entity.id()), 0);
    ACTIVE.lock().unwrap_or_else(|p| p.into_inner()).remove(&entity.id());
    if let (Some(level), Some(pos), Some([w, h])) = (entity.level(&*host), entity.position(&*host), entity.dimensions(&*host))
        && let Some(&key) = BLOCK_PARTICLE.get()
    {
        let options = ParticleOptions::block(key, "iceandfire:block/dragon_ice".into(), 0xFFFFFF);
        let _ = level.send_particles(host, &options, None, [pos[0], pos[1] + h / 2.0, pos[2]], [w / 2.0, h / 2.0, w / 2.0], 0.0, 15);
    }
    let _ = entity.play_sound(host, "minecraft:block.glass.break", 3.0, 1.0);
}

/// A creature joining its level: one saved frozen keeps thawing.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    if FROZEN.get(host, Holder::Entity(id)).unwrap_or(0) > 0 {
        ACTIVE.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
    }
}

/// Each server tick (`tickFrozen`): the frozen creatures count down, thaw, and are held.
pub fn tick(host: &mut dyn ServerHost) {
    let active: Vec<u32> = ACTIVE.lock().unwrap_or_else(|p| p.into_inner()).iter().copied().collect();
    for id in active {
        let Some(entity) = host.entity(id) else {
            ACTIVE.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            continue;
        };
        let holder = Holder::Entity(id);
        let ticks = FROZEN.get(host, holder).unwrap_or(0);
        if ticks == 0 {
            ACTIVE.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            continue;
        }
        let kind = entity.kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
        if kind == DragonKind::Ice.entity_type() {
            thaw(host, entity);
            continue;
        }
        if entity.fire_ticks(&*host).is_some_and(|f| f > 0) {
            thaw(host, entity);
            let _ = entity.clear_fire(host);
            continue;
        }
        if host.living(entity).and_then(|l| l.health(&*host)).is_none_or(|h| h <= 0.0) {
            thaw(host, entity);
            continue;
        }
        if ticks <= 1 {
            thaw(host, entity);
            continue;
        }
        let _ = FROZEN.set(host, holder, ticks - 1);
        let creative = entity
            .uuid(host)
            .and_then(|u| host.player(u))
            .is_some_and(|p| p.is_creative(&*host).unwrap_or(false));
        if !creative && let Some(v) = entity.velocity(&*host) {
            let mut v = [v[0] * 0.25, v[1], v[2] * 0.25];
            if kind != "minecraft:ender_dragon" && !entity.on_ground(&*host).unwrap_or(true) {
                v[1] -= 0.2;
            }
            let _ = entity.set_velocity(host, v);
        }
    }
}

/// When the server stops.
pub fn forget_all() {
    ACTIVE.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// On the client: the frozen creatures it sees, and how long they have left.
static SEEN: LazyLock<Mutex<HashMap<u32, u32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Each client tick: read who is frozen.
pub fn client_tick(host: &mut dyn ClientHost) {
    let Ok(query) = host.query(&FROZEN) else { return };
    let mut seen = HashMap::new();
    for row in query.iter().flatten() {
        if let AttachmentHolder::Entity(entity) = row.holder
            && *row.value > 0
        {
            seen.insert(entity.id(), *row.value);
        }
    }
    *SEEN.lock().unwrap_or_else(|p| p.into_inner()) = seen;
}

/// How often the ice's texture repeats per block over each side (`renderMovingAABB`: UVs of
/// 0.425 x the box's size either side of 0 on a texture that wraps, so a seam down the middle).
const REPEAT: f32 = 0.85;

/// The whole numbers `a + s * (b - a)` crosses for `s` in 0..1, as the `s` where it does, with
/// 0 and 1: where one side's texture repeats.
fn cuts(a: f32, b: f32) -> Vec<f32> {
    let mut out = vec![0.0];
    if (b - a).abs() > 1e-6 {
        let mut k = a.min(b).floor() + 1.0;
        while k < a.max(b) {
            out.push((k - a) / (b - a));
            k += 1.0;
        }
    }
    out.push(1.0);
    out.sort_by(|x, y| x.total_cmp(y));
    out
}

/// One side of the ice: corners `c` in the order Ice and Fire gives them, the first two along v
/// and the next two along u (outside, counter-clockwise), with u at the first and third corner
/// and v at the first and second, in repeats of the texture. Drawn a piece per repeat, as the
/// atlas holds each texture once.
fn side(draw: &mut dyn BlockEntityDrawContext, sprite: &str, c: [[f32; 3]; 4], u: [f32; 2], v: [f32; 2]) {
    let e1 = [c[1][0] - c[0][0], c[1][1] - c[0][1], c[1][2] - c[0][2]];
    let e2 = [c[2][0] - c[1][0], c[2][1] - c[1][1], c[2][2] - c[1][2]];
    let at = |t: f32, s: f32| [c[0][0] + t * e1[0] + s * e2[0], c[0][1] + t * e1[1] + s * e2[1], c[0][2] + t * e1[2] + s * e2[2]];
    let (su, sv) = (cuts(u[0], u[1]), cuts(v[0], v[1]));
    for s in su.windows(2) {
        let (ua, ub) = (u[0] + s[0] * (u[1] - u[0]), u[0] + s[1] * (u[1] - u[0]));
        let k = ((ua + ub) / 2.0).floor();
        for t in sv.windows(2) {
            let (va, vb) = (v[0] + t[0] * (v[1] - v[0]), v[0] + t[1] * (v[1] - v[0]));
            let m = ((va + vb) / 2.0).floor();
            let corners = [at(t[0], s[0]), at(t[1], s[0]), at(t[1], s[1]), at(t[0], s[1])];
            let uv = [(ua - k) * 16.0, (va - m) * 16.0, (ub - k) * 16.0, (vb - m) * 16.0];
            let _ = draw.quad(sprite, corners, uv, 0xFFFFFF);
        }
    }
}

/// After a creature is drawn: its ice, a box a little inside its sides and a little over its
/// head, along the world's axes, frosted ice that cracks as it thaws, full bright
/// (`RenderFrozenState`).
pub fn render(host: &dyn ClientHost, event: &mut RenderLivingPostEvent<'_>) {
    let Some(ticks) = SEEN.lock().ok().and_then(|s| s.get(&event.entity.id).copied()) else { return };
    let Some([w, h]) = host.entity(event.entity.id).and_then(|e| e.dimensions(host)) else { return };
    let sprite = match ticks {
        t if t >= 100 => "block/frosted_ice_0",
        t if t >= 50 => "block/frosted_ice_1",
        t if t >= 20 => "block/frosted_ice_2",
        _ => "block/frosted_ice_3",
    };
    let r = w as f32 / 2.0 - 0.125;
    let (x0, x1, y0, y1, z0, z1) = (-r, r, 0.0, h as f32 + 0.325, -r, r);
    let (hu, hv) = (REPEAT * r, REPEAT * (y1 - y0) / 2.0);
    let draw: &mut dyn BlockEntityDrawContext = &mut *event.draw;
    let light = draw.light();
    draw.push();
    draw.rotate_about([0.0, 1.0, 0.0], event.entity.body_yaw, [0.0, 0.0, 0.0]);
    draw.set_light(0xF0F0);
    // East, west, north, south: u across, v down from the top.
    side(draw, sprite, [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1], [x1, y0, z1]], [-hu, hu], [hv, -hv]);
    side(draw, sprite, [[x0, y0, z1], [x0, y1, z1], [x0, y1, z0], [x0, y0, z0]], [-hu, hu], [hv, -hv]);
    side(draw, sprite, [[x0, y0, z0], [x0, y1, z0], [x1, y1, z0], [x1, y0, z0]], [-hu, hu], [hv, -hv]);
    side(draw, sprite, [[x1, y0, z1], [x1, y1, z1], [x0, y1, z1], [x0, y0, z1]], [-hu, hu], [hv, -hv]);
    // Top and bottom.
    side(draw, sprite, [[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]], [-hu, hu], [hu, -hu]);
    side(draw, sprite, [[x1, y0, z1], [x0, y0, z1], [x0, y0, z0], [x1, y0, z0]], [-hu, hu], [hu, -hu]);
    draw.set_light(light);
    draw.pop();
}
