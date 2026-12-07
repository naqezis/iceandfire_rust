//! Ice and Fire's `ModelCyclops`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 128];

pub static PARTS: [PartDef; 26] = [
    PartDef { name: "body", parent: -1, tex: [88, 46], mirror: false, inflate: 0.0, origin: [-5.0, -7.0, -3.0], size: [10.0, 9.0, 8.0] },
    PartDef { name: "UpperBody", parent: 0, tex: [85, 21], mirror: false, inflate: 0.0, origin: [-6.0, -13.9, -4.1], size: [12.0, 14.0, 9.0] },
    PartDef { name: "Belly", parent: 1, tex: [35, 25], mirror: true, inflate: 0.0, origin: [-4.5, -2.0, -4.8], size: [9.0, 13.0, 3.0] },
    PartDef { name: "Chest", parent: 1, tex: [93, 30], mirror: true, inflate: 0.0, origin: [-5.0, -2.0, -4.8], size: [10.0, 5.0, 2.0] },
    PartDef { name: "leftarm", parent: 1, tex: [64, 0], mirror: true, inflate: 0.0, origin: [0.0, -2.0, -2.0], size: [6.0, 13.0, 6.0] },
    PartDef { name: "leftarm2", parent: 4, tex: [60, 22], mirror: true, inflate: 0.0, origin: [-2.0, -2.0, -1.7], size: [5.0, 15.0, 5.0] },
    PartDef { name: "Head", parent: 1, tex: [90, 0], mirror: false, inflate: 0.0, origin: [-4.5, -8.0, -6.0], size: [9.0, 10.0, 9.0] },
    PartDef { name: "rightear", parent: 6, tex: [0, 7], mirror: false, inflate: 0.0, origin: [-1.0, -2.7, -1.3], size: [1.0, 4.0, 2.0] },
    PartDef { name: "topTeethL", parent: 6, tex: [90, 70], mirror: true, inflate: 0.0, origin: [-0.6, -0.5, -6.2], size: [5.0, 1.0, 6.0] },
    PartDef { name: "Leftear", parent: 6, tex: [0, 7], mirror: true, inflate: 0.0, origin: [0.0, -2.7, -1.3], size: [1.0, 4.0, 2.0] },
    PartDef { name: "Horn", parent: 6, tex: [29, 0], mirror: false, inflate: 0.0, origin: [-1.5, -5.6, -2.8], size: [3.0, 3.0, 3.0] },
    PartDef { name: "Horn2", parent: 10, tex: [17, 0], mirror: false, inflate: 0.0, origin: [-1.0, -2.9, -3.3], size: [2.0, 3.0, 2.0] },
    PartDef { name: "Jaw", parent: 6, tex: [90, 80], mirror: false, inflate: 0.0, origin: [-5.0, -0.5, -6.6], size: [10.0, 2.0, 9.0] },
    PartDef { name: "bottomTeethL", parent: 12, tex: [90, 70], mirror: true, inflate: 0.0, origin: [-0.2, -3.7, -6.6], size: [5.0, 1.0, 6.0] },
    PartDef { name: "bottomTeethR", parent: 12, tex: [90, 70], mirror: false, inflate: 0.0, origin: [-4.6, -3.7, -6.6], size: [5.0, 1.0, 6.0] },
    PartDef { name: "Eye", parent: 6, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-2.5, -2.0, -4.4], size: [5.0, 4.0, 1.0] },
    PartDef { name: "Eye_1", parent: 15, tex: [8, 6], mirror: false, inflate: 0.0, origin: [-1.5, -1.5, -4.6], size: [3.0, 3.0, 1.0] },
    PartDef { name: "topTeethR", parent: 6, tex: [90, 70], mirror: false, inflate: 0.0, origin: [-4.3, -0.5, -6.2], size: [5.0, 1.0, 6.0] },
    PartDef { name: "rightarm", parent: 1, tex: [64, 0], mirror: false, inflate: 0.0, origin: [-6.0, -2.0, -2.0], size: [6.0, 13.0, 6.0] },
    PartDef { name: "rightarm2", parent: 18, tex: [60, 22], mirror: false, inflate: 0.0, origin: [-3.0, -2.0, -1.7], size: [5.0, 15.0, 5.0] },
    PartDef { name: "Loin", parent: 0, tex: [52, 49], mirror: false, inflate: 0.0, origin: [-5.5, 0.0, -4.1], size: [11.0, 16.0, 5.0] },
    PartDef { name: "LoinBack", parent: 20, tex: [49, 45], mirror: false, inflate: 0.0, origin: [-5.5, 0.0, -5.6], size: [11.0, 16.0, 8.0] },
    PartDef { name: "leftleg", parent: 0, tex: [0, 45], mirror: true, inflate: 0.0, origin: [-3.0, 1.0, -3.0], size: [6.0, 13.0, 6.0] },
    PartDef { name: "leftleg2", parent: 22, tex: [0, 15], mirror: true, inflate: 0.0, origin: [-3.0, 1.0, -3.0], size: [6.0, 15.0, 6.0] },
    PartDef { name: "rightleg", parent: 0, tex: [0, 45], mirror: false, inflate: 0.0, origin: [-3.0, 1.0, -3.0], size: [6.0, 13.0, 6.0] },
    PartDef { name: "rightleg2", parent: 24, tex: [0, 15], mirror: false, inflate: 0.0, origin: [-3.0, 1.0, -3.0], size: [6.0, 15.0, 6.0] },
];

pub static POSE: [Pose; 26] = [
    [0.0, -3.5, 0.0, 0.0, 0.0, 0.0],
    [0.0, -6.0, 0.5, 0.0, 0.0, 0.0],
    [0.0, -2.3, -0.2, 0.045553, 0.0, 0.0],
    [0.0, -9.7, -0.1, 0.0, 0.0, 0.0],
    [5.0, -11.2, -0.4, 0.045553, 0.0, -0.174533],
    [3.1, 10.0, -0.1, -0.087266, 0.0, 0.0],
    [0.0, -16.1, 0.6, 0.0, 0.0, 0.0],
    [-4.5, -2.7, -1.1, -0.069813, -0.523599, 0.0],
    [0.0, 2.3, 0.3, 0.0, 0.0, 0.0],
    [4.5, -2.7, -1.1, -0.069813, 0.523599, 0.0],
    [0.0, -5.7, -1.2, 0.455356, 0.0, 0.0],
    [0.0, -5.0, 0.5, 0.0, 0.0, 0.0],
    [0.0, 2.3, 0.3, 0.091106, 0.0, 0.0],
    [0.0, 2.3, 0.3, 0.0, 0.0, 0.0],
    [0.0, 2.3, 0.3, 0.0, 0.0, 0.0],
    [0.0, -5.1, -2.3, 0.091106, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 2.3, 0.3, 0.0, 0.0, 0.0],
    [-5.0, -11.2, -0.4, 0.0, 0.0, 0.174533],
    [-3.1, 10.0, 0.1, -0.087266, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, -3.141593, 0.0],
    [4.0, 1.2, 1.0, 0.0, 0.0, -0.017453],
    [0.0, 10.0, 0.2, 0.0, 0.0, 0.017453],
    [-4.0, 1.2, 1.0, 0.0, 0.0, 0.017453],
    [0.0, 10.0, 0.2, 0.0, 0.0, -0.017453],
];

pub const BODY: usize = 0;
pub const UPPERBODY: usize = 1;
pub const BELLY: usize = 2;
pub const CHEST: usize = 3;
pub const LEFTARM: usize = 4;
pub const LEFTARM2: usize = 5;
pub const HEAD: usize = 6;
pub const RIGHTEAR: usize = 7;
pub const TOPTEETHL: usize = 8;
pub const LEFTEAR: usize = 9;
pub const HORN: usize = 10;
pub const HORN2: usize = 11;
pub const JAW: usize = 12;
pub const BOTTOMTEETHL: usize = 13;
pub const BOTTOMTEETHR: usize = 14;
pub const EYE: usize = 15;
pub const EYE_1: usize = 16;
pub const TOPTEETHR: usize = 17;
pub const RIGHTARM: usize = 18;
pub const RIGHTARM2: usize = 19;
pub const LOIN: usize = 20;
pub const LOINBACK: usize = 21;
pub const LEFTLEG: usize = 22;
pub const LEFTLEG2: usize = 23;
pub const RIGHTLEG: usize = 24;
pub const RIGHTLEG2: usize = 25;
