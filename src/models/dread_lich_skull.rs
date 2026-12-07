//! Ice and Fire's `ModelDreadLichSkull`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [64, 32];

pub static PARTS: [PartDef; 2] = [
    PartDef { name: "bipedHead", parent: -1, tex: [0, 0], mirror: false, inflate: -0.5, origin: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0] },
    PartDef { name: "bipedHeadwear", parent: -1, tex: [32, 0], mirror: false, inflate: 0.0, origin: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0] },
];

pub static POSE: [Pose; 2] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
];

pub const BIPEDHEAD: usize = 0;
pub const BIPEDHEADWEAR: usize = 1;
