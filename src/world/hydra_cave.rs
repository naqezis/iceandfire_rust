//! Hydra caves (`WorldGenHydraCave`): in the swamps a mound of grass with four ways in, swamp oaks
//! and grass on top, a hollow inside with chests, skulls, bushes, tall grass and mushrooms on its
//! floor, and a hydra at its heart, kept within 15 blocks of it.
//!
//! As the cyclops cave ([`super::cyclops_cave`]), each is a structure of the mod's own type, laid
//! out when its start is found and drawn a chunk at a time. What Ice and Fire rolls per block of
//! the mound (the doorway's ragged edge, dirt or grass) is a hash of the cave's seed and the
//! position; what it rolls on the floor and the mound's top, and the trees, are rolled once, in a
//! fixed order (Ice and Fire's goes through a hash set's order), so a load lays them out again
//! from the seed. The swamp oaks are vanilla's `swamp_oak` built here: Ice and Fire places one on
//! one block in nine of the mound, through blocks it lays later; here they stand on its top.
use super::util::{hash, mix, Rng, HORIZONTALS};
use mod_api::{
    BlockKey, BlockMetadata, BlockState, BoundingBox, Compound, FoundStructure, GenerationContext, HeightmapType,
    PieceContext, Registrar, StateConstraint, StructureError, StructurePiece, StructureType, Tag,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// `dangerousWorldGenDistanceLimit`.
const SPAWN_DISTANCE: i64 = 800;
/// `generateHydraChance`.
const CHANCE: i32 = 60;
const DOORWAY: u64 = 51;
const DIRT: u64 = 52;

/// The blocks, resolved when the mod registers.
pub struct Keys {
    grass_block: BlockKey,
    dirt: BlockKey,
    stone: BlockKey,
    air: BlockKey,
    short_grass: BlockKey,
    tall_grass: BlockKey,
    log: BlockKey,
    leaves: BlockKey,
    vine: BlockKey,
    chest: BlockKey,
    skull: BlockKey,
    brown: BlockKey,
    red: BlockKey,
}

impl Keys {
    pub fn resolve(r: &mut dyn Registrar) -> Keys {
        Keys {
            grass_block: r.block_key("minecraft:grass_block"),
            dirt: r.block_key("minecraft:dirt"),
            stone: r.block_key("minecraft:stone"),
            air: r.block_key("minecraft:air"),
            short_grass: r.block_key("minecraft:short_grass"),
            tall_grass: r.block_key("minecraft:tall_grass"),
            log: r.block_key("minecraft:oak_log"),
            leaves: r.block_key("minecraft:oak_leaves"),
            vine: r.block_key("minecraft:vine"),
            chest: r.block_key("minecraft:chest"),
            skull: r.block_key("minecraft:skeleton_skull"),
            brown: r.block_key("minecraft:brown_mushroom"),
            red: r.block_key("minecraft:red_mushroom"),
        }
    }
}

#[derive(Debug)]
struct States {
    grass_block: BlockState,
    dirt: BlockState,
    stone: BlockState,
    air: BlockState,
    short_grass: BlockState,
    tall_grass: BlockState,
    log: BlockState,
    /// Leaves by their distance to a log, 1 to 7; [0] the persistent kind.
    leaves: [BlockState; 8],
    /// Vines hanging from their north, east, south or west side.
    vines: [BlockState; 4],
    /// Chests facing north, east, south.
    chests: [BlockState; 3],
    skulls: Vec<BlockState>,
    brown: BlockState,
    red: BlockState,
}

impl States {
    fn resolve(k: &Keys, metadata: &dyn BlockMetadata) -> Result<States, StructureError> {
        let of = |key: BlockKey, c: &[StateConstraint]| {
            BlockState::of(metadata, key, c).map_err(|e| StructureError(format!("hydra cave block: {e:?}")))
        };
        let leaf = |distance: u8, persistent: bool| {
            of(
                k.leaves,
                &[
                    StateConstraint::new("distance", distance.to_string()),
                    StateConstraint::new("persistent", if persistent { "true" } else { "false" }),
                    StateConstraint::new("waterlogged", "false"),
                ],
            )
        };
        let mut leaves = Vec::with_capacity(8);
        leaves.push(leaf(7, true)?);
        for d in 1..=7 {
            leaves.push(leaf(d, false)?);
        }
        let vine = |side: &str| {
            let b = |s: &str| if s == side { "true" } else { "false" };
            of(
                k.vine,
                &[
                    StateConstraint::new("north", b("north")),
                    StateConstraint::new("east", b("east")),
                    StateConstraint::new("south", b("south")),
                    StateConstraint::new("west", b("west")),
                    StateConstraint::new("up", "false"),
                ],
            )
        };
        let facing = |f: &str| of(k.chest, &[StateConstraint::new("facing", f)]);
        let mut skulls = Vec::with_capacity(16);
        for r in 0..16 {
            skulls.push(of(k.skull, &[StateConstraint::new("rotation", r.to_string())])?);
        }
        Ok(States {
            grass_block: of(k.grass_block, &[StateConstraint::new("snowy", "false")])?,
            dirt: of(k.dirt, &[])?,
            stone: of(k.stone, &[])?,
            air: of(k.air, &[])?,
            short_grass: of(k.short_grass, &[])?,
            tall_grass: of(k.tall_grass, &[StateConstraint::new("half", "lower")])?,
            log: of(k.log, &[StateConstraint::new("axis", "y")])?,
            leaves: leaves.try_into().map_err(|_| StructureError("hydra cave: leaves".into()))?,
            vines: [vine("north")?, vine("east")?, vine("south")?, vine("west")?],
            chests: [facing("north")?, facing("east")?, facing("south")?],
            skulls,
            brown: of(k.brown, &[])?,
            red: of(k.red, &[])?,
        })
    }
}

/// What the cave sets on its mound and floor, rolled once.
#[derive(Clone, Copy, Debug)]
enum Place {
    ShortGrass,
    Log,
    /// Leaves at this distance from a log (1 to 7); 0 for the persistent kind.
    Leaves(u8),
    /// A vine hanging from its north, east, south or west side.
    Vine(u8),
    /// Dirt under a tree.
    Dirt,
    /// A chest facing north, east or south, with its loot's seed.
    Chest(u8, i64),
    Skull(u8),
    TallGrass,
    Mushroom(bool),
}

fn d2(a: [i32; 3], b: [i32; 3]) -> i64 {
    let d = [(a[0] - b[0]) as i64, (a[1] - b[1]) as i64, (a[2] - b[2]) as i64];
    d[0] * d[0] + d[1] * d[1] + d[2] * d[2]
}

fn add(p: [i32; 3], d: [i32; 3]) -> [i32; 3] {
    [p[0] + d[0], p[1] + d[1], p[2] + d[2]]
}

#[derive(Debug)]
struct CavePiece {
    origin: [i32; 3],
    seed: u64,
    /// The mound's half sizes and squared radius, and the hollow's.
    size: [i32; 3],
    outer2: f64,
    hollow: [i32; 3],
    inner2: f64,
    things: Vec<([i32; 3], Place)>,
    variant: u8,
    yaw: f32,
    states: States,
}

impl CavePiece {
    /// The cave from its origin (the chunk's corner at the surface) and seed: the mound's and
    /// hollow's sizes, the floor's things, and the grass and trees on the mound's top.
    fn lay_out(origin: [i32; 3], seed: u64, states: States) -> CavePiece {
        let mut r = Rng(seed);
        let ys = r.int(2);
        let size = [8 + r.int(2), 5 + ys, 8 + r.int(2)];
        let f = (size[0] + size[1] + size[2]) as f32 * 0.333 + 0.5;
        let ys2 = r.int(2);
        let hollow = [6 + r.int(2), 4 + ys2, 6 + r.int(2)];
        let f2 = (hollow[0] + hollow[1] + hollow[2]) as f32 * 0.333 + 0.5;
        let mut piece = CavePiece {
            origin,
            seed,
            size,
            outer2: (f * f) as f64,
            hollow,
            inner2: (f2 * f2) as f64,
            things: Vec::new(),
            variant: 0,
            yaw: 0.0,
            states,
        };
        let mut placed: HashMap<[i32; 3], Place> = HashMap::new();
        let mut order: Vec<[i32; 3]> = Vec::new();
        let put = |placed: &mut HashMap<[i32; 3], Place>, order: &mut Vec<[i32; 3]>, p: [i32; 3], what: Place| {
            if placed.insert(p, what).is_none() {
                order.push(p);
            }
        };
        // The floor (`y == position.y` within the hollow), in a fixed order: where the four sides
        // over a block are air, a chest (1 in 30), a skull (1 in 45), a bush (1 in 35), tall grass
        // (1 in 15) or a mushroom (1 in 15).
        let o = origin;
        let air = |p: [i32; 3], placed: &HashMap<[i32; 3], Place>| piece.in_hollow(p) && !placed.contains_key(&p);
        for dz in -hollow[2]..=hollow[2] {
            for dx in -hollow[0]..=hollow[0] {
                let p = [o[0] + dx, o[1], o[2] + dz];
                if d2(p, o) as f64 > piece.inner2 {
                    continue;
                }
                let up = [p[0], p[1] + 1, p[2]];
                let touching = |placed: &HashMap<[i32; 3], Place>| HORIZONTALS.iter().all(|v| air(add(up, *v), placed));
                if r.int(30) == 0 && touching(&placed) {
                    let facing = r.int(3) as u8;
                    put(&mut placed, &mut order, up, Place::Chest(facing, r.next() as i64));
                    continue;
                }
                if r.int(45) == 0 && touching(&placed) {
                    put(&mut placed, &mut order, up, Place::Skull(r.int(15) as u8));
                    continue;
                }
                if r.int(35) == 0 && touching(&placed) {
                    put(&mut placed, &mut order, up, Place::Leaves(0));
                    for d in [[0, 1, 0], [0, 0, -1], [0, 0, 1], [-1, 0, 0], [1, 0, 0]] {
                        if r.float() < 0.3 {
                            put(&mut placed, &mut order, add(up, d), Place::Leaves(7));
                        }
                    }
                    continue;
                }
                if r.int(15) == 0 && touching(&placed) {
                    put(&mut placed, &mut order, up, Place::TallGrass);
                    continue;
                }
                if r.int(15) == 0 && touching(&placed) {
                    put(&mut placed, &mut order, up, Place::Mushroom(r.int(2) == 1));
                    continue;
                }
            }
        }
        // The mound's top: on each block of it with air over it, grass one time in four and a
        // swamp oak one time in nine.
        let reach = piece.reach();
        for dz in -reach..=reach {
            for dx in -reach..=reach {
                let Some(top) = piece.top(o[0] + dx, o[2] + dz) else { continue };
                let up = [top[0], top[1] + 1, top[2]];
                let h = hash(seed, top, 53);
                if h % 4 == 0 && !placed.contains_key(&up) {
                    put(&mut placed, &mut order, up, Place::ShortGrass);
                }
                if (h >> 8) % 9 == 0 {
                    let mut tr = Rng(mix(seed ^ h));
                    swamp_oak(&piece, &mut placed, &mut order, up, &mut tr);
                }
            }
        }
        piece.variant = r.int(3) as u8;
        piece.yaw = r.float() * 360.0;
        piece.things = order.into_iter().map(|p| (p, placed[&p])).collect();
        piece
    }

    /// How far out the mound reaches.
    fn reach(&self) -> i32 {
        self.size[0].max(self.size[2])
    }

    fn in_outer(&self, p: [i32; 3]) -> bool {
        let o = self.origin;
        (p[0] - o[0]).abs() <= self.size[0]
            && (p[1] - o[1]).abs() <= self.size[1]
            && (p[2] - o[2]).abs() <= self.size[2]
            && d2(p, o) as f64 <= self.outer2
    }

    /// `isNotInDoorway`: above the floor and outside the cross of ways in (two either side of the
    /// middle, ragged by a block), or in its top one or two layers.
    fn walled(&self, p: [i32; 3]) -> bool {
        let h = hash(self.seed, p, DOORWAY);
        let o = self.origin;
        let door_x = p[0] >= o[0] - 2 + (h & 1) as i32 && p[0] <= o[0] + 2 + ((h >> 1) & 1) as i32;
        let door_z = p[2] >= o[2] - 2 + ((h >> 2) & 1) as i32 && p[2] <= o[2] + 2 + ((h >> 3) & 1) as i32;
        (!door_x && !door_z && p[1] > o[1]) || p[1] > o[1] + self.size[1] - (1 + ((h >> 4) & 1) as i32)
    }

    fn in_hollow(&self, p: [i32; 3]) -> bool {
        let o = self.origin;
        p[1] > o[1]
            && (p[0] - o[0]).abs() <= self.hollow[0]
            && (p[1] - o[1]).abs() <= self.hollow[1]
            && (p[2] - o[2]).abs() <= self.hollow[2]
            && d2(p, o) as f64 <= self.inner2
    }

    /// A block of the mound that stays (the hollow takes those inside it).
    fn mound(&self, p: [i32; 3]) -> bool {
        self.in_outer(p) && self.walled(p) && !self.in_hollow(p)
    }

    /// The top block of the mound in a column, if it has one.
    fn top(&self, x: i32, z: i32) -> Option<[i32; 3]> {
        let o = self.origin;
        (o[1] + 1..=o[1] + self.size[1]).rev().map(|y| [x, y, z]).find(|p| self.mound(*p))
    }

    /// What the mound puts at `p`, before the hollow and the things: grass (dirt one time in two
    /// under another block of it, as Ice and Fire's turns the block under each it lays to dirt),
    /// grass on the floor, stone in what is open under the floor; None to leave it.
    fn mound_block(&self, p: [i32; 3]) -> Option<BlockState> {
        if !self.in_outer(p) {
            return None;
        }
        let o = self.origin;
        let above = [p[0], p[1] + 1, p[2]];
        let under_mound = self.in_outer(above) && self.walled(above) && hash(self.seed, p, DIRT) & 1 == 0;
        if self.walled(p) || p[1] == o[1] {
            return Some(if under_mound { self.states.dirt } else { self.states.grass_block });
        }
        None
    }
}

/// Vanilla's `swamp_oak` (`TreeFeatures.SWAMP_OAK`): an oak trunk 5 to 8 high on dirt, a blob of
/// leaves round its top (radius 2, 2, 3, 3 from the top down, corners left out one time in two and
/// always on top), vines hanging from one leaf side in four, down to five long.
fn swamp_oak(piece: &CavePiece, placed: &mut HashMap<[i32; 3], Place>, order: &mut Vec<[i32; 3]>, base: [i32; 3], r: &mut Rng) {
    let height = 5 + r.int(4);
    let free = |p: [i32; 3], placed: &HashMap<[i32; 3], Place>| {
        !piece.mound(p) && !matches!(placed.get(&p), Some(Place::Log | Place::Chest(..) | Place::Skull(_) | Place::Dirt))
    };
    for y in 0..height {
        if !free([base[0], base[1] + y, base[2]], placed) {
            return;
        }
    }
    let set = |placed: &mut HashMap<[i32; 3], Place>, order: &mut Vec<[i32; 3]>, p: [i32; 3], what: Place| {
        if placed.insert(p, what).is_none() {
            order.push(p);
        }
    };
    set(placed, order, [base[0], base[1] - 1, base[2]], Place::Dirt);
    let mut logs = Vec::new();
    for y in 0..height {
        let p = [base[0], base[1] + y, base[2]];
        set(placed, order, p, Place::Log);
        logs.push(p);
    }
    let top = [base[0], base[1] + height, base[2]];
    let mut leaves = Vec::new();
    for (i, radius) in [(0i32, 2i32), (-1, 2), (-2, 3), (-3, 3)] {
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let corner = dx.abs() == radius && dz.abs() == radius;
                if corner && (r.int(2) == 0 || i == 0) {
                    continue;
                }
                let p = [top[0] + dx, top[1] + i, top[2] + dz];
                if free(p, placed) && !matches!(placed.get(&p), Some(Place::Leaves(_))) {
                    leaves.push(p);
                }
            }
        }
    }
    // The leaves' distance to a log, through leaves.
    let mut dist: HashMap<[i32; 3], u8> = HashMap::new();
    let leaf_set: HashSet<[i32; 3]> = leaves.iter().copied().collect();
    let mut queue: std::collections::VecDeque<([i32; 3], u8)> = logs.iter().map(|p| (*p, 0u8)).collect();
    let steps = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
    while let Some((p, d)) = queue.pop_front() {
        if d >= 7 {
            continue;
        }
        for s in steps {
            let n = add(p, s);
            if leaf_set.contains(&n) && !dist.contains_key(&n) {
                dist.insert(n, d + 1);
                queue.push_back((n, d + 1));
            }
        }
    }
    for p in &leaves {
        set(placed, order, *p, Place::Leaves(dist.get(p).copied().unwrap_or(7)));
    }
    // `LeaveVineDecorator(0.25)`: west, east, north, south of each leaf.
    for p in &leaves {
        for (d, side) in [([-1, 0, 0], 1u8), ([1, 0, 0], 3u8), ([0, 0, -1], 2u8), ([0, 0, 1], 0u8)] {
            if r.float() >= 0.25 {
                continue;
            }
            let mut v = add(*p, d);
            let mut n = 5;
            while n > 0 && free(v, placed) && !placed.contains_key(&v) {
                set(placed, order, v, Place::Vine(side));
                v = [v[0], v[1] - 1, v[2]];
                n -= 1;
            }
        }
    }
}

pub struct HydraCaves {
    pub keys: Arc<Keys>,
}

impl StructureType for HydraCaves {
    /// `WorldGenHydraCave.place`: one chunk in 60, far from spawn, at the chunk's corner on the
    /// surface, where none of the four blocks three under its corners two out is air.
    fn find_generation_point(&self, cx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        if cx.random().next_int_bound(CHANCE) != 0 {
            return None;
        }
        let c = cx.chunk();
        let (ox, oz) = (c.x * 16, c.z * 16);
        if (ox as i64).pow(2) + (oz as i64).pow(2) < SPAWN_DISTANCE * SPAWN_DISTANCE {
            return None;
        }
        let y = cx.base_height(ox, oz, HeightmapType::WorldSurfaceWg);
        for (dx, dz) in [(2, -2), (2, 2), (-2, -2), (-2, 2)] {
            if cx.base_height(ox + dx, oz + dz, HeightmapType::WorldSurfaceWg) <= y - 3 {
                return None;
            }
        }
        let seed = cx.random().next_long() as u64;
        let states = States::resolve(&self.keys, cx.metadata()).ok()?;
        let piece = CavePiece::lay_out([ox, y, oz], seed, states);
        Some(FoundStructure { position: [ox, y, oz], pieces: vec![Arc::new(piece)] })
    }

    fn load_piece(&self, metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        let origin = match tag.get(&"origin".into()) {
            Some(Tag::IntArray(v)) if v.len() == 3 => [v[0], v[1], v[2]],
            _ => return Err(StructureError("hydra cave: missing origin".into())),
        };
        let seed = match tag.get(&"seed".into()) {
            Some(Tag::Long(v)) => *v as u64,
            _ => return Err(StructureError("hydra cave: missing seed".into())),
        };
        Ok(Arc::new(CavePiece::lay_out(origin, seed, States::resolve(&self.keys, metadata)?)))
    }
}

impl StructurePiece for CavePiece {
    fn bounding_box(&self) -> BoundingBox {
        let r = self.reach() + 4;
        let o = self.origin;
        BoundingBox::new([o[0] - r, o[1] - self.size[1] - 1, o[2] - r], [o[0] + r, o[1] + self.size[1] + 12, o[2] + r])
    }

    fn post_process(&self, cx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let chunk = cx.chunk_box();
        let bb = self.bounding_box();
        let (x0, x1) = (chunk.min[0].max(bb.min[0]), chunk.max[0].min(bb.max[0]));
        let (z0, z1) = (chunk.min[2].max(bb.min[2]), chunk.max[2].min(bb.max[2]));
        let o = self.origin;
        let s = &self.states;
        // The mound, the floor and stone under it.
        for x in x0..=x1 {
            for z in z0..=z1 {
                for y in o[1] - self.size[1]..=o[1] + self.size[1] {
                    let p = [x, y, z];
                    if !self.in_outer(p) {
                        continue;
                    }
                    if let Some(state) = self.mound_block(p) {
                        cx.set_block(p, state);
                    } else if y < o[1] && cx.block(p).is_some_and(|b| !cx.solid_render(b)) {
                        cx.set_block(p, s.stone);
                    }
                }
            }
        }
        // The hollow.
        for x in x0..=x1 {
            for z in z0..=z1 {
                for y in o[1] + 1..=o[1] + self.hollow[1] {
                    let p = [x, y, z];
                    if self.in_hollow(p) {
                        cx.set_block(p, s.air);
                    }
                }
            }
        }
        // The things, where the world leaves room: what grows needs air (a log may take grass or
        // leaves), dirt goes under a trunk.
        let inside = |p: [i32; 3]| chunk.is_inside(p);
        for (p, what) in &self.things {
            if !inside(*p) {
                continue;
            }
            let here = cx.block(*p);
            let open = here.is_some_and(|b| cx.is_air(b));
            let soft = here.is_some_and(|b| cx.is_air(b) || b.block() == s.short_grass.block() || b.block() == s.leaves[1].block());
            match *what {
                Place::ShortGrass if open => {
                    cx.set_block(*p, s.short_grass);
                }
                Place::Log if soft => {
                    cx.set_block(*p, s.log);
                }
                Place::Leaves(d) if open => {
                    cx.set_block(*p, s.leaves[(d as usize).min(7)]);
                }
                Place::Vine(side) if open => {
                    cx.set_block(*p, s.vines[(side as usize).min(3)]);
                }
                Place::Dirt => {
                    cx.set_block(*p, s.dirt);
                }
                Place::Chest(f, seed) if open => {
                    if cx.set_block(*p, s.chests[(f as usize).min(2)]) {
                        let mut nbt = Compound::new();
                        nbt.insert("id".into(), Tag::String("minecraft:chest".into()));
                        nbt.insert("LootTable".into(), Tag::String("iceandfire:chest/hydra_cave".into()));
                        nbt.insert("LootTableSeed".into(), Tag::Long(seed));
                        cx.block_entity(*p, nbt);
                    }
                }
                Place::Skull(rot) if open => {
                    if cx.set_block(*p, s.skulls[(rot as usize).min(15)]) {
                        let mut nbt = Compound::new();
                        nbt.insert("id".into(), Tag::String("minecraft:skull".into()));
                        cx.block_entity(*p, nbt);
                    }
                }
                Place::TallGrass if open => {
                    cx.set_block(*p, s.tall_grass);
                }
                Place::Mushroom(red) if open => {
                    cx.set_block(*p, if red { s.red } else { s.brown });
                }
                _ => {}
            }
        }
        // The hydra at its heart, half a block and a block over the floor.
        if chunk.is_inside(o) {
            let mut nbt = Compound::new();
            nbt.insert("id".into(), Tag::String(crate::creature::hydra::TYPE.into()));
            let pos = [o[0] as f64 + 0.5, o[1] as f64 + 1.5, o[2] as f64 + 0.5];
            nbt.insert("Pos".into(), Tag::List(pos.iter().map(|v| Tag::Double(v.to_bits())).collect()));
            nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(self.yaw.to_bits()), Tag::Float(0f32.to_bits())]));
            nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
            nbt.insert(
                "Tags".into(),
                Tag::List(vec![Tag::String(format!("iaf_variant_{}", self.variant).as_str().into()), Tag::String("iaf_hydra_home".into())]),
            );
            cx.entity(nbt);
        }
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        tag.insert("origin".into(), Tag::IntArray(self.origin.to_vec()));
        tag.insert("seed".into(), Tag::Long(self.seed as i64));
    }
}
