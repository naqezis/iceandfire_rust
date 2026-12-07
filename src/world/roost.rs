//! Dragon roosts (`WorldGenDragonRoosts` with `WorldGenFireDragonRoosts`,
//! `WorldGenIceDragonRoosts` and `WorldGenLightningDragonRoosts`, and their decorations
//! `WorldGenRoostBoulder`, `WorldGenRoostArch`, `WorldGenRoostSpire`, `WorldGenRoostSpike`,
//! `generateRoostPile` and `generateTreasurePile`): a scorched, frozen or cracked bowl in the
//! land, an adult dragon at home in it and its hoard in heaps and chests around it.
//!
//! Ice and Fire places a roost as one feature, in one pass over its area with one random. Here
//! it is a structure of the mod's own type, whose piece the game places a chunk at a time on
//! its world generation workers: so its layout is drawn when the start is found (its size, its
//! dragon, and where each boulder, spire, spike, heap and chest stands, at the height the ground
//! will have there), saved with the piece, and each chunk draws its own part of it. What Ice and
//! Fire rolls per block (gravel or dirt, whether a block of the land around scorches) is a hash of
//! the roost's seed and the position, so every chunk agrees.
use super::block_lists;
use super::util::{add, area, d2, hash, unit, Rng, HORIZONTALS};
use mod_api::{
    BlockKey, BlockMetadata, BlockState, BoundingBox, Compound, FoundStructure, GenerationContext,
    HeightmapType, NoiseBlock, PieceContext, Registrar, StateConstraint, StructureError,
    StructurePiece, StructureType, Tag,
};
use std::collections::HashMap;
use std::sync::Arc;

/// Fire, ice and lightning, in `DragonKind` order.
const KINDS: [&str; 3] = ["fire", "ice", "lightning"];
/// `dangerousWorldGenDistanceLimit`: no roost this close to the middle of the world.
const SPAWN_DISTANCE: i64 = 800;

/// 1.20.1's `Tags.Blocks.STONE`, `COBBLESTONE` and `GRAVEL`, which 26.3 has no tags for.
const STONE: &[&str] = &[
    "minecraft:stone", "minecraft:granite", "minecraft:diorite", "minecraft:andesite", "minecraft:polished_granite",
    "minecraft:polished_diorite", "minecraft:polished_andesite", "minecraft:deepslate", "minecraft:polished_deepslate",
    "minecraft:tuff", "minecraft:infested_stone", "minecraft:infested_deepslate",
];
const COBBLESTONE: &[&str] = &[
    "minecraft:cobblestone", "minecraft:mossy_cobblestone", "minecraft:cobbled_deepslate", "minecraft:infested_cobblestone",
];

/// The blocks a roost is made of and changes, resolved when the mod registers.
pub struct Keys {
    /// `transform`: what each kind turns a block of the land into.
    transform: [HashMap<BlockKey, BlockKey>; 3],
    gravel: BlockKey,
    dirt: BlockKey,
    cobblestone: BlockKey,
    short_grass: BlockKey,
    /// The hoard: gold, silver and copper heaps.
    treasure: [BlockKey; 3],
    /// What `handleCustomGeneration` heaps up: ash, dragon ice; the lightning roost has spires.
    roost_pile: [Option<BlockKey>; 3],
    crackled_stone: BlockKey,
    crackled_gravel: BlockKey,
    crackled_cobblestone: BlockKey,
    chest: BlockKey,
    air: BlockKey,
}

impl Keys {
    pub fn resolve(r: &mut dyn Registrar) -> Keys {
        let mut key = |id: &str| r.block_key(id);
        let names = [
            ("chared", "ash"),
            ("frozen", "frozen_splinters"),
            ("crackled", "ash"),
        ];
        let mut transform: [HashMap<BlockKey, BlockKey>; 3] = Default::default();
        for (i, (prefix, wood)) in names.iter().enumerate() {
            let to = |s: &str| format!("iceandfire:{prefix}_{s}");
            let map = &mut transform[i];
            // Later entries win: Ice and Fire's checks in their order, grass block first.
            let air = key("minecraft:air");
            for id in block_lists::CLEARED {
                map.insert(key(id), air);
            }
            let wood = key(&format!("iceandfire:{wood}"));
            for id in block_lists::WOOD {
                map.insert(key(id), wood);
            }
            let cobble = key(&to("cobblestone"));
            for id in COBBLESTONE {
                map.insert(key(id), cobble);
            }
            let stone = key(&to("stone"));
            for id in STONE {
                map.insert(key(id), stone);
            }
            let dirt = key(&to("dirt"));
            for id in block_lists::DIRT {
                map.insert(key(id), dirt);
            }
            map.insert(key("minecraft:gravel"), key(&to("gravel")));
            map.insert(key("minecraft:dirt_path"), key(&to("dirt_path")));
            map.insert(key("minecraft:grass_block"), key(&to("grass")));
        }
        Keys {
            transform,
            gravel: key("minecraft:gravel"),
            dirt: key("minecraft:dirt"),
            cobblestone: key("minecraft:cobblestone"),
            short_grass: key("minecraft:short_grass"),
            treasure: [key("iceandfire:gold_pile"), key("iceandfire:silver_pile"), key("iceandfire:copper_pile")],
            roost_pile: [Some(key("iceandfire:ash")), Some(key("iceandfire:dragon_ice")), None],
            crackled_stone: key("iceandfire:crackled_stone"),
            crackled_gravel: key("iceandfire:crackled_gravel"),
            crackled_cobblestone: key("iceandfire:crackled_cobblestone"),
            chest: key("minecraft:chest"),
            air: key("minecraft:air"),
        }
    }
}

/// The states one roost places, resolved once for its piece.
#[derive(Debug)]
struct States {
    transform: HashMap<BlockKey, BlockState>,
    air: BlockState,
    /// The shell's fill and rim, and the surface's (`transform` of gravel, dirt, cobblestone and
    /// 1.20.1's `Blocks.GRASS`, the plant, which every kind turns to air).
    gravel: BlockState,
    dirt: BlockState,
    cobble: BlockState,
    grass: BlockState,
    pile: Option<BlockState>,
    /// The hoard's heap at 1 to 8 layers.
    treasure: Vec<BlockState>,
    treasure_key: BlockKey,
    crackled_stone: BlockState,
    crackled_gravel: BlockState,
    crackled_cobblestone: BlockState,
    /// A chest facing north, east and south (`HORIZONTALS[nextInt(3)]`).
    chest: [BlockState; 3],
}

impl States {
    fn resolve(keys: &Keys, kind: usize, metadata: &dyn BlockMetadata) -> Result<States, StructureError> {
        let of = |key: BlockKey, constraints: &[StateConstraint]| {
            BlockState::of(metadata, key, constraints).map_err(|e| StructureError(format!("roost block: {e:?}")))
        };
        let plain = |key: BlockKey| of(key, &[]);
        let mut transform = HashMap::new();
        for (from, to) in &keys.transform[kind] {
            transform.insert(*from, plain(*to)?);
        }
        let turned = |key: BlockKey| -> Result<BlockState, StructureError> {
            plain(keys.transform[kind].get(&key).copied().unwrap_or(key))
        };
        let mut treasure = Vec::new();
        for layers in 1..=8 {
            treasure.push(of(keys.treasure[kind], &[StateConstraint::new("layers", layers.to_string())])?);
        }
        let facing = |f: &str| of(keys.chest, &[StateConstraint::new("facing", f)]);
        Ok(States {
            transform,
            air: plain(keys.air)?,
            gravel: turned(keys.gravel)?,
            dirt: turned(keys.dirt)?,
            cobble: turned(keys.cobblestone)?,
            grass: turned(keys.short_grass)?,
            pile: keys.roost_pile[kind].map(|k| plain(k)).transpose()?,
            treasure,
            treasure_key: keys.treasure[kind],
            crackled_stone: plain(keys.crackled_stone)?,
            crackled_gravel: plain(keys.crackled_gravel)?,
            crackled_cobblestone: plain(keys.crackled_cobblestone)?,
            chest: [facing("north")?, facing("east")?, facing("south")?],
        })
    }
}

// ---- rolls -------------------------------------------------------------------------------------

const SHELL: u64 = 1;
const SURFACE: u64 = 2;
const SCORCH: u64 = 3;
const CUSTOM: u64 = 4;
const SPIKE: u64 = 5;
const BOULDER: u64 = 6;
const TREASURE: u64 = 7;
const CHEST: u64 = 8;
const ARCH: u64 = 9;
const SEED: u64 = 10;

// ---- shape --------------------------------------------------------------------------------------

/// The roost's parts, around its origin (the first free block above the land at its middle).
struct Shape {
    o: [i32; 3],
    /// `generateSurface`: 2 high.
    area_surface: i64,
    /// `generateShell`: `radius / 5` deep.
    shell_depth: i32,
    area_shell: i64,
    /// `hollowOut`: `radius - 2`, 2 high.
    area_hollow: i64,
    /// `generateDecoration`: `radius - 2 + 15`, a fifth of that high.
    reach: i32,
    decoration_height: i32,
    area_decoration: i64,
}

impl Shape {
    fn new(o: [i32; 3], radius: i32) -> Shape {
        let shell_depth = radius / 5;
        let reach = radius - 2 + 15;
        let decoration_height = reach / 5;
        Shape {
            o,
            area_surface: area(radius, 2),
            shell_depth,
            area_shell: area(radius, shell_depth),
            area_hollow: area(radius - 2, 2),
            reach,
            decoration_height,
            area_decoration: area(reach, decoration_height),
        }
    }

    fn in_shell(&self, p: [i32; 3]) -> bool {
        p[1] >= self.o[1] - self.shell_depth && p[1] <= self.o[1] + 1 && d2(p, self.o) <= self.area_shell
    }

    fn in_hollow(&self, p: [i32; 3]) -> bool {
        p[1] >= self.o[1] + 1 && p[1] <= self.o[1] + 3 && d2(p, self.o) <= self.area_hollow
    }

    /// The first free block above the ground at (x, z) once the roost is built, from the land's
    /// own `natural` one there (the generation heightmap, as Ice and Fire's `getSurfacePosition`).
    fn surface(&self, natural: i32, x: i32, z: i32) -> i32 {
        let top = natural.max(self.o[1] + 2);
        let bottom = (self.o[1] - self.shell_depth - 1).min(natural - 1);
        for y in (bottom..top).rev() {
            let p = [x, y, z];
            if (y < natural || self.in_shell(p)) && !self.in_hollow(p) {
                return y + 1;
            }
        }
        natural
    }
}

// ---- features -----------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Boulder,
    Arch,
    Spire,
    Spike,
    Pile,
    Treasure,
    Chest,
}

const FEATURE_KINDS: [Kind; 7] = [Kind::Boulder, Kind::Arch, Kind::Spire, Kind::Spike, Kind::Pile, Kind::Treasure, Kind::Chest];

/// One of the roost's decorations: its kind, where it stands, its own random's seed, and what
/// else it needs (a boulder's radius, a spike's or a chest's direction, the ground under an
/// arch's second leg).
#[derive(Clone, Debug)]
struct Feature {
    kind: Kind,
    at: [i32; 3],
    seed: u64,
    extra: i32,
}

/// `WorldGenRoostArch`'s shape up to its second leg: the pillar's height, its top's direction,
/// width and diagonal, and where the top ends.
fn arch_top(at: [i32; 3], rng: &mut Rng) -> (i32, usize, i32, bool, [i32; 3]) {
    let height = 3 + rng.int(3);
    let width = (height - 2).min(3);
    let dir = rng.int(3) as usize;
    let diagonal = rng.boolean();
    let top = [at[0], at[1] + height, at[2]];
    let i = (width - 1).max(0);
    let mut end = add(top, HORIZONTALS[dir], i);
    if diagonal {
        end = add(end, HORIZONTALS[(dir + 1) % 4], i);
    }
    (height, dir, width, diagonal, end)
}

// ---- the structure ----------------------------------------------------------------------------

pub struct Roost {
    pub keys: Arc<Keys>,
}

/// The land's own first free height at (x, z), asked once per column.
fn natural(cx: &mut dyn GenerationContext, heights: &mut HashMap<(i32, i32), i32>, x: i32, z: i32) -> i32 {
    *heights.entry((x, z)).or_insert_with(|| cx.base_height(x, z, HeightmapType::WorldSurfaceWg))
}

fn config_kind(config: &Tag) -> Option<usize> {
    let Tag::Compound(c) = config else { return None };
    match c.get(&"dragon".into()) {
        Some(Tag::String(s)) => {
            let s = s.to_string().ok()?;
            KINDS.iter().position(|k| *k == s)
        }
        _ => None,
    }
}

impl StructureType for Roost {
    fn find_generation_point(&self, cx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        let kind = config_kind(&cx.config())?;
        let c = cx.chunk();
        let (ox, oz) = (c.x * 16 + 8, c.z * 16 + 8);
        if (ox as i64).pow(2) + (oz as i64).pow(2) < SPAWN_DISTANCE * SPAWN_DISTANCE {
            return None;
        }
        let oy = cx.base_height(ox, oz, HeightmapType::WorldSurfaceWg);
        // `checkFluid`: never on water or lava.
        if matches!(cx.noise_column(ox, oz).get(oy - 1), NoiseBlock::Water | NoiseBlock::Lava) {
            return None;
        }
        let (radius, male, variant, seed) = {
            let r = cx.random();
            (12 + r.next_int_bound(8), r.next_boolean(), r.next_int_bound(4), r.next_long() as u64)
        };
        let o = [ox, oy, oz];
        let states = States::resolve(&self.keys, kind, cx.metadata()).ok()?;
        let shape = Shape::new(o, radius);
        let mut heights: HashMap<(i32, i32), i32> = HashMap::new();
        let mut features = Vec::new();
        let (reach, h) = (shape.reach, shape.decoration_height);
        for x in ox - reach..=ox + reach {
            for z in oz - reach..=oz + reach {
                for y in oy - h..=oy + h {
                    let p = [x, y, z];
                    let d = d2(p, o);
                    if d > shape.area_decoration {
                        continue;
                    }
                    let distance = d as f64 / shape.area_decoration as f64;
                    let roll = |salt: u64, n: u64| hash(seed, p, salt) % n == 0;
                    let fseed = hash(seed, p, SEED);
                    let surface = |cx: &mut dyn GenerationContext, heights: &mut HashMap<(i32, i32), i32>| {
                        [x, shape.surface(natural(cx, heights, x, z), x, z), z]
                    };
                    // `handleCustomGeneration`
                    if kind == 2 {
                        if distance > 0.05 && roll(CUSTOM, 800) {
                            features.push(Feature { kind: Kind::Spire, at: surface(cx, &mut heights), seed: fseed, extra: 0 });
                        }
                        if distance > 0.05 && roll(SPIKE, 1000) {
                            let dir = (hash(seed, p, SPIKE + 100) % 3) as i32;
                            features.push(Feature { kind: Kind::Spike, at: surface(cx, &mut heights), seed: fseed, extra: dir });
                        }
                    } else if roll(CUSTOM, 1000) {
                        features.push(Feature { kind: Kind::Pile, at: surface(cx, &mut heights), seed: fseed, extra: 0 });
                    }
                    if distance > 0.5 && roll(BOULDER, 1000) {
                        let s = surface(cx, &mut heights);
                        let radius = (hash(seed, p, BOULDER + 100) % 3) as i32;
                        // It settles a block into the ground (`WorldGenRoostBoulder` sinks to dirt or stone).
                        features.push(Feature { kind: Kind::Boulder, at: [s[0], s[1] - 1, s[2]], seed: fseed, extra: radius });
                    }
                    if distance < 0.3 && roll(TREASURE, if male { 200 } else { 300 }) {
                        features.push(Feature { kind: Kind::Treasure, at: p, seed: fseed, extra: 0 });
                    }
                    if distance < 0.3 && roll(CHEST, if male { 500 } else { 700 }) {
                        let facing = (hash(seed, p, CHEST + 100) % 3) as i32;
                        features.push(Feature { kind: Kind::Chest, at: p, seed: fseed, extra: facing });
                    }
                    if roll(ARCH, 5000) {
                        let at = surface(cx, &mut heights);
                        let (_, _, _, _, end) = arch_top(at, &mut Rng(fseed));
                        let n = natural(cx, &mut heights, end[0], end[2]);
                        let ground = shape.surface(n, end[0], end[2]);
                        features.push(Feature { kind: Kind::Arch, at, seed: fseed, extra: ground });
                    }
                }
            }
        }
        let piece = RoostPiece { kind, origin: o, radius, male, variant, seed, features, states };
        Some(FoundStructure { position: o, pieces: vec![Arc::new(piece)] })
    }

    fn load_piece(&self, metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        let int = |k: &str| match tag.get(&k.into()) {
            Some(Tag::Int(v)) => Ok(*v),
            Some(Tag::Byte(v)) => Ok(*v as i32),
            _ => Err(StructureError(format!("roost: missing {k}"))),
        };
        let origin = match tag.get(&"origin".into()) {
            Some(Tag::IntArray(v)) if v.len() == 3 => [v[0], v[1], v[2]],
            _ => return Err(StructureError("roost: missing origin".into())),
        };
        let seed = match tag.get(&"seed".into()) {
            Some(Tag::Long(v)) => *v as u64,
            _ => return Err(StructureError("roost: missing seed".into())),
        };
        let kind = int("kind")?.clamp(0, 2) as usize;
        let mut features = Vec::new();
        if let Some(Tag::List(list)) = tag.get(&"features".into()) {
            for f in list {
                if let Tag::IntArray(v) = f
                    && v.len() == 7
                    && let Some(k) = FEATURE_KINDS.get(v[0] as usize)
                {
                    let seed = ((v[5] as u32 as u64) << 32) | v[6] as u32 as u64;
                    features.push(Feature { kind: *k, at: [v[1], v[2], v[3]], seed, extra: v[4] });
                }
            }
        }
        Ok(Arc::new(RoostPiece {
            kind,
            origin,
            radius: int("radius")?,
            male: int("male")? != 0,
            variant: int("variant")?,
            seed,
            features,
            states: States::resolve(&self.keys, kind, metadata)?,
        }))
    }
}

#[derive(Debug)]
struct RoostPiece {
    kind: usize,
    origin: [i32; 3],
    radius: i32,
    male: bool,
    variant: i32,
    seed: u64,
    features: Vec<Feature>,
    states: States,
}

fn free(cx: &mut dyn PieceContext, p: [i32; 3]) -> bool {
    match cx.block(p) {
        Some(s) => cx.is_air(s),
        None => false,
    }
}

/// `getHeightmapPos(WORLD_SURFACE, ...)`: the first free block above the highest one in the
/// column, looking from `from` down to `to`.
fn column_surface(cx: &mut dyn PieceContext, x: i32, z: i32, from: i32, to: i32) -> Option<i32> {
    for y in (to..=from).rev() {
        if let Some(s) = cx.block([x, y, z])
            && !cx.is_air(s)
        {
            return Some(y + 1);
        }
    }
    None
}

impl RoostPiece {
    fn shape(&self) -> Shape {
        Shape::new(self.origin, self.radius)
    }

    /// The roost's body in one column: its surface, shell and hollow, then the scorched land
    /// around (`generateSurface`, `generateShell`, `hollowOut`, `generateDecoration`'s transform).
    fn column(&self, cx: &mut dyn PieceContext, shape: &Shape, x: i32, z: i32) {
        let s = &self.states;
        let o = self.origin;
        for y in o[1]..=o[1] + 2 {
            let p = [x, y, z];
            if d2(p, o) > shape.area_surface || y - o[1] >= 2 + (hash(self.seed, p, SURFACE) % 2) as i32 {
                continue;
            }
            if free(cx, [x, y - 1, z]) || cx.block([x, y - 1, z]).is_none() {
                continue;
            }
            let state = if free(cx, [x, y + 1, z]) { s.grass } else { s.dirt };
            cx.set_block(p, state);
        }
        for y in o[1] - shape.shell_depth..=o[1] + 1 {
            let p = [x, y, z];
            let d = d2(p, o);
            if d < shape.area_shell {
                cx.set_block(p, if hash(self.seed, p, SHELL) & 1 == 0 { s.gravel } else { s.dirt });
            } else if d == shape.area_shell {
                cx.set_block(p, s.cobble);
            }
        }
        for y in o[1] + 1..=o[1] + 3 {
            let p = [x, y, z];
            if d2(p, o) <= shape.area_hollow {
                cx.set_block(p, s.air);
            }
        }
        for y in o[1] - shape.decoration_height..=o[1] + shape.decoration_height {
            let p = [x, y, z];
            let d = d2(p, o);
            if d > shape.area_decoration {
                continue;
            }
            let distance = d as f64 / shape.area_decoration as f64;
            if unit(hash(self.seed, p, SCORCH)) <= distance * 0.5 {
                continue;
            }
            let Some(state) = cx.block(p) else { continue };
            if let Some(to) = s.transform.get(&state.block())
                && *to != state
            {
                cx.set_block(p, *to);
            }
        }
    }

    fn feature(&self, cx: &mut dyn PieceContext, f: &Feature, chunk: BoundingBox) {
        let s = &self.states;
        let mut rng = Rng(f.seed);
        let at = f.at;
        let in_chunk = |p: [i32; 3]| chunk.is_inside(p);
        match f.kind {
            Kind::Boulder => {
                // `WorldGenRoostBoulder`, its own lumps of the kind's cobblestone, air replaced.
                let i1 = f.extra;
                let mut pos = at;
                for _ in 0..3 {
                    let (j, k, l) = (i1 + rng.int(2), i1 + rng.int(2), i1 + rng.int(2));
                    let r = (j + k + l) as f32 * 0.333 + 0.5;
                    let r2 = (r * r) as f64;
                    for dx in -j..=j {
                        for dy in -k..=k {
                            for dz in -l..=l {
                                let p = [pos[0] + dx, pos[1] + dy, pos[2] + dz];
                                if d2(p, pos) as f64 <= r2 {
                                    cx.set_block(p, s.cobble);
                                }
                            }
                        }
                    }
                    pos = [
                        pos[0] - (i1 + 1) + rng.int(2 + i1 * 2),
                        pos[1] - rng.int(2),
                        pos[2] - (i1 + 1) + rng.int(2 + i1 * 2),
                    ];
                }
            }
            Kind::Arch => {
                let (height, dir, width, diagonal, end) = arch_top(at, &mut rng);
                for i in 0..height {
                    cx.set_block([at[0], at[1] + i, at[2]], s.cobble);
                }
                let top = [at[0], at[1] + height, at[2]];
                for i in 0..width {
                    let mut p = add(top, HORIZONTALS[dir], i);
                    if diagonal {
                        p = add(p, HORIZONTALS[(dir + 1) % 4], i);
                    }
                    if i < width - 1 || rng.boolean() {
                        cx.set_block(p, s.cobble);
                    }
                }
                // The second leg, down to the ground found when the roost was laid out.
                for y in (f.extra..end[1]).rev() {
                    cx.set_block([end[0], y, end[2]], s.cobble);
                }
            }
            Kind::Spire => {
                let height = 5 + rng.int(5);
                let mut bump = 0usize;
                for i in 0..height {
                    let p = [at[0], at[1] + i, at[2]];
                    cx.set_block(p, s.crackled_stone);
                    if rng.boolean() {
                        bump = (bump + 1) % 4;
                    }
                    let mut offset = 1;
                    if i < 4 {
                        for d in HORIZONTALS {
                            cx.set_block(add(p, d, 1), s.crackled_gravel);
                        }
                        offset = 2;
                    }
                    if i < height - 2 {
                        cx.set_block(add(p, HORIZONTALS[bump], offset), s.crackled_cobblestone);
                    }
                }
            }
            Kind::Spike => {
                let dir = HORIZONTALS[(f.extra as usize).min(3)];
                let along_z = dir[2] != 0;
                for i in 0..5 {
                    let j = (5 - (i as f32 * 1.75) as i32).max(0);
                    let l = 5 - i;
                    let k = (5 - (i as f32 * 1.5) as i32).max(0);
                    let r = (j + l) as f32 * 0.333 + 0.5;
                    let r2 = (r * r) as f64;
                    let up = add([at[0], at[1] + 1, at[2]], dir, i);
                    let (xr, zr) = if along_z { (j, 0) } else { (0, k) };
                    for dx in -xr..=xr {
                        for dy in -l..=l {
                            for dz in -zr..=zr {
                                let p = [up[0] + dx, up[1] + dy, up[2] + dz];
                                if d2(p, at) as f64 > r2 {
                                    continue;
                                }
                                let height = (p[1] - up[1]).max(0);
                                if i > 0 || rng.float() < height as f32 * 0.3 {
                                    cx.set_block(p, s.crackled_stone);
                                }
                            }
                        }
                    }
                }
            }
            Kind::Pile => {
                // `generateRoostPile`: a cone of ash or dragon ice.
                let Some(pile) = s.pile else { return };
                let radius = rng.int(4);
                let a = area(radius, 0);
                for i in 0..radius {
                    let lr = radius - i;
                    for dx in -lr..=lr {
                        for dz in -lr..=lr {
                            let p = [at[0] + dx, at[1] + i, at[2] + dz];
                            if d2(p, at) <= a {
                                cx.set_block(p, pile);
                            }
                        }
                    }
                }
            }
            Kind::Treasure => {
                // `generateTreasurePile`: heaps of the hoard on the ground, a layer on a layer.
                let layers = rng.int(3);
                for i in 0..layers {
                    let radius = layers - i;
                    let a = area(radius, 0);
                    for dx in -radius..=radius {
                        for dz in -radius..=radius {
                            let p = [at[0] + dx, at[1] + i, at[2] + dz];
                            let n = 1 + rng.int(7);
                            if d2(p, at) > a || !in_chunk(p) {
                                continue;
                            }
                            let Some(y) = column_surface(cx, p[0], p[2], at[1] + 8, at[1] - 8) else { continue };
                            let place = [p[0], y, p[2]];
                            if !free(cx, place) {
                                continue;
                            }
                            cx.set_block(place, s.treasure[(n - 1) as usize]);
                            let below = [p[0], y - 1, p[2]];
                            if cx.block(below).is_some_and(|b| b.block() == s.treasure_key) {
                                cx.set_block(below, s.treasure[7]);
                            }
                        }
                    }
                }
            }
            Kind::Chest => {
                if !in_chunk(at) {
                    return;
                }
                let Some(y) = column_surface(cx, at[0], at[2], at[1] + 8, at[1] - 8) else { return };
                let p = [at[0], y, at[2]];
                if cx.set_block(p, s.chest[(f.extra as usize).min(2)]) {
                    let mut nbt = Compound::new();
                    nbt.insert("id".into(), Tag::String("minecraft:chest".into()));
                    let table = format!("iceandfire:chest/{}_dragon_roost", KINDS[self.kind]);
                    nbt.insert("LootTable".into(), Tag::String(table.as_str().into()));
                    nbt.insert("LootTableSeed".into(), Tag::Long(f.seed as i64));
                    cx.block_entity(p, nbt);
                }
            }
        }
    }

    /// The roost's dragon (`spawnDragon`): an adult of 40 days and the roost's radius, its colour
    /// and sex as the roost drew them, at home here and not ageing.
    fn dragon(&self, cx: &mut dyn PieceContext) {
        let o = self.origin;
        let mut nbt = Compound::new();
        let id = format!("iceandfire:{}_dragon", KINDS[self.kind]);
        nbt.insert("id".into(), Tag::String(id.as_str().into()));
        let pos = [o[0] as f64 + 0.5, o[1] as f64 + 1.0, o[2] as f64 + 0.5];
        nbt.insert("Pos".into(), Tag::List(pos.iter().map(|v| Tag::Double(v.to_bits())).collect()));
        let yaw = (self.seed % 360) as f32;
        nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(yaw.to_bits()), Tag::Float(0f32.to_bits())]));
        nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
        let tags = [
            format!("iaf_age_{}", 40 + self.radius),
            format!("iaf_male_{}", self.male as u8),
            format!("iaf_variant_{}", self.variant),
            "iaf_ageless".to_owned(),
            "iaf_home".to_owned(),
        ];
        nbt.insert("Tags".into(), Tag::List(tags.iter().map(|t| Tag::String(t.as_str().into())).collect()));
        cx.entity(nbt);
    }
}

impl StructurePiece for RoostPiece {
    fn bounding_box(&self) -> BoundingBox {
        let shape = self.shape();
        let o = self.origin;
        let r = shape.reach + 12;
        let down = shape.shell_depth.max(shape.decoration_height) + 6;
        let up = shape.decoration_height.max(14) + 6;
        BoundingBox::new([o[0] - r, o[1] - down, o[2] - r], [o[0] + r, o[1] + up, o[2] + r])
    }

    fn post_process(&self, cx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let shape = self.shape();
        let o = self.origin;
        let chunk = cx.chunk_box();
        let reach = shape.reach;
        for x in chunk.min[0].max(o[0] - reach)..=chunk.max[0].min(o[0] + reach) {
            for z in chunk.min[2].max(o[2] - reach)..=chunk.max[2].min(o[2] + reach) {
                self.column(cx, &shape, x, z);
            }
        }
        for f in &self.features {
            // Whatever of a feature falls in this chunk; none reaches 12 blocks from where it stands.
            let near = f.at[0] >= chunk.min[0] - 12
                && f.at[0] <= chunk.max[0] + 12
                && f.at[2] >= chunk.min[2] - 12
                && f.at[2] <= chunk.max[2] + 12;
            if near {
                self.feature(cx, f, chunk);
            }
        }
        if chunk.is_inside(o) {
            self.dragon(cx);
        }
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        tag.insert("kind".into(), Tag::Byte(self.kind as i8));
        tag.insert("origin".into(), Tag::IntArray(self.origin.to_vec()));
        tag.insert("radius".into(), Tag::Int(self.radius));
        tag.insert("male".into(), Tag::Byte(self.male as i8));
        tag.insert("variant".into(), Tag::Int(self.variant));
        tag.insert("seed".into(), Tag::Long(self.seed as i64));
        let features = self
            .features
            .iter()
            .map(|f| {
                let k = FEATURE_KINDS.iter().position(|k| *k == f.kind).unwrap_or(0) as i32;
                Tag::IntArray(vec![k, f.at[0], f.at[1], f.at[2], f.extra, (f.seed >> 32) as i32, f.seed as i32])
            })
            .collect();
        tag.insert("features".into(), Tag::List(features));
    }
}
