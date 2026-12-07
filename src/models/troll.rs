//! Ice and Fire's `ModelTroll`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [256, 128];

pub static PARTS: [PartDef; 33] = [
    PartDef { name: "body", parent: -1, tex: [88, 46], mirror: false, inflate: 0.0, origin: [-5.0, -7.0, -3.0], size: [10.0, 9.0, 8.0] },
    PartDef { name: "leftleg", parent: 0, tex: [0, 45], mirror: true, inflate: 0.0, origin: [-3.0, 1.0, -2.0], size: [6.0, 13.0, 6.0] },
    PartDef { name: "leftleg2", parent: 1, tex: [0, 15], mirror: true, inflate: 0.0, origin: [-3.0, 1.0, -2.0], size: [6.0, 15.0, 6.0] },
    PartDef { name: "upperBody", parent: 0, tex: [85, 21], mirror: false, inflate: 0.0, origin: [-6.0, -13.9, -4.1], size: [12.0, 14.0, 9.0] },
    PartDef { name: "head", parent: 3, tex: [90, 0], mirror: false, inflate: 0.0, origin: [-4.0, -8.0, -4.0], size: [8.0, 10.0, 8.0] },
    PartDef { name: "mouth", parent: 4, tex: [114, 0], mirror: false, inflate: 0.0, origin: [-2.5, -0.6, -4.6], size: [5.0, 3.0, 2.0] },
    PartDef { name: "jaw", parent: 4, tex: [40, 11], mirror: false, inflate: 0.0, origin: [-2.0, -0.6, -4.6], size: [4.0, 2.0, 6.0] },
    PartDef { name: "hornL", parent: 6, tex: [60, 101], mirror: true, inflate: 0.0, origin: [-1.5, -0.5, 0.0], size: [2.0, 2.0, 7.0] },
    PartDef { name: "hornL2", parent: 7, tex: [46, 90], mirror: true, inflate: 0.0, origin: [-1.01, -0.8, -0.0], size: [2.0, 2.0, 7.0] },
    PartDef { name: "hornR", parent: 6, tex: [60, 101], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, 0.0], size: [2.0, 2.0, 7.0] },
    PartDef { name: "hornR2", parent: 9, tex: [46, 90], mirror: true, inflate: 0.0, origin: [-0.01, -0.8, -0.0], size: [2.0, 2.0, 7.0] },
    PartDef { name: "teeth", parent: 6, tex: [39, 0], mirror: false, inflate: 0.0, origin: [-2.1, -3.6, -3.6], size: [4.0, 2.0, 6.0] },
    PartDef { name: "nose", parent: 4, tex: [114, 100], mirror: false, inflate: 0.0, origin: [-1.0, -0.6, -4.6], size: [2.0, 5.0, 2.0] },
    PartDef { name: "nose2", parent: 12, tex: [114, 120], mirror: false, inflate: 0.0, origin: [-1.5, -1.8, -1.6], size: [3.0, 4.0, 2.0] },
    PartDef { name: "leftarm", parent: 3, tex: [64, 0], mirror: true, inflate: 0.0, origin: [0.0, -2.0, -2.0], size: [6.0, 13.0, 7.0] },
    PartDef { name: "leftarm2", parent: 14, tex: [60, 24], mirror: true, inflate: 0.0, origin: [-2.0, -5.0, -1.7], size: [5.0, 16.0, 7.0] },
    PartDef { name: "rightarm", parent: 3, tex: [64, 0], mirror: false, inflate: 0.0, origin: [-6.0, -2.0, -2.0], size: [6.0, 13.0, 7.0] },
    PartDef { name: "rightarm2", parent: 16, tex: [60, 24], mirror: false, inflate: 0.0, origin: [-3.0, -5.0, -1.7], size: [5.0, 16.0, 7.0] },
    PartDef { name: "log1", parent: 17, tex: [10, 100], mirror: false, inflate: 0.0, origin: [-1.5, -17.9, -3.5], size: [6.0, 20.0, 6.0] },
    PartDef { name: "log2", parent: 18, tex: [10, 70], mirror: false, inflate: 0.0, origin: [-2.0, -6.9, -3.0], size: [7.0, 24.0, 6.0] },
    PartDef { name: "column", parent: 18, tex: [220, 28], mirror: false, inflate: 0.0, origin: [-1.5, -20.0, -2.5], size: [8.0, 42.0, 8.0] },
    PartDef { name: "top", parent: 20, tex: [177, 0], mirror: false, inflate: 0.0, origin: [-1.5, 20.0, -3.5], size: [10.0, 4.0, 10.0] },
    PartDef { name: "bottom", parent: 20, tex: [177, 0], mirror: false, inflate: 0.0, origin: [-1.5, -21.0, -3.5], size: [10.0, 4.0, 10.0] },
    PartDef { name: "handle", parent: 18, tex: [232, 80], mirror: false, inflate: 0.0, origin: [-1.5, -20.0, -1.5], size: [3.0, 42.0, 3.0] },
    PartDef { name: "blade1", parent: 23, tex: [186, 84], mirror: false, inflate: 0.0, origin: [-1.0, 12.0, 0.0], size: [2.0, 10.0, 10.0] },
    PartDef { name: "blade2_2", parent: 24, tex: [161, 99], mirror: false, inflate: 0.0, origin: [-1.0, -5.0, -6.0], size: [2.0, 5.0, 5.0] },
    PartDef { name: "blade2_1", parent: 23, tex: [189, 69], mirror: false, inflate: 0.0, origin: [-1.0, 2.0, -1.0], size: [2.0, 2.0, 6.0] },
    PartDef { name: "block", parent: 23, tex: [182, 19], mirror: false, inflate: 0.0, origin: [-2.0, 11.0, -8.0], size: [4.0, 10.0, 15.0] },
    PartDef { name: "blade2", parent: 23, tex: [186, 66], mirror: false, inflate: 0.0, origin: [-1.0, 1.0, -1.0], size: [2.0, 2.0, 9.0] },
    PartDef { name: "chest", parent: 3, tex: [93, 29], mirror: false, inflate: 0.0, origin: [-5.0, -2.0, -4.8], size: [10.0, 6.0, 2.0] },
    PartDef { name: "rightleg", parent: 0, tex: [0, 45], mirror: false, inflate: 0.0, origin: [-3.0, 1.0, -2.0], size: [6.0, 13.0, 6.0] },
    PartDef { name: "rightleg2", parent: 30, tex: [0, 15], mirror: false, inflate: 0.0, origin: [-3.0, 1.0, -2.0], size: [6.0, 15.0, 6.0] },
    PartDef { name: "loin", parent: 0, tex: [50, 56], mirror: false, inflate: 0.0, origin: [-5.5, 0.0, -3.5], size: [11.0, 13.0, 9.0] },
];

pub static POSE: [Pose; 33] = [
    [0.0, -2.4, 0.0, 0.0, 0.0, 0.0],
    [4.0, 1.2, 1.0, -0.261799, 0.0, -0.087266],
    [0.0, 9.6, -0.2, 0.349066, 0.0, 0.087266],
    [0.0, -6.0, 1.3, 0.318697, 0.0, 0.0],
    [0.0, -15.8, -1.0, -0.182038, 0.0, 0.0],
    [0.0, 0.3, -1.0, -0.182038, 0.0, 0.0],
    [0.0, 2.3, -2.0, -0.091106, 0.0, 0.0],
    [1.3, -1.5, -1.0, -0.591841, 2.640683, -0.174533],
    [-0.5, 1.3, 6.6, 1.411448, 0.0, 0.0],
    [-1.3, -1.5, -1.0, -0.774054, -2.959555, 0.273144],
    [-0.5, 1.3, 6.6, 1.274788, 0.0, 0.0],
    [0.0, 2.0, -1.0, 0.0, 0.0, 0.0],
    [0.0, -4.5, -0.2, -0.546288, 0.0, 0.0],
    [0.0, 5.1, -3.0, -1.274788, 0.0, 0.0],
    [5.0, -11.2, -0.4, -0.136659, 0.0, -0.174533],
    [2.1, 10.0, -0.1, -0.318697, 0.0, 0.0],
    [-5.0, -11.2, -0.4, -0.045553, 0.273144, 0.0],
    [-2.1, 10.0, 0.1, -2.139948, 0.227591, -0.136659],
    [-0.5, 8.0, -0.4, -1.593486, 0.0, 0.0],
    [0.0, 9.0, -1.0, -0.045553, 0.0, 0.0],
    [0.0, 0.0, -3.0, -0.045553, 0.0, 0.0],
    [-1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.3, 0.0, 1.0, -0.045553, 0.0, 0.0],
    [0.0, 0.0, -2.0, 0.0, 0.0, 0.0],
    [0.0, 17.0, 9.0, 3.141593, 0.0, 0.0],
    [0.0, 2.0, -1.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 7.0, -1.0, 0.0, 0.0, 0.0],
    [0.0, -8.9, 0.5, -0.227591, 0.0, 0.0],
    [-4.0, 1.2, 1.0, -0.261799, 0.0, 0.087266],
    [0.0, 9.6, -0.2, 0.349066, 0.0, -0.087266],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
];

pub const BODY: usize = 0;
pub const LEFTLEG: usize = 1;
pub const LEFTLEG2: usize = 2;
pub const UPPERBODY: usize = 3;
pub const HEAD: usize = 4;
pub const MOUTH: usize = 5;
pub const JAW: usize = 6;
pub const HORNL: usize = 7;
pub const HORNL2: usize = 8;
pub const HORNR: usize = 9;
pub const HORNR2: usize = 10;
pub const TEETH: usize = 11;
pub const NOSE: usize = 12;
pub const NOSE2: usize = 13;
pub const LEFTARM: usize = 14;
pub const LEFTARM2: usize = 15;
pub const RIGHTARM: usize = 16;
pub const RIGHTARM2: usize = 17;
pub const LOG1: usize = 18;
pub const LOG2: usize = 19;
pub const COLUMN: usize = 20;
pub const TOP: usize = 21;
pub const BOTTOM: usize = 22;
pub const HANDLE: usize = 23;
pub const BLADE1: usize = 24;
pub const BLADE2_2: usize = 25;
pub const BLADE2_1: usize = 26;
pub const BLOCK: usize = 27;
pub const BLADE2: usize = 28;
pub const CHEST: usize = 29;
pub const RIGHTLEG: usize = 30;
pub const RIGHTLEG2: usize = 31;
pub const LOIN: usize = 32;
