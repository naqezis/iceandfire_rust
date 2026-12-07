//! Ice and Fire's `ModelCockatrice`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 64];

pub static PARTS: [PartDef; 32] = [
    PartDef { name: "lowerBody", parent: -1, tex: [65, 32], mirror: false, inflate: 0.0, origin: [-4.0, -1.0, 0.0], size: [8.0, 8.0, 9.0] },
    PartDef { name: "upperBody", parent: 0, tex: [67, 5], mirror: false, inflate: 0.0, origin: [-3.0, -2.0, -5.0], size: [6.0, 7.0, 8.0] },
    PartDef { name: "leftUpperArm", parent: 1, tex: [0, 20], mirror: true, inflate: 0.0, origin: [0.0, -1.0, -1.0], size: [2.0, 5.0, 3.0] },
    PartDef { name: "leftLowerArm", parent: 2, tex: [0, 12], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, -6.0], size: [2.0, 2.0, 6.0] },
    PartDef { name: "leftLowerArmWing", parent: 3, tex: [20, 9], mirror: false, inflate: 0.0, origin: [-0.5, 0.0, -8.0], size: [1.0, 12.0, 8.0] },
    PartDef { name: "leftUpperArmWing", parent: 2, tex: [22, 10], mirror: false, inflate: 0.0, origin: [-0.5, 0.0, -3.5], size: [1.0, 4.0, 7.0] },
    PartDef { name: "neck", parent: 1, tex: [29, 51], mirror: false, inflate: 0.0, origin: [-2.0, -2.0, -6.5], size: [4.0, 5.0, 7.0] },
    PartDef { name: "neck2", parent: 6, tex: [0, 47], mirror: false, inflate: 0.0, origin: [-2.02, -2.0, -8.0], size: [4.0, 4.0, 8.0] },
    PartDef { name: "head", parent: 7, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-2.5, -4.0, -5.0], size: [5.0, 5.0, 6.0] },
    PartDef { name: "Wattle", parent: 8, tex: [47, 9], mirror: true, inflate: 0.0, origin: [-0.5, -1.5, 0.6], size: [1.0, 4.0, 5.0] },
    PartDef { name: "upperJaw", parent: 8, tex: [28, 0], mirror: false, inflate: 0.0, origin: [-1.5, -2.4, -4.0], size: [3.0, 3.0, 4.0] },
    PartDef { name: "upperJaw_1", parent: 10, tex: [20, 0], mirror: false, inflate: 0.0, origin: [-0.5, -0.5, -2.9], size: [1.0, 1.0, 3.0] },
    PartDef { name: "Comb1", parent: 8, tex: [38, 15], mirror: true, inflate: 0.0, origin: [-0.5, -1.5, 0.6], size: [1.0, 4.0, 5.0] },
    PartDef { name: "Comb2", parent: 8, tex: [38, 15], mirror: false, inflate: 0.0, origin: [-0.52, -1.5, 0.6], size: [1.0, 4.0, 5.0] },
    PartDef { name: "lowerJaw", parent: 8, tex: [49, 0], mirror: false, inflate: 0.0, origin: [-1.5, -0.5, -4.3], size: [3.0, 1.0, 4.0] },
    PartDef { name: "RightUpperArm", parent: 1, tex: [0, 20], mirror: true, inflate: 0.0, origin: [-2.0, -1.0, -1.0], size: [2.0, 5.0, 3.0] },
    PartDef { name: "RightLowerArm", parent: 15, tex: [0, 12], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -6.0], size: [2.0, 2.0, 6.0] },
    PartDef { name: "RightLowerArmWing", parent: 16, tex: [20, 9], mirror: true, inflate: 0.0, origin: [-0.5, 0.0, -8.0], size: [1.0, 12.0, 8.0] },
    PartDef { name: "RightUpperArmWing", parent: 15, tex: [22, 10], mirror: true, inflate: 0.0, origin: [-0.5, 0.0, -3.5], size: [1.0, 4.0, 7.0] },
    PartDef { name: "tail1", parent: 0, tex: [91, 0], mirror: false, inflate: 0.0, origin: [-2.0, 0.0, 0.0], size: [4.0, 5.0, 7.0] },
    PartDef { name: "tail2", parent: 19, tex: [90, 13], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, 0.0], size: [3.0, 4.0, 8.0] },
    PartDef { name: "rightToeClaw2", parent: 20, tex: [0, 40], mirror: false, inflate: 0.0, origin: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 1.0] },
    PartDef { name: "tail3", parent: 20, tex: [49, 16], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, 0.0], size: [2.0, 3.0, 12.0] },
    PartDef { name: "tail4", parent: 22, tex: [47, 40], mirror: false, inflate: 0.0, origin: [-1.02, -0.2, 0.1], size: [2.0, 2.0, 12.0] },
    PartDef { name: "TailPlume", parent: 23, tex: [37, 31], mirror: false, inflate: 0.0, origin: [-0.5, -9.1, -0.2], size: [1.0, 7.0, 5.0] },
    PartDef { name: "TailPlume_1", parent: 23, tex: [35, 29], mirror: false, inflate: 0.0, origin: [-0.5, -11.5, -0.4], size: [1.0, 10.0, 6.0] },
    PartDef { name: "leftThigh", parent: -1, tex: [14, 35], mirror: true, inflate: 0.0, origin: [0.0, -2.5, -2.0], size: [3.0, 6.0, 5.0] },
    PartDef { name: "leftLeg", parent: 26, tex: [2, 25], mirror: true, inflate: 0.0, origin: [-1.0, 0.4, -6.7], size: [2.0, 2.0, 8.0] },
    PartDef { name: "leftFoot", parent: 27, tex: [0, 36], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -3.1], size: [3.0, 2.0, 4.0] },
    PartDef { name: "rightThigh", parent: -1, tex: [14, 35], mirror: false, inflate: 0.0, origin: [-3.0, -2.5, -2.0], size: [3.0, 6.0, 5.0] },
    PartDef { name: "rightLeg", parent: 29, tex: [2, 25], mirror: false, inflate: 0.0, origin: [-1.0, 0.4, -6.7], size: [2.0, 2.0, 8.0] },
    PartDef { name: "rightFoot", parent: 30, tex: [0, 36], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -3.0], size: [3.0, 2.0, 4.0] },
];

pub static POSE: [Pose; 32] = [
    [0.0, 7.9, -2.5, -0.155509, 0.0, 0.0],
    [0.0, 1.1, -2.0, 0.091106, -0.0, 0.0],
    [2.5, 1.3, -3.3, 0.0, 0.226893, -0.872665],
    [0.9, 3.0, 0.0, 0.70424, -0.0, 0.0],
    [0.4, 0.8, 2.4, 0.013614, -0.0, 0.0],
    [1.4, 2.7, 1.1, 1.518436, -0.0, 0.0],
    [0.0, 0.8, -3.5, -0.455356, -0.0, 0.0],
    [0.0, 0.3, -5.6, -0.318697, -0.0, 0.0],
    [0.0, 0.8, -6.03, 1.138304, 0.0, 0.0],
    [-0.0, -2.1, -2.03, -1.593486, -0.0, 0.0],
    [0.0, -1.0, -4.93, -0.001745, -0.0, 0.0],
    [-0.0, -1.0, -3.83, 1.365895, -0.0, 0.0],
    [-0.0, -2.5, -2.03, 1.229235, -0.0, 0.0],
    [-0.0, -0.7, -1.03, 1.138304, 0.0, 0.0],
    [0.0, 0.1, -4.53, -0.091106, 0.0, 0.0],
    [-2.5, 1.3, -3.3, 0.0, -0.226893, 0.872665],
    [-0.9, 3.0, 0.0, 0.70424, -0.0, 0.0],
    [0.4, 0.8, 2.4, 0.013614, -0.0, 0.0],
    [-1.0, 2.7, 1.1, 1.518436, -0.0, 0.0],
    [0.0, -1.0, 8.5, 0.119031, -0.0, 0.0],
    [0.0, 0.2, 6.7, 0.0, 0.0, 0.0],
    [0.0, 0.2, -2.5, -1.762783, -0.0, 0.0],
    [0.0, 0.3, 7.2, -0.052534, -0.0, 0.0],
    [0.0, 0.6, 10.0, -0.052534, -0.0, 0.0],
    [0.0, 0.9, 7.3, -0.774054, -0.0, 0.0],
    [0.0, 1.2, 3.5, -0.500909, -0.0, 0.0],
    [3.0, 14.0, 3.0, 0.0, 0.0, 0.0],
    [1.2, 2.9, 1.1, 1.308997, -0.0, 0.0],
    [0.0, 0.9, -5.7, -1.308997, -0.0, 0.0],
    [-3.0, 14.0, 3.0, 0.0, 0.0, 0.0],
    [-1.2, 2.9, 1.1, 1.308997, -0.0, 0.0],
    [0.0, 0.9, -5.7, -1.308997, -0.0, 0.0],
];

pub const LOWERBODY: usize = 0;
pub const UPPERBODY: usize = 1;
pub const LEFTUPPERARM: usize = 2;
pub const LEFTLOWERARM: usize = 3;
pub const LEFTLOWERARMWING: usize = 4;
pub const LEFTUPPERARMWING: usize = 5;
pub const NECK: usize = 6;
pub const NECK2: usize = 7;
pub const HEAD: usize = 8;
pub const WATTLE: usize = 9;
pub const UPPERJAW: usize = 10;
pub const UPPERJAW_1: usize = 11;
pub const COMB1: usize = 12;
pub const COMB2: usize = 13;
pub const LOWERJAW: usize = 14;
pub const RIGHTUPPERARM: usize = 15;
pub const RIGHTLOWERARM: usize = 16;
pub const RIGHTLOWERARMWING: usize = 17;
pub const RIGHTUPPERARMWING: usize = 18;
pub const TAIL1: usize = 19;
pub const TAIL2: usize = 20;
pub const RIGHTTOECLAW2: usize = 21;
pub const TAIL3: usize = 22;
pub const TAIL4: usize = 23;
pub const TAILPLUME: usize = 24;
pub const TAILPLUME_1: usize = 25;
pub const LEFTTHIGH: usize = 26;
pub const LEFTLEG: usize = 27;
pub const LEFTFOOT: usize = 28;
pub const RIGHTTHIGH: usize = 29;
pub const RIGHTLEG: usize = 30;
pub const RIGHTFOOT: usize = 31;
