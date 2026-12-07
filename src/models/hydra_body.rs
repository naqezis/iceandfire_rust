//! Ice and Fire's `ModelHydraBody`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [256, 128];

pub static PARTS: [PartDef; 13] = [
    PartDef { name: "BodyUpper", parent: -1, tex: [67, 47], mirror: false, inflate: 0.0, origin: [-4.5, -1.8, 0.0], size: [9.0, 7.0, 9.0] },
    PartDef { name: "BodySpike1", parent: 0, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 4.0] },
    PartDef { name: "BodySpike2", parent: 0, tex: [40, 0], mirror: false, inflate: 0.0, origin: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "BodyLower", parent: 0, tex: [103, 47], mirror: false, inflate: 0.0, origin: [-3.5, -3.5, 0.0], size: [7.0, 6.0, 9.0] },
    PartDef { name: "Tail1", parent: 3, tex: [69, 34], mirror: false, inflate: 0.0, origin: [-2.5, -2.0, 1.0], size: [5.0, 5.0, 8.0] },
    PartDef { name: "Tail2", parent: 4, tex: [95, 34], mirror: false, inflate: 0.0, origin: [-2.01, -1.6, 0.9], size: [4.0, 4.0, 8.0] },
    PartDef { name: "Tail3", parent: 5, tex: [70, 15], mirror: false, inflate: 0.0, origin: [-1.5, -1.3, 0.7], size: [3.0, 4.0, 9.0] },
    PartDef { name: "Tail4", parent: 6, tex: [97, 16], mirror: false, inflate: 0.0, origin: [-1.52, -1.3, 0.8], size: [3.0, 3.0, 9.0] },
    PartDef { name: "Tail5", parent: 7, tex: [42, 17], mirror: false, inflate: 0.0, origin: [-1.0, -0.4, 1.0], size: [2.0, 2.0, 8.0] },
    PartDef { name: "TailSpike2", parent: 8, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 4.0] },
    PartDef { name: "TailSpike3", parent: 8, tex: [40, 0], mirror: false, inflate: 0.0, origin: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "TailSpike1", parent: 7, tex: [40, 0], mirror: false, inflate: 0.0, origin: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "BodySpike3", parent: 3, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 4.0] },
];

pub static POSE: [Pose; 13] = [
    [0.0, 19.1, -9.7, 0.0, 0.0, 0.0],
    [0.0, -1.2, 3.0, 0.643328, -0.0, 0.0],
    [0.0, -1.2, 7.0, 0.643328, -0.0, 0.0],
    [0.0, 2.2, 8.1, -0.091106, -0.0, 0.0],
    [0.0, -1.2, 7.3, 0.045553, 0.0, 0.0],
    [0.0, 0.5, 7.4, 0.0, 0.0, 0.0],
    [0.0, -0.1, 7.7, 0.091106, 0.0, 0.0],
    [0.0, 0.3, 8.0, 0.0, 0.0, 0.0],
    [0.0, -0.4, 7.5, 0.091106, 0.0, 0.0],
    [0.0, 0.0, 3.0, 0.643328, -0.0, 0.0],
    [0.0, 0.0, 7.0, 0.643328, -0.0, 0.0],
    [0.0, -0.6, 4.2, 0.643328, -0.0, 0.0],
    [0.0, -3.1, 2.5, 0.643328, -0.0, 0.0],
];

pub const BODYUPPER: usize = 0;
pub const BODYSPIKE1: usize = 1;
pub const BODYSPIKE2: usize = 2;
pub const BODYLOWER: usize = 3;
pub const TAIL1: usize = 4;
pub const TAIL2: usize = 5;
pub const TAIL3: usize = 6;
pub const TAIL4: usize = 7;
pub const TAIL5: usize = 8;
pub const TAILSPIKE2: usize = 9;
pub const TAILSPIKE3: usize = 10;
pub const TAILSPIKE1: usize = 11;
pub const BODYSPIKE3: usize = 12;
