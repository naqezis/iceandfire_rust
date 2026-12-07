//! Ice and Fire's `ModelCockatriceChick`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 64];

pub static PARTS: [PartDef; 21] = [
    PartDef { name: "lowerBody", parent: -1, tex: [65, 32], mirror: false, inflate: 0.0, origin: [-4.5, -1.0, 0.0], size: [9.0, 9.0, 9.0] },
    PartDef { name: "tail1", parent: 0, tex: [91, 0], mirror: false, inflate: 0.0, origin: [-2.0, 0.0, 0.0], size: [4.0, 4.0, 7.0] },
    PartDef { name: "tail2", parent: 1, tex: [90, 13], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, 0.0], size: [3.0, 3.0, 8.0] },
    PartDef { name: "tail3", parent: 2, tex: [49, 16], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, 0.0], size: [2.0, 2.0, 12.0] },
    PartDef { name: "rightToeClaw2", parent: 2, tex: [0, 40], mirror: false, inflate: 0.0, origin: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 1.0] },
    PartDef { name: "upperBody", parent: 0, tex: [67, 5], mirror: false, inflate: 0.0, origin: [-3.5, -2.0, -5.0], size: [7.0, 8.0, 8.0] },
    PartDef { name: "RightUpperArm", parent: 5, tex: [0, 20], mirror: true, inflate: 0.0, origin: [-2.0, 0.0, -1.0], size: [2.0, 5.0, 3.0] },
    PartDef { name: "RightUpperArmWing", parent: 6, tex: [22, 10], mirror: true, inflate: 0.0, origin: [-0.5, 0.0, -2.5], size: [1.0, 4.0, 7.0] },
    PartDef { name: "leftUpperArm", parent: 5, tex: [0, 20], mirror: true, inflate: 0.0, origin: [0.0, 0.0, -1.0], size: [2.0, 5.0, 3.0] },
    PartDef { name: "leftUpperArmWing", parent: 8, tex: [22, 10], mirror: false, inflate: 0.0, origin: [-0.5, 0.0, -2.5], size: [1.0, 4.0, 7.0] },
    PartDef { name: "neck", parent: 5, tex: [29, 51], mirror: false, inflate: 0.0, origin: [-2.5, -2.0, -6.5], size: [5.0, 5.0, 7.0] },
    PartDef { name: "neck2", parent: 10, tex: [0, 47], mirror: false, inflate: 0.0, origin: [-2.02, -2.0, -8.0], size: [4.0, 4.0, 8.0] },
    PartDef { name: "head", parent: 11, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-2.5, -4.0, -5.0], size: [5.0, 5.0, 6.0] },
    PartDef { name: "upperJaw", parent: 12, tex: [28, 1], mirror: false, inflate: 0.0, origin: [-1.5, -2.4, -4.0], size: [3.0, 2.0, 4.0] },
    PartDef { name: "lowerJaw", parent: 12, tex: [50, 0], mirror: false, inflate: 0.0, origin: [-1.0, -0.5, -4.3], size: [2.0, 1.0, 4.0] },
    PartDef { name: "leftThigh", parent: -1, tex: [14, 35], mirror: true, inflate: 0.0, origin: [0.0, -2.5, -2.0], size: [3.0, 6.0, 5.0] },
    PartDef { name: "leftLeg", parent: 15, tex: [2, 25], mirror: true, inflate: 0.0, origin: [-1.0, 0.4, -6.7], size: [2.0, 2.0, 8.0] },
    PartDef { name: "leftFoot", parent: 16, tex: [0, 36], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -3.1], size: [3.0, 2.0, 4.0] },
    PartDef { name: "rightThigh", parent: -1, tex: [14, 35], mirror: false, inflate: 0.0, origin: [-3.0, -2.5, -2.0], size: [3.0, 6.0, 5.0] },
    PartDef { name: "rightLeg", parent: 18, tex: [2, 25], mirror: false, inflate: 0.0, origin: [-1.0, 0.4, -6.7], size: [2.0, 2.0, 8.0] },
    PartDef { name: "rightFoot", parent: 19, tex: [0, 36], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -3.0], size: [3.0, 2.0, 4.0] },
];

pub static POSE: [Pose; 21] = [
    [0.0, 9.0, -0.5, -0.318697, 0.0, 0.0],
    [0.0, -0.3, 6.5, 0.182038, -0.0, 0.0],
    [0.0, 0.1, 4.7, 0.182038, 0.0, 0.0],
    [0.0, 0.3, 5.2, -0.052534, -0.0, 0.0],
    [0.0, 0.2, -2.5, -1.762783, -0.0, 0.0],
    [0.0, 1.1, -2.0, 0.091106, -0.0, 0.0],
    [-2.5, 1.3, -3.3, 0.0, -0.226893, 0.872665],
    [-1.0, 2.7, 1.1, 1.518436, -0.0, 0.0],
    [2.5, 1.3, -3.3, 0.0, 0.226893, -0.872665],
    [1.4, 2.7, 1.1, 1.518436, -0.0, 0.0],
    [0.0, 1.8, -1.5, -0.455356, -0.0, 0.0],
    [0.0, 1.0, -2.6, -0.318697, -0.0, 0.0],
    [0.0, 0.8, -6.03, 1.138304, 0.0, 0.0],
    [0.0, 0.0, -3.93, -0.001745, -0.0, 0.0],
    [0.0, -0.1, -3.53, -0.091106, 0.0, 0.0],
    [3.0, 15.2, 3.0, 0.0, 0.0, 0.0],
    [1.2, 0.9, 0.1, 1.308997, -0.0, 0.0],
    [0.0, 0.9, -5.7, -1.308997, -0.0, 0.0],
    [-3.0, 15.2, 3.0, 0.0, 0.0, 0.0],
    [-1.2, 0.9, 0.1, 1.308997, -0.0, 0.0],
    [0.0, 0.9, -5.7, -1.308997, -0.0, 0.0],
];

pub const LOWERBODY: usize = 0;
pub const TAIL1: usize = 1;
pub const TAIL2: usize = 2;
pub const TAIL3: usize = 3;
pub const RIGHTTOECLAW2: usize = 4;
pub const UPPERBODY: usize = 5;
pub const RIGHTUPPERARM: usize = 6;
pub const RIGHTUPPERARMWING: usize = 7;
pub const LEFTUPPERARM: usize = 8;
pub const LEFTUPPERARMWING: usize = 9;
pub const NECK: usize = 10;
pub const NECK2: usize = 11;
pub const HEAD: usize = 12;
pub const UPPERJAW: usize = 13;
pub const LOWERJAW: usize = 14;
pub const LEFTTHIGH: usize = 15;
pub const LEFTLEG: usize = 16;
pub const LEFTFOOT: usize = 17;
pub const RIGHTTHIGH: usize = 18;
pub const RIGHTLEG: usize = 19;
pub const RIGHTFOOT: usize = 20;
