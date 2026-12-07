//! Cyclops caves (`WorldGenCyclopsCave`) and wandering cyclopes (`SpawnWanderingCyclops`).
//!
//! A cave stands on a beach: a dome of stone, open to the four winds at its foot, over a floor of
//! mossy cobblestone, hollow inside; on its floor bone skeletons, at most two sheep pens of oak
//! fence with their sheep, gold piles under a chest, and torches on fence posts; and a cyclops
//! at its heart. A wandering cyclops walks the plains with a few sheep.
//!
//! As the dragon caves ([`super::cave`]), each is a structure of the mod's own type, laid out
//! when its start is found and drawn a chunk at a time; what Ice and Fire rolls per block (the
//! doorway's ragged edge) is a hash of the cave's seed and the position, and what it rolls per
//! floor block (a skeleton, a pen, a hoard, a torch) is rolled once, when the start is found.
use super::util::{d2, hash, mix, unit, HORIZONTALS};
use mod_api::{
    BlockKey, BlockMetadata, BlockState, BoundingBox, Compound, FoundStructure, GenerationContext, HeightmapType,
    PieceContext, Registrar, StateConstraint, StructureError, StructurePiece, StructureType, Tag,
};
use std::collections::HashSet;
use std::sync::Arc;

/// `dangerousWorldGenDistanceLimit`.
const SPAWN_DISTANCE: i64 = 800;
const DOORWAY: u64 = 31;
const COLOR: u64 = 32;

/// The blocks, resolved when the mod registers.
pub struct Keys {
    stone: BlockKey,
    mossy: BlockKey,
    cobble: BlockKey,
    air: BlockKey,
    bedrock: BlockKey,
    chest: BlockKey,
    bone: BlockKey,
    fence: BlockKey,
    torch: BlockKey,
    gold: BlockKey,
}

impl Keys {
    pub fn resolve(r: &mut dyn Registrar) -> Keys {
        Keys {
            stone: r.block_key("minecraft:stone"),
            mossy: r.block_key("minecraft:mossy_cobblestone"),
            cobble: r.block_key("minecraft:cobblestone"),
            air: r.block_key("minecraft:air"),
            bedrock: r.block_key("minecraft:bedrock"),
            chest: r.block_key("minecraft:chest"),
            bone: r.block_key("minecraft:bone_block"),
            fence: r.block_key("minecraft:oak_fence"),
            torch: r.block_key("minecraft:torch"),
            gold: r.block_key("iceandfire:gold_pile"),
        }
    }
}

#[derive(Debug)]
struct States {
    stone: BlockState,
    mossy: BlockState,
    cobble: BlockState,
    air: BlockState,
    bedrock: BlockKey,
    chest: BlockKey,
    /// Chests facing north, east, south.
    chests: [BlockState; 3],
    /// Bone blocks along x, y, z.
    bones: [BlockState; 3],
    /// Oak fences by their connections (north 1, east 2, south 4, west 8).
    fences: Vec<BlockState>,
    torch: BlockState,
    /// Gold piles of 1 to 8 layers.
    gold: Vec<BlockState>,
}

impl States {
    fn resolve(k: &Keys, metadata: &dyn BlockMetadata) -> Result<States, StructureError> {
        let of = |key: BlockKey, c: &[StateConstraint]| {
            BlockState::of(metadata, key, c).map_err(|e| StructureError(format!("cyclops cave block: {e:?}")))
        };
        let facing = |f: &str| of(k.chest, &[StateConstraint::new("facing", f)]);
        let axis = |a: &str| of(k.bone, &[StateConstraint::new("axis", a)]);
        let mut fences = Vec::with_capacity(16);
        for bits in 0..16u8 {
            let b = |i: u8| if bits & (1 << i) != 0 { "true" } else { "false" };
            fences.push(of(
                k.fence,
                &[
                    StateConstraint::new("north", b(0)),
                    StateConstraint::new("east", b(1)),
                    StateConstraint::new("south", b(2)),
                    StateConstraint::new("west", b(3)),
                ],
            )?);
        }
        let mut gold = Vec::with_capacity(8);
        for layers in 1..=8 {
            gold.push(of(k.gold, &[StateConstraint::new("layers", layers.to_string())])?);
        }
        Ok(States {
            stone: of(k.stone, &[])?,
            mossy: of(k.mossy, &[])?,
            cobble: of(k.cobble, &[])?,
            air: of(k.air, &[])?,
            bedrock: k.bedrock,
            chest: k.chest,
            chests: [facing("north")?, facing("east")?, facing("south")?],
            bones: [axis("x")?, axis("y")?, axis("z")?],
            fences,
            torch: of(k.torch, &[])?,
            gold,
        })
    }
}

/// What stands on the floor, rolled when the start is found.
#[derive(Clone, Debug)]
enum Thing {
    /// A bone block at a place, along an axis (0 x, 1 y, 2 z).
    Bone([i32; 3], u8),
    /// An oak fence post (connections worked out from the others).
    Fence([i32; 3]),
    Torch([i32; 3]),
    /// A gold pile of so many layers.
    Gold([i32; 3], u8),
    /// A chest facing north, east or south, with its loot's seed.
    Chest([i32; 3], u8, i64),
    /// A sheep, yellow or white.
    Sheep([i32; 3], bool),
}

impl Thing {
    fn encode(&self) -> [i64; 6] {
        match *self {
            Thing::Bone(p, a) => [0, p[0] as i64, p[1] as i64, p[2] as i64, a as i64, 0],
            Thing::Fence(p) => [1, p[0] as i64, p[1] as i64, p[2] as i64, 0, 0],
            Thing::Torch(p) => [2, p[0] as i64, p[1] as i64, p[2] as i64, 0, 0],
            Thing::Gold(p, l) => [3, p[0] as i64, p[1] as i64, p[2] as i64, l as i64, 0],
            Thing::Chest(p, f, s) => [4, p[0] as i64, p[1] as i64, p[2] as i64, f as i64, s],
            Thing::Sheep(p, y) => [5, p[0] as i64, p[1] as i64, p[2] as i64, y as i64, 0],
        }
    }

    fn decode(v: &[i64]) -> Option<Thing> {
        let p = [v[1] as i32, v[2] as i32, v[3] as i32];
        Some(match v[0] {
            0 => Thing::Bone(p, v[4] as u8),
            1 => Thing::Fence(p),
            2 => Thing::Torch(p),
            3 => Thing::Gold(p, v[4] as u8),
            4 => Thing::Chest(p, v[4] as u8, v[5]),
            5 => Thing::Sheep(p, v[4] != 0),
            _ => return None,
        })
    }

    fn pos(&self) -> [i32; 3] {
        match *self {
            Thing::Bone(p, _) | Thing::Fence(p) | Thing::Torch(p) | Thing::Gold(p, _) | Thing::Chest(p, _, _) | Thing::Sheep(p, _) => p,
        }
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

fn clockwise(d: usize) -> usize {
    (d + 1) % 4
}

fn counter(d: usize) -> usize {
    (d + 3) % 4
}

fn step(p: [i32; 3], d: usize, n: i32) -> [i32; 3] {
    let v = HORIZONTALS[d];
    [p[0] + v[0] * n, p[1] + v[1] * n, p[2] + v[2] * n]
}

/// The cave's numbers, all rolled when the start is found.
#[derive(Debug)]
struct CavePiece {
    origin: [i32; 3],
    seed: u64,
    /// The shell's height and squared radius, and the hollow's height and squared radius (each
    /// a sphere cut flat at its height, as its box cuts it).
    shell_y: i32,
    shell2: f64,
    hollow_y: i32,
    hollow2: f64,
    things: Vec<Thing>,
    states: States,
}

impl CavePiece {
    /// The cave's layout (`place`, `generateShell`) from its origin: the chunk's corner at the
    /// surface.
    fn lay_out(origin: [i32; 3], seed: u64, r: &mut Roll, states: States) -> CavePiece {
        let sx = 16 + r.int(2);
        let sy = 12 + r.int(2);
        let sz = 16 + r.int(2);
        let shell_r = (sx + sy + sz) as f32 * 0.333 + 0.5;
        let ix = 14 + r.int(2);
        let iy = 10 + r.int(2);
        let iz = 14 + r.int(2);
        let hollow_r = (ix + iy + iz) as f32 * 0.333 + 0.5;
        let hollow2 = (hollow_r * hollow_r) as f64;
        let inside = |p: [i32; 3]| d2(p, origin) as f64 <= hollow2 && p[1] > origin[1] && p[1] <= origin[1] + iy;
        let touching_air = |p: [i32; 3]| HORIZONTALS.iter().all(|v| inside([p[0] + v[0], p[1], p[2] + v[2]]));
        let mut things = Vec::new();
        let mut pens = 0;
        // The floor inside the hollow, in a fixed order.
        for dz in -iz..=iz {
            for dx in -ix..=ix {
                let p = [origin[0] + dx, origin[1], origin[2] + dz];
                if d2(p, origin) as f64 > hollow2 {
                    continue;
                }
                let up = [p[0], p[1] + 1, p[2]];
                if r.int(130) == 0 && touching_air(up) {
                    skeleton(&mut things, up, r, origin, hollow2);
                }
                if r.int(130) == 0 && (d2(p, origin) as f64) <= hollow2 * 0.8 && pens < 2 {
                    pen(&mut things, up, r, origin, hollow2);
                    pens += 1;
                }
                if r.int(80) == 0 && touching_air(up) {
                    things.push(Thing::Gold(up, 8));
                    for d in 0..4 {
                        things.push(Thing::Gold(step(up, d, 1), 1 + r.int(7) as u8));
                    }
                    let facing = r.int(3) as u8;
                    things.push(Thing::Chest([up[0], up[1] + 1, up[2]], facing, r.next() as i64));
                }
                if r.int(50) == 0 && touching_air(up) {
                    let height = r.int(2) + 1;
                    for f in 0..height {
                        things.push(Thing::Fence([up[0], up[1] + f, up[2]]));
                    }
                    things.push(Thing::Torch([up[0], up[1] + height, up[2]]));
                }
            }
        }
        CavePiece { origin, seed, shell_y: sy, shell2: (shell_r * shell_r) as f64, hollow_y: iy, hollow2, things, states }
    }

    fn in_doorway(&self, p: [i32; 3]) -> bool {
        let h = hash(self.seed, p, DOORWAY);
        let o = self.origin;
        let door_x = p[0] >= o[0] - 2 + (h & 1) as i32 && p[0] <= o[0] + 2 + ((h >> 1) & 1) as i32;
        let door_z = p[2] >= o[2] - 2 + ((h >> 2) & 1) as i32 && p[2] <= o[2] + 2 + ((h >> 3) & 1) as i32;
        let roof = p[1] > o[1] + self.shell_y - (3 + ((h >> 4) & 1) as i32);
        !((!door_x && !door_z && p[1] > o[1]) || roof)
    }

    fn fence_state(&self, p: [i32; 3], fences: &HashSet<[i32; 3]>) -> BlockState {
        let mut bits = 0usize;
        for (i, d) in [0usize, 1, 2, 3].iter().enumerate() {
            if fences.contains(&step(p, *d, 1)) {
                bits |= 1 << i;
            }
        }
        self.states.fences[bits]
    }
}

/// `generateSkeleton`: a spine of bone five or seven long along north, east or south, ribs on
/// every other one, one or two high, closed over.
fn skeleton(things: &mut Vec<Thing>, at: [i32; 3], r: &mut Roll, origin: [i32; 3], hollow2: f64) {
    let dir = r.int(3) as usize;
    let along = if HORIZONTALS[dir][0] != 0 { 0u8 } else { 2 };
    let across = if along == 0 { 2u8 } else { 0 };
    let max_rib = r.int(2);
    let length = 5 + r.int(2) * 2;
    let within = |p: [i32; 3]| d2(p, origin) as f64 <= hollow2.max(0.0) * 1.0;
    for spine in 0..length {
        let seg = step(at, dir, spine);
        if within(seg) {
            things.push(Thing::Bone(seg, along));
        }
        if spine % 2 != 0 {
            let right = step(seg, counter(dir), 1);
            let left = step(seg, clockwise(dir), 1);
            for rib in [right, left] {
                if within(rib) {
                    things.push(Thing::Bone(rib, across));
                }
            }
            for h in 1..max_rib + 2 {
                let r_up = step([right[0], right[1] + h, right[2]], counter(dir), 1);
                let l_up = step([left[0], left[1] + h, left[2]], clockwise(dir), 1);
                for p in [r_up, l_up] {
                    if within(p) {
                        things.push(Thing::Bone(p, 1));
                    }
                }
            }
            for rib in [right, left] {
                let top = [rib[0], rib[1] + max_rib + 2, rib[2]];
                if within(top) {
                    things.push(Thing::Bone(top, across));
                }
            }
        }
    }
}

/// `generateSheepPen`: a square of oak fence five to seven a side, with two to four sheep (one
/// in four yellow) along its inside.
fn pen(things: &mut Vec<Thing>, at: [i32; 3], r: &mut Roll, origin: [i32; 3], hollow2: f64) {
    let width = 5 + r.int(3);
    let mut sheep = 2 + r.int(3);
    let mut dir = 0usize;
    let mut end = at;
    let mut posts = HashSet::new();
    for _ in 0..4 {
        for side in 0..width {
            let p = step(end, dir, side);
            if d2(p, origin) as f64 <= hollow2 {
                posts.insert(p);
                things.push(Thing::Fence(p));
                let inside = step(p, clockwise(dir), 1);
                if sheep > 0 && !posts.contains(&inside) {
                    things.push(Thing::Sheep(inside, r.int(4) == 0));
                    sheep -= 1;
                }
            }
        }
        end = step(end, dir, width);
        dir = clockwise(dir);
    }
}

pub struct CyclopsCave {
    pub keys: Arc<Keys>,
}

impl StructureType for CyclopsCave {
    /// `WorldGenCyclopsCave.place` and `WorldUtil.canGenerate`: far from spawn, no water under
    /// the origin, and the ground under the four corners 10 blocks out no lower than three
    /// below it.
    fn find_generation_point(&self, cx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        let c = cx.chunk();
        let (ox, oz) = (c.x * 16, c.z * 16);
        if (ox as i64).pow(2) + (oz as i64).pow(2) < SPAWN_DISTANCE * SPAWN_DISTANCE {
            return None;
        }
        let y = cx.base_height(ox, oz, HeightmapType::WorldSurfaceWg);
        if cx.base_height(ox, oz, HeightmapType::OceanFloorWg) < y {
            return None;
        }
        for (dx, dz) in [(10, -10), (10, 10), (-10, 10), (-10, -10)] {
            if cx.base_height(ox + dx, oz + dz, HeightmapType::WorldSurfaceWg) < y - 2 {
                return None;
            }
        }
        let seed = cx.random().next_long() as u64;
        let states = States::resolve(&self.keys, cx.metadata()).ok()?;
        let piece = CavePiece::lay_out([ox, y, oz], seed, &mut Roll(seed), states);
        Some(FoundStructure { position: [ox, y, oz], pieces: vec![Arc::new(piece)] })
    }

    fn load_piece(&self, metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        let ints = |k: &str| match tag.get(&k.into()) {
            Some(Tag::IntArray(v)) => Ok(v.clone()),
            _ => Err(StructureError(format!("cyclops cave: missing {k}"))),
        };
        let long = |k: &str| match tag.get(&k.into()) {
            Some(Tag::Long(v)) => Ok(*v),
            _ => Err(StructureError(format!("cyclops cave: missing {k}"))),
        };
        let o = ints("origin")?;
        if o.len() != 3 {
            return Err(StructureError("cyclops cave: bad origin".into()));
        }
        let things = match tag.get(&"things".into()) {
            Some(Tag::LongArray(v)) => v.chunks_exact(6).filter_map(Thing::decode).collect(),
            _ => Vec::new(),
        };
        let float = |k: &str| match tag.get(&k.into()) {
            Some(Tag::Double(bits)) => Ok(f64::from_bits(*bits)),
            _ => Err(StructureError(format!("cyclops cave: missing {k}"))),
        };
        Ok(Arc::new(CavePiece {
            origin: [o[0], o[1], o[2]],
            seed: long("seed")? as u64,
            shell_y: ints("shell_y")?.first().copied().unwrap_or(12),
            shell2: float("shell2")?,
            hollow_y: ints("hollow_y")?.first().copied().unwrap_or(10),
            hollow2: float("hollow2")?,
            things,
            states: States::resolve(&self.keys, metadata)?,
        }))
    }
}

impl StructurePiece for CavePiece {
    fn bounding_box(&self) -> BoundingBox {
        let r = self.shell2.sqrt().ceil() as i32 + 1;
        let o = self.origin;
        BoundingBox::new([o[0] - r, o[1] - r, o[2] - r], [o[0] + r, o[1] + r, o[2] + r])
    }

    fn post_process(&self, cx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let chunk = cx.chunk_box();
        let bb = self.bounding_box();
        let (x0, x1) = (chunk.min[0].max(bb.min[0]), chunk.max[0].min(bb.max[0]));
        let (z0, z1) = (chunk.min[2].max(bb.min[2]), chunk.max[2].min(bb.max[2]));
        let o = self.origin;
        let s = &self.states;
        // `generateShell`: stone round it but in the doorways, the floor of mossy cobblestone,
        // cobblestone filling what is open under it.
        for x in x0..=x1 {
            for z in z0..=z1 {
                for y in bb.min[1]..=bb.max[1] {
                    let p = [x, y, z];
                    if d2(p, o) as f64 > self.shell2 || (y - o[1]).abs() > self.shell_y {
                        continue;
                    }
                    let Some(here) = cx.block(p) else { continue };
                    if here.block() != s.bedrock && here.block() != s.chest && !self.in_doorway(p) {
                        cx.set_block(p, s.stone);
                    }
                    if y == o[1] {
                        cx.set_block(p, s.mossy);
                    }
                    if y < o[1] && cx.block(p).is_some_and(|b| !cx.solid_render(b) && b.block() != s.bedrock) {
                        cx.set_block(p, s.cobble);
                    }
                }
            }
        }
        // The hollow.
        for x in x0..=x1 {
            for z in z0..=z1 {
                for y in o[1] + 1..=(o[1] + self.hollow_y).min(bb.max[1]) {
                    let p = [x, y, z];
                    if d2(p, o) as f64 <= self.hollow2 {
                        cx.set_block(p, s.air);
                    }
                }
            }
        }
        // What stands on the floor.
        let fences: HashSet<[i32; 3]> =
            self.things.iter().filter_map(|t| if let Thing::Fence(p) = t { Some(*p) } else { None }).collect();
        let near = |p: [i32; 3]| p[0] >= chunk.min[0] && p[0] <= chunk.max[0] && p[2] >= chunk.min[2] && p[2] <= chunk.max[2];
        for t in &self.things {
            let p = t.pos();
            if !near(p) {
                continue;
            }
            match *t {
                Thing::Bone(_, a) => {
                    cx.set_block(p, s.bones[a.min(2) as usize]);
                }
                Thing::Fence(_) => {
                    let state = self.fence_state(p, &fences);
                    cx.set_block(p, state);
                }
                Thing::Torch(_) => {
                    cx.set_block(p, s.torch);
                }
                Thing::Gold(_, l) => {
                    cx.set_block(p, s.gold[(l.clamp(1, 8) - 1) as usize]);
                }
                Thing::Chest(_, f, seed) => {
                    if cx.set_block(p, s.chests[f.min(2) as usize]) {
                        let mut nbt = Compound::new();
                        nbt.insert("id".into(), Tag::String("minecraft:chest".into()));
                        nbt.insert("LootTable".into(), Tag::String("iceandfire:chest/cyclops_cave".into()));
                        nbt.insert("LootTableSeed".into(), Tag::Long(seed));
                        cx.block_entity(p, nbt);
                    }
                }
                Thing::Sheep(_, yellow) => {
                    if cx.block(p).is_some_and(|b| cx.is_air(b)) {
                        let mut nbt = mob_at("minecraft:sheep", [p[0] as f64 + 0.5, p[1] as f64 + 0.5, p[2] as f64 + 0.5], 0.0);
                        nbt.insert("Color".into(), Tag::Byte(if yellow { 4 } else { 0 }));
                        cx.entity(nbt);
                    }
                }
            }
        }
        // The cyclops at its heart (`absMoveTo` half a block and a half up), never set up by
        // `finalizeSpawn`: its kind is the first.
        if chunk.is_inside(o) {
            let yaw = (unit(mix(self.seed ^ 0x5EED)) * 360.0) as f32;
            let mut nbt = mob_at("iceandfire:cyclops", [o[0] as f64 + 0.5, o[1] as f64 + 1.5, o[2] as f64 + 0.5], yaw);
            nbt.insert("Tags".into(), Tag::List(vec![Tag::String("iaf_variant_0".into())]));
            cx.entity(nbt);
        }
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        tag.insert("origin".into(), Tag::IntArray(self.origin.to_vec()));
        tag.insert("seed".into(), Tag::Long(self.seed as i64));
        tag.insert("shell_y".into(), Tag::IntArray(vec![self.shell_y]));
        tag.insert("shell2".into(), Tag::Double(self.shell2.to_bits()));
        tag.insert("hollow_y".into(), Tag::IntArray(vec![self.hollow_y]));
        tag.insert("hollow2".into(), Tag::Double(self.hollow2.to_bits()));
        tag.insert("things".into(), Tag::LongArray(self.things.iter().flat_map(|t| t.encode()).collect()));
    }
}

/// A mob's NBT at `pos`, turned to `yaw`, kept for good.
fn mob_at(id: &str, pos: [f64; 3], yaw: f32) -> Compound {
    let mut nbt = Compound::new();
    nbt.insert("id".into(), Tag::String(id.into()));
    nbt.insert("Pos".into(), Tag::List(pos.iter().map(|v| Tag::Double(v.to_bits())).collect()));
    nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(yaw.to_bits()), Tag::Float(0f32.to_bits())]));
    nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
    nbt
}

// ---- wandering cyclopes -----------------------------------------------------------------------

/// `Sheep.getRandomSheepColor`: white 81.836 %, black, gray and light gray 5 % each, brown 3 %,
/// pink 0.164 % (dye ids).
fn sheep_color(roll: f64) -> i8 {
    let r = roll * 100.0;
    if r < 5.0 {
        15
    } else if r < 10.0 {
        7
    } else if r < 15.0 {
        8
    } else if r < 18.0 {
        12
    } else if r < 18.164 {
        6
    } else {
        0
    }
}

#[derive(Debug)]
struct WanderingPiece {
    at: [i32; 3],
    seed: u64,
}

pub struct WanderingCyclops;

impl StructureType for WanderingCyclops {
    /// `SpawnWanderingCyclops.place`: far from spawn, at the surface eight blocks into the chunk.
    fn find_generation_point(&self, cx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        let c = cx.chunk();
        let (x, z) = (c.x * 16 + 8, c.z * 16 + 8);
        if (x as i64).pow(2) + (z as i64).pow(2) < SPAWN_DISTANCE * SPAWN_DISTANCE {
            return None;
        }
        let y = cx.base_height(x, z, HeightmapType::WorldSurfaceWg);
        let seed = cx.random().next_long() as u64;
        Some(FoundStructure { position: [x, y, z], pieces: vec![Arc::new(WanderingPiece { at: [x, y, z], seed })] })
    }

    fn load_piece(&self, _metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        let at = match tag.get(&"at".into()) {
            Some(Tag::IntArray(v)) if v.len() == 3 => [v[0], v[1], v[2]],
            _ => return Err(StructureError("wandering cyclops: missing at".into())),
        };
        let seed = match tag.get(&"seed".into()) {
            Some(Tag::Long(v)) => *v as u64,
            _ => 0,
        };
        Ok(Arc::new(WanderingPiece { at, seed }))
    }
}

impl StructurePiece for WanderingPiece {
    fn bounding_box(&self) -> BoundingBox {
        let a = self.at;
        BoundingBox::new([a[0] - 1, a[1], a[2] - 1], [a[0] + 1, a[1] + 2, a[2] + 1])
    }

    /// A cyclops a block above the ground, and three to five sheep of the usual colours.
    fn post_process(&self, cx: &mut dyn PieceContext) -> Result<(), StructureError> {
        if !cx.chunk_box().is_inside(self.at) {
            return Ok(());
        }
        let a = self.at;
        let pos = [a[0] as f64 + 0.5, a[1] as f64 + 1.0, a[2] as f64 + 0.5];
        cx.entity(mob_at("iceandfire:cyclops", pos, (unit(mix(self.seed)) * 360.0) as f32));
        let mut r = Roll(self.seed ^ COLOR);
        for _ in 0..3 + r.int(3) {
            let mut nbt = mob_at("minecraft:sheep", pos, 0.0);
            nbt.insert("Color".into(), Tag::Byte(sheep_color(unit(r.next()))));
            cx.entity(nbt);
        }
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        tag.insert("at".into(), Tag::IntArray(self.at.to_vec()));
        tag.insert("seed".into(), Tag::Long(self.seed as i64));
    }
}
