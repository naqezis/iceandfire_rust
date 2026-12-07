//! Ice and Fire's `ModelDreadGhoul`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 64];

pub static PARTS: [PartDef; 9] = [
    PartDef { name: "body", parent: -1, tex: [16, 16], mirror: false, inflate: 0.0, origin: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0] },
    PartDef { name: "head", parent: 0, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-4.0, -7.4, -4.0], size: [8.0, 8.0, 8.0] },
    PartDef { name: "head2", parent: 1, tex: [32, 0], mirror: false, inflate: 0.0, origin: [-4.5, -6.4, -4.1], size: [9.0, 8.0, 8.0] },
    PartDef { name: "legRight", parent: 0, tex: [0, 16], mirror: false, inflate: 0.0, origin: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0] },
    PartDef { name: "legLeft", parent: 0, tex: [0, 16], mirror: true, inflate: 0.0, origin: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0] },
    PartDef { name: "armRight", parent: 0, tex: [40, 16], mirror: false, inflate: 0.0, origin: [-3.0, -2.0, -2.0], size: [3.0, 12.0, 4.0] },
    PartDef { name: "clawsRight", parent: 5, tex: [56, 25], mirror: false, inflate: 0.0, origin: [-3.0, -2.0, -2.0], size: [4.0, 3.0, 4.0] },
    PartDef { name: "armLeft", parent: 0, tex: [40, 16], mirror: true, inflate: 0.0, origin: [0.0, -2.0, -2.0], size: [3.0, 12.0, 4.0] },
    PartDef { name: "clawsLeft", parent: 7, tex: [56, 25], mirror: true, inflate: 0.0, origin: [-1.0, -2.0, -2.0], size: [4.0, 3.0, 4.0] },
];

pub static POSE: [Pose; 9] = [
    [0.0, 0.0, 0.0, 0.045553, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.045553, 0.0, 0.0],
    [0.0, 0.4, 0.0, 0.0, 0.0, 0.0],
    [-1.9, 12.0, 0.1, -0.045553, 0.0, 0.0],
    [1.9, 12.0, 0.1, -0.045553, 0.0, 0.0],
    [-4.0, 2.0, 0.0, -0.136659, 0.091106, 0.227591],
    [0.5, 11.0, 0.0, 0.0, 0.0, -0.289725],
    [4.0, 2.0, -0.0, -0.136659, 0.091106, -0.227591],
    [-0.5, 11.0, 0.0, -0.0, 0.0, 0.289725],
];

pub const BODY: usize = 0;
pub const HEAD: usize = 1;
pub const HEAD2: usize = 2;
pub const LEGRIGHT: usize = 3;
pub const LEGLEFT: usize = 4;
pub const ARMRIGHT: usize = 5;
pub const CLAWSRIGHT: usize = 6;
pub const ARMLEFT: usize = 7;
pub const CLAWSLEFT: usize = 8;
