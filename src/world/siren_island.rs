//! Siren islands (`WorldGenSirenIsland`). Ice and Fire tries one ocean chunk in 400
//! (`generateSirenChance`) far from spawn and from the last ocean structure; here a structure type
//! of the port's own with one start in 20 x 20 chunks, kept where its chunk is ocean, at least
//! 800 blocks from spawn.
//!
//! The island grows from the surface of the sea 1 to 4 blocks up and down, layer by layer, until
//! the block in its middle is solid: rings of stone, cobblestone, gravel and mossy cobblestone
//! wider with each layer, with 1 to 3 sirens on the first tops that have air over two blocks by
//! two, then a last ring filled down to the ground. Ice and Fire builds it in one go, reading the
//! world as it builds; the port builds it chunk by chunk, so each chunk works the island out
//! again the same way (the depth in its middle known from the start, each layer with a draw of
//! its own) and writes only its own blocks and sirens.
use super::util::mix;
use mod_api::{
    BlockKey, BlockMetadata, BoundingBox, Compound, FoundStructure, GenerationContext, HeightmapType, PieceContext,
    Registrar, StructureError, StructurePiece, StructureType, Tag,
};
use std::collections::HashSet;
use std::sync::Arc;

/// `isFarEnoughFromSpawn`: `dangerousWorldGenDistanceLimit`.
const SPAWN_DISTANCE: i64 = 800;
/// `MAX_ISLAND_RADIUS`.
const MAX_ISLAND_RADIUS: i32 = 10;

/// The blocks, resolved when the mod registers.
pub struct Keys {
    stone: BlockKey,
    cobblestone: BlockKey,
    gravel: BlockKey,
    mossy: BlockKey,
}

impl Keys {
    pub fn resolve(r: &mut dyn Registrar) -> Keys {
        Keys {
            stone: r.block_key("minecraft:stone"),
            cobblestone: r.block_key("minecraft:cobblestone"),
            gravel: r.block_key("minecraft:gravel"),
            mossy: r.block_key("minecraft:mossy_cobblestone"),
        }
    }

    /// `getStone`: above 90 of 100 mossy cobblestone, above 70 gravel, above 45 cobblestone,
    /// else stone.
    fn stone(&self, chance: i32) -> BlockKey {
        if chance > 90 {
            self.mossy
        } else if chance > 70 {
            self.gravel
        } else if chance > 45 {
            self.cobblestone
        } else {
            self.stone
        }
    }
}

pub struct SirenIslands {
    pub keys: Arc<Keys>,
}

#[derive(Debug)]
struct IslandPiece {
    /// The chunk's corner at the sea's surface (`WORLD_SURFACE_WG`).
    at: [i32; 3],
    /// The height over the ground in its middle (`OCEAN_FLOOR_WG`): the first layer that is solid
    /// there is the one below it.
    floor: i32,
    seed: u64,
    keys: Arc<KeysRef>,
}

/// The keys as a piece holds them (a piece must be `Debug`).
struct KeysRef(Arc<Keys>);

impl std::fmt::Debug for KeysRef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Keys")
    }
}

impl StructureType for SirenIslands {
    fn find_generation_point(&self, cx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        let c = cx.chunk();
        let (x, z) = (c.x * 16, c.z * 16);
        if (x as i64).pow(2) + (z as i64).pow(2) < SPAWN_DISTANCE * SPAWN_DISTANCE {
            return None;
        }
        let surface = cx.base_height(x, z, HeightmapType::WorldSurfaceWg);
        let floor = cx.base_height(x, z, HeightmapType::OceanFloorWg);
        // Only on the sea: water over the ground in its middle.
        if floor >= surface {
            return None;
        }
        let seed = cx.random().next_long() as u64;
        let keys = Arc::new(KeysRef(self.keys.clone()));
        Some(FoundStructure { position: [x, surface, z], pieces: vec![Arc::new(IslandPiece { at: [x, surface, z], floor, seed, keys })] })
    }

    fn load_piece(&self, _metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        let at = match tag.get(&"at".into()) {
            Some(Tag::IntArray(v)) if v.len() == 3 => [v[0], v[1], v[2]],
            _ => return Err(StructureError("siren island: missing at".into())),
        };
        let floor = match tag.get(&"floor".into()) {
            Some(Tag::Int(v)) => *v,
            _ => at[1] - 1,
        };
        let seed = match tag.get(&"seed".into()) {
            Some(Tag::Long(v)) => *v as u64,
            _ => 0,
        };
        Ok(Arc::new(IslandPiece { at, floor, seed, keys: Arc::new(KeysRef(self.keys.clone())) }))
    }
}

struct Roll(u64);

impl Roll {
    fn new(seed: u64, salt: u64) -> Roll {
        Roll(mix(seed ^ salt.wrapping_mul(0x9E37_79B9_7F4A_7C15)))
    }
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        mix(self.0)
    }
    fn int(&mut self, bound: i32) -> i32 {
        if bound <= 0 { 0 } else { (self.next() % bound as u64) as i32 }
    }
    fn float(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// `getRadius`: the first layers as wide as they are deep (10 at most), then a quarter of the
/// depth more than the height above the sea.
fn radius(layer: i32, up: i32) -> i32 {
    if layer > up { (layer as f32 * 0.25) as i32 + up } else { layer.min(MAX_ISLAND_RADIUS) }
}

/// One layer's ring positions (`for i < radius; for j < 2 pi i + nextInt(2)`), each with its
/// stone's draw and its own draw for a siren there.
fn ring(rng: &mut Roll, centre: [i32; 2], r: i32, mut each: impl FnMut(&mut Roll, i32, i32)) {
    let mut i = 0.0f32;
    while i < r as f32 {
        let mut j = 0.0f32;
        while j < std::f32::consts::TAU * i + rng.int(2) as f32 {
            let x = (centre[0] as f32 + j.sin() * i + rng.int(2) as f32).floor() as i32;
            let z = (centre[1] as f32 + j.cos() * i + rng.int(2) as f32).floor() as i32;
            each(rng, x, z);
            j += 0.5;
        }
        i += 0.5;
    }
}

/// What the island is: the stones of its layers above the ground, and where its sirens stand.
struct Island {
    up: i32,
    stones: Vec<([i32; 3], i32)>,
    sirens: Vec<([i32; 3], u8, u8, f32)>,
    last_layer: i32,
    last_y: i32,
}

impl IslandPiece {
    /// The island as `place` builds it, the sea's surface known: water up to the surface, air
    /// above, the ground below `floor` in its middle.
    fn island(&self) -> Island {
        let mut head = Roll::new(self.seed, 0);
        let up = head.int(4) + 1;
        let mut sirens_left = 1 + head.int(3);
        let [cx, surface, cz] = self.at;
        let water_top = surface - 1;
        let mut placed: HashSet<[i32; 3]> = HashSet::new();
        let mut stones = Vec::new();
        let mut sirens = Vec::new();
        let mut layer = 0;
        let mut y = surface + up;
        while y >= self.floor && y >= -64 {
            layer += 1;
            let mut rng = Roll::new(self.seed, layer as u64);
            let r = radius(layer, up);
            ring(&mut rng, [cx, cz], r, |rng, x, z| {
                let chance = rng.int(100);
                stones.push(([x, y, z], chance));
                placed.insert([x, y, z]);
                // `isEmptyBlock` over it, east, north and north-east: air above the sea and no
                // stone of a higher layer there.
                let empty = |p: [i32; 3]| p[1] > water_top && !placed.contains(&p);
                let up_pos = [x, y + 1, z];
                if empty(up_pos)
                    && empty([x + 1, y + 1, z])
                    && empty([x, y + 1, z - 1])
                    && empty([x + 1, y + 1, z - 1])
                    && rng.int(3) == 0
                    && sirens_left > 0
                {
                    let hair = rng.int(2) as u8;
                    let pose = rng.int(2) as u8;
                    let yaw = rng.float() * 360.0;
                    sirens.push(([x + 1, y + 1, z - 1], hair, pose, yaw));
                    sirens_left -= 1;
                }
            });
            y -= 1;
        }
        Island { up, stones, sirens, last_layer: layer + 1, last_y: y }
    }
}

impl StructurePiece for IslandPiece {
    /// As wide as its widest layer and the draws' extra block, from the world's bottom to the
    /// top of the island.
    fn bounding_box(&self) -> BoundingBox {
        let [x, surface, z] = self.at;
        let layers = (surface + 4 - self.floor + 2).max(1);
        let r = radius(layers, 4).max(MAX_ISLAND_RADIUS) + 2;
        BoundingBox::new([x - r, -64, z - r], [x + r, surface + 6, z + r])
    }

    fn post_process(&self, cx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let chunk = cx.chunk();
        let mine = |x: i32, z: i32| x >> 4 == chunk.x && z >> 4 == chunk.z;
        let keys = &self.keys.0;
        let island = self.island();
        for ([x, y, z], chance) in &island.stones {
            if mine(*x, *z) {
                let state = cx.state(keys.stone(*chance));
                cx.set_block([*x, *y, *z], state);
            }
        }
        // The last ring, each stone filled down until the ground (`stonePos.getY() >= 0`).
        let [ox, _, oz] = self.at;
        let mut rng = Roll::new(self.seed, island.last_layer as u64);
        let mut columns = Vec::new();
        ring(&mut rng, [ox, oz], radius(island.last_layer, island.up), |_, x, z| columns.push((x, z)));
        for (x, z) in columns {
            if !mine(x, z) {
                continue;
            }
            let mut y = island.last_y;
            let mut fill = Roll::new(self.seed ^ ((x as u64) << 32 | (z as u32 as u64)), 7);
            while y >= 0 {
                let solid = cx.block([x, y, z]).is_some_and(|s| cx.solid_render(s));
                if solid {
                    break;
                }
                let state = cx.state(keys.stone(fill.int(100)));
                cx.set_block([x, y, z], state);
                y -= 1;
            }
        }
        for ([x, y, z], hair, pose, yaw) in &island.sirens {
            if mine(*x, *z) {
                let at = [*x as f64 + 0.5, *y as f64 + 1.0, *z as f64 + 0.5];
                cx.entity(crate::creature::siren::island_nbt(*hair, *pose, at, *yaw));
            }
        }
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        tag.insert("at".into(), Tag::IntArray(self.at.to_vec()));
        tag.insert("floor".into(), Tag::Int(self.floor));
        tag.insert("seed".into(), Tag::Long(self.seed as i64));
    }
}
