//! Ice and Fire's `ModelPixie`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [32, 32];

pub static PARTS: [PartDef; 12] = [
    PartDef { name: "Body", parent: -1, tex: [0, 8], mirror: false, inflate: 0.0, origin: [-1.5, -7.9, -1.4], size: [3.0, 5.0, 2.0] },
    PartDef { name: "Neck", parent: 0, tex: [40, 25], mirror: false, inflate: 0.0, origin: [-1.5, -1.1, -1.0], size: [3.0, 1.0, 1.0] },
    PartDef { name: "Right_Arm", parent: 0, tex: [0, 17], mirror: false, inflate: 0.0, origin: [-0.6, -0.5, -1.0], size: [1.0, 6.0, 1.0] },
    PartDef { name: "Right_Wing2", parent: 0, tex: [24, 10], mirror: false, inflate: 0.0, origin: [-1.2, -0.5, 0.5], size: [3.0, 10.0, 1.0] },
    PartDef { name: "Right_Wing", parent: 0, tex: [14, 10], mirror: false, inflate: 0.0, origin: [-1.2, -0.5, 0.5], size: [3.0, 12.0, 1.0] },
    PartDef { name: "Right_Leg", parent: 0, tex: [5, 17], mirror: true, inflate: 0.0, origin: [-0.6, -0.5, -0.9], size: [1.0, 6.0, 1.0] },
    PartDef { name: "Dress", parent: 0, tex: [0, 24], mirror: false, inflate: 0.0, origin: [-2.0, -0.4, -1.5], size: [4.0, 3.0, 2.0] },
    PartDef { name: "Head", parent: 0, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-2.0, -3.8, -1.6], size: [4.0, 4.0, 4.0] },
    PartDef { name: "Left_Wing", parent: 0, tex: [14, 10], mirror: true, inflate: 0.0, origin: [-1.8, -0.5, 0.5], size: [3.0, 12.0, 1.0] },
    PartDef { name: "Left_Leg", parent: 0, tex: [5, 17], mirror: false, inflate: 0.0, origin: [-0.6, -0.5, -0.9], size: [1.0, 6.0, 1.0] },
    PartDef { name: "Left_Wing2", parent: 0, tex: [24, 10], mirror: true, inflate: 0.0, origin: [-1.8, -0.5, 0.5], size: [3.0, 10.0, 1.0] },
    PartDef { name: "Left_Arm", parent: 0, tex: [0, 17], mirror: false, inflate: 0.0, origin: [-0.6, -0.5, -0.9], size: [1.0, 6.0, 1.0] },
];

pub static POSE: [Pose; 12] = [
    [0.0, 16.9, 0.5, 0.0, 0.0, 0.0],
    [0.0, -8.2, 0.0, 0.0, 0.0, 0.0],
    [-1.8, -7.0, 0.0, 0.0, 0.0, 0.174533],
    [-1.4, -5.0, -0.1, 0.523599, -0.018326, 1.047198],
    [-1.2, -6.3, 0.4, 0.523599, -0.261799, 1.745329],
    [-0.8, -1.5, 0.0, 0.0, 0.0, 0.0],
    [0.0, -2.5, 0.1, 0.0, 0.0, 0.0],
    [0.0, -8.0, -0.8, 0.0, 0.0, 0.0],
    [1.2, -6.3, 0.4, 0.523599, 0.261799, -1.745329],
    [0.8, -1.5, 0.0, 0.0, 0.0, 0.0],
    [1.4, -5.0, -0.1, 0.523599, 0.018326, -1.047198],
    [1.8, -7.0, 0.0, 0.0, 0.0, -0.174533],
];

pub const BODY: usize = 0;
pub const NECK: usize = 1;
pub const RIGHT_ARM: usize = 2;
pub const RIGHT_WING2: usize = 3;
pub const RIGHT_WING: usize = 4;
pub const RIGHT_LEG: usize = 5;
pub const DRESS: usize = 6;
pub const HEAD: usize = 7;
pub const LEFT_WING: usize = 8;
pub const LEFT_LEG: usize = 9;
pub const LEFT_WING2: usize = 10;
pub const LEFT_ARM: usize = 11;
