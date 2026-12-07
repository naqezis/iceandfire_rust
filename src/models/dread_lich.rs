//! Ice and Fire's `ModelDreadLich`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 64];

pub static PARTS: [PartDef; 13] = [
    PartDef { name: "body", parent: -1, tex: [16, 16], mirror: false, inflate: 0.0, origin: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0] },
    PartDef { name: "legLeft", parent: 0, tex: [0, 16], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, -1.0], size: [2.0, 12.0, 2.0] },
    PartDef { name: "robeLowerLeft", parent: 1, tex: [48, 35], mirror: false, inflate: 0.0, origin: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0] },
    PartDef { name: "robe", parent: 0, tex: [4, 34], mirror: false, inflate: 0.0, origin: [-4.5, 0.0, -2.5], size: [9.0, 12.0, 5.0] },
    PartDef { name: "legRight", parent: 0, tex: [0, 16], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -1.0], size: [2.0, 12.0, 2.0] },
    PartDef { name: "robeLowerRight", parent: 4, tex: [48, 35], mirror: true, inflate: 0.0, origin: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0] },
    PartDef { name: "armRight", parent: 0, tex: [40, 16], mirror: false, inflate: 0.0, origin: [-1.0, -2.0, -1.0], size: [2.0, 12.0, 2.0] },
    PartDef { name: "sleeveRight", parent: 6, tex: [33, 35], mirror: false, inflate: 0.0, origin: [-2.2, -2.0, -2.0], size: [3.0, 12.0, 4.0] },
    PartDef { name: "head", parent: 0, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0] },
    PartDef { name: "mask", parent: 8, tex: [40, 6], mirror: false, inflate: 0.0, origin: [-3.5, -10.0, -4.1], size: [7.0, 8.0, 0.0] },
    PartDef { name: "hood", parent: 8, tex: [60, 0], mirror: false, inflate: 0.0, origin: [-4.5, -8.6, -4.5], size: [9.0, 9.0, 9.0] },
    PartDef { name: "armLeft", parent: 0, tex: [40, 16], mirror: true, inflate: 0.0, origin: [-1.0, -2.0, -1.0], size: [2.0, 12.0, 2.0] },
    PartDef { name: "sleeveLeft", parent: 11, tex: [33, 35], mirror: true, inflate: 0.0, origin: [-1.0, -2.0, -2.0], size: [3.0, 12.0, 4.0] },
];

pub static POSE: [Pose; 13] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [2.0, 12.0, 0.1, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.1, 0.0, 0.0, 0.0, 0.0],
    [-2.0, 12.0, 0.1, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-5.0, 2.0, 0.0, 0.0, -0.100007, 0.100007],
    [0.0, -0.1, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [5.0, 2.0, -0.0, 0.0, 0.100007, -0.100007],
    [0.0, -0.1, 0.0, 0.0, 0.0, 0.0],
];

pub const BODY: usize = 0;
pub const LEGLEFT: usize = 1;
pub const ROBELOWERLEFT: usize = 2;
pub const ROBE: usize = 3;
pub const LEGRIGHT: usize = 4;
pub const ROBELOWERRIGHT: usize = 5;
pub const ARMRIGHT: usize = 6;
pub const SLEEVERIGHT: usize = 7;
pub const HEAD: usize = 8;
pub const MASK: usize = 9;
pub const HOOD: usize = 10;
pub const ARMLEFT: usize = 11;
pub const SLEEVELEFT: usize = 12;
