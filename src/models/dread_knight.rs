//! Ice and Fire's `ModelDreadKnight`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 64];

pub static PARTS: [PartDef; 13] = [
    PartDef { name: "body", parent: -1, tex: [16, 16], mirror: false, inflate: 0.0, origin: [-4.0, 0.0, -2.0], size: [8.0, 12.0, 4.0] },
    PartDef { name: "chestplate", parent: 0, tex: [1, 32], mirror: false, inflate: 0.0, origin: [-4.5, 0.0, -2.5], size: [9.0, 11.0, 5.0] },
    PartDef { name: "legRight", parent: 0, tex: [0, 16], mirror: false, inflate: 0.0, origin: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0] },
    PartDef { name: "robeLowerRight", parent: 2, tex: [58, 33], mirror: true, inflate: 0.0, origin: [-2.1, 0.0, -2.5], size: [4.0, 7.0, 5.0] },
    PartDef { name: "armLeft", parent: 0, tex: [40, 16], mirror: true, inflate: 0.0, origin: [-1.0, -2.0, -2.0], size: [4.0, 12.0, 4.0] },
    PartDef { name: "sleeveLeft", parent: 4, tex: [35, 33], mirror: true, inflate: 0.0, origin: [-1.0, -2.1, -2.5], size: [5.0, 6.0, 5.0] },
    PartDef { name: "legLeft", parent: 0, tex: [0, 16], mirror: true, inflate: 0.0, origin: [-2.0, 0.0, -2.0], size: [4.0, 12.0, 4.0] },
    PartDef { name: "robeLowerLeft", parent: 6, tex: [58, 33], mirror: false, inflate: 0.0, origin: [-1.9, 0.0, -2.5], size: [4.0, 7.0, 5.0] },
    PartDef { name: "head", parent: 0, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0] },
    PartDef { name: "crown", parent: 8, tex: [58, -1], mirror: false, inflate: 0.0, origin: [-4.5, -10.2, -4.5], size: [9.0, 11.0, 9.0] },
    PartDef { name: "cloak", parent: 0, tex: [81, 37], mirror: false, inflate: 0.0, origin: [-4.5, 0.0, 2.3], size: [9.0, 21.0, 1.0] },
    PartDef { name: "armRight", parent: 0, tex: [40, 16], mirror: false, inflate: 0.0, origin: [-3.0, -2.0, -2.0], size: [4.0, 12.0, 4.0] },
    PartDef { name: "sleeveRight", parent: 11, tex: [35, 33], mirror: false, inflate: 0.0, origin: [-4.0, -2.1, -2.5], size: [5.0, 6.0, 5.0] },
];

pub static POSE: [Pose; 13] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.1, 0.0, 0.0, 0.0, 0.0],
    [-1.9, 12.0, 0.1, 0.0, 0.0, 0.0],
    [0.0, -0.2, 0.0, 0.0, 0.0, 0.0],
    [5.0, 2.0, -0.0, -0.0, 0.100007, -0.100007],
    [0.0, -0.1, 0.0, 0.0, 0.0, 0.0],
    [1.9, 12.0, 0.1, 0.0, 0.0, 0.0],
    [0.0, -0.2, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.1, 0.0, 0.045553, 0.0, 0.0],
    [-5.0, 2.0, 0.0, -0.0, -0.100007, 0.100007],
    [0.0, -0.1, 0.0, 0.0, 0.0, 0.0],
];

pub const BODY: usize = 0;
pub const CHESTPLATE: usize = 1;
pub const LEGRIGHT: usize = 2;
pub const ROBELOWERRIGHT: usize = 3;
pub const ARMLEFT: usize = 4;
pub const SLEEVELEFT: usize = 5;
pub const LEGLEFT: usize = 6;
pub const ROBELOWERLEFT: usize = 7;
pub const HEAD: usize = 8;
pub const CROWN: usize = 9;
pub const CLOAK: usize = 10;
pub const ARMRIGHT: usize = 11;
pub const SLEEVERIGHT: usize = 12;
