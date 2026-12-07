//! Sheep follow cyclopes (`EntitySheepAIFollowCyclops`, added by `ServerEvents.onEntityJoinWorld`
//! on `MobSpawnEvent.FinalizeSpawn` to a mob of the entity tag `iceandfire:sheep`).
//!
//! The goal is given when a sheep is made (`finalizeSpawn`) and is not saved, so a sheep from the
//! disk, from a chunk generated with it, or one bred, has none; here the same, as with the fear
//! (`super::fear`). It has no flags and runs beside the sheep's own goals.
//!
//! - `canUse`: the nearest cyclops within the sheep's box grown 16 / 8 / 16, at least √10 away.
//! - `canContinueToUse` is false while that cyclops lives, so the goal stops and starts again at
//!   each goal tick (every other tick), and each start's tick finds a new path: to a spot up to 2
//!   blocks toward the cyclops (`DefaultRandomPos.getPosTowards(mob, 2, 7, cyclops, π/2)`), at 1.2.
use mod_api::{Host, ServerHost};
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{LazyLock, Mutex};

/// The entity tag of the sheep (`IafTagRegistry.SHEEP`).
const SHEEP: &str = "iceandfire:sheep";
const CYCLOPS: &str = super::cyclops::TYPE;

/// The sheep `finalizeSpawn` saw this tick, by kind and place, until they join.
static FRESH: LazyLock<Mutex<Vec<(String, [f64; 3])>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// The sheep that follow, by entity id.
static FOLLOWERS: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
static TICK: AtomicU64 = AtomicU64::new(0);
static RNG: AtomicU64 = AtomicU64::new(0xD1B5_4A32_D192_ED03);

fn unit() -> f64 {
    let mut x = RNG.load(Ordering::Relaxed);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    RNG.store(x, Ordering::Relaxed);
    (x >> 11) as f64 / (1u64 << 53) as f64
}

/// `MobSpawnEvent.FinalizeSpawn`: a sheep, about to join.
pub fn finalize(host: &dyn Host, kind: &str, pos: [f64; 3]) {
    if host.entity_type_in_tag(kind, SHEEP) {
        FRESH.lock().unwrap_or_else(|p| p.into_inner()).push((kind.to_string(), pos));
    }
}

/// An entity joins its level: a sheep made this tick starts following.
pub fn join(id: u32, kind: &str, pos: [f64; 3], loaded_from_disk: bool) {
    if loaded_from_disk {
        return;
    }
    let mut fresh = FRESH.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(i) = fresh.iter().position(|(k, p)| k == kind && (0..3).all(|j| (p[j] - pos[j]).abs() < 1e-6)) {
        fresh.swap_remove(i);
        FOLLOWERS.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
    }
}

/// Each server tick's end: on every other tick each following sheep heads for its cyclops.
pub fn tick_end(host: &mut dyn ServerHost) {
    FRESH.lock().unwrap_or_else(|p| p.into_inner()).clear();
    if TICK.fetch_add(1, Ordering::Relaxed) % 2 != 0 {
        return;
    }
    let ids: Vec<u32> = FOLLOWERS.lock().unwrap_or_else(|p| p.into_inner()).iter().copied().collect();
    let mut gone = Vec::new();
    for id in ids {
        let Some(sheep) = host.entity(id) else {
            gone.push(id);
            continue;
        };
        if !host.living(sheep).and_then(|l| l.alive(&*host)).unwrap_or(false) {
            gone.push(id);
            continue;
        }
        let (Some(level), Some(at), Some(bb)) = (sheep.level(&*host), sheep.position(&*host), sheep.bounding_box(&*host)) else {
            continue;
        };
        let min = [bb[0][0] - 16.0, bb[0][1] - 8.0, bb[0][2] - 16.0];
        let max = [bb[1][0] + 16.0, bb[1][1] + 8.0, bb[1][2] + 16.0];
        let mut nearest: Option<([f64; 3], f64)> = None;
        for e in level.entities_in(&*host, min, max).unwrap_or_default() {
            if e.kind(&*host).map(|k| k.id(&*host)).as_deref() != Some(CYCLOPS) {
                continue;
            }
            let Some(p) = e.position(&*host) else { continue };
            let d = (p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2);
            if nearest.is_none_or(|(_, best)| d <= best) {
                nearest = Some((p, d));
            }
        }
        let Some((target, d)) = nearest else { continue };
        if d < 10.0 {
            continue;
        }
        // Up to 2 blocks toward the cyclops, within a quarter turn either way.
        let base = (target[2] - at[2]).atan2(target[0] - at[0]);
        let angle = base + (unit() * 2.0 - 1.0) * std::f64::consts::FRAC_PI_4 * 2.0 * 0.5;
        let reach = 1.0 + unit();
        let to = [at[0] + angle.cos() * reach, at[1], at[2] + angle.sin() * reach];
        if let Some(mob) = host.mob(sheep) {
            let _ = mob.move_to(host, to, 1.2);
        }
    }
    if !gone.is_empty() {
        let mut followers = FOLLOWERS.lock().unwrap_or_else(|p| p.into_inner());
        for id in gone {
            followers.remove(&id);
        }
    }
}

/// When the server stops.
pub fn forget_all() {
    FRESH.lock().unwrap_or_else(|p| p.into_inner()).clear();
    FOLLOWERS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}
