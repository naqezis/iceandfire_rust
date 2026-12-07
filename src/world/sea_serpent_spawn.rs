//! Sea serpents in the oceans (`SpawnSeaSerpent`). Ice and Fire's feature tries each ocean chunk
//! far from spawn with a chance of 1 in 251 (`seaSerpentSpawnChance + 1`); here it is a structure
//! type of the port's own with a start in every ocean chunk that rolls the same chance itself. Its
//! piece sets one serpent about the ocean floor sixteen blocks into the chunk (Ice and Fire offsets
//! the place by eight twice), up to 29 blocks above it where there is water, its colour, size and
//! age drawn as `onWorldSpawn` draws them. It stands where its chunk is made, so a place in the
//! next chunk waits for that one.
use super::util::mix;
use mod_api::{
    BlockKey, BlockMetadata, BlockStateRecord, BoundingBox, Compound, FoundStructure, GenerationContext, HeightmapType,
    PieceContext, Registrar, StructureError, StructurePiece, StructureType, Tag,
};
use std::sync::Arc;

/// `isFarEnoughFromSpawn`: `dangerousWorldGenDistanceLimit`.
const SPAWN_DISTANCE: i64 = 800;
/// `seaSerpentSpawnChance + 1`.
const CHANCE: i32 = 251;

#[derive(Debug)]
struct SerpentPiece {
    /// The chunk's corner plus 16 (`position.offset(8, 0, 8)` twice), on the ocean floor.
    at: [i32; 3],
    seed: u64,
    wet: Arc<Vec<BlockKey>>,
}

/// The blocks whose fluid is water (`getFluidState().getType() == Fluids.WATER`), besides any
/// waterlogged one, resolved when the mod registers.
pub struct SeaSerpents {
    wet: Arc<Vec<BlockKey>>,
}

impl SeaSerpents {
    pub fn new(r: &mut dyn Registrar) -> Self {
        let wet = ["minecraft:water", "minecraft:seagrass", "minecraft:tall_seagrass", "minecraft:kelp", "minecraft:kelp_plant", "minecraft:bubble_column"]
            .iter()
            .map(|id| r.block_key(id))
            .collect();
        SeaSerpents { wet: Arc::new(wet) }
    }
}

impl StructureType for SeaSerpents {
    /// `SpawnSeaSerpent.place`: the chunk's corner (its biome an ocean's), far from spawn, one
    /// time in 251.
    fn find_generation_point(&self, cx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        let c = cx.chunk();
        let (x0, z0) = (c.x * 16, c.z * 16);
        let (fx, fz) = (x0 + 8, z0 + 8);
        if (fx as i64).pow(2) + (fz as i64).pow(2) < SPAWN_DISTANCE * SPAWN_DISTANCE {
            return None;
        }
        if cx.random().next_int_bound(CHANCE) != 0 {
            return None;
        }
        let (x, z) = (x0 + 16, z0 + 16);
        let floor = cx.base_height(x, z, HeightmapType::OceanFloorWg);
        let surface = cx.base_height(x0, z0, HeightmapType::WorldSurfaceWg);
        let seed = cx.random().next_long() as u64;
        Some(FoundStructure { position: [x0, surface, z0], pieces: vec![Arc::new(SerpentPiece { at: [x, floor, z], seed, wet: self.wet.clone() })] })
    }

    fn load_piece(&self, _metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        let at = match tag.get(&"at".into()) {
            Some(Tag::IntArray(v)) if v.len() == 3 => [v[0], v[1], v[2]],
            _ => return Err(StructureError("sea serpents: missing at".into())),
        };
        let seed = match tag.get(&"seed".into()) {
            Some(Tag::Long(v)) => *v as u64,
            _ => 0,
        };
        Ok(Arc::new(SerpentPiece { at, seed, wet: self.wet.clone() }))
    }
}

struct Roll(u64);

impl Roll {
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

impl StructurePiece for SerpentPiece {
    /// Five blocks about its place, the whole height.
    fn bounding_box(&self) -> BoundingBox {
        let a = self.at;
        BoundingBox::new([a[0] - 5, -64, a[2] - 5], [a[0] + 5, 319, a[2] + 5])
    }

    /// The serpent at `(nextInt(10) - 5, nextInt(30), nextInt(10) - 5)` from the floor, if that is
    /// water, mid-block; then `onWorldSpawn`: colour `nextInt(7)`, ancient one time in 15, size.
    fn post_process(&self, cx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let chunk = cx.chunk();
        let [ax, _, az] = self.at;
        let floor = [HeightmapType::OceanFloorWg, HeightmapType::OceanFloor].into_iter().filter_map(|k| cx.height(k, ax, az)).max();
        let floor = floor.unwrap_or(self.at[1]);
        let mut r = Roll(self.seed);
        let d = [r.int(10) - 5, r.int(30), r.int(10) - 5];
        let (x, y, z) = (ax + d[0], floor + d[1], az + d[2]);
        if x >> 4 != chunk.x || z >> 4 != chunk.z {
            return Ok(());
        }
        let water = cx.block([x, y, z]).is_some_and(|b| {
            self.wet.contains(&b.block())
                || cx.metadata().property(BlockStateRecord::new(b.block(), b.ordinal()), "waterlogged").ok().flatten() == Some("true")
        });
        if !water {
            return Ok(());
        }
        let variant = r.int(7) as u8;
        let ancient = r.int(15) == 1;
        let size = if ancient { 6.0 + r.float() * 3.0 } else { 1.5 + r.float() * 4.0 };
        let pos = [x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5];
        cx.entity(crate::creature::sea_serpent::world_nbt(pos, variant, ancient, size));
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        tag.insert("at".into(), Tag::IntArray(self.at.to_vec()));
        tag.insert("seed".into(), Tag::Long(self.seed as i64));
    }
}
