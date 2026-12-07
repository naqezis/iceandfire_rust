//! Ice and Fire's `ModelGhost`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 64];

pub static PARTS: [PartDef; 14] = [
    PartDef { name: "body", parent: -1, tex: [16, 16], mirror: false, inflate: 0.0, origin: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0] },
    PartDef { name: "armLeft", parent: 0, tex: [40, 16], mirror: true, inflate: 0.0, origin: [-1.0, -2.0, -1.0], size: [2.0, 12.0, 2.0] },
    PartDef { name: "sleeveLeft", parent: 1, tex: [33, 35], mirror: true, inflate: 0.0, origin: [-1.0, -2.0, -2.0], size: [3.0, 12.0, 4.0] },
    PartDef { name: "legLeft", parent: 0, tex: [0, 16], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, -1.0], size: [2.0, 12.0, 2.0] },
    PartDef { name: "robeLowerLeft", parent: 3, tex: [48, 35], mirror: false, inflate: 0.0, origin: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0] },
    PartDef { name: "head", parent: 0, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0] },
    PartDef { name: "hood", parent: 5, tex: [60, 0], mirror: false, inflate: 0.0, origin: [-4.5, -8.6, -4.5], size: [9.0, 9.0, 9.0] },
    PartDef { name: "mask", parent: 5, tex: [40, 8], mirror: false, inflate: 0.0, origin: [-4.0, -8.6, -4.4], size: [8.0, 8.0, 0.0] },
    PartDef { name: "jaw", parent: 7, tex: [98, 8], mirror: false, inflate: 0.0, origin: [-2.0, 0.0, -4.5], size: [4.0, 2.0, 8.0] },
    PartDef { name: "armRight", parent: 0, tex: [40, 16], mirror: false, inflate: 0.0, origin: [-1.0, -2.0, -1.0], size: [2.0, 12.0, 2.0] },
    PartDef { name: "sleeveRight", parent: 9, tex: [33, 35], mirror: false, inflate: 0.0, origin: [-2.2, -2.0, -2.0], size: [3.0, 12.0, 4.0] },
    PartDef { name: "robe", parent: 0, tex: [4, 34], mirror: false, inflate: 0.0, origin: [-4.5, 0.0, -2.5], size: [9.0, 12.0, 5.0] },
    PartDef { name: "legRight", parent: 0, tex: [0, 16], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -1.0], size: [2.0, 12.0, 2.0] },
    PartDef { name: "robeLowerRight", parent: 12, tex: [48, 35], mirror: true, inflate: 0.0, origin: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0] },
];

pub static POSE: [Pose; 14] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [5.0, 2.0, -0.0, -1.457001, 0.100007, -0.100007],
    [0.0, -0.1, 0.0, 0.0, 0.0, 0.0],
    [2.2, 12.0, 0.1, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, -1.4, 0.2, 0.136659, 0.0, 0.0],
    [-5.0, 2.0, 0.0, -1.457001, -0.100007, 0.100007],
    [0.0, -0.1, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.1, 0.0, 0.0, 0.0, 0.0],
    [-2.3, 12.0, 0.1, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
];

pub const BODY: usize = 0;
pub const ARMLEFT: usize = 1;
pub const SLEEVELEFT: usize = 2;
pub const LEGLEFT: usize = 3;
pub const ROBELOWERLEFT: usize = 4;
pub const HEAD: usize = 5;
pub const HOOD: usize = 6;
pub const MASK: usize = 7;
pub const JAW: usize = 8;
pub const ARMRIGHT: usize = 9;
pub const SLEEVERIGHT: usize = 10;
pub const ROBE: usize = 11;
pub const LEGRIGHT: usize = 12;
pub const ROBELOWERRIGHT: usize = 13;
