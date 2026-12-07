//! Pixie villages (`WorldGenPixieVillage`): in the dark forests, one chunk in 60 far from spawn
//! gets five to nine paths of ten to 24 blocks (dirt path, spruce planks over water), each
//! starting somewhere along the last one and running south, west or north; beside one path block
//! in eight stands a pixie house of a random kind facing the path, on coarse dirt where the
//! ground doesn't hold it, with a pixie by it.
//!
//! Ice and Fire places it as a feature at the chunk's corner, whose writes reach only that chunk
//! and the eight round it (`WorldGenRegion`'s write radius): the port's own structure type keeps
//! to the same nine chunks. Its paths and houses are rolled once from its seed, when the start is
//! found; their heights come from each chunk's heightmap as it is placed, as the feature reads
//! them.
use super::util::{mix, HORIZONTALS};
use mod_api::{
    BlockKey, BlockMetadata, BlockState, BoundingBox, Compound, FoundStructure, GenerationContext, HeightmapType,
    PieceContext, Registrar, StateConstraint, StructureError, StructurePiece, StructureType, Tag,
};
use std::sync::Arc;

/// `dangerousWorldGenDistanceLimit`.
const SPAWN_DISTANCE: i64 = 800;
/// `spawnPixiesChance`.
const CHANCE: i64 = 60;
/// `pixieVillageSize`.
const SIZE: i32 = 5;
/// The houses by the kind rolled (`nextInt(5)`; the dark oak's case is never reached).
const HOUSES: [(&str, u8); 5] = [
    ("iceandfire:pixie_house_mushroom_red", 1),
    ("iceandfire:pixie_house_mushroom_brown", 0),
    ("iceandfire:pixie_house_oak", 3),
    ("iceandfire:pixie_house_birch", 2),
    ("iceandfire:pixie_house_spruce", 5),
];
const FACINGS: [&str; 4] = ["north", "east", "south", "west"];

/// The blocks, resolved when the mod registers.
pub struct Keys {
    path: BlockKey,
    planks: BlockKey,
    coarse: BlockKey,
    houses: [BlockKey; 5],
    /// Blocks with a fluid in them (`getFluidState().isEmpty()` false), as a surface has them.
    wet: Vec<BlockKey>,
}

impl Keys {
    pub fn resolve(r: &mut dyn Registrar) -> Keys {
        Keys {
            path: r.block_key("minecraft:dirt_path"),
            planks: r.block_key("minecraft:spruce_planks"),
            coarse: r.block_key("minecraft:coarse_dirt"),
            houses: HOUSES.map(|(id, _)| r.block_key(id)),
            wet: ["minecraft:water", "minecraft:lava", "minecraft:seagrass", "minecraft:tall_seagrass", "minecraft:kelp",
                "minecraft:kelp_plant", "minecraft:bubble_column"]
                .iter()
                .map(|id| r.block_key(id))
                .collect(),
        }
    }
}

#[derive(Debug)]
struct States {
    wet: Vec<BlockKey>,
    path: BlockState,
    planks: BlockState,
    coarse: BlockState,
    /// Each kind of house facing north, east, south, west.
    houses: Vec<[BlockState; 4]>,
}

impl States {
    fn resolve(k: &Keys, metadata: &dyn BlockMetadata) -> Result<States, StructureError> {
        let of = |key: BlockKey, c: &[StateConstraint]| {
            BlockState::of(metadata, key, c).map_err(|e| StructureError(format!("pixie village block: {e:?}")))
        };
        let mut houses = Vec::with_capacity(5);
        for key in k.houses {
            let f = |i: usize| of(key, &[StateConstraint::new("facing", FACINGS[i])]);
            houses.push([f(0)?, f(1)?, f(2)?, f(3)?]);
        }
        Ok(States { wet: k.wet.clone(), path: of(k.path, &[])?, planks: of(k.planks, &[])?, coarse: of(k.coarse, &[])?, houses })
    }
}

/// A plain random from a seed, for what is rolled once.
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

/// One path block, in the order Ice and Fire lays them, and the house beside it if one stands
/// there: the side it is on and its kind.
#[derive(Clone, Copy, Debug)]
struct Step {
    x: i32,
    z: i32,
    house: Option<(usize, usize)>,
}

#[derive(Debug)]
struct VillagePiece {
    /// The chunk's corner at the surface, where the feature starts.
    origin: [i32; 3],
    seed: u64,
    steps: Vec<Step>,
    states: States,
}

impl VillagePiece {
    /// `place`'s rolls: the paths, and the houses along them.
    fn lay_out(origin: [i32; 3], seed: u64, states: States) -> VillagePiece {
        let mut r = Roll(seed);
        let mut steps = Vec::new();
        let roads = SIZE + r.int(5);
        let (mut bx, mut bz) = (origin[0], origin[2]);
        for _ in 0..roads {
            let length = 10 + r.int(15);
            // `Direction.from2DDataValue(nextInt(3))`: south, west or north.
            let dir = [2usize, 3, 0][r.int(3) as usize];
            let v = HORIZONTALS[dir];
            for i in 0..length {
                let (x, z) = (bx + v[0] * i, bz + v[2] * i);
                let house = (r.int(8) == 0).then(|| {
                    let side = if r.next() & 1 == 0 { (dir + 1) % 4 } else { (dir + 3) % 4 };
                    (side, r.int(5) as usize)
                });
                steps.push(Step { x, z, house });
            }
            let on = r.int(length);
            bx += v[0] * on;
            bz += v[2] * on;
        }
        VillagePiece { origin, seed, steps, states }
    }

    /// The nine chunks its writes reach.
    fn reach(&self) -> ([i32; 2], [i32; 2]) {
        let (cx, cz) = (self.origin[0].div_euclid(16), self.origin[2].div_euclid(16));
        ([cx * 16 - 16, cz * 16 - 16], [cx * 16 + 31, cz * 16 + 31])
    }
}

pub struct PixieVillage {
    pub keys: Arc<Keys>,
}

impl StructureType for PixieVillage {
    /// `WorldGenPixieVillage.place`: one chunk in 60, far from spawn, at the chunk's corner on the
    /// surface.
    fn find_generation_point(&self, cx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        if cx.random().next_int_bound(CHANCE as i32) != 0 {
            return None;
        }
        let c = cx.chunk();
        let (ox, oz) = (c.x * 16, c.z * 16);
        if (ox as i64).pow(2) + (oz as i64).pow(2) < SPAWN_DISTANCE * SPAWN_DISTANCE {
            return None;
        }
        let y = cx.base_height(ox, oz, HeightmapType::WorldSurfaceWg);
        let seed = cx.random().next_long() as u64;
        let states = States::resolve(&self.keys, cx.metadata()).ok()?;
        let piece = VillagePiece::lay_out([ox, y, oz], seed, states);
        Some(FoundStructure { position: [ox, y, oz], pieces: vec![Arc::new(piece)] })
    }

    fn load_piece(&self, metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        let origin = match tag.get(&"origin".into()) {
            Some(Tag::IntArray(v)) if v.len() == 3 => [v[0], v[1], v[2]],
            _ => return Err(StructureError("pixie village: missing origin".into())),
        };
        let seed = match tag.get(&"seed".into()) {
            Some(Tag::Long(v)) => *v as u64,
            _ => return Err(StructureError("pixie village: missing seed".into())),
        };
        Ok(Arc::new(VillagePiece::lay_out(origin, seed, States::resolve(&self.keys, metadata)?)))
    }
}

impl StructurePiece for VillagePiece {
    fn bounding_box(&self) -> BoundingBox {
        let (lo, hi) = self.reach();
        let y = self.origin[1];
        BoundingBox::new([lo[0], y - 48, lo[1]], [hi[0], y + 48, hi[1]])
    }

    /// The paths and houses of this chunk, in Ice and Fire's order: each path block one below
    /// the surface, a house a block above it beside, and its pixie two above the path block.
    fn post_process(&self, cx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let chunk = cx.chunk_box();
        let (lo, hi) = self.reach();
        let inside = |x: i32, z: i32| x >= chunk.min[0] && x <= chunk.max[0] && z >= chunk.min[2] && z <= chunk.max[2];
        let reached = |x: i32, z: i32| x >= lo[0] && x <= hi[0] && z >= lo[1] && z <= hi[1];
        let s = &self.states;
        for step in &self.steps {
            let (x, z) = (step.x, step.z);
            if !reached(x, z) {
                continue;
            }
            let Some(height) = cx.height(HeightmapType::WorldSurfaceWg, x, z) else { continue };
            let y = height - 1;
            if inside(x, z) {
                // Spruce planks over water, a path elsewhere.
                let wet = cx.block([x, y, z]).is_some_and(|b| s.wet.contains(&b.block()));
                cx.set_block([x, y, z], if wet { s.planks } else { s.path });
            }
            let Some((side, kind)) = step.house else { continue };
            let v = HORIZONTALS[side];
            let (hx, hz) = (x + v[0], z + v[2]);
            if !reached(hx, hz) {
                continue;
            }
            if inside(hx, hz) {
                // The house faces the path (`houseDir.getOpposite()`).
                let facing = (side + 2) % 4;
                let at = [hx, y + 1, hz];
                if cx.set_block(at, s.houses[kind][facing]) {
                    let mut nbt = Compound::new();
                    nbt.insert("id".into(), Tag::String("iceandfire:pixie_house".into()));
                    nbt.insert("HouseType".into(), Tag::Int(HOUSES[kind].1 as i32));
                    cx.block_entity(at, nbt);
                }
                let ground = [hx, y, hz];
                if !cx.block(ground).is_some_and(|b| cx.solid_render(b)) {
                    cx.set_block(ground, s.coarse);
                    cx.set_block([hx, y - 1, hz], s.coarse);
                }
            }
            // Its pixie, at the path block's corner two blocks up, kept for good.
            if inside(x, z) {
                let mut nbt = Compound::new();
                nbt.insert("id".into(), Tag::String("iceandfire:pixie".into()));
                nbt.insert(
                    "Pos".into(),
                    Tag::List([x as f64, (y + 2) as f64, z as f64].iter().map(|v| Tag::Double(v.to_bits())).collect()),
                );
                nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
                cx.entity(nbt);
            }
        }
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        tag.insert("origin".into(), Tag::IntArray(self.origin.to_vec()));
        tag.insert("seed".into(), Tag::Long(self.seed as i64));
    }
}
