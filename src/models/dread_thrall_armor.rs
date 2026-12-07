//! Ice and Fire's `ModelDreadThrallArmor`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [64, 32];

pub static PARTS: [PartDef; 7] = [
    PartDef { name: "body", parent: -1, tex: [16, 16], mirror: false, inflate: 1.0, origin: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0] },
    PartDef { name: "head", parent: 0, tex: [0, 0], mirror: false, inflate: 1.0, origin: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0] },
    PartDef { name: "headware", parent: 1, tex: [32, 0], mirror: false, inflate: 1.5, origin: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0] },
    PartDef { name: "armRight", parent: 0, tex: [40, 16], mirror: false, inflate: 1.0, origin: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0] },
    PartDef { name: "armLeft", parent: 0, tex: [40, 16], mirror: true, inflate: 1.0, origin: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0] },
    PartDef { name: "legRight", parent: 0, tex: [0, 16], mirror: false, inflate: 1.0, origin: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0] },
    PartDef { name: "legLeft", parent: 0, tex: [0, 16], mirror: true, inflate: 1.0, origin: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0] },
];

pub static POSE: [Pose; 7] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-5.0, 2.0, 0.0, 0.0, 0.0, 0.0],
    [5.0, 2.0, 0.0, 0.0, 0.0, 0.0],
    [-1.9, 12.0, 0.0, 0.0, 0.0, 0.0],
    [1.9, 12.0, 0.0, 0.0, 0.0, 0.0],
];

pub const BODY: usize = 0;
pub const HEAD: usize = 1;
pub const HEADWARE: usize = 2;
pub const ARMRIGHT: usize = 3;
pub const ARMLEFT: usize = 4;
pub const LEGRIGHT: usize = 5;
pub const LEGLEFT: usize = 6;
