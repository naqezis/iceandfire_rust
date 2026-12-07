//! Ice and Fire's `ModelDreadBeast`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [256, 128];

pub static PARTS: [PartDef; 28] = [
    PartDef { name: "Body", parent: -1, tex: [38, 45], mirror: false, inflate: 0.0, origin: [-4.0, -3.9, -6.5], size: [8.0, 10.0, 10.0] },
    PartDef { name: "LegL1", parent: 0, tex: [0, 54], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0] },
    PartDef { name: "LegL2", parent: 1, tex: [11, 54], mirror: true, inflate: 0.0, origin: [-1.01, 0.0, -1.6], size: [2.0, 6.0, 2.0] },
    PartDef { name: "LegR1", parent: 0, tex: [0, 54], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0] },
    PartDef { name: "LegR2", parent: 3, tex: [11, 54], mirror: false, inflate: 0.0, origin: [-1.01, 0.0, -1.6], size: [2.0, 6.0, 2.0] },
    PartDef { name: "pelt_2", parent: 0, tex: [91, 49], mirror: false, inflate: 0.0, origin: [-4.0, -3.4, 0.0], size: [8.0, 4.0, 9.0] },
    PartDef { name: "Neck1", parent: 0, tex: [0, 28], mirror: false, inflate: 0.0, origin: [-2.5, -2.0, -8.2], size: [5.0, 6.0, 8.0] },
    PartDef { name: "HeadBase", parent: 6, tex: [0, 15], mirror: false, inflate: 0.0, origin: [-3.5, -3.51, -4.6], size: [7.0, 6.0, 6.0] },
    PartDef { name: "EarR", parent: 7, tex: [3, 0], mirror: false, inflate: 0.0, origin: [-1.5, -1.1, -3.1], size: [3.0, 1.0, 4.0] },
    PartDef { name: "EarR2", parent: 8, tex: [5, 2], mirror: true, inflate: 0.0, origin: [-1.0, -1.1, -1.5], size: [2.0, 1.0, 2.0] },
    PartDef { name: "ChopsL", parent: 7, tex: [37, 0], mirror: true, inflate: 0.0, origin: [-1.0, -0.5, -3.6], size: [4.0, 2.0, 5.0] },
    PartDef { name: "EarL", parent: 7, tex: [3, 0], mirror: true, inflate: 0.0, origin: [-1.5, -1.1, -3.1], size: [3.0, 1.0, 4.0] },
    PartDef { name: "EarL2", parent: 11, tex: [5, 2], mirror: false, inflate: 0.0, origin: [-1.0, -1.1, -1.5], size: [2.0, 1.0, 2.0] },
    PartDef { name: "HeadFront", parent: 7, tex: [14, 2], mirror: false, inflate: 0.0, origin: [-1.5, -2.2, -5.4], size: [3.0, 4.0, 8.0] },
    PartDef { name: "Jaw", parent: 7, tex: [28, 9], mirror: false, inflate: 0.0, origin: [-2.0, -0.7, -5.9], size: [4.0, 3.0, 7.0] },
    PartDef { name: "ChopsR", parent: 7, tex: [37, 0], mirror: false, inflate: 0.0, origin: [-3.0, -0.5, -3.6], size: [4.0, 2.0, 5.0] },
    PartDef { name: "pelt_4", parent: 7, tex: [92, 49], mirror: false, inflate: 0.0, origin: [-3.0, -3.4, 0.0], size: [6.0, 4.0, 9.0] },
    PartDef { name: "pelt", parent: 0, tex: [90, 49], mirror: false, inflate: 0.0, origin: [-5.0, -3.4, 0.0], size: [10.0, 4.0, 9.0] },
    PartDef { name: "LowerBody", parent: 0, tex: [4, 69], mirror: false, inflate: 0.0, origin: [-3.0, -2.7, -0.1], size: [6.0, 8.0, 14.0] },
    PartDef { name: "BackLegR1", parent: 18, tex: [20, 52], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 8.0, 5.0] },
    PartDef { name: "BackLegR2", parent: 19, tex: [0, 44], mirror: true, inflate: 0.0, origin: [-1.01, 0.0, -0.3], size: [2.0, 8.0, 2.0] },
    PartDef { name: "Tail", parent: 18, tex: [50, 14], mirror: false, inflate: 0.0, origin: [-1.5, -1.0, 0.0], size: [3.0, 4.0, 7.0] },
    PartDef { name: "Tail2", parent: 21, tex: [81, 22], mirror: false, inflate: 0.0, origin: [-2.01, -1.7, -0.8], size: [4.0, 5.0, 8.0] },
    PartDef { name: "Tail3", parent: 22, tex: [69, 10], mirror: false, inflate: 0.0, origin: [-1.01, -2.1, 0.0], size: [2.0, 4.0, 7.0] },
    PartDef { name: "pelt_3", parent: 18, tex: [91, 49], mirror: false, inflate: 0.0, origin: [-4.0, -3.4, 0.0], size: [8.0, 4.0, 9.0] },
    PartDef { name: "BackLegL1", parent: 18, tex: [20, 52], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 8.0, 5.0] },
    PartDef { name: "BackLegL2", parent: 25, tex: [0, 44], mirror: false, inflate: 0.0, origin: [-1.01, 0.0, -0.3], size: [2.0, 8.0, 2.0] },
    PartDef { name: "pelt_1", parent: 0, tex: [90, 49], mirror: false, inflate: 0.0, origin: [-5.0, -3.4, 0.0], size: [10.0, 4.0, 9.0] },
];

pub static POSE: [Pose; 28] = [
    [0.0, 9.3, -6.0, 0.091106, 0.0, 0.0],
    [3.3, 2.0, -3.5, -0.091106, 0.0, 0.0],
    [0.0, 6.4, 0.1, 0.0, 0.0, 0.0],
    [-3.3, 2.0, -3.5, -0.091106, 0.0, 0.0],
    [0.0, 6.4, 0.1, 0.0, 0.0, 0.0],
    [0.0, -0.8, 3.6, 0.091106, 0.0, 0.0],
    [0.0, -0.8, -4.5, 0.36425, 0.0, 0.0],
    [0.0, 1.4, -8.6, -0.122173, 0.0, 0.0],
    [-3.3, -1.5, 0.9, -2.640683, 0.500909, -1.502554],
    [-0.3, 0.1, -2.9, 0.091106, 0.0, 0.0],
    [2.2, 1.6, -1.0, -2.595305, -0.819607, 0.956091],
    [3.3, -1.5, 0.9, -2.549752, -0.36425, 1.502554],
    [0.3, 0.1, -2.9, 0.091106, 0.0, 0.0],
    [0.0, -1.2, -5.1, -0.273144, 0.0, 0.0],
    [0.0, 1.5, -5.7, 0.273144, 0.0, -3.141593],
    [-2.2, 1.6, -1.0, -2.595305, 0.819607, -0.956091],
    [0.0, 1.4, -3.4, 0.318697, 0.0, 0.0],
    [0.0, 0.2, -5.4, 0.455356, 0.0, 0.0],
    [0.0, -0.5, 3.0, -0.136659, 0.0, 0.0],
    [2.5, -0.5, 9.3, 0.045553, 0.0, 0.0],
    [0.0, 7.5, 1.4, 0.0, 0.0, 0.0],
    [0.0, -1.6, 13.2, -0.956091, 0.0, 0.0],
    [0.0, 0.4, 6.0, 0.546288, 0.0, -0.091106],
    [0.0, 0.7, 5.7, -0.136659, 0.0, 0.0],
    [0.0, 0.4, 5.6, 0.318697, 0.0, 0.0],
    [-2.5, -0.5, 9.3, 0.045553, 0.0, 0.0],
    [0.0, 7.5, 1.4, 0.0, 0.0, 0.0],
    [0.0, -0.8, 0.6, 0.546288, 0.0, 0.0],
];

pub const BODY: usize = 0;
pub const LEGL1: usize = 1;
pub const LEGL2: usize = 2;
pub const LEGR1: usize = 3;
pub const LEGR2: usize = 4;
pub const PELT_2: usize = 5;
pub const NECK1: usize = 6;
pub const HEADBASE: usize = 7;
pub const EARR: usize = 8;
pub const EARR2: usize = 9;
pub const CHOPSL: usize = 10;
pub const EARL: usize = 11;
pub const EARL2: usize = 12;
pub const HEADFRONT: usize = 13;
pub const JAW: usize = 14;
pub const CHOPSR: usize = 15;
pub const PELT_4: usize = 16;
pub const PELT: usize = 17;
pub const LOWERBODY: usize = 18;
pub const BACKLEGR1: usize = 19;
pub const BACKLEGR2: usize = 20;
pub const TAIL: usize = 21;
pub const TAIL2: usize = 22;
pub const TAIL3: usize = 23;
pub const PELT_3: usize = 24;
pub const BACKLEGL1: usize = 25;
pub const BACKLEGL2: usize = 26;
pub const PELT_1: usize = 27;
