//! Dragon skeletons in the world (`SpawnDragonSkeleton`, `generateDragonSkeletons`): fire dragons'
//! in deserts, ice dragons' in very snowy land, lightning dragons' in savannas. Ice and Fire's
//! feature tries each chunk of those biomes with a chance of 1 in 301
//! (`generateDragonSkeletonChance + 1`); here each kind is a structure type of the port's own with a
//! start in every such chunk that rolls the same chance itself. Its piece lays a dead dragon down
//! on the ground in the middle of the chunk (`position.offset(8, 0, 8)`, one block above the
//! surface it then falls to): 10 to 109 days old, half harvested (`setDeathStage((age / 5) / 2)`,
//! so already bones), turned any way.
use crate::dragon::DragonKind;
use mod_api::{BoundingBox, Compound, FoundStructure, GenerationContext, HeightmapType, PieceContext, StructureError, StructurePiece, StructureType, Tag};
use std::sync::Arc;

/// `generateDragonSkeletonChance + 1`.
const CHANCE: i32 = 301;

pub struct Skeletons {
    pub kind: DragonKind,
}

#[derive(Debug)]
struct SkeletonPiece {
    kind: DragonKind,
    /// The chunk's middle, on its surface as the generator saw it.
    at: [i32; 3],
    age: i32,
    yaw: i32,
}

impl StructureType for Skeletons {
    fn find_generation_point(&self, cx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        if cx.random().next_int_bound(CHANCE) != 0 {
            return None;
        }
        let c = cx.chunk();
        let (x, z) = (c.x * 16 + 8, c.z * 16 + 8);
        let y = cx.base_height(x, z, HeightmapType::WorldSurfaceWg);
        let age = 10 + cx.random().next_int_bound(100);
        let yaw = cx.random().next_int_bound(360);
        Some(FoundStructure { position: [x, y, z], pieces: vec![Arc::new(SkeletonPiece { kind: self.kind, at: [x, y, z], age, yaw })] })
    }

    fn load_piece(&self, _metadata: &dyn mod_api::BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        let at = match tag.get(&"at".into()) {
            Some(Tag::IntArray(v)) if v.len() == 3 => [v[0], v[1], v[2]],
            _ => return Err(StructureError("dragon skeleton: missing at".into())),
        };
        let int = |key: &str| match tag.get(&key.into()) {
            Some(Tag::Int(v)) => *v,
            _ => 0,
        };
        Ok(Arc::new(SkeletonPiece { kind: self.kind, at, age: int("age").max(10), yaw: int("yaw") }))
    }
}

impl StructurePiece for SkeletonPiece {
    /// Its chunk's column.
    fn bounding_box(&self) -> BoundingBox {
        let a = self.at;
        BoundingBox::new([a[0] - 8, -64, a[2] - 8], [a[0] + 7, 319, a[2] + 7])
    }

    fn post_process(&self, cx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let chunk = cx.chunk();
        let [x, _, z] = self.at;
        if x >> 4 != chunk.x || z >> 4 != chunk.z {
            return Ok(());
        }
        // `getHeightmapPos(WORLD_SURFACE_WG, ...)`: the generation's surface, or a finished chunk's.
        let y = [HeightmapType::WorldSurfaceWg, HeightmapType::WorldSurface].into_iter().filter_map(|k| cx.height(k, x, z)).max().unwrap_or(self.at[1]);
        let mut nbt = Compound::new();
        nbt.insert("id".into(), Tag::String(self.kind.entity_type().into()));
        let pos = [x as f64 + 0.5, y as f64 + 1.0, z as f64 + 0.5];
        nbt.insert("Pos".into(), Tag::List(pos.iter().map(|v| Tag::Double(v.to_bits())).collect()));
        nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float((self.yaw as f32).to_bits()), Tag::Float(0f32.to_bits())]));
        nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
        nbt.insert(
            "Tags".into(),
            Tag::List(vec![
                Tag::String(format!("iaf_age_{}", self.age).as_str().into()),
                Tag::String(format!("iaf_dead_{}", (self.age / 5) / 2).as_str().into()),
            ]),
        );
        cx.entity(nbt);
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        tag.insert("at".into(), Tag::IntArray(self.at.to_vec()));
        tag.insert("age".into(), Tag::Int(self.age));
        tag.insert("yaw".into(), Tag::Int(self.yaw));
    }
}
