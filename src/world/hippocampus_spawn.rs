//! Hippocampi in the oceans (`SpawnHippocampus`). Ice and Fire's feature tries each ocean chunk
//! with a chance of 1 in 41 (`hippocampusSpawnChance`); here it is a structure type of the port's
//! own with a start in every ocean chunk that rolls the same chance itself. Its piece sets up to
//! four hippocampi about the ocean floor sixteen blocks into the chunk (Ice and Fire offsets the
//! place by eight twice), each up to 29 blocks above it where there is water, of a kind drawn at
//! random. They stand where their chunk is made, so a place in the next chunk waits for that one.
use super::util::mix;
use mod_api::{
    BlockKey, BlockMetadata, BlockStateRecord, BoundingBox, Compound, FoundStructure, GenerationContext, HeightmapType,
    PieceContext, Registrar, StructureError, StructurePiece, StructureType, Tag,
};
use std::sync::Arc;

/// `hippocampusSpawnChance + 1`.
const CHANCE: i32 = 41;

#[derive(Debug)]
struct HerdPiece {
    /// The chunk's corner plus 16 (`position.offset(8, 0, 8)` twice), at the world's bottom.
    at: [i32; 3],
    seed: u64,
    wet: Arc<Vec<BlockKey>>,
}

/// The blocks whose fluid is water (`getFluidState().getType() == Fluids.WATER`), besides any
/// waterlogged one, resolved when the mod registers.
pub struct Hippocampi {
    wet: Arc<Vec<BlockKey>>,
}

impl Hippocampi {
    pub fn new(r: &mut dyn Registrar) -> Self {
        let wet = ["minecraft:water", "minecraft:seagrass", "minecraft:tall_seagrass", "minecraft:kelp", "minecraft:kelp_plant", "minecraft:bubble_column"]
            .iter()
            .map(|id| r.block_key(id))
            .collect();
        Hippocampi { wet: Arc::new(wet) }
    }
}

impl StructureType for Hippocampi {
    fn find_generation_point(&self, cx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        if cx.random().next_int_bound(CHANCE) != 0 {
            return None;
        }
        let c = cx.chunk();
        let (x, z) = (c.x * 16 + 16, c.z * 16 + 16);
        let y = cx.base_height(x, z, HeightmapType::OceanFloorWg);
        let seed = cx.random().next_long() as u64;
        Some(FoundStructure { position: [x, y, z], pieces: vec![Arc::new(HerdPiece { at: [x, y, z], seed, wet: self.wet.clone() })] })
    }

    fn load_piece(&self, _metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        let at = match tag.get(&"at".into()) {
            Some(Tag::IntArray(v)) if v.len() == 3 => [v[0], v[1], v[2]],
            _ => return Err(StructureError("hippocampi: missing at".into())),
        };
        let seed = match tag.get(&"seed".into()) {
            Some(Tag::Long(v)) => *v as u64,
            _ => 0,
        };
        Ok(Arc::new(HerdPiece { at, seed, wet: self.wet.clone() }))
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
}

impl HerdPiece {
    /// The places and kinds in Ice and Fire's draw: `for (i = 0; i < nextInt(5); i++)` (the bound
    /// drawn again each time round), each `(nextInt(10) - 5, nextInt(30), nextInt(10) - 5)` from
    /// the floor, then `nextInt(6)` for its kind.
    fn spots(&self) -> Vec<([i32; 3], i32)> {
        let mut r = Roll(self.seed);
        let mut out = Vec::new();
        let mut i = 0;
        while i < r.int(5) {
            let p = [r.int(10) - 5, r.int(30), r.int(10) - 5];
            let variant = r.int(6);
            out.push((p, variant));
            i += 1;
        }
        out
    }
}

impl StructurePiece for HerdPiece {
    /// Five blocks about its place, the whole height.
    fn bounding_box(&self) -> BoundingBox {
        let a = self.at;
        BoundingBox::new([a[0] - 5, -64, a[2] - 5], [a[0] + 5, 319, a[2] + 5])
    }

    fn post_process(&self, cx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let chunk = cx.chunk();
        // The floor where the place is: the generation's, or a finished chunk's own.
        let [ax, _, az] = self.at;
        let floor = [HeightmapType::OceanFloorWg, HeightmapType::OceanFloor].into_iter().filter_map(|k| cx.height(k, ax, az)).max();
        let Some(floor) = floor.or(Some(self.at[1])) else { return Ok(()) };
        for (d, variant) in self.spots() {
            let (x, y, z) = (ax + d[0], floor + d[1], az + d[2]);
            if x >> 4 != chunk.x || z >> 4 != chunk.z {
                continue;
            }
            let water = cx.block([x, y, z]).is_some_and(|b| {
                self.wet.contains(&b.block())
                    || cx.metadata().property(BlockStateRecord::new(b.block(), b.ordinal()), "waterlogged").ok().flatten() == Some("true")
            });
            if !water {
                continue;
            }
            let mut nbt = Compound::new();
            nbt.insert("id".into(), Tag::String(super::super::creature::hippocampus::TYPE.into()));
            let pos = [x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5];
            nbt.insert("Pos".into(), Tag::List(pos.iter().map(|v| Tag::Double(v.to_bits())).collect()));
            nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(0f32.to_bits()), Tag::Float(0f32.to_bits())]));
            nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
            nbt.insert("Tags".into(), Tag::List(vec![Tag::String(format!("iaf_variant_{variant}").as_str().into())]));
            cx.entity(nbt);
        }
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        tag.insert("at".into(), Tag::IntArray(self.at.to_vec()));
        tag.insert("seed".into(), Tag::Long(self.seed as i64));
    }
}
