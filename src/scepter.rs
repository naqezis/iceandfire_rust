//! The cockatrice scepter (`ItemCockatriceScepter`). Each use lasts one tick, so a held click
//! uses it again every four: the living thing the player points at within 32 blocks joins the
//! player's targets (not one that is blind, nor one that can't be turned to stone), and every
//! target the player still looks at withers (Wither III for 40 ticks, and 2 wither damage when
//! the player's own tick count is a multiple of 20), with a beam of black effect particles to it.
//! Targets the player looks away from, or that die, are dropped. The wear the scepter counts is
//! only taken in `releaseUsing`, which a one-tick use never reaches: it doesn't wear.
use mod_api::{
    EntityRef, HostSide, InteractionResult, ItemPart, ParticleKey, ParticleOptions, PlayerRef, Registrar, ServerHost,
    UseItemEvent,
};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

pub const SCEPTER: &str = "iceandfire:cockatrice_scepter";
const REACH: f64 = 32.0;

/// Kinds that can't be turned to stone (`IBlacklistedFromStatues`), which the scepter passes by.
pub(crate) const STATUE_PROOF: [&str; 8] = [
    "iceandfire:cockatrice",
    "iceandfire:dragon_egg",
    "iceandfire:deathworm",
    "iceandfire:ghost",
    "iceandfire:dragon_skull",
    "iceandfire:mob_skull",
    "iceandfire:myrmex_egg",
    "iceandfire:stone_statue",
];

/// Each player's targets (`MiscData.targetedByScepter`), by entity id.
static TARGETS: LazyLock<Mutex<HashMap<u128, Vec<u32>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static PARTICLE: OnceLock<ParticleKey> = OnceLock::new();
static RNG: Mutex<u64> = Mutex::new(0x2545_F491_4F6C_DD1D);

fn unit() -> f64 {
    let mut rng = RNG.lock().unwrap_or_else(|p| p.into_inner());
    crate::ride::unit(&mut rng)
}

/// Where a segment from `from` to `to` enters `bounds`, as a distance from `from` (`AABB.clip`).
fn clip(bounds: [[f64; 3]; 2], from: [f64; 3], to: [f64; 3]) -> Option<f64> {
    let mut near = 0.0f64;
    let mut far = 1.0f64;
    for axis in 0..3 {
        let d = to[axis] - from[axis];
        if d.abs() < 1e-9 {
            if from[axis] < bounds[0][axis] || from[axis] > bounds[1][axis] {
                return None;
            }
            continue;
        }
        let (mut a, mut b) = ((bounds[0][axis] - from[axis]) / d, (bounds[1][axis] - from[axis]) / d);
        if a > b {
            std::mem::swap(&mut a, &mut b);
        }
        near = near.max(a);
        far = far.min(b);
        if near > far {
            return None;
        }
    }
    let length = ((to[0] - from[0]).powi(2) + (to[1] - from[1]).powi(2) + (to[2] - from[2]).powi(2)).sqrt();
    Some(near * length)
}

fn contains(bounds: [[f64; 3]; 2], p: [f64; 3]) -> bool {
    (0..3).all(|a| p[a] >= bounds[0][a] && p[a] <= bounds[1][a])
}

/// The view vector of `yaw` and `pitch` in degrees (`Entity.calculateViewVector`).
fn view(yaw: f32, pitch: f32) -> [f64; 3] {
    let (y, p) = ((yaw as f64).to_radians(), (pitch as f64).to_radians());
    [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()]
}

/// Whether `e` may be taken: alive, living (or a player), not blind and not stone-proof.
pub(crate) fn takeable(host: &dyn ServerHost, e: EntityRef) -> bool {
    let Some(living) = host.living(e) else { return false };
    if living.health(host).is_none_or(|h| h <= 0.0) || e.spectator(host).unwrap_or(false) || crate::creature::is_dead_mob(e.id()) {
        return false;
    }
    let kind = e.kind(host).map(|k| k.id(host)).unwrap_or_default();
    // A blind cyclops can't be turned to stone (`canBeTurnedToStone`).
    if STATUE_PROOF.contains(&kind.as_str()) || (kind == crate::creature::cyclops::TYPE && crate::creature::cyclops::is_blind(e.id())) {
        return false;
    }
    let blind = host.effect_key("minecraft:blindness").is_some_and(|k| living.effect(host, k).is_some());
    !blind
}

/// The living thing the player points at (`onUseTick`'s pick): the nearest whose box the view
/// line enters, or one the eyes are inside.
fn pointed(host: &dyn ServerHost, player: EntityRef) -> Option<EntityRef> {
    pointed_by(host, player, &takeable)
}

/// The nearest `fits` the player points at within 32 blocks, as [`pointed`] picks.
pub(crate) fn pointed_by(host: &dyn ServerHost, player: EntityRef, fits: &dyn Fn(&dyn ServerHost, EntityRef) -> bool) -> Option<EntityRef> {
    let (level, at, [yaw, pitch], bounds) =
        (player.level(host)?, player.position(host)?, player.rotation(host)?, player.bounding_box(host)?);
    let eye = [at[0], at[1] + player.eye_height(host).unwrap_or(1.62) as f64, at[2]];
    let look = view(yaw, pitch);
    let end = [eye[0] + look[0] * REACH, eye[1] + look[1] * REACH, eye[2] + look[2] * REACH];
    // `getBoundingBox().expandTowards(look * 32).inflate(1)`.
    let mut lo = bounds[0];
    let mut hi = bounds[1];
    for a in 0..3 {
        let d = look[a] * REACH;
        if d < 0.0 {
            lo[a] += d;
        } else {
            hi[a] += d;
        }
        lo[a] -= 1.0;
        hi[a] += 1.0;
    }
    let mut best: Option<(f64, EntityRef)> = None;
    for e in level.entities_in(host, lo, hi).unwrap_or_default() {
        if e.id() == player.id() || !fits(host, e) {
            continue;
        }
        let Some(b) = e.bounding_box(host) else { continue };
        if contains(b, eye) {
            return Some(e);
        }
        if let Some(d) = clip(b, eye, end)
            && best.is_none_or(|(bd, _)| d < bd)
        {
            best = Some((d, e));
        }
    }
    best.map(|(_, e)| e)
}

/// A line of effect particles from the player's middle to the target's (`drawParticleBeam`).
fn beam(host: &mut dyn ServerHost, origin: EntityRef, target: EntityRef) {
    let Some(&key) = PARTICLE.get() else { return };
    let (Some(level), Some(o), Some(t)) = (origin.level(&*host), origin.position(&*host), target.position(&*host)) else { return };
    let eye = origin.eye_height(&*host).unwrap_or(1.62) as f64;
    let height = target.dimensions(&*host).map_or(1.0, |d| d[1]);
    let d = [t[0] - o[0], t[1] + height * 0.5 - (o[1] + eye * 0.5), t[2] - o[2]];
    let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if length < 1e-6 {
        return;
    }
    let n = [d[0] / length, d[1] / length, d[2] / length];
    let mut options = ParticleOptions::simple(key);
    options.color = [0.0, 0.0, 0.0, 1.0];
    let mut along = unit();
    while along < length {
        along += 1.0;
        let at = [o[0] + n[0] * along, o[1] + n[1] * along + eye * 0.5, o[2] + n[2] * along];
        let _ = level.send_particles(host, &options, None, at, [0.0; 3], 0.0, 1);
    }
}

fn use_tick(host: &mut dyn ServerHost, player: PlayerRef) {
    let pe = player.entity();
    let uuid = player.uuid();
    if let Some(target) = pointed(&*host, pe) {
        let mut targets = TARGETS.lock().unwrap_or_else(|p| p.into_inner());
        let list = targets.entry(uuid).or_default();
        if !list.contains(&target.id()) {
            list.push(target.id());
        }
    }
    let list = TARGETS.lock().unwrap_or_else(|p| p.into_inner()).get(&uuid).cloned().unwrap_or_default();
    let caster_alive = host.living(pe).and_then(|l| l.health(&*host)).is_some_and(|h| h > 0.0);
    let tick = pe.tick_count(&*host).unwrap_or(1);
    let mut kept = Vec::new();
    for id in list {
        let Some(target) = host.entity(id) else { continue };
        let Some(living) = host.living(target) else { continue };
        let alive = living.health(&*host).is_some_and(|h| h > 0.0);
        if !caster_alive || !alive || !crate::creature::cockatrice::looking_at(&*host, pe, target, 0.2) {
            continue;
        }
        kept.push(id);
        if let Some(key) = host.effect_key("minecraft:wither") {
            let _ = living.add_effect(host, &mod_api::ActiveEffect::new(key, 40, 2, false, true, true));
        }
        if tick % 20 == 0 {
            let _ = target.hurt(host, "minecraft:wither", 2.0, None, None);
        }
        beam(host, pe, target);
    }
    TARGETS.lock().unwrap_or_else(|p| p.into_inner()).insert(uuid, kept);
}

struct ScepterPart;

#[mod_api::horizon_part]
impl ItemPart for ScepterPart {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        if let HostSide::Server(host) = host
            && let Some(player) = host.player(event.player)
        {
            use_tick(host, player);
        }
        Some(InteractionResult::Pass)
    }
}

pub fn register(r: &mut dyn Registrar) {
    let _ = PARTICLE.set(r.particle_key("minecraft:entity_effect"));
    let key = r.item_key(SCEPTER);
    r.attach_item_part(key, "cockatrice_scepter", Arc::new(ScepterPart));
}

/// When the server stops.
pub fn forget_all() {
    TARGETS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}
