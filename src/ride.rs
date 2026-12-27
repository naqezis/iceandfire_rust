//! What Ice and Fire's mounts share: the keys each rider holds (sent by the client,
//! `dragon::controls`), where a rider looks, the point they look at, and a small random source.
//!
//! The game tells the server a rider's own movement keys only for a LAN guest
//! (`player_input`), so the client sends them with Ice and Fire's keys in one payload, and each
//! mount reads them here by its rider's UUID.
use mod_api::{EntityRef, ServerHost};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// The keys each rider last sent.
static INPUT: LazyLock<Mutex<HashMap<u128, i32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// A rider's keys: vanilla's movement keys (as `PlayerInput` packs them), then Ice and Fire's.
pub mod input {
    pub const FORWARD: i32 = 1;
    pub const BACKWARD: i32 = 2;
    pub const LEFT: i32 = 4;
    pub const RIGHT: i32 = 8;
    pub const JUMP: i32 = 16;
    pub const SNEAK: i32 = 32;
    pub const SPRINT: i32 = 64;
    /// `dragon_fireAttack` (R): breathe where the rider looks.
    pub const BREATH: i32 = 128;
    /// `dragon_strike` (V; Ice and Fire's G is 26.3's Quick Actions): bite or strike what the
    /// rider looks at.
    pub const BITE: i32 = 256;
    /// `dragon_down` (X): fly down.
    pub const DOWN: i32 = 512;
}

/// A rider's keys changed.
pub fn player_input(player: u128, flags: i32) {
    INPUT.lock().unwrap_or_else(|p| p.into_inner()).insert(player, flags);
}

/// The keys `player` holds.
pub fn keys(player: u128) -> i32 {
    INPUT.lock().unwrap_or_else(|p| p.into_inner()).get(&player).copied().unwrap_or(0)
}

/// Rider input belongs to a connection, not to a future login with the same UUID.
pub fn logged_out(player: u128) {
    INPUT.lock().unwrap_or_else(|p| p.into_inner()).remove(&player);
}

#[test]
fn logout_releases_only_that_riders_keys() {
    player_input(71, input::FORWARD | input::BREATH);
    player_input(72, input::BITE);
    logged_out(71);
    assert_eq!(keys(71), 0);
    assert_eq!(keys(72), input::BITE);
    logged_out(72);
}

/// Forget every rider: a world closed.
pub fn forget_all() {
    INPUT.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// Where a rider facing `yaw` and `pitch` (degrees) looks, and the same along the ground.
pub fn look(yaw: f32, pitch: f32) -> ([f64; 3], [f64; 3]) {
    let (yr, pr) = ((yaw as f64).to_radians(), (pitch as f64).to_radians());
    ([-yr.sin() * pr.cos(), -pr.sin(), yr.cos() * pr.cos()], [-yr.sin(), 0.0, yr.cos()])
}

/// The point the rider looks at: the first block along `look` from `eye`, or `reach` away.
pub fn look_target(host: &mut dyn ServerHost, mount: EntityRef, eye: [f64; 3], look: [f64; 3], reach: f64) -> [f64; 3] {
    let Some(level) = mount.level(&*host) else { return eye };
    let mut t = 2.0;
    while t < reach {
        let p = [eye[0] + look[0] * t, eye[1] + look[1] * t, eye[2] + look[2] * t];
        let bp = [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32];
        let solid = level
            .block_state(&*host, bp)
            .and_then(|s| host.block_state_string(s))
            .is_some_and(|s| !s.starts_with("minecraft:air") && !s.starts_with("minecraft:cave_air") && !s.starts_with("minecraft:void_air"));
        if solid {
            return p;
        }
        t += 0.5;
    }
    [eye[0] + look[0] * reach, eye[1] + look[1] * reach, eye[2] + look[2] * reach]
}

/// xorshift64*: the next number of `rng`.
pub fn next(rng: &mut u64) -> u64 {
    let mut x = *rng;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *rng = x;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// True one time in `one_in`.
pub fn chance(rng: &mut u64, one_in: u64) -> bool {
    next(rng) % one_in.max(1) == 0
}

/// A number in [0, 1).
pub fn unit(rng: &mut u64) -> f64 {
    (next(rng) >> 11) as f64 / (1u64 << 53) as f64
}

/// `moveRelative`: `amount` along the input (`strafe` left, `forward`), turned by `yaw`.
pub fn move_relative(amount: f64, strafe: f64, forward: f64, yaw: f32) -> [f64; 2] {
    let len = strafe * strafe + forward * forward;
    if len < 1.0e-7 {
        return [0.0, 0.0];
    }
    let n = if len > 1.0 { len.sqrt() } else { 1.0 };
    let (x, z) = (strafe / n * amount, forward / n * amount);
    let (s, c) = ((yaw as f64).to_radians().sin(), (yaw as f64).to_radians().cos());
    [x * c - z * s, z * c + x * s]
}
