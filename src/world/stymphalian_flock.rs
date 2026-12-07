//! Stymphalian birds in the swamps (`SpawnStymphalianBird`). Ice and Fire's feature tries each
//! swamp chunk far from spawn with a chance of 1 in 81 (`stymphalianBirdSpawnChance`); here it is a
//! structure type of the port's own with one start in 9 x 9 chunks, kept where its chunk is
//! swamp, which comes to the same. Its piece sets the birds down on the surface within five
//! blocks of the chunk's middle, each where the block under it hides what is behind it.
use super::util::mix;
use mod_api::{
    BlockMetadata, BoundingBox, Compound, FoundStructure, GenerationContext, HeightmapType, PieceContext,
    StructureError, StructurePiece, StructureType, Tag,
};
use std::sync::Arc;

/// `isFarEnoughFromSpawn`: `dangerousWorldGenDistanceLimit`.
const SPAWN_DISTANCE: i64 = 800;

#[derive(Debug)]
struct FlockPiece {
    at: [i32; 3],
    seed: u64,
}

pub struct StymphalianBirds;

impl StructureType for StymphalianBirds {
    /// `SpawnStymphalianBird.place`: far from spawn, eight blocks into the chunk.
    fn find_generation_point(&self, cx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        let c = cx.chunk();
        let (x, z) = (c.x * 16 + 8, c.z * 16 + 8);
        if (x as i64).pow(2) + (z as i64).pow(2) < SPAWN_DISTANCE * SPAWN_DISTANCE {
            return None;
        }
        let y = cx.base_height(x, z, HeightmapType::WorldSurfaceWg);
        let seed = cx.random().next_long() as u64;
        Some(FoundStructure { position: [x, y, z], pieces: vec![Arc::new(FlockPiece { at: [x, y, z], seed })] })
    }

    fn load_piece(&self, _metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        let at = match tag.get(&"at".into()) {
            Some(Tag::IntArray(v)) if v.len() == 3 => [v[0], v[1], v[2]],
            _ => return Err(StructureError("stymphalian birds: missing at".into())),
        };
        let seed = match tag.get(&"seed".into()) {
            Some(Tag::Long(v)) => *v as u64,
            _ => 0,
        };
        Ok(Arc::new(FlockPiece { at, seed }))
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

impl FlockPiece {
    /// Where the birds stand, in Ice and Fire's draw: `for (i = 0; i < 4 + nextInt(4); i++)`
    /// (the bound drawn again each time round), each `nextInt(10) - 5` from the middle.
    fn spots(&self) -> Vec<[i32; 2]> {
        let mut r = Roll(self.seed);
        let mut spots = Vec::new();
        let mut i = 0;
        while i < 4 + r.int(4) {
            spots.push([self.at[0] + r.int(10) - 5, self.at[2] + r.int(10) - 5]);
            i += 1;
        }
        spots
    }
}

impl StructurePiece for FlockPiece {
    /// Its five blocks about the middle, the whole height: the birds stand where the surface is.
    fn bounding_box(&self) -> BoundingBox {
        let a = self.at;
        BoundingBox::new([a[0] - 5, -64, a[2] - 5], [a[0] + 5, 319, a[2] + 5])
    }

    /// Each bird on the surface where it falls, 1.5 above it, where the block under it occludes.
    fn post_process(&self, cx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let chunk = cx.chunk();
        for [x, z] in self.spots() {
            if x >> 4 != chunk.x || z >> 4 != chunk.z {
                continue;
            }
            // The generation's surface. A chunk being made has only that one, a finished one
            // (`/place`) only the world's: the other reads as the bottom of the world.
            let Some(y) = [HeightmapType::WorldSurfaceWg, HeightmapType::WorldSurface].into_iter().filter_map(|k| cx.height(k, x, z)).max() else {
                continue;
            };
            let Some(below) = cx.block([x, y - 1, z]) else { continue };
            if !cx.solid_render(below) {
                continue;
            }
            let mut nbt = Compound::new();
            nbt.insert("id".into(), Tag::String("iceandfire:stymphalian_bird".into()));
            let pos = [x as f64 + 0.5, y as f64 + 1.5, z as f64 + 0.5];
            nbt.insert("Pos".into(), Tag::List(pos.iter().map(|v| Tag::Double(v.to_bits())).collect()));
            // `moveTo(x, y, z, 0, 0)`.
            nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(0f32.to_bits()), Tag::Float(0f32.to_bits())]));
            nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
            cx.entity(nbt);
        }
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        tag.insert("at".into(), Tag::IntArray(self.at.to_vec()));
        tag.insert("seed".into(), Tag::Long(self.seed as i64));
    }
}
