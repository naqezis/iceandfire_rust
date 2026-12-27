//! The dread torch's snowflakes (`BlockDreadTorch.animateTick`, `BlockDreadTorchWall.animateTick`,
//! `ParticleDreadTorch`).
//!
//! Horizon runs no `animateTick` for a mod block, so the client does vanilla's sampling itself
//! (`ClientLevel.animateTick`): each tick 667 positions within 16 blocks of the player and 667
//! within 32, each axis `nextInt(r) - nextInt(r)` from the player's block; a dread torch among them
//! lets out one snowflake. Torches the world already holds count as new ones, with no block entity.
use mod_api::{BlockKey, ClientHost, ParticleKey, ParticleOptions};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

pub const TORCH: &str = "iceandfire:dread_torch";
pub const WALL: &str = "iceandfire:dread_torch_wall";

/// The particle type, resolved at registration.
pub static PARTICLE: OnceLock<ParticleKey> = OnceLock::new();
/// The two blocks, resolved on the first client tick.
static BLOCKS: OnceLock<Option<(BlockKey, BlockKey)>> = OnceLock::new();

static RNG: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

fn next_int(state: &mut u64, bound: i32) -> i32 {
    let mut x = *state;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    ((x >> 33) % bound as u64) as i32
}

/// Each client tick, unpaused: the torches the sampling finds smoke.
pub fn client_tick(host: &mut dyn ClientHost) {
    if host.is_paused() {
        return;
    }
    let Some(key) = PARTICLE.get().copied() else { return };
    let Some((torch, wall)) = *BLOCKS.get_or_init(|| Some((host.block_key(TORCH)?, host.block_key(WALL)?))) else { return };
    let Some(player) = host.local_player() else { return };
    let (Some(level), Some(pos)) = (player.level(&*host), player.entity().position(&*host)) else { return };
    let centre = [pos[0].floor() as i32, pos[1].floor() as i32, pos[2].floor() as i32];
    let mut found = Vec::new();
    let mut state = RNG.load(Ordering::Relaxed);
    for _ in 0..667 {
        for radius in [16, 32] {
            let at = [
                centre[0] + next_int(&mut state, radius) - next_int(&mut state, radius),
                centre[1] + next_int(&mut state, radius) - next_int(&mut state, radius),
                centre[2] + next_int(&mut state, radius) - next_int(&mut state, radius),
            ];
            match level.block(&*host, at) {
                Some(b) if b == torch => found.push((at, None)),
                Some(b) if b == wall => {
                    let facing = level
                        .block_state(&*host, at)
                        .and_then(|s| host.block_state_string(s))
                        .and_then(|s| s.split("facing=").nth(1).map(|f| f.split([',', ']']).next().unwrap_or("").to_string()));
                    found.push((at, Some(facing.unwrap_or_default())));
                }
                _ => {}
            }
        }
    }
    RNG.store(state, Ordering::Relaxed);
    for (at, facing) in found {
        let spot = match facing {
            // `BlockDreadTorch`: above the middle.
            None => [at[0] as f64 + 0.5, at[1] as f64 + 0.6, at[2] as f64 + 0.5],
            // `BlockDreadTorchWall`: 0.27 out from the wall it hangs on, 0.92 up.
            Some(f) => {
                let away: [f64; 2] = match f.as_str() {
                    "north" => [0.0, 1.0],
                    "south" => [0.0, -1.0],
                    "west" => [1.0, 0.0],
                    "east" => [-1.0, 0.0],
                    _ => [0.0, 0.0],
                };
                [at[0] as f64 + 0.5 + 0.27 * away[0], at[1] as f64 + 0.7 + 0.22, at[2] as f64 + 0.5 + 0.27 * away[1]]
            }
        };
        let _ = host.add_particle(&ParticleOptions::simple(key), spot, [0.0; 3]);
    }
}

/// `ParticleDreadTorch`: a small or big snowflake (`snowflake_0`, `snowflake_1`), white, lit
/// fully. It drifts as a plain particle does, 0.01 more upward, slows to three quarters each time
/// it moves and shrinks from 0.125 · lifetime · 0.09 to nothing; 4 to 40 ticks.
pub struct Provider;

impl mod_api::ParticleProvider for Provider {
    fn tick(&self, particle: &mut mod_api::ModParticle) {
        if particle.age <= 1 {
            let mut rng = (particle.position[0].to_bits() ^ particle.position[1].to_bits().rotate_left(19) ^ particle.position[2].to_bits().rotate_left(37))
                | 1;
            let mut unit = || {
                rng ^= rng << 13;
                rng ^= rng >> 7;
                rng ^= rng << 17;
                (rng >> 11) as f64 / (1u64 << 53) as f64
            };
            particle.lifetime = (4.0 / (unit() * 0.9 + 0.1)) as i32;
            // `Particle`'s spawn motion: a random direction at 0.06 to 0.18 · 0.4, 0.1 up.
            let v = [unit() * 2.0 - 1.0, unit() * 2.0 - 1.0, unit() * 2.0 - 1.0];
            let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1.0e-6);
            let s = (unit() + unit() + 1.0) * 0.15 * 0.4;
            particle.state = [v[0] / n * s, v[1] / n * s + 0.1 + 0.01, v[2] / n * s, 0.0];
            particle.frame = (unit() < 0.5) as u32;
            particle.rgba = [1.0, 1.0, 1.0, 1.0];
        }
        particle.size = 0.125 * (particle.lifetime - particle.age).max(0) as f32 * 0.09;
        for k in 0..3 {
            particle.position[k] += particle.state[k];
            particle.state[k] *= 0.75;
        }
    }
}
