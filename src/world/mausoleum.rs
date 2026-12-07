//! The dread mausoleum's sealed door (`BlockDreadWoodLock`): dreadwood planks round a lock that
//! nothing breaks, until a dread key (a dread lich's drop) is used on the lock. Then the planks
//! and locks within reach of it are gone, dropping nothing, and the key with them.
//!
//! The mausoleum itself is data (`data/iceandfire/worldgen/structure/mausoleum.json`, written by
//! tools/build_content.py).
use mod_api::{BlockPart, InteractionResult, ServerHost, SoundSource, UseItemOnEvent};

const PLANKS: &str = "iceandfire:dreadwood_planks";
const LOCK: &str = "iceandfire:dreadwood_planks_lock";
const KEY: &str = "iceandfire:dread_key";

/// The lock's part (`BlockDreadWoodLock.use`): any click is taken; a dread key opens it.
pub struct LockPart;

#[mod_api::horizon_part]
impl BlockPart for LockPart {
    fn use_item_on(&self, host: &mut dyn ServerHost, event: &mut UseItemOnEvent<'_>) -> Option<InteractionResult> {
        let click = event.click;
        let Some(stack) = click.stack else { return Some(InteractionResult::Success) };
        if stack.item().id(&*host) != KEY {
            return Some(InteractionResult::Success);
        }
        let Some(level) = host.level(click.dimension.key().id()) else { return Some(InteractionResult::Success) };
        if let Some(p) = host.player(click.player)
            && !p.is_creative(&*host).unwrap_or(false)
            && let Some(l) = host.living(p.entity())
        {
            let _ = l.set_hand_item(host, click.hand, stack.clone().shrink(1));
        }
        // `deleteNearbyWood`: planks and locks joined to the lock, each within √32 blocks of it.
        let start = click.pos;
        let mut stack_pos = vec![start];
        let mut seen = std::collections::HashSet::new();
        while let Some(pos) = stack_pos.pop() {
            if !seen.insert(pos) {
                continue;
            }
            let d2 = (0..3).map(|k| ((pos[k] - start[k]) as i64).pow(2)).sum::<i64>();
            if d2 >= 32 {
                continue;
            }
            let block = level.block_state(&*host, pos).and_then(|s| host.block_state_string(s)).unwrap_or_default();
            let name = block.split('[').next().unwrap_or_default();
            if name != PLANKS && name != LOCK {
                continue;
            }
            let _ = level.destroy_block(host, pos, false, None, false);
            for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
                stack_pos.push([pos[0] + d[0], pos[1] + d[1], pos[2] + d[2]]);
            }
        }
        let at = [start[0] as f64 + 0.5, start[1] as f64 + 0.5, start[2] as f64 + 0.5];
        let _ = level.play_sound(host, "minecraft:entity.zombie.attack_iron_door", at, SoundSource::Blocks, 1.0, 1.0);
        let _ = level.play_sound(host, "minecraft:block.chest.open", at, SoundSource::Blocks, 1.0, 2.0);
        Some(InteractionResult::Success)
    }
}
