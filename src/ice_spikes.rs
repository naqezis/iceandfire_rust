//! The ice dragon's spikes (`BlockIceSpikes`): a low block (1–15 × 0–8 × 1–15) that stands only on
//! a block that hides what is behind it and hurts what walks on it.
//!
//! - `stepOn`: anything but an ice dragon takes 1 damage as from a cactus; a living thing moving in
//!   both x and z is thrown back 0.5 against its motion (`LivingEntity.knockback(0.5, dx, dz)`).
//! - `updateShape`: without such a block below it breaks, as a torch does without its wall.
//!
//! The step hook has no host and the neighbour hook only the level's ticks, so both are queued
//! and done at the end of the server tick.
use crate::dragon::breath::knockback;
use mod_api::{BlockPart, BlockState, CanSurviveEvent, HostBlockStates, LevelHost, LevelTicksHost, NeighborChangedEvent, Registrar, ServerHost};
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

pub const BLOCK: &str = "iceandfire:dragon_ice_spikes";
const ICE_DRAGON: &str = "iceandfire:ice_dragon";

pub fn register(r: &mut dyn Registrar) {
    let block = r.block_key(BLOCK);
    let _ = r.attach_block_part(block, "ice_spikes", Arc::new(Spikes));
}

/// Steps this tick on a mod block: entity, its type, the block's state.
static STEPS: LazyLock<Mutex<Vec<(u32, String, BlockState)>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// The spikes' one state, read at the first tick's end (the step hook has no host to read it).
static STATE: OnceLock<Option<BlockState>> = OnceLock::new();
/// Spikes whose neighbours changed this tick: dimension and position.
static CHECKS: LazyLock<Mutex<Vec<(String, [i32; 3])>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// `block_step_on` for a mod block: kept if it may be the spikes.
pub fn stepped(entity: i32, kind: &str, state: BlockState) {
    if entity < 0 || STATE.get().is_some_and(|s| *s != Some(state)) {
        return;
    }
    STEPS.lock().unwrap_or_else(|p| p.into_inner()).push((entity as u32, kind.to_string(), state));
}

/// Each server tick's end: the steps hurt, and spikes left without ground break.
pub fn tick_end(host: &mut dyn ServerHost) {
    let spikes = *STATE.get_or_init(|| host.block_state_id(BLOCK));
    let steps = std::mem::take(&mut *STEPS.lock().unwrap_or_else(|p| p.into_inner()));
    for (id, kind, state) in steps {
        if Some(state) != spikes || kind == ICE_DRAGON {
            continue;
        }
        let Some(entity) = host.entity(id) else { continue };
        let _ = entity.hurt(host, "minecraft:cactus", 1.0, None, None);
        if host.living(entity).is_some()
            && let Some(v) = entity.velocity(&*host)
            && v[0] != 0.0
            && v[2] != 0.0
        {
            knockback(host, entity, 0.5, v[0], v[2]);
        }
    }
    let checks = std::mem::take(&mut *CHECKS.lock().unwrap_or_else(|p| p.into_inner()));
    for (dimension, pos) in checks {
        let Some(level) = host.level(&dimension) else { continue };
        let here = level.block_state(&*host, pos).and_then(|s| host.block_state_string(s)).unwrap_or_default();
        if here.split('[').next() != Some(BLOCK) {
            continue;
        }
        let below = [pos[0], pos[1] - 1, pos[2]];
        let solid = level.block_state(&*host, below).and_then(|s| host.block_states().is_solid_render(s)).unwrap_or(true);
        if !solid {
            let _ = level.destroy_block(host, pos, true, None, false);
        }
    }
}

/// When the server stops.
pub fn forget_all() {
    STEPS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    CHECKS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

struct Spikes;

#[mod_api::horizon_part]
impl BlockPart for Spikes {
    /// `canSurvive` as it is placed: not on air or a fluid (the read-only level can't tell
    /// whether a block hides what is behind it; the neighbour check below does).
    fn can_survive(&self, level: &dyn LevelHost, event: &mut CanSurviveEvent) -> Option<bool> {
        let p = event.pos;
        let below = [p.x, p.y - 1, p.z];
        let state = level.block_state(below)?;
        let name = level.state_string(state).unwrap_or_default();
        let block = name.split('[').next().unwrap_or("");
        let fluid = level.fluid_state(below).is_some_and(|f| !f.is_empty());
        Some(!(block.ends_with("air") || block == BLOCK || (fluid && matches!(block, "minecraft:water" | "minecraft:lava"))))
    }

    /// `updateShape`: checked at the tick's end with the whole host.
    fn neighbor_changed(&self, _level: &mut dyn LevelTicksHost, event: &mut NeighborChangedEvent) {
        let p = event.pos;
        CHECKS
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .push((event.dimension.key().id().to_string(), [p.x, p.y, p.z]));
    }
}
