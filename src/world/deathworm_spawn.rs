//! Death worms in the deserts (`SpawnDeathWorm`). Ice and Fire's feature tries each desert chunk
//! far from spawn with a chance of 1 in 31 (`deathWormSpawnRate`); here it is a structure type of
//! the port's own with a start in every chunk of the desert that rolls the same chance itself.
//! Its piece sets one worm on the surface in the chunk's middle, a block above it; the worm draws
//! its colour and size when it first joins (`finalizeSpawn`).
use mod_api::{
    BlockMetadata, BoundingBox, Compound, FoundStructure, GenerationContext, HeightmapType, PieceContext, StructureError,
    StructurePiece, StructureType, Tag,
};
use std::sync::Arc;

/// `isFarEnoughFromSpawn`: `dangerousWorldGenDistanceLimit`.
const SPAWN_DISTANCE: i64 = 800;
/// `deathWormSpawnRate + 1`.
const CHANCE: i32 = 31;

#[derive(Debug)]
struct WormPiece {
    at: [i32; 3],
}

pub struct DeathWorms;

impl StructureType for DeathWorms {
    /// `SpawnDeathWorm.place`: far from spawn, eight blocks into the chunk, one time in 31.
    fn find_generation_point(&self, cx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        let c = cx.chunk();
        let (x, z) = (c.x * 16 + 8, c.z * 16 + 8);
        if (x as i64).pow(2) + (z as i64).pow(2) < SPAWN_DISTANCE * SPAWN_DISTANCE {
            return None;
        }
        if cx.random().next_int_bound(CHANCE) != 0 {
            return None;
        }
        let y = cx.base_height(x, z, HeightmapType::WorldSurfaceWg);
        Some(FoundStructure { position: [x, y, z], pieces: vec![Arc::new(WormPiece { at: [x, y, z] })] })
    }

    fn load_piece(&self, _metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        match tag.get(&"at".into()) {
            Some(Tag::IntArray(v)) if v.len() == 3 => Ok(Arc::new(WormPiece { at: [v[0], v[1], v[2]] })),
            _ => Err(StructureError("death worm: missing at".into())),
        }
    }
}

impl StructurePiece for WormPiece {
    /// Its one column, the whole height: the worm stands where the surface is.
    fn bounding_box(&self) -> BoundingBox {
        let a = self.at;
        BoundingBox::new([a[0], -64, a[2]], [a[0], 319, a[2]])
    }

    /// The worm at `(x + 0.5, surface + 1, z + 0.5)`.
    fn post_process(&self, cx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let [x, _, z] = self.at;
        let chunk = cx.chunk();
        if x >> 4 != chunk.x || z >> 4 != chunk.z {
            return Ok(());
        }
        // The generation's surface; a finished chunk (`/place`) has only the world's.
        let Some(y) = [HeightmapType::WorldSurfaceWg, HeightmapType::WorldSurface].into_iter().filter_map(|k| cx.height(k, x, z)).max() else {
            return Ok(());
        };
        let mut nbt = Compound::new();
        nbt.insert("id".into(), Tag::String(super::super::creature::deathworm::TYPE.into()));
        let pos = [x as f64 + 0.5, y as f64 + 1.0, z as f64 + 0.5];
        nbt.insert("Pos".into(), Tag::List(pos.iter().map(|v| Tag::Double(v.to_bits())).collect()));
        nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
        cx.entity(nbt);
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        tag.insert("at".into(), Tag::IntArray(self.at.to_vec()));
    }
}
