//! Dragon caves (`WorldGenDragonCave` with `WorldGenFireDragonCave`, `WorldGenIceDragonCave`
//! and `WorldGenLightningDragonCave`, and `WorldGenCaveStalactites`): deep under the land, a
//! lair walled in the dragon's scorched, frozen or cracked stone veined with ore, its hoard on
//! the floor, stalactites hanging from its roof, and an old dragon asleep in it.
//!
//! As the roosts ([`super::roost`]), a structure of the mod's own type, laid out when its start
//! is found (its spheres, its stalactites, its dragon) and drawn a chunk at a time; what Ice
//! and Fire rolls per block (the hollow's ragged edge, ore or stone, gold or nothing) is a hash
//! of the cave's seed and the position, the same in every chunk.
use super::util::{add, d2, hash, unit, HORIZONTALS};
use mod_api::{
    BlockKey, BlockMetadata, BlockState, BoundingBox, Compound, FoundStructure, GenerationContext,
    HeightmapType, PieceContext, Registrar, StateConstraint, StructureError, StructurePiece,
    StructureType, Tag,
};
use std::collections::HashSet;
use std::sync::Arc;

/// Fire, ice and lightning, in `DragonKind` order.
const KINDS: [&str; 3] = ["fire", "ice", "lightning"];
/// `dangerousWorldGenDistanceLimit`.
const SPAWN_DISTANCE: i64 = 800;
/// `oreToStoneRatioForDragonCaves`: one block in this and one of the shell is ore.
const ORE_RATIO: u64 = 45;
/// `dragonDenGoldAmount`.
const GOLD_AMOUNT: u64 = 4;

/// `iceandfire:dragon_cave_common_ores`, `_uncommon_ores`, `_rare_ores` and each kind's own.
const COMMON: &[&str] = &["minecraft:coal_ore", "minecraft:copper_ore", "minecraft:iron_ore"];
const UNCOMMON: &[&str] = &["minecraft:lapis_ore", "minecraft:redstone_ore", "minecraft:gold_ore", "iceandfire:silver_ore"];
const RARE: &[&str] = &["minecraft:diamond_ore", "minecraft:emerald_ore"];
const KIND_ORES: [&[&str]; 3] = [&["minecraft:emerald_ore"], &["iceandfire:sapphire_ore"], &["minecraft:budding_amethyst"]];
/// `PALETTE_BLOCK1` and `PALETTE_BLOCK2`, also the stalactites' block (the first).
const PALETTE: [[&str; 2]; 3] = [
    ["iceandfire:chared_stone", "iceandfire:chared_cobblestone"],
    ["iceandfire:frozen_stone", "iceandfire:frozen_cobblestone"],
    ["iceandfire:crackled_stone", "iceandfire:crackled_cobblestone"],
];
/// `WorldGenCaveStalactites`' height.
const STALACTITE: [i32; 3] = [3, 3, 6];
const TREASURE: [&str; 3] = ["iceandfire:gold_pile", "iceandfire:silver_pile", "iceandfire:copper_pile"];
/// What a hoard lies on: `#minecraft:base_stone_overworld` and the dragon environment blocks.
const FLOOR: &[&str] = &[
    "minecraft:stone", "minecraft:granite", "minecraft:diorite", "minecraft:andesite", "minecraft:tuff", "minecraft:deepslate",
    "iceandfire:chared_cobblestone", "iceandfire:chared_dirt", "iceandfire:chared_dirt_path", "iceandfire:chared_grass",
    "iceandfire:chared_gravel", "iceandfire:chared_stone", "iceandfire:frozen_cobblestone", "iceandfire:frozen_dirt",
    "iceandfire:frozen_dirt_path", "iceandfire:frozen_grass", "iceandfire:frozen_gravel", "iceandfire:frozen_stone",
    "iceandfire:frozen_splinters", "iceandfire:crackled_cobblestone", "iceandfire:crackled_dirt",
    "iceandfire:crackled_dirt_path", "iceandfire:crackled_grass", "iceandfire:crackled_stone",
];

const HOLLOW: u64 = 21;
const ORE: u64 = 22;
const HOARD: u64 = 23;

/// The blocks of the caves, resolved when the mod registers.
pub struct Keys {
    palette: [[BlockKey; 2]; 3],
    common: Vec<BlockKey>,
    uncommon: Vec<BlockKey>,
    rare: Vec<BlockKey>,
    kind_ores: [Vec<BlockKey>; 3],
    floor: HashSet<BlockKey>,
    treasure: [BlockKey; 3],
    chest: BlockKey,
    air: BlockKey,
    bedrock: BlockKey,
}

fn keys_of(r: &mut dyn Registrar, ids: &[&str]) -> Vec<BlockKey> {
    ids.iter().map(|id| r.block_key(id)).collect()
}

impl Keys {
    pub fn resolve(r: &mut dyn Registrar) -> Keys {
        Keys {
            palette: PALETTE.map(|[a, b]| [r.block_key(a), r.block_key(b)]),
            common: keys_of(r, COMMON),
            uncommon: keys_of(r, UNCOMMON),
            rare: keys_of(r, RARE),
            kind_ores: KIND_ORES.map(|ids| keys_of(r, ids)),
            floor: keys_of(r, FLOOR).into_iter().collect(),
            treasure: TREASURE.map(|t| r.block_key(t)),
            chest: r.block_key("minecraft:chest"),
            air: r.block_key("minecraft:air"),
            bedrock: r.block_key("minecraft:bedrock"),
        }
    }
}

#[derive(Debug)]
struct States {
    palette: [BlockState; 2],
    common: Vec<BlockState>,
    uncommon: Vec<BlockState>,
    rare: Vec<BlockState>,
    kind_ores: Vec<BlockState>,
    treasure: Vec<BlockState>,
    chest: [BlockState; 3],
    air: BlockState,
    floor: HashSet<BlockKey>,
    bedrock: BlockKey,
}

impl States {
    fn resolve(keys: &Keys, kind: usize, metadata: &dyn BlockMetadata) -> Result<States, StructureError> {
        let of = |key: BlockKey, c: &[StateConstraint]| {
            BlockState::of(metadata, key, c).map_err(|e| StructureError(format!("cave block: {e:?}")))
        };
        let all = |keys: &[BlockKey]| keys.iter().map(|k| of(*k, &[])).collect::<Result<Vec<_>, _>>();
        let mut treasure = Vec::new();
        for layers in 1..=8 {
            treasure.push(of(keys.treasure[kind], &[StateConstraint::new("layers", layers.to_string())])?);
        }
        let facing = |f: &str| of(keys.chest, &[StateConstraint::new("facing", f)]);
        Ok(States {
            palette: [of(keys.palette[kind][0], &[])?, of(keys.palette[kind][1], &[])?],
            common: all(&keys.common)?,
            uncommon: all(&keys.uncommon)?,
            rare: all(&keys.rare)?,
            kind_ores: all(&keys.kind_ores[kind])?,
            treasure,
            chest: [facing("north")?, facing("east")?, facing("south")?],
            air: of(keys.air, &[])?,
            floor: keys.floor.clone(),
            bedrock: keys.bedrock,
        })
    }
}

/// One of the cave's spheres: Ice and Fire's `getAllInCutOffSphereMutable` (`r` round its
/// centre, `cut` blocks up and down) less its hollow, `getAllInRandomlyDistributedRangeYCutOffSphereMutable`
/// (`r - 2` round, always within three quarters of that, ragged beyond, half as high).
#[derive(Clone, Copy, Debug)]
struct Sphere {
    c: [i32; 3],
    r: i32,
    cut: i32,
}

impl Sphere {
    fn shell(&self, p: [i32; 3]) -> bool {
        let dy = p[1] - self.c[1];
        dy >= -self.cut && dy <= self.cut && d2(p, self.c) <= (self.r * self.r) as i64
    }

    fn hollow(&self, p: [i32; 3], seed: u64, index: usize) -> bool {
        let max = self.r - 2;
        if max <= 0 {
            return false;
        }
        let min = (max as f32 * 0.75) as i32;
        let cut = max / 2;
        let dy = p[1] - self.c[1];
        if dy < -cut || dy > cut {
            return false;
        }
        let d = d2(p, self.c) as f64;
        let (max2, min2) = ((max * max) as f64, (min * min) as f64);
        if d <= min2 {
            return true;
        }
        if d > max2 {
            return false;
        }
        let u = unit(hash(seed, p, HOLLOW + index as u64)) as f32;
        d <= max2 * u.clamp(min as f32 / max as f32, 1.0) as f64
    }
}

pub struct Cave {
    pub keys: Arc<Keys>,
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

impl StructureType for Cave {
    fn find_generation_point(&self, cx: &mut dyn GenerationContext) -> Option<FoundStructure> {
        let kind = config_kind(&cx.config())?;
        let c = cx.chunk();
        let (ox, oz) = (c.x * 16 + 8, c.z * 16 + 8);
        if (ox as i64).pow(2) + (oz as i64).pow(2) < SPAWN_DISTANCE * SPAWN_DISTANCE {
            return None;
        }
        // Under the ocean floor of the area, and never above 40 (Ice and Fire samples 20 by 20
        // blocks from its origin; here a grid of them).
        let mut floor = 40;
        for k in (0..20).step_by(5) {
            for l in (0..20).step_by(5) {
                floor = floor.min(cx.base_height(c.x * 16 + k, c.z * 16 + l, HeightmapType::OceanFloorWg));
            }
        }
        let (male, age, extra, deeper, variant, seed, spheres_more) = {
            let r = cx.random();
            let male = r.next_boolean();
            let age = 75 + r.next_int_bound(50);
            let extra = r.next_int_bound(4);
            let deeper = r.next_int_bound(30);
            let variant = r.next_int_bound(4);
            let seed = r.next_long() as u64;
            let more = r.next_int_bound(2);
            (male, age, extra, deeper, variant, seed, more)
        };
        let y = floor - 20 - deeper;
        if y < cx.min_y() + 20 {
            return None;
        }
        let center = [ox, y, oz];
        let radius = (age as f32 * 0.2) as i32 + extra;
        let mut spheres = vec![Sphere { c: center, r: radius, cut: radius / 2 }];
        let mut stalactites = Vec::new();
        {
            let r = cx.random();
            for _ in 0..3 + spheres_more {
                let dir = r.next_int_bound(3) as usize;
                let sr = 2 * (radius as f32 / 3.0) as i32 + r.next_int_bound(8);
                spheres.push(Sphere { c: add(center, HORIZONTALS[dir], radius - 2), r: sr, cut: sr });
            }
            for s in &spheres {
                for _ in 0..15 + r.next_int_bound(10) {
                    let at = [
                        s.c[0] + r.next_int_bound(s.r) - s.r / 2,
                        s.c[1] + s.r / 2 - 1,
                        s.c[2] + r.next_int_bound(s.r) - s.r / 2,
                    ];
                    stalactites.push((at, STALACTITE[kind] + r.next_int_bound(3)));
                }
            }
        }
        let states = States::resolve(&self.keys, kind, cx.metadata()).ok()?;
        // The start stands at the land above the cave: the biome it asks for is the land's, as Ice
        // and Fire's biome modifier chose the chunk by its biome.
        let surface = cx.base_height(ox, oz, HeightmapType::WorldSurfaceWg);
        let piece = CavePiece { kind, center, male, variant, age, seed, spheres, stalactites, states };
        Some(FoundStructure { position: [ox, surface, oz], pieces: vec![Arc::new(piece)] })
    }

    fn load_piece(&self, metadata: &dyn BlockMetadata, tag: &Compound) -> Result<Arc<dyn StructurePiece>, StructureError> {
        let int = |k: &str| match tag.get(&k.into()) {
            Some(Tag::Int(v)) => Ok(*v),
            Some(Tag::Byte(v)) => Ok(*v as i32),
            _ => Err(StructureError(format!("cave: missing {k}"))),
        };
        let ints = |k: &str| match tag.get(&k.into()) {
            Some(Tag::IntArray(v)) => Ok(v.clone()),
            _ => Err(StructureError(format!("cave: missing {k}"))),
        };
        let center = ints("center")?;
        if center.len() != 3 {
            return Err(StructureError("cave: bad center".into()));
        }
        let seed = match tag.get(&"seed".into()) {
            Some(Tag::Long(v)) => *v as u64,
            _ => return Err(StructureError("cave: missing seed".into())),
        };
        let kind = int("kind")?.clamp(0, 2) as usize;
        let spheres = ints("spheres")?.chunks_exact(5).map(|s| Sphere { c: [s[0], s[1], s[2]], r: s[3], cut: s[4] }).collect();
        let stalactites = ints("stalactites")?.chunks_exact(4).map(|s| ([s[0], s[1], s[2]], s[3])).collect();
        Ok(Arc::new(CavePiece {
            kind,
            center: [center[0], center[1], center[2]],
            male: int("male")? != 0,
            variant: int("variant")?,
            age: int("age")?,
            seed,
            spheres,
            stalactites,
            states: States::resolve(&self.keys, kind, metadata)?,
        }))
    }
}

#[derive(Debug)]
struct CavePiece {
    kind: usize,
    center: [i32; 3],
    male: bool,
    variant: i32,
    age: i32,
    seed: u64,
    spheres: Vec<Sphere>,
    stalactites: Vec<([i32; 3], i32)>,
    states: States,
}

impl CavePiece {
    fn hollow(&self, p: [i32; 3]) -> bool {
        self.spheres.iter().enumerate().any(|(i, s)| s.hollow(p, self.seed, i))
    }

    fn shell(&self, p: [i32; 3]) -> bool {
        self.spheres.iter().any(|s| s.shell(p))
    }

    /// `createShell`: the kind's two stones, one block in `ORE_RATIO + 1` an ore, half of
    /// those the kind's own and the rest rare (15%), uncommon (30%) or common.
    fn shell_block(&self, p: [i32; 3]) -> BlockState {
        let s = &self.states;
        let h = hash(self.seed, p, ORE);
        if h % (ORE_RATIO + 1) == 0 {
            let pick = |list: &Vec<BlockState>| (!list.is_empty()).then(|| list[((h >> 24) % list.len() as u64) as usize]);
            let ore = if (h >> 8) & 1 == 0 {
                pick(&s.kind_ores)
            } else {
                let chance = unit(mix_bits(h));
                if chance <= 0.15 {
                    pick(&s.rare)
                } else if chance <= 0.45 {
                    pick(&s.uncommon)
                } else {
                    pick(&s.common)
                }
            };
            if let Some(ore) = ore {
                return ore;
            }
        }
        s.palette[((h >> 40) & 1) as usize]
    }

    /// `setGoldPile`: on the floor, gold (or silver, or copper) in one block of
    /// `dragonDenGoldAmount` (twice that for a female) of 59 in 99, and a chest in one of 99.
    fn hoard(&self, cx: &mut dyn PieceContext, p: [i32; 3]) {
        let s = &self.states;
        let h = hash(self.seed, p, HOARD);
        let chance = h % 99 + 1;
        if chance < 60 {
            let gold = GOLD_AMOUNT * if self.male { 1 } else { 2 };
            if (h >> 16) % gold == 0 {
                cx.set_block(p, s.treasure[((h >> 32) % 7) as usize]);
            }
        } else if chance == 61 && cx.set_block(p, s.chest[((h >> 16) % 3) as usize]) {
            let mut nbt = Compound::new();
            nbt.insert("id".into(), Tag::String("minecraft:chest".into()));
            let sex = if self.male { "male" } else { "female" };
            let table = format!("iceandfire:chest/{}_dragon_{sex}_cave", KINDS[self.kind]);
            nbt.insert("LootTable".into(), Tag::String(table.as_str().into()));
            nbt.insert("LootTableSeed".into(), Tag::Long(h as i64));
            cx.block_entity(p, nbt);
        }
    }

    /// `createDragon`: an old dragon of 75 to 124 days, asleep at the cave's heart, at home here
    /// and not ageing.
    fn dragon(&self, cx: &mut dyn PieceContext) {
        let o = self.center;
        let mut nbt = Compound::new();
        let id = format!("iceandfire:{}_dragon", KINDS[self.kind]);
        nbt.insert("id".into(), Tag::String(id.as_str().into()));
        let pos = [o[0] as f64 + 0.5, o[1] as f64 + 0.5, o[2] as f64 + 0.5];
        nbt.insert("Pos".into(), Tag::List(pos.iter().map(|v| Tag::Double(v.to_bits())).collect()));
        let yaw = (self.seed % 360) as f32;
        nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(yaw.to_bits()), Tag::Float(0f32.to_bits())]));
        nbt.insert("PersistenceRequired".into(), Tag::Byte(1));
        let tags = [
            format!("iaf_age_{}", self.age),
            format!("iaf_male_{}", self.male as u8),
            format!("iaf_variant_{}", self.variant),
            "iaf_ageless".to_owned(),
            // `createDragon` gives it a `homePos` but not `hasHomePosition`: it never looks for home.
            "iaf_sleep".to_owned(),
        ];
        nbt.insert("Tags".into(), Tag::List(tags.iter().map(|t| Tag::String(t.as_str().into())).collect()));
        cx.entity(nbt);
    }
}

fn mix_bits(h: u64) -> u64 {
    super::util::mix(h ^ 0x5851_F42D_4C95_7F2D)
}

impl StructurePiece for CavePiece {
    fn bounding_box(&self) -> BoundingBox {
        let mut min = self.center;
        let mut max = self.center;
        for s in &self.spheres {
            for i in 0..3 {
                let r = if i == 1 { s.cut } else { s.r };
                min[i] = min[i].min(s.c[i] - r - 1);
                max[i] = max[i].max(s.c[i] + r + 1);
            }
        }
        BoundingBox::new(min, max)
    }

    fn post_process(&self, cx: &mut dyn PieceContext) -> Result<(), StructureError> {
        let chunk = cx.chunk_box();
        let bb = self.bounding_box();
        let (x0, x1) = (chunk.min[0].max(bb.min[0]), chunk.max[0].min(bb.max[0]));
        let (z0, z1) = (chunk.min[2].max(bb.min[2]), chunk.max[2].min(bb.max[2]));
        let s = &self.states;
        // `createShell` and `hollowOut`.
        for x in x0..=x1 {
            for z in z0..=z1 {
                for y in bb.min[1]..=bb.max[1] {
                    let p = [x, y, z];
                    if self.hollow(p) {
                        cx.set_block(p, s.air);
                    } else if self.shell(p) && cx.block(p).is_some_and(|b| b.block() != s.bedrock) {
                        let block = self.shell_block(p);
                        cx.set_block(p, block);
                    }
                }
            }
        }
        // `decorateCave`: the stalactites, then the hoard on the floor below the cave's middle.
        for (at, height) in &self.stalactites {
            if at[0] < chunk.min[0] - 1 || at[0] > chunk.max[0] + 1 || at[2] < chunk.min[2] - 1 || at[2] > chunk.max[2] + 1 {
                continue;
            }
            for i in 0..*height {
                let p = [at[0], at[1] - i, at[2]];
                if i < height / 2 {
                    for d in HORIZONTALS {
                        cx.set_block(add(p, d, 1), s.palette[0]);
                    }
                }
                cx.set_block(p, s.palette[0]);
            }
        }
        for x in x0..=x1 {
            for z in z0..=z1 {
                for y in bb.min[1] + 1..self.center[1] {
                    let p = [x, y, z];
                    if !self.hollow(p) {
                        continue;
                    }
                    let on_floor = cx.block([x, y - 1, z]).is_some_and(|b| s.floor.contains(&b.block()));
                    let free = cx.block(p).is_some_and(|b| cx.is_air(b));
                    if on_floor && free {
                        self.hoard(cx, p);
                    }
                }
            }
        }
        if chunk.is_inside(self.center) {
            self.dragon(cx);
        }
        Ok(())
    }

    fn add_additional_save_data(&self, tag: &mut Compound) {
        tag.insert("kind".into(), Tag::Byte(self.kind as i8));
        tag.insert("center".into(), Tag::IntArray(self.center.to_vec()));
        tag.insert("male".into(), Tag::Byte(self.male as i8));
        tag.insert("variant".into(), Tag::Int(self.variant));
        tag.insert("age".into(), Tag::Int(self.age));
        tag.insert("seed".into(), Tag::Long(self.seed as i64));
        let spheres = self.spheres.iter().flat_map(|s| [s.c[0], s.c[1], s.c[2], s.r, s.cut]).collect();
        tag.insert("spheres".into(), Tag::IntArray(spheres));
        let stalactites = self.stalactites.iter().flat_map(|(a, h)| [a[0], a[1], a[2], *h]).collect();
        tag.insert("stalactites".into(), Tag::IntArray(stalactites));
    }
}
