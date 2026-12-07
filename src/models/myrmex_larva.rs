//! Ice and Fire's `ModelMyrmexLarva`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 128];

pub static PARTS: [PartDef; 10] = [
    PartDef { name: "Body2", parent: -1, tex: [70, 53], mirror: false, inflate: 0.0, origin: [-3.0, -2.7, -0.1], size: [6.0, 7.0, 4.0] },
    PartDef { name: "Body3", parent: 0, tex: [36, 73], mirror: false, inflate: 0.0, origin: [-4.5, -3.4, -1.4], size: [9.0, 9.0, 9.0] },
    PartDef { name: "Body4", parent: 1, tex: [58, 35], mirror: false, inflate: 0.0, origin: [-3.0, -2.7, -1.5], size: [6.0, 7.0, 4.0] },
    PartDef { name: "Body5", parent: 2, tex: [82, 35], mirror: false, inflate: 0.0, origin: [-3.5, -2.5, -2.1], size: [7.0, 8.0, 6.0] },
    PartDef { name: "Body4_1", parent: 3, tex: [58, 35], mirror: false, inflate: 0.0, origin: [-3.0, -2.7, -1.5], size: [6.0, 7.0, 4.0] },
    PartDef { name: "Body5_1", parent: 4, tex: [82, 35], mirror: false, inflate: 0.0, origin: [-3.5, -2.5, -2.1], size: [7.0, 8.0, 6.0] },
    PartDef { name: "Body4_2", parent: 5, tex: [58, 35], mirror: false, inflate: 0.0, origin: [-3.0, -2.7, -1.5], size: [6.0, 7.0, 4.0] },
    PartDef { name: "Body1", parent: 0, tex: [34, 47], mirror: false, inflate: 0.0, origin: [-3.5, -2.1, -6.3], size: [7.0, 8.0, 9.0] },
    PartDef { name: "Neck1", parent: 7, tex: [32, 22], mirror: false, inflate: 0.0, origin: [-2.5, -2.0, -3.5], size: [5.0, 5.0, 4.0] },
    PartDef { name: "HeadBase", parent: 8, tex: [2, 2], mirror: false, inflate: 0.0, origin: [-4.0, -2.51, -8.1], size: [8.0, 6.0, 8.0] },
];

pub static POSE: [Pose; 10] = [
    [0.0, 19.0, -6.0, -0.045553, 0.0, 0.0],
    [0.0, 0.2, 4.1, 0.0, 0.0, 0.0],
    [0.0, -0.4, 7.3, 0.045553, 0.0, 0.0],
    [0.0, -0.4, 4.2, -0.045553, 0.0, 0.0],
    [0.0, 0.6, 3.3, 0.045553, 0.0, 0.0],
    [0.0, -0.4, 4.2, -0.045553, 0.0, 0.0],
    [0.0, 0.8, 4.3, -0.455356, 0.0, 0.0],
    [0.0, -0.7, -1.0, 0.045553, 0.0, 0.0],
    [0.0, 2.0, -5.0, -1.684592, 0.0, 0.0],
    [0.0, 1.2, -3.3, 2.595305, 0.0, 0.0],
];

pub const BODY2: usize = 0;
pub const BODY3: usize = 1;
pub const BODY4: usize = 2;
pub const BODY5: usize = 3;
pub const BODY4_1: usize = 4;
pub const BODY5_1: usize = 5;
pub const BODY4_2: usize = 6;
pub const BODY1: usize = 7;
pub const NECK1: usize = 8;
pub const HEADBASE: usize = 9;
