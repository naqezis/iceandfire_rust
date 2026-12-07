//! Ground a dragon's breath changed goes back (`BlockReturningState`, `BlockFallingReturningState`,
//! `BlockCharedPath`): charred, frozen and crackled dirt, grass, stone, cobblestone, gravel and
//! paths the breath leaves are `revert=true` and, on a random tick, one time in three become
//! what they were. The same blocks a roost or cave is built of are `revert=false` and stay.
use mod_api::{BlockPart, BlockUpdateFlags, Flow, LevelWriteHost, RandomTickEvent, Registrar};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// The ground each kind of breath leaves, and what it goes back to.
pub const RETURNING: [(&str, &str); 18] = [
    ("iceandfire:chared_dirt", "minecraft:dirt"),
    ("iceandfire:chared_grass", "minecraft:grass_block"),
    ("iceandfire:chared_stone", "minecraft:stone"),
    ("iceandfire:chared_cobblestone", "minecraft:cobblestone"),
    ("iceandfire:chared_gravel", "minecraft:gravel"),
    ("iceandfire:chared_dirt_path", "minecraft:dirt_path"),
    ("iceandfire:frozen_dirt", "minecraft:dirt"),
    ("iceandfire:frozen_grass", "minecraft:grass_block"),
    ("iceandfire:frozen_stone", "minecraft:stone"),
    ("iceandfire:frozen_cobblestone", "minecraft:cobblestone"),
    ("iceandfire:frozen_gravel", "minecraft:gravel"),
    ("iceandfire:frozen_dirt_path", "minecraft:dirt_path"),
    ("iceandfire:crackled_dirt", "minecraft:dirt"),
    ("iceandfire:crackled_grass", "minecraft:grass_block"),
    ("iceandfire:crackled_stone", "minecraft:stone"),
    ("iceandfire:crackled_cobblestone", "minecraft:cobblestone"),
    ("iceandfire:crackled_gravel", "minecraft:gravel"),
    ("iceandfire:crackled_dirt_path", "minecraft:dirt_path"),
];

/// A random stream of the mod's own for the one-in-three draw.
static RNG: AtomicU64 = AtomicU64::new(0x2545_F491_4F6C_DD1D);

fn roll(n: u64) -> u64 {
    let mut x = RNG.load(Ordering::Relaxed);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    RNG.store(x, Ordering::Relaxed);
    x % n
}

struct Returning;

#[mod_api::horizon_part]
impl BlockPart for Returning {
    fn random_tick(&self, level: &mut dyn LevelWriteHost, event: &mut RandomTickEvent) -> Flow {
        let Some(state) = level.state_string(event.state) else { return Flow::Continue };
        if !state.contains("revert=true") || roll(3) != 0 {
            return Flow::Continue;
        }
        let name = state.split('[').next().unwrap_or("");
        let Some((_, back)) = RETURNING.iter().find(|(from, _)| *from == name) else { return Flow::Continue };
        if let Some(to) = level.block_state_id(back) {
            let pos = [event.pos.x, event.pos.y, event.pos.z];
            level.set_block(pos, to, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
        }
        Flow::Continue
    }
}

/// At load: the returning blocks' part.
pub fn register(r: &mut dyn Registrar) {
    let part = Arc::new(Returning);
    for (block, _) in RETURNING {
        let key = r.block_key(block);
        r.attach_block_part(key, "returning", part.clone());
    }
}
