//! The royal's and the swarmer's flight (`EntityMyrmexRoyal.FlyMoveHelper`, `AIFlyRandom`,
//! `AIFlyAtTarget`, `getPositionRelativetoGround`, `isDirectPathBetweenPoints`), run in the mod's
//! tick: the game then moves them by the speed they were given, with its gravity and drag, as the
//! original's move control leaves it to `travel`.
use super::*;
use mod_api::{ClipBlock, ClipFluid};

/// What a flier wants: `FlyMoveHelper`'s wanted point (`MOVE_TO`, else `WAIT`) and its
/// `speedModifier` (1.75 until the first `setWantedPosition`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Fly {
    pub(crate) wanted: Option<[f64; 3]>,
    pub(crate) speed: f64,
}

impl Default for Fly {
    fn default() -> Self {
        Fly { wanted: None, speed: 1.75 }
    }
}

impl Fly {
    /// `setWantedPosition`.
    pub(crate) fn want(&mut self, at: [f64; 3], speed: f64) {
        self.wanted = Some(at);
        self.speed = speed;
    }
}

fn is_empty(host: &dyn ServerHost, level: LevelRef, p: [i32; 3]) -> bool {
    block_id(host, level, p).ends_with("air")
}

/// `getPositionRelativetoGround`: over (x, z) at its own block height, raised by as much as the
/// first solid block within ten below lies under that height.
pub(crate) fn relative_to_ground(host: &dyn ServerHost, level: LevelRef, y: i32, x: f64, z: f64) -> [i32; 3] {
    let p = [x.floor() as i32, y, z.floor() as i32];
    for d in 0..10 {
        if !is_empty(host, level, [p[0], p[1] - d, p[2]]) {
            return [p[0], p[1] + d, p[2]];
        }
    }
    p
}

/// `isDirectPathBetweenPoints`: nothing solid between the two blocks' middles.
pub(crate) fn direct(host: &dyn ServerHost, level: LevelRef, a: [i32; 3], b: [i32; 3]) -> bool {
    let c = |p: [i32; 3]| [p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5];
    level.clip(host, c(a), c(b), ClipBlock::Collider, ClipFluid::None).is_none_or(|h| h.miss)
}

/// `horizontalCollision`, ahead of the move: its box, moved across by its speed, meets a block.
fn collides_ahead(host: &dyn ServerHost, level: LevelRef, bb: [[f64; 3]; 2], v: [f64; 3]) -> bool {
    if v[0].abs() < 1.0e-4 && v[2].abs() < 1.0e-4 {
        return false;
    }
    let b = [bb[0][0] + v[0], bb[0][1] + 0.01, bb[0][2] + v[2], bb[1][0] + v[0], bb[1][1] - 0.01, bb[1][2] + v[2]];
    level.has_collisions(host, b).unwrap_or(false)
}

/// `FlyMoveHelper.tick`: towards the wanted point by 0.1 × its speed each tick, facing the way it
/// goes (its target, if it has one); flown into something, it turns about and makes slowly for a
/// spot near the ground close by; there (within its box's mean size) it wants nothing more and
/// halves its speed.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fly_move(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    level: LevelRef,
    pos: [f64; 3],
    fly: &mut Fly,
    v: &mut [f64; 3],
    target: Option<EntityRef>,
    rng: &mut u64,
) {
    let Some(mut w) = fly.wanted else { return };
    let bb = entity.bounding_box(&*host);
    if let Some(b) = bb
        && collides_ahead(&*host, level, b, *v)
    {
        if let Some([yaw, pitch]) = entity.rotation(&*host) {
            let _ = entity.set_rotation(host, yaw + 180.0, pitch);
        }
        fly.speed = 0.1;
        let x = pos[0] + int(rng, 15) as f64 - 7.0;
        let z = pos[2] + int(rng, 15) as f64 - 7.0;
        let t = relative_to_ground(&*host, level, pos[1].floor() as i32, x, z);
        w = [t[0] as f64, t[1] as f64, t[2] as f64];
        fly.wanted = Some(w);
    }
    let d = [w[0] - pos[0], w[1] - pos[1], w[2] - pos[2]];
    let d3 = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let size = bb.map(|b| ((b[1][0] - b[0][0]) + (b[1][1] - b[0][1]) + (b[1][2] - b[0][2])) / 3.0).unwrap_or(1.0);
    if d3 < size {
        fly.wanted = None;
        for c in v.iter_mut() {
            *c *= 0.5;
        }
        return;
    }
    let k = 0.1 * fly.speed / d3;
    v[0] += d[0] * k;
    v[1] += d[1] * k;
    v[2] += d[2] * k;
    let yaw = match target.and_then(|t| t.position(&*host)) {
        Some(tp) => -((tp[0] - pos[0]).atan2(tp[2] - pos[2]).to_degrees()) as f32,
        None => -(v[0].atan2(v[2]).to_degrees()) as f32,
    };
    let pitch = entity.rotation(&*host).map(|r| r[1]).unwrap_or(0.0);
    let _ = entity.set_rotation(host, yaw, pitch);
    let _ = entity.set_head_yaw(host, yaw);
}

/// `AIFlyRandom`: flying with no target, now and then (one try in two) a spot to fly to: around
/// itself within 15 (a swarmer around its summoner, within 5), over the ground; with a clear line
/// to it, and while it wants nothing else. It flies there slowly (0.25).
#[allow(clippy::too_many_arguments)]
pub(crate) fn fly_random(
    host: &mut dyn ServerHost,
    mob: MobRef,
    level: LevelRef,
    pos: [f64; 3],
    fly: &mut Fly,
    rng: &mut u64,
    around: Option<[f64; 3]>,
    has_target: bool,
) {
    let pick = |host: &dyn ServerHost, rng: &mut u64| match around {
        Some(c) => relative_to_ground(host, level, pos[1].floor() as i32, c[0] + int(rng, 10) as f64 - 5.0, c[2] + int(rng, 10) as f64 - 5.0),
        None => relative_to_ground(host, level, pos[1].floor() as i32, pos[0] + int(rng, 30) as f64 - 15.0, pos[2] + int(rng, 30) as f64 - 15.0),
    };
    let here = block_pos(pos);
    let mut t = pick(&*host, rng);
    if !(direct(&*host, level, here, t) && fly.wanted.is_none() && int(rng, 2) == 0) {
        return;
    }
    // Its one tick.
    if !direct(&*host, level, here, t) {
        t = pick(&*host, rng);
    }
    if is_empty(&*host, level, t) {
        let at = [t[0] as f64 + 0.5, t[1] as f64 + 0.5, t[2] as f64 + 0.5];
        fly.want(at, 0.25);
        if !has_target {
            let _ = mob.look_at(host, at);
        }
    }
}

/// `AIFlyAtTarget` (no flags: it runs beside the other goals): one try in seven, wanting nothing
/// and more than 2 from its target, it makes for the target's eyes at full speed; while it does,
/// touching the target it strikes (`doHurtTarget`), and within 3 it aims at the eyes again. True
/// when it should strike.
pub(crate) fn fly_at_target(host: &mut dyn ServerHost, entity: EntityRef, fly: &mut Fly, running: &mut bool, rng: &mut u64, t: EntityRef) -> bool {
    let (Some(pos), Some(tp)) = (entity.position(&*host), t.position(&*host)) else {
        *running = false;
        return false;
    };
    let eye = t.eye_position(&*host).unwrap_or([tp[0], tp[1] + 1.0, tp[2]]);
    if *running && !(fly.wanted.is_some() && alive(&*host, t)) {
        *running = false;
    }
    if !*running {
        if fly.wanted.is_some() || int(rng, 7) != 0 || dist2(pos, tp) <= 4.0 {
            return false;
        }
        *running = true;
        fly.want(eye, 1.0);
    }
    let touching = match (entity.bounding_box(&*host), t.bounding_box(&*host)) {
        (Some(a), Some(b)) => intersects(a, b),
        _ => false,
    };
    if touching {
        return true;
    }
    if dist2(pos, tp) < 9.0 {
        fly.want(eye, 1.0);
    }
    false
}

/// `playEffect(n)` (entity events 76 and 77): hearts about it.
pub(crate) fn hearts(host: &mut dyn ServerHost, level: LevelRef, pos: [f64; 3], size: [f32; 2], n: u32) {
    let Some(keys) = PARTICLES.get() else { return };
    let [w, h] = size;
    let at = [pos[0], pos[1] + 0.5 + h as f64 * 0.5, pos[2]];
    let _ = level.send_particles(host, &ParticleOptions::simple(keys[1]), None, at, [w as f64 * 0.6, h as f64 * 0.3, w as f64 * 0.6], 0.02, n as i32);
}
