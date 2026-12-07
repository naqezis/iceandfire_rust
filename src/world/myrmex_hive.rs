//! Myrmex hives (`WorldGenMyrmexHive`, `WorldGenMyrmexDecoration`): a resin shell with a domed
//! queen's chamber, tunnels of resin rings out to rooms (food, nursery, empty, shiny, trash), entrance
//! shafts rising at 45 degrees to the surface, and the rooms' furnishings: bone skeletons, leaf
//! heaps, pumpkins or melons, mushrooms, gold and silver piles with chests, trash heaps with ores,
//! cocoons with loot, and biolights hanging from the ceilings.
//!
//! The layout follows the original's order and draws (sizes, path lengths, room chances, room
//! types, branching) from one random stream; what is decided block by block (the ragged edges of
//! the spheres and rings, sticky or plain resin, every furnishing) draws from a hash of the
//! position, so a world generator that builds the hive chunk by chunk (6c) decides each block
//! the same way. The queen's nest (`placeSmallGen`) builds the small form into the live level.
use crate::creature::myrmex::hive::{Hive, Room};
use mod_api::{
    BlockKey, BlockMetadata, BlockState, BoundingBox, Compound, FoundStructure, GenerationContext, HeightmapType, NoiseBlock,
    PieceContext, Registrar, StructureError, StructurePiece, StructureType, Tag,
};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, LazyLock, Mutex};

/// What a hive is built into: a live level or a chunk being generated.
pub trait World {
    /// The block at `pos` (its id, no properties); "" where nothing can be read.
    fn block(&self, pos: [i32; 3]) -> String;
    /// Whether the block at `pos` is a full, opaque block (`canOcclude`, `isFaceSturdy(UP)`).
    fn occludes(&self, pos: [i32; 3]) -> bool;
    /// Puts `state` (`id[props]`) at `pos`.
    fn set(&mut self, pos: [i32; 3], state: &str);
    /// The column's height by the hive's heightmap (`MOTION_BLOCKING_NO_LEAVES` for a queen's
    /// nest, `WORLD_SURFACE_WG` in generation): the first free y above its top.
    fn surface(&mut self, x: i32, z: i32) -> i32;
    /// `canSeeSkyFromBelowWater`.
    fn sky(&self, pos: [i32; 3]) -> bool;
    /// Whether the block at `pos` is in `#minecraft:logs`.
    fn is_log(&self, pos: [i32; 3]) -> bool;
    /// The container just put at `pos` gets loot table `table` (`setLootTable`).
    fn loot(&mut self, pos: [i32; 3], table: &str, seed: i64);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dir {
    North,
    South,
    West,
    East,
}

impl Dir {
    fn step(self) -> [i32; 3] {
        match self {
            Dir::North => [0, 0, -1],
            Dir::South => [0, 0, 1],
            Dir::West => [-1, 0, 0],
            Dir::East => [1, 0, 0],
        }
    }
    fn opposite(self) -> Dir {
        match self {
            Dir::North => Dir::South,
            Dir::South => Dir::North,
            Dir::West => Dir::East,
            Dir::East => Dir::West,
        }
    }
    /// `Direction.get2DDataValue`.
    pub fn data(self) -> u8 {
        match self {
            Dir::South => 0,
            Dir::West => 1,
            Dir::North => 2,
            Dir::East => 3,
        }
    }
    fn along_x(self) -> bool {
        matches!(self, Dir::West | Dir::East)
    }
    /// `getClockWise` / `getCounterClockWise` about the y axis.
    fn clockwise(self) -> Dir {
        match self {
            Dir::North => Dir::East,
            Dir::East => Dir::South,
            Dir::South => Dir::West,
            Dir::West => Dir::North,
        }
    }
    fn counter_clockwise(self) -> Dir {
        self.clockwise().opposite()
    }
}

/// `WorldGenMyrmexHive.RoomType`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoomType {
    Tunnel,
    Enterance,
    Queen,
    Food,
    Empty,
    Nursery,
    Shiny,
    Trash,
}

fn add(a: [i32; 3], b: [i32; 3]) -> [i32; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn mul(d: [i32; 3], n: i32) -> [i32; 3] {
    [d[0] * n, d[1] * n, d[2] * n]
}

fn dist2(a: [i32; 3], b: [i32; 3]) -> f64 {
    (0..3).map(|k| ((a[k] - b[k]) as f64).powi(2)).sum()
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A small random stream (structural draws, and a furnishing's own draws).
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(mix(seed) | 1)
    }
    fn next(&mut self) -> u64 {
        self.0 = mix(self.0);
        self.0
    }
    pub fn int(&mut self, bound: i32) -> i32 {
        (self.next() % bound.max(1) as u64) as i32
    }
    fn boolean(&mut self) -> bool {
        self.next() & 1 == 1
    }
}

fn is_empty(block: &str) -> bool {
    block.ends_with("air")
}

/// `BlockMyrmexResin`: plain or sticky resin.
fn is_resin(block: &str) -> bool {
    block.starts_with("iceandfire:myrmex_resin_")
}

/// `BlockMyrmexResin` or `BlockMyrmexConnectedResin`.
fn is_any_resin(block: &str) -> bool {
    is_resin(block) || (block.starts_with("iceandfire:myrmex_") && (block.ends_with("_resin_block") || block.ends_with("_resin_glass")))
}

/// One hive being built.
pub struct Gen<'a> {
    w: &'a mut dyn World,
    rng: Rng,
    salt: u64,
    /// Each sphere, ring and furnishing draws its blocks' randoms under its own number.
    op: u64,
    small: bool,
    jungle: bool,
    entrances: i32,
    total_rooms: i32,
    has_food: bool,
    has_nursery: bool,
    pub hive: Hive,
    /// Only the layout: the structural draws, the operations' numbers and the shafts' heights, no
    /// block read or written (the world generator's first pass, when the start is found).
    dry: bool,
    /// A full hive's garrison: workers, soldiers and sentinels.
    pub garrison: [i32; 3],
}

impl<'a> Gen<'a> {
    pub fn new(w: &'a mut dyn World, seed: u64, small: bool, jungle: bool, uuid: u128, center: [i32; 3]) -> Self {
        Gen {
            w,
            rng: Rng::new(seed),
            salt: mix(seed ^ 0x4D59_524D_4558_0001),
            op: 0,
            small,
            jungle,
            entrances: 0,
            total_rooms: 0,
            has_food: false,
            has_nursery: false,
            hive: Hive::new(uuid, center, 100),
            dry: false,
            garrison: [0; 3],
        }
    }

    /// The random a block decides by: its position, this operation and `k`.
    fn at(&self, pos: [i32; 3], k: u64) -> u64 {
        let p = (pos[0] as i64 as u64).wrapping_mul(0x9E37_79B9)
            ^ (pos[1] as i64 as u64).wrapping_mul(0x85EB_CA6B_0000_0001)
            ^ (pos[2] as i64 as u64).wrapping_mul(0xC2B2_AE35_0000_0003);
        mix(self.salt ^ p ^ self.op.wrapping_mul(0x27D4_EB2F_1656_67C5) ^ k.wrapping_mul(0x1656_67B1_9E37_79F9))
    }

    fn at_int(&self, pos: [i32; 3], k: u64, bound: i32) -> i32 {
        (self.at(pos, k) % bound.max(1) as u64) as i32
    }

    fn at_float(&self, pos: [i32; 3], k: u64) -> f32 {
        (self.at(pos, k) >> 40) as f32 / (1u64 << 24) as f32
    }

    fn resin(&self, sticky: bool) -> &'static str {
        match (self.jungle, sticky) {
            (false, false) => "iceandfire:myrmex_resin_desert",
            (false, true) => "iceandfire:myrmex_resin_sticky_desert",
            (true, false) => "iceandfire:myrmex_resin_jungle",
            (true, true) => "iceandfire:myrmex_resin_sticky_jungle",
        }
    }

    fn empty(&self, pos: [i32; 3]) -> bool {
        is_empty(&self.w.block(pos))
    }

    // ---- the hive's parts ------------------------------------------------------------------------

    /// `generateMainRoom`: the queen's chamber and the four tunnels out of it.
    pub fn main_room(&mut self, pos: [i32; 3]) {
        self.sphere_fill(pos, 14, 7);
        self.sphere_carve(pos, 12, 5);
        self.decorate_sphere(pos, 12, 5, RoomType::Queen);
        for d in [Dir::North, Dir::South, Dir::West, Dir::East] {
            let length = 15 + self.rng.int(10);
            let start = add(add(pos, mul(d.step(), 9)), [0, -1, 0]);
            self.path(start, length, d, 100);
        }
        if !self.small {
            // The garrison's loops: `i < 4 + rand.nextInt(3)` and the others draw their bound again
            // before every round.
            let mut n = [0; 3];
            while n[0] < 4 + self.rng.int(3) {
                n[0] += 1;
            }
            while n[1] < 2 + self.rng.int(2) {
                n[1] += 1;
            }
            while n[2] < self.rng.int(2) {
                n[2] += 1;
            }
            self.garrison = n;
        }
    }

    /// `generatePath`.
    fn path(&mut self, offset: [i32; 3], length: i32, d: Dir, room_chance: i32) {
        if room_chance == 0 {
            return;
        }
        if self.small {
            let length = length / 2;
            if self.entrances < 1 {
                for i in 0..length {
                    self.circle(add(offset, mul(d.step(), i)), 3, d, false);
                }
                self.entrance(add(offset, mul(d.step(), length)), 4, 4, d);
            } else if self.total_rooms < 2 {
                for i in 0..length {
                    self.circle(add(offset, mul(d.step(), i)), 3, d, false);
                }
                self.room(add(offset, mul(d.step(), length)), 6, 4, room_chance / 2, d);
                for i in -3..3 {
                    self.circle_air(add(offset, mul(d.step(), i)), 3, d);
                    self.circle_air(add(offset, mul(d.step(), length + i)), 3, d);
                }
                self.total_rooms += 1;
            }
            return;
        }
        if self.rng.int(100) < room_chance {
            let first = self.entrances < 3 && {
                let roll = self.rng.int(1 + self.entrances * 2) == 0;
                roll && self.has_food && self.has_nursery && self.total_rooms > 3
            };
            if first || self.entrances == 0 {
                self.entrance(add(offset, d.step()), 4, 4, d);
            } else {
                for i in 0..length {
                    self.circle(add(offset, mul(d.step(), i)), 3, d, false);
                }
                for i in -3..3 {
                    self.circle_air(add(offset, mul(d.step(), length + i)), 3, d);
                }
                self.total_rooms += 1;
                self.room(add(offset, mul(d.step(), length)), 7, 4, room_chance / 2, d);
            }
        }
    }

    /// `generateRoom`: a room of a random type (the first a food room, the next a nursery), and
    /// in a full hive, tunnels out of it in each other direction one time in three.
    fn room(&mut self, pos: [i32; 3], size: i32, height: i32, room_chance: i32, d: Dir) {
        let mut kind = [RoomType::Food, RoomType::Empty, RoomType::Nursery, RoomType::Shiny, RoomType::Trash][self.rng.int(5) as usize];
        if !self.has_food {
            kind = RoomType::Food;
            self.has_food = true;
        } else if !self.has_nursery {
            kind = RoomType::Nursery;
            self.has_nursery = true;
        }
        self.sphere_respect_resin(pos, size + 2, height + 2);
        self.sphere_carve(pos, size, height - 1);
        self.decorate_sphere(pos, size, height - 1, kind);
        self.hive.add_room(
            pos,
            match kind {
                RoomType::Food => Room::Food,
                RoomType::Nursery => Room::Nursery,
                _ => Room::Misc,
            },
        );
        if !self.small {
            for branch in [Dir::North, Dir::South, Dir::West, Dir::East] {
                if self.rng.int(3) == 0 && d.opposite() != branch {
                    let length = 5 + self.rng.int(20);
                    self.path(add(pos, mul(branch.step(), size - 2)), length, branch, room_chance);
                }
            }
        }
    }

    /// `generateEntrance`: a shaft of rings up and out towards the surface, and a dome where it
    /// comes out.
    fn entrance(&mut self, pos: [i32; 3], size: i32, height: i32, d: Dir) {
        let mut up = add(pos, [0, 1, 0]);
        self.hive.bottoms.push((up, d.data()));
        let mut steps = 0;
        while steps < 96 && up[1] < self.w.surface(up[0], up[2]) && !self.w.is_log(up) {
            self.circle(up, size, d, true);
            up = add(add(up, [0, 1, 0]), d.step());
            steps += 1;
        }
        self.sphere_respect_air(up, size + 4, height + 2);
        self.sphere_carve(add(up, [0, 1, 0]), size, height);
        self.decorate_sphere(add(up, [0, 1, 0]), size, height - 1, RoomType::Enterance);
        self.hive.entrances.push((up, d.data()));
        self.entrances += 1;
    }

    // ---- spheres ---------------------------------------------------------------------------------

    /// The spheres' shared start: half-sizes `j`, `k`, `l` and the radius `f`.
    fn sphere_size(&mut self, size: i32, height: i32) -> (i32, i32, i32, f32) {
        let y_size = self.rng.int(2);
        let j = size + self.rng.int(2);
        let k = height + y_size;
        let l = size + self.rng.int(2);
        (j, k, l, (j + k + l) as f32 * 0.333)
    }

    /// Calls `each` for every position the sphere takes, after the original's random cut.
    fn sphere_each(&mut self, pos: [i32; 3], size: i32, height: i32, mut each: impl FnMut(&mut Self, [i32; 3])) {
        let (j, k, l, f) = self.sphere_size(size, height);
        self.op += 1;
        if self.dry {
            return;
        }
        for x in -j..=j {
            for y in -k..=k {
                for z in -l..=l {
                    let p = add(pos, [x, y, z]);
                    let cut = (f * f * self.at_float(p, 0).clamp(0.75, 1.0)) as f64;
                    if dist2(p, pos) <= cut {
                        each(self, p);
                    }
                }
            }
        }
    }

    /// `generateSphere(..., fill, fill2)`: resin everywhere it takes, one block in three sticky.
    fn sphere_fill(&mut self, pos: [i32; 3], size: i32, height: i32) {
        self.sphere_each(pos, size, height, |g, p| {
            let sticky = g.at_int(p, 1, 3) == 0;
            g.w.set(p, g.resin(sticky));
        });
    }

    /// `generateSphere(..., AIR)`: hollowed out where it isn't empty already.
    fn sphere_carve(&mut self, pos: [i32; 3], size: i32, height: i32) {
        self.sphere_each(pos, size, height, |g, p| {
            if !g.empty(p) {
                g.w.set(p, "minecraft:air");
            }
        });
    }

    /// `generateSphereRespectResin`: resin over what is solid, and over air with no resin below.
    fn sphere_respect_resin(&mut self, pos: [i32; 3], size: i32, height: i32) {
        self.sphere_each(pos, size, height, |g, p| {
            if !g.empty(p) || !g.resin_under(p) {
                let sticky = g.at_int(p, 1, 3) == 0;
                g.w.set(p, g.resin(sticky));
            }
        });
    }

    /// `generateSphereRespectAir`: resin over what is solid only.
    fn sphere_respect_air(&mut self, pos: [i32; 3], size: i32, height: i32) {
        self.sphere_each(pos, size, height, |g, p| {
            if !g.empty(p) {
                let sticky = g.at_int(p, 1, 3) == 0;
                g.w.set(p, g.resin(sticky));
            }
        });
    }

    /// `hasResinUnder`: down through the empty blocks, the first one is resin.
    fn resin_under(&self, pos: [i32; 3]) -> bool {
        let mut p = add(pos, [0, -1, 0]);
        while self.empty(p) && p[1] > 1 {
            p[1] -= 1;
        }
        is_any_resin(&self.w.block(p))
    }

    /// `decorateSphere`: on every floor block in it (the block below occludes) a furnishing of
    /// the room's kind may stand, and from every ceiling biolights may hang.
    fn decorate_sphere(&mut self, pos: [i32; 3], size: i32, height: i32, kind: RoomType) {
        let (j, k, l, f) = self.sphere_size(size, height);
        self.op += 1;
        if self.dry {
            return;
        }
        for x in -j..=j {
            for y in -k..=k + 1 {
                for z in -l..=l {
                    let p = add(pos, [x, y, z]);
                    if dist2(p, pos) > (f * f) as f64 {
                        continue;
                    }
                    if self.w.occludes(add(p, [0, -1, 0])) && self.empty(p) {
                        self.decorate(p, pos, size, kind);
                    }
                    if self.empty(p) {
                        self.tubers(p, kind);
                    }
                }
            }
        }
    }

    // ---- rings -----------------------------------------------------------------------------------

    /// The positions of a ring of `radius` across a tunnel going `d` (`(x, z, 0)` for a tunnel
    /// along z, `(0, x, z)` along x), with `scale` drawing a factor for each of the two axes.
    fn ring(&mut self, center: [i32; 3], radius: i32, d: Dir, scaled: bool) -> Vec<[i32; 3]> {
        let mut out = Vec::new();
        let mut step = 0u64;
        let mut i = 0.0f32;
        while i < radius as f32 {
            let mut j = 0.0f32;
            while j < 2.0 * std::f32::consts::PI * i {
                let (sa, sb) = if scaled {
                    let fa = self.at_float(center, 100 + step * 2).clamp(0.5, 1.0);
                    let fb = self.at_float(center, 101 + step * 2).clamp(0.5, 1.0);
                    (fa, fb)
                } else {
                    (1.0, 1.0)
                };
                let x = (j.sin() * i * sa).floor() as i32;
                let z = (j.cos() * i * sb).floor() as i32;
                out.push(if d.along_x() { add(center, [0, x, z]) } else { add(center, [x, z, 0]) });
                step += 1;
                j += 0.5;
            }
            i += 0.5;
        }
        out
    }

    /// `generateCircle` (or `generateCircleRespectSky` with `respect_sky`): a ring of resin,
    /// hollowed by a smaller ragged ring of air, its ceiling hung with biolights.
    fn circle(&mut self, pos: [i32; 3], size: i32, d: Dir, respect_sky: bool) {
        self.op += 1;
        if self.dry {
            self.decorate_circle(pos, size, d);
            return;
        }
        for p in self.ring(pos, size + 2, d, false) {
            if respect_sky && self.w.sky(p) {
                continue;
            }
            let sticky = self.at_int(p, 1, 3) == 0;
            self.w.set(p, self.resin(sticky));
        }
        for p in self.ring(pos, size, d, true) {
            self.w.set(p, "minecraft:air");
        }
        self.decorate_circle(pos, size, d);
    }

    /// `generateCircleAir`: a ragged ring of air only.
    fn circle_air(&mut self, pos: [i32; 3], size: i32, d: Dir) {
        self.op += 1;
        if self.dry {
            self.decorate_circle(pos, size, d);
            return;
        }
        for p in self.ring(pos, size, d, true) {
            self.w.set(p, "minecraft:air");
        }
        self.decorate_circle(pos, size, d);
    }

    /// `decorateCircle`: biolights from the tunnel's ceiling. A tunnel along z hangs them on the
    /// ring across x instead (`decorateTubers(position.offset(0, x, z))` as the original writes it).
    fn decorate_circle(&mut self, pos: [i32; 3], size: i32, _d: Dir) {
        self.op += 1;
        if self.dry {
            return;
        }
        for p in self.ring(pos, size + 2, Dir::East, false) {
            if self.empty(p) {
                self.tubers(p, RoomType::Tunnel);
            }
        }
    }

    // ---- furnishings -----------------------------------------------------------------------------

    /// `decorate`: a room's furnishings, each by its own chance.
    fn decorate(&mut self, p: [i32; 3], center: [i32; 3], size: i32, kind: RoomType) {
        match kind {
            RoomType::Food => {
                if self.at_int(p, 2, 45) == 0 && is_resin(&self.w.block(add(p, [0, -1, 0]))) {
                    self.skeleton(p, center, size);
                }
                if self.at_int(p, 3, 13) == 0 {
                    self.leaves(p, false);
                }
                if self.at_int(p, 4, 12) == 0 && self.sturdy_below(p) {
                    self.w.set(p, if self.jungle { "minecraft:melon" } else { "minecraft:pumpkin" });
                }
                if self.at_int(p, 5, 6) == 0 && self.sturdy_below(p) {
                    let brown = self.at(p, 6) & 1 == 1;
                    self.w.set(p, if brown { "minecraft:brown_mushroom" } else { "minecraft:red_mushroom" });
                }
                if self.at_int(p, 7, 12) == 0 {
                    let table = if self.jungle { "iceandfire:chest/myrmex_jungle_food_chest" } else { "iceandfire:chest/myrmex_desert_food_chest" };
                    self.cocoon(p, table);
                }
            }
            RoomType::Shiny => {
                if self.at_int(p, 2, 12) == 0 {
                    self.gold(p);
                }
            }
            RoomType::Trash => {
                if self.at_int(p, 2, 24) == 0 {
                    self.leaves(p, true);
                }
                if self.at(p, 3) & 1 == 1 {
                    self.trash_ore(p, center, size);
                }
                if self.at_int(p, 4, 12) == 0 {
                    self.cocoon(p, "iceandfire:chest/myrmex_trash_chest");
                }
            }
            _ => {}
        }
    }

    fn sturdy_below(&self, p: [i32; 3]) -> bool {
        self.w.occludes(add(p, [0, -1, 0]))
    }

    /// `decorateTubers`: under a ceiling, one block in 20 (tunnels and entrances) or 6, a chain of
    /// biolights 1 long (tunnels, entrances), 1–5 (the queen's chamber) or 1–3.
    fn tubers(&mut self, p: [i32; 3], kind: RoomType) {
        let narrow = matches!(kind, RoomType::Enterance | RoomType::Tunnel);
        if !self.w.occludes(add(p, [0, 1, 0])) || self.at_int(p, 8, if narrow { 20 } else { 6 }) != 0 {
            return;
        }
        let length = match kind {
            RoomType::Enterance | RoomType::Tunnel => 1,
            RoomType::Queen => 1 + self.at_int(p, 9, 5),
            _ => 1 + self.at_int(p, 9, 3),
        };
        let light = if self.jungle { "iceandfire:myrmex_jungle_biolight" } else { "iceandfire:myrmex_desert_biolight" };
        for i in 0..length {
            let q = add(p, [0, -i, 0]);
            if self.empty(q) {
                let down = i != length - 1;
                self.w.set(q, &format!("{light}[down={down}]"));
            }
        }
    }

    /// The draws of one furnishing, from its anchor.
    fn piece_rng(&self, p: [i32; 3], k: u64) -> Rng {
        Rng::new(self.at(p, k))
    }

    /// `generateSkeleton`: a spine of bone blocks 5–7 long (to the south, west or north) with
    /// ribs on every other segment, inside the room.
    fn skeleton(&mut self, p: [i32; 3], origin: [i32; 3], radius: i32) {
        if !self.sturdy_below(p) {
            return;
        }
        let mut r = self.piece_rng(p, 20);
        let d = [Dir::South, Dir::West, Dir::North][r.int(3) as usize];
        let along = if d.along_x() { "x" } else { "z" };
        let across = if d.along_x() { "z" } else { "x" };
        let max_rib = r.int(2);
        let inside = |q: [i32; 3]| dist2(origin, q) <= (radius * radius) as f64;
        let mut spine = 0;
        while spine < 5 + r.int(2) * 2 {
            let segment = add(p, mul(d.step(), spine));
            if inside(segment) {
                self.w.set(segment, &format!("minecraft:bone_block[axis={along}]"));
            }
            if spine % 2 != 0 {
                let right = add(segment, d.counter_clockwise().step());
                let left = add(segment, d.clockwise().step());
                for rib in [right, left] {
                    if inside(rib) {
                        self.w.set(rib, &format!("minecraft:bone_block[axis={across}]"));
                    }
                }
                for h in 1..max_rib + 2 {
                    let up_right = add(add(right, [0, h, 0]), d.counter_clockwise().step());
                    let up_left = add(add(left, [0, h, 0]), d.clockwise().step());
                    for q in [up_right, up_left] {
                        if inside(q) {
                            self.w.set(q, "minecraft:bone_block[axis=y]");
                        }
                    }
                }
                for q in [add(right, [0, max_rib + 2, 0]), add(left, [0, max_rib + 2, 0])] {
                    if inside(q) {
                        self.w.set(q, &format!("minecraft:bone_block[axis={across}]"));
                    }
                }
            }
            spine += 1;
        }
    }

    /// `generateLeaves` (leaves in the empty blocks of three small blobs) and `generateTrashHeap`
    /// (`trash`: dirt, sand or cobblestone in every block of them).
    fn leaves(&mut self, p: [i32; 3], trash: bool) {
        if !self.sturdy_below(p) {
            return;
        }
        let mut r = self.piece_rng(p, if trash { 21 } else { 22 });
        let block = if trash {
            ["minecraft:dirt", "minecraft:sand", "minecraft:cobblestone"][r.int(3) as usize].to_string()
        } else if self.jungle {
            "minecraft:jungle_leaves[persistent=true]".to_string()
        } else {
            "minecraft:oak_leaves[persistent=true]".to_string()
        };
        let mut at = p;
        for _ in 0..3 {
            let j = r.int(2);
            let k = r.int(2);
            let l = r.int(2);
            let f = (j + k + l) as f32 * 0.333 + 0.5;
            for x in -j..=j {
                for y in -k..=k {
                    for z in -l..=l {
                        let q = add(at, [x, y, z]);
                        if dist2(q, at) <= (f * f) as f64 && (trash || self.empty(q)) {
                            self.w.set(q, &block);
                        }
                    }
                }
            }
            at = add(at, [-1 + r.int(2), -r.int(2), -1 + r.int(2)]);
        }
    }

    /// `generateTrashOre`: where a trash heap just went, an ore now and then.
    fn trash_ore(&mut self, p: [i32; 3], origin: [i32; 3], radius: i32) {
        if dist2(origin, p) > (radius * radius) as f64 {
            return;
        }
        let here = self.w.block(p);
        if !matches!(here.as_str(), "minecraft:dirt" | "minecraft:sand" | "minecraft:cobblestone" | "minecraft:gravel") {
            return;
        }
        let mut r = self.piece_rng(p, 23);
        let mut ore = "minecraft:redstone_ore";
        if r.int(3) == 0 {
            ore = if r.boolean() { "minecraft:gold_ore" } else { "iceandfire:silver_ore" };
            if r.int(2) == 0 {
                ore = "minecraft:copper_ore";
            }
        } else if r.int(3) == 0 {
            ore = "minecraft:diamond_ore";
        } else if r.int(2) == 0 {
            ore = if r.boolean() { "minecraft:emerald_ore" } else { "iceandfire:sapphire_ore" };
            if r.int(2) == 0 {
                ore = "minecraft:amethyst_cluster";
            }
        }
        self.w.set(p, ore);
    }

    /// `generateCocoon`: a cocoon of the hive's colour with loot.
    fn cocoon(&mut self, p: [i32; 3], table: &str) {
        if !self.sturdy_below(p) {
            return;
        }
        let block = if self.jungle { "iceandfire:jungle_myrmex_cocoon" } else { "iceandfire:desert_myrmex_cocoon" };
        self.w.set(p, block);
        let seed = self.at(p, 24) as i64;
        self.w.loot(p, table, seed);
    }

    /// `getGroundedPos`: down while the block below is empty.
    fn grounded(&self, p: [i32; 3]) -> [i32; 3] {
        let mut q = p;
        while self.empty(add(q, [0, -1, 0])) && q[1] > 0 {
            q[1] -= 1;
        }
        q
    }

    /// `generateGold`: a full pile of gold or silver, lower piles about it, and one time in
    /// three a chest of loot on it.
    fn gold(&mut self, p: [i32; 3]) {
        let mut r = self.piece_rng(p, 25);
        let pile = if r.int(2) == 1 { "iceandfire:silver_pile" } else { "iceandfire:gold_pile" };
        if !self.sturdy_below(p) {
            return;
        }
        self.w.set(p, &format!("{pile}[layers=8]"));
        for d in [Dir::North, Dir::South, Dir::West, Dir::East] {
            let q = self.grounded(add(p, d.step()));
            let layers = 1 + r.int(7);
            self.w.set(q, &format!("{pile}[layers={layers}]"));
        }
        if r.int(3) == 0 {
            let facing = ["north", "east", "south"][r.int(3) as usize];
            let above = add(p, [0, 1, 0]);
            self.w.set(above, &format!("minecraft:chest[facing={facing}]"));
            let seed = r.next() as i64;
            self.w.loot(above, "iceandfire:chest/myrmex_loot_chest", seed);
        }
    }
}

/// A hive of the world generator (`place`): the chamber at `center`, its tunnels, rooms and
/// entrances; its hive, its garrison and the ground under the middle (`getGroundedPos`, which a
/// dry pass doesn't look for).
pub fn full_hive(w: &mut dyn World, seed: u64, jungle: bool, uuid: u128, center: [i32; 3], dry: bool) -> (Hive, [i32; 3], [i32; 3]) {
    let mut g = Gen::new(w, seed, false, jungle, uuid, center);
    g.dry = dry;
    g.main_room(center);
    let ground = if dry { center } else { g.grounded(center) };
    (g.hive, g.garrison, ground)
}

/// A queen's nest (`placeSmallGen`): the chamber at `pos`, a tunnel to an entrance, a food room and
/// a nursery; its hive.
pub fn small_hive(w: &mut dyn World, seed: u64, jungle: bool, uuid: u128, pos: [i32; 3]) -> Hive {
    let mut g = Gen::new(w, seed, true, jungle, uuid, pos);
    g.main_room(pos);
    g.hive
}

/// The live level, for a queen's nest: reads and writes go straight to it.
pub struct Live<'h> {
    pub host: &'h mut dyn mod_api::ServerHost,
    pub level: mod_api::LevelRef,
}

impl World for Live<'_> {
    fn block(&self, pos: [i32; 3]) -> String {
        self.level.block(&*self.host, pos).map(|k| k.id(&*self.host)).unwrap_or_default()
    }

    fn occludes(&self, pos: [i32; 3]) -> bool {
        use mod_api::HostBlockStates;
        self.level
            .block_state(&*self.host, pos)
            .and_then(|s| self.host.block_states().is_solid_render(s))
            .unwrap_or(false)
    }

    fn set(&mut self, pos: [i32; 3], state: &str) {
        if let Some(id) = self.host.block_state_id(state) {
            let _ = self.level.set_block(self.host, pos, id, mod_api::BlockUpdateFlags::CLIENTS);
        }
    }

    fn surface(&mut self, x: i32, z: i32) -> i32 {
        let dimension = self.level.dimension_id();
        self.host
            .surface_heights(dimension, &[(x, z)], mod_api::Heightmap::MotionBlockingNoLeaves)
            .ok()
            .and_then(|v| v.first().copied().flatten())
            .unwrap_or(i32::MIN)
    }

    fn sky(&self, pos: [i32; 3]) -> bool {
        crate::creature::myrmex::can_see_sky(&*self.host, self.level, pos)
    }

    fn is_log(&self, pos: [i32; 3]) -> bool {
        self.level
            .block_state(&*self.host, pos)
            .and_then(|s| self.host.block_in_tag(s.block(), "minecraft:logs"))
            .unwrap_or(false)
    }

    fn loot(&mut self, pos: [i32; 3], table: &str, seed: i64) {
        if let Some(be) = self.host.block_entity(self.level, pos) {
            let mut c = mod_api::Compound::new();
            c.insert("LootTable".into(), mod_api::Tag::String(table.into()));
            c.insert("LootTableSeed".into(), mod_api::Tag::Long(seed));
            let _ = be.merge_data(self.host, c);
        }
    }
}

// ---- the world generator (6c) ------------------------------------------------------------------

/// `myrmexColonyGenChance`: one chunk in 150.
const CHANCE: i32 = 150;
/// `dangerousWorldGenDistanceLimit`.
const SPAWN_DISTANCE: i64 = 800;
/// `getNearestHive(pos, 200)`: no hive within 200 plus its own radius.
const APART: i32 = 200;
/// A hive's radius (`new MyrmexHive(world, position, 100)`).
const HIVE_RADIUS: i32 = 100;
/// The deserts and jungles the hives are in are the overworld's.
const DIMENSION: &str = "minecraft:overworld";

/// Every block the generator writes.
const BLOCKS: &[&str] = &[
    "minecraft:air",
    "iceandfire:myrmex_resin_desert",
    "iceandfire:myrmex_resin_sticky_desert",
    "iceandfire:myrmex_resin_jungle",
    "iceandfire:myrmex_resin_sticky_jungle",
    "iceandfire:myrmex_desert_biolight",
    "iceandfire:myrmex_jungle_biolight",
    "iceandfire:desert_myrmex_cocoon",
    "iceandfire:jungle_myrmex_cocoon",
    "iceandfire:gold_pile",
    "iceandfire:silver_pile",
    "minecraft:chest",
    "minecraft:pumpkin",
    "minecraft:melon",
    "minecraft:brown_mushroom",
    "minecraft:red_mushroom",
    "minecraft:bone_block",
    "minecraft:oak_leaves",
    "minecraft:jungle_leaves",
    "minecraft:dirt",
    "minecraft:sand",
    "minecraft:cobblestone",
    "minecraft:redstone_ore",
    "minecraft:gold_ore",
    "iceandfire:silver_ore",
    "minecraft:copper_ore",
    "minecraft:diamond_ore",
    "minecraft:emerald_ore",
    "iceandfire:sapphire_ore",
    "minecraft:amethyst_cluster",
];

/// The blocks the generator writes, resolved when the mod registers.
#[derive(Debug)]
pub struct HiveKeys(HashMap<&'static str, BlockKey>);

impl HiveKeys {
    pub fn resolve(r: &mut dyn Registrar) -> HiveKeys {
        HiveKeys(BLOCKS.iter().map(|id| (*id, r.block_key(id))).collect())
    }
}

/// The middles of starts found in this session whose middle's chunk isn't built yet: they count
/// for the next start as hives in the register do (the original asks the register at once).
static CLAIMS: LazyLock<Mutex<Vec<[i32; 3]>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// The world closed: its claims go.
pub fn forget_claims() {
    CLAIMS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

fn d2(a: [i32; 3], b: [i32; 3]) -> i64 {
    (0..3).map(|k| ((a[k] - b[k]) as i64).pow(2)).sum()
}

/// `WorldGenMyrmexHive` as a structure of its own (desert or jungle), with a start in every chunk
/// of its biomes that rolls the chance itself.
pub struct MyrmexHives {
    pub jungle: bool,
    pub keys: Arc<HiveKeys>,
}

impl StructureType for MyrmexHives {
    /// `place`: one chunk in 150, far from spawn, at the chunk's corner on the surface, not over a
    /// fluid and with no hive near; the middle 20 below the surface plus up to 9 (at least y 15).
    /// The layout is drawn here once, dry, for the heights the shafts climb to.
    fn find_generation_point(&self, cx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        if cx.random().next_int_bound(CHANCE) != 0 {
            return None;
        }
        let c = cx.chunk();
        let (x, z) = (c.x * 16, c.z * 16);
        if (x as i64).pow(2) + (z as i64).pow(2) < SPAWN_DISTANCE * SPAWN_DISTANCE {
            return None;
        }
        let y = cx.base_height(x, z, HeightmapType::WorldSurfaceWg);
        if matches!(cx.noise_column(x, z).get(y - 1), NoiseBlock::Water | NoiseBlock::Lava) {
            return None;
        }
        // Vanilla checks the biome after this: a start it would turn down claims nothing.
        if !cx.column_has_valid_biome(x, z, y, y) {
            return None;
        }
        let down = (y - 20 + cx.random().next_int_bound(10)).max(15);
        let center = [x, down, z];
        let seed = cx.random().next_long() as u64;
        let uuid = ((mix(seed ^ 0x4849_5645) as u128) << 64) | mix(seed ^ 0x5555_4944) as u128;
        let pos = [x, y, z];
        {
            let mut claims = CLAIMS.lock().unwrap_or_else(|p| p.into_inner());
            let reach = (APART + HIVE_RADIUS) as i64;
            if claims.iter().any(|m| *m != center && d2(*m, pos) <= reach * reach)
                || crate::creature::myrmex::hive::near_any(DIMENSION, pos, APART, uuid)
            {
                return None;
            }
            if !claims.contains(&center) {
                claims.push(center);
            }
        }
        let mut dry = Dry { cx, surfaces: BTreeMap::new() };
        let (_, garrison, _) = full_hive(&mut dry, seed, self.jungle, uuid, center, true);
        let piece = HivePiece {
            chunk: [c.x, c.z],
            center,
            surface: y,
            seed,
            jungle: self.jungle,
            uuid,
            surfaces: dry.surfaces,
            garrison,
            keys: self.keys.clone(),
        };
        Some(FoundStructure { position: pos, pieces: vec![Arc::new(piece)] })
    }

    fn load_piece(&self, _metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        let ints = |k: &str| match tag.get(&k.into()) {
            Some(Tag::IntArray(v)) => Ok(v.clone()),
            _ => Err(StructureError(format!("myrmex hive: missing {k}"))),
        };
        let long = |k: &str| match tag.get(&k.into()) {
            Some(Tag::Long(v)) => Ok(*v as u64),
            _ => Err(StructureError(format!("myrmex hive: missing {k}"))),
        };
        let h = ints("hive")?;
        let g = ints("garrison")?;
        let f = ints("surfaces")?;
        if h.len() < 7 || g.len() < 3 || f.len() % 3 != 0 {
            return Err(StructureError("myrmex hive: bad data".into()));
        }
        Ok(Arc::new(HivePiece {
            chunk: [h[0], h[1]],
            center: [h[2], h[3], h[4]],
            surface: h[5],
            jungle: h[6] != 0,
            seed: long("seed")?,
            uuid: ((long("uuid_hi")? as u128) << 64) | long("uuid_lo")? as u128,
            garrison: [g[0], g[1], g[2]],
            surfaces: f.chunks(3).map(|c| ((c[0], c[1]), c[2])).collect(),
            keys: self.keys.clone(),
        }))
    }
}

/// One hive: the nine chunks round its middle's, which the original's writes reach.
#[derive(Debug)]
struct HivePiece {
    chunk: [i32; 2],
    center: [i32; 3],
    surface: i32,
    seed: u64,
    jungle: bool,
    uuid: u128,
    /// The surface by column where the shafts asked for it, from the start's dry pass.
    surfaces: BTreeMap<(i32, i32), i32>,
    garrison: [i32; 3],
    keys: Arc<HiveKeys>,
}

impl StructurePiece for HivePiece {
    fn bounding_box(&self) -> BoundingBox {
        let (x0, z0) = ((self.chunk[0] - 1) * 16, (self.chunk[1] - 1) * 16);
        let top = self.surfaces.values().copied().fold(self.surface, i32::max) + 16;
        BoundingBox::new([x0, self.center[1] - 16, z0], [x0 + 47, top, z0 + 47])
    }

    /// The whole hive, built again in memory, written where it falls in this chunk; from the
    /// middle's chunk also the garrison on the ground under the middle and the hive's entry in
    /// the register.
    fn post_process(&self, cx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let chunk = cx.chunk_box();
        let region = self.bounding_box();
        let mut w = ChunkWorld {
            cx: RefCell::new(cx),
            keys: &self.keys,
            states: HashMap::new(),
            overlay: HashMap::new(),
            region,
            chunk,
            surfaces: &self.surfaces,
        };
        let (hive, _, ground) = full_hive(&mut w, self.seed, self.jungle, self.uuid, self.center, false);
        let inside = |p: [i32; 3]| p[0] >= chunk.min[0] && p[0] <= chunk.max[0] && p[2] >= chunk.min[2] && p[2] <= chunk.max[2];
        if !inside(self.center) {
            return Ok(());
        }
        let cx = w.cx.into_inner();
        let tags = [format!("iaf_variant_{}", self.jungle as u8), format!("iaf_hive_{:032x}", self.uuid)];
        let at = [ground[0] as f64 + 0.5, ground[1] as f64 + 1.0, ground[2] as f64 + 0.5];
        let mut spawn = |kind: &str| {
            let mut nbt = Compound::new();
            nbt.insert("id".into(), Tag::String(kind.into()));
            nbt.insert("Pos".into(), Tag::List(at.iter().map(|v| Tag::Double(v.to_bits())).collect()));
            nbt.insert("Tags".into(), Tag::List(tags.iter().map(|t| Tag::String(t.as_str().into())).collect()));
            cx.entity(nbt);
        };
        spawn("iceandfire:myrmex_queen");
        for (n, kind) in self.garrison.iter().zip(["iceandfire:myrmex_worker", "iceandfire:myrmex_soldier", "iceandfire:myrmex_sentinel"]) {
            for _ in 0..*n {
                spawn(kind);
            }
        }
        crate::creature::myrmex::hive::add_later(DIMENSION, hive);
        CLAIMS.lock().unwrap_or_else(|p| p.into_inner()).retain(|m| *m != self.center);
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        let h = vec![self.chunk[0], self.chunk[1], self.center[0], self.center[1], self.center[2], self.surface, self.jungle as i32];
        tag.insert("hive".into(), Tag::IntArray(h));
        tag.insert("seed".into(), Tag::Long(self.seed as i64));
        tag.insert("uuid_hi".into(), Tag::Long((self.uuid >> 64) as u64 as i64));
        tag.insert("uuid_lo".into(), Tag::Long(self.uuid as u64 as i64));
        tag.insert("garrison".into(), Tag::IntArray(self.garrison.to_vec()));
        tag.insert("surfaces".into(), Tag::IntArray(self.surfaces.iter().flat_map(|((x, z), h)| [*x, *z, *h]).collect()));
    }
}

/// The start's dry pass: the surface from the noise (`getBaseHeight`, kept for the chunks), and
/// nothing else read or written.
struct Dry<'c> {
    cx: &'c mut dyn GenerationContext,
    surfaces: BTreeMap<(i32, i32), i32>,
}

impl World for Dry<'_> {
    fn block(&self, _pos: [i32; 3]) -> String {
        "minecraft:stone".into()
    }
    fn occludes(&self, _pos: [i32; 3]) -> bool {
        true
    }
    fn set(&mut self, _pos: [i32; 3], _state: &str) {}
    fn surface(&mut self, x: i32, z: i32) -> i32 {
        if let Some(h) = self.surfaces.get(&(x, z)) {
            return *h;
        }
        let h = self.cx.base_height(x, z, HeightmapType::WorldSurfaceWg);
        self.surfaces.insert((x, z), h);
        h
    }
    fn sky(&self, _pos: [i32; 3]) -> bool {
        false
    }
    /// The trees of the chunks round it aren't known when the start is found: no shaft stops at
    /// a log.
    fn is_log(&self, _pos: [i32; 3]) -> bool {
        false
    }
    fn loot(&mut self, _pos: [i32; 3], _table: &str, _seed: i64) {}
}

/// One chunk's pass: the hive's writes in the nine chunks are kept (later reads see them, as the
/// original's region does), those in this chunk also go to the world, and those outside the
/// nine are dropped (`ensureCanWrite`).
struct ChunkWorld<'a, 'c> {
    cx: RefCell<&'c mut dyn PieceContext>,
    keys: &'a HiveKeys,
    states: HashMap<String, Option<BlockState>>,
    overlay: HashMap<[i32; 3], BlockState>,
    region: BoundingBox,
    chunk: BoundingBox,
    surfaces: &'a BTreeMap<(i32, i32), i32>,
}

impl ChunkWorld<'_, '_> {
    fn in_region(&self, p: [i32; 3]) -> bool {
        p[0] >= self.region.min[0] && p[0] <= self.region.max[0] && p[2] >= self.region.min[2] && p[2] <= self.region.max[2]
    }

    fn in_chunk(&self, p: [i32; 3]) -> bool {
        p[0] >= self.chunk.min[0]
            && p[0] <= self.chunk.max[0]
            && p[2] >= self.chunk.min[2]
            && p[2] <= self.chunk.max[2]
            && p[1] >= self.chunk.min[1]
            && p[1] <= self.chunk.max[1]
    }

    fn read(&self, p: [i32; 3]) -> Option<BlockState> {
        if let Some(s) = self.overlay.get(&p) {
            return Some(*s);
        }
        self.cx.borrow_mut().block(p)
    }

    fn name(&self, s: BlockState) -> String {
        self.cx.borrow().metadata().name(s.block()).map(str::to_string).unwrap_or_default()
    }

    /// `id[key=value,...]` as a state, resolved once per pass.
    fn resolve(&mut self, state: &str) -> Option<BlockState> {
        if let Some(s) = self.states.get(state) {
            return *s;
        }
        let (id, props) = match state.split_once('[') {
            Some((id, rest)) => (id, rest.trim_end_matches(']')),
            None => (state, ""),
        };
        let pairs: Vec<(&str, &str)> = props.split(',').filter_map(|kv| kv.split_once('=')).collect();
        let resolved = self.keys.0.get(id).map(|key| {
            let cx = self.cx.borrow();
            if pairs.is_empty() { cx.state(*key) } else { cx.state_with(*key, &pairs) }
        });
        self.states.insert(state.to_string(), resolved);
        resolved
    }
}

impl World for ChunkWorld<'_, '_> {
    fn block(&self, pos: [i32; 3]) -> String {
        match self.read(pos) {
            Some(s) => self.name(s),
            None => "minecraft:stone".into(),
        }
    }

    fn occludes(&self, pos: [i32; 3]) -> bool {
        match self.read(pos) {
            Some(s) => self.cx.borrow().solid_render(s),
            None => true,
        }
    }

    fn set(&mut self, pos: [i32; 3], state: &str) {
        if !self.in_region(pos) {
            return;
        }
        let Some(s) = self.resolve(state) else { return };
        self.overlay.insert(pos, s);
        if self.in_chunk(pos) {
            self.cx.borrow_mut().set_block(pos, s);
        }
    }

    fn surface(&mut self, x: i32, z: i32) -> i32 {
        match self.surfaces.get(&(x, z)) {
            Some(h) => *h,
            None => self.cx.borrow_mut().height(HeightmapType::WorldSurfaceWg, x, z).unwrap_or(i32::MIN),
        }
    }

    /// `canSeeSkyFromBelowWater`, by the heightmap as the chunk stands.
    fn sky(&self, pos: [i32; 3]) -> bool {
        self.cx.borrow_mut().height(HeightmapType::WorldSurfaceWg, pos[0], pos[2]).is_some_and(|h| pos[1] >= h)
    }

    fn is_log(&self, _pos: [i32; 3]) -> bool {
        false
    }

    fn loot(&mut self, pos: [i32; 3], table: &str, seed: i64) {
        if !self.in_chunk(pos) || !self.in_region(pos) {
            return;
        }
        let cocoon = self.overlay.get(&pos).map(|s| self.name(*s)).is_some_and(|n| n.ends_with("_myrmex_cocoon"));
        let mut nbt = Compound::new();
        let id = if cocoon { crate::creature::myrmex::blocks::COCOON_TYPE } else { "minecraft:chest" };
        nbt.insert("id".into(), Tag::String(id.into()));
        nbt.insert("LootTable".into(), Tag::String(table.into()));
        nbt.insert("LootTableSeed".into(), Tag::Long(seed));
        self.cx.borrow_mut().block_entity(pos, nbt);
    }
}
