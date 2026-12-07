//! Ice and Fire's `ModelPixieHouse`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 64];

pub static PARTS: [PartDef; 6] = [
    PartDef { name: "stalk", parent: -1, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-4.5, -10.0, -4.5], size: [9.0, 10.0, 9.0] },
    PartDef { name: "grass", parent: 0, tex: [72, 45], mirror: true, inflate: 0.0, origin: [-2.1, -6.5, -6.9], size: [2.0, 8.0, 7.0] },
    PartDef { name: "cap1", parent: 0, tex: [0, 21], mirror: false, inflate: 0.0, origin: [-8.0, -8.0, -8.0], size: [16.0, 3.0, 16.0] },
    PartDef { name: "stalk2", parent: 2, tex: [4, 24], mirror: false, inflate: 0.0, origin: [-1.0, -5.5, -1.0], size: [2.0, 6.0, 2.0] },
    PartDef { name: "cap2", parent: 2, tex: [0, 44], mirror: false, inflate: 0.0, origin: [-6.0, -8.0, -6.0], size: [12.0, 3.0, 12.0] },
    PartDef { name: "grass2", parent: 0, tex: [48, 43], mirror: true, inflate: 0.0, origin: [-0.9, -6.5, -6.0], size: [3.0, 8.0, 8.0] },
];

pub static POSE: [Pose; 6] = [
    [0.0, 24.0, 0.0, 0.0, 0.0, 0.0],
    [-2.8, -1.4, 5.9, 0.0, 0.546288, 0.0],
    [0.0, -5.0, 0.0, 0.0, 0.0, 0.0],
    [-4.4, -3.1, 0.8, 0.091106, -0.045553, -1.229235],
    [0.0, -1.9, 0.0, 0.0, 0.0, 0.0],
    [4.4, -1.4, -6.0, 0.0, -2.640683, 0.0],
];

pub const STALK: usize = 0;
pub const GRASS: usize = 1;
pub const CAP1: usize = 2;
pub const STALK2: usize = 3;
pub const CAP2: usize = 4;
pub const GRASS2: usize = 5;
