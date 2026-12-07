//! Ice and Fire's `ModelHydraHead`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [256, 128];

pub static PARTS: [PartDef; 14] = [
    PartDef { name: "Neck1", parent: -1, tex: [56, 80], mirror: false, inflate: 0.0, origin: [-2.5, -3.0, -7.0], size: [5.0, 6.0, 9.0] },
    PartDef { name: "Neck2", parent: 0, tex: [85, 72], mirror: false, inflate: 0.0, origin: [-2.0, -2.8, -7.0], size: [4.0, 5.0, 8.0] },
    PartDef { name: "Neck3", parent: 1, tex: [25, 90], mirror: false, inflate: 0.0, origin: [-1.92, -2.0, -8.0], size: [4.0, 4.0, 9.0] },
    PartDef { name: "Neck4", parent: 2, tex: [35, 70], mirror: true, inflate: 0.0, origin: [-2.0, -2.0, -8.2], size: [4.0, 4.0, 9.0] },
    PartDef { name: "neckSpike2", parent: 3, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 4.0] },
    PartDef { name: "HeadPivot", parent: 3, tex: [6, 77], mirror: false, inflate: 0.0, origin: [0.0, 0.0, 0.0], size: [0.0, 0.0, 0.0] },
    PartDef { name: "Head1", parent: 5, tex: [6, 77], mirror: false, inflate: 0.0, origin: [-3.0, -1.3, -2.5], size: [6.0, 3.0, 4.0] },
    PartDef { name: "LowerJaw1", parent: 6, tex: [6, 63], mirror: false, inflate: 0.0, origin: [-2.0, -0.6, -7.0], size: [4.0, 1.0, 7.0] },
    PartDef { name: "TeethL1", parent: 7, tex: [6, 44], mirror: false, inflate: 0.0, origin: [-1.9, 0.8, -4.1], size: [2.0, 2.0, 6.0] },
    PartDef { name: "TeethR1", parent: 8, tex: [6, 44], mirror: true, inflate: 0.0, origin: [-0.2, 0.8, -4.1], size: [2.0, 2.0, 6.0] },
    PartDef { name: "TeethTR1", parent: 6, tex: [6, 44], mirror: false, inflate: 0.0, origin: [-1.9, 0.8, -4.1], size: [2.0, 2.0, 6.0] },
    PartDef { name: "TeethTL1", parent: 10, tex: [6, 44], mirror: true, inflate: 0.0, origin: [-0.2, 0.8, -4.1], size: [2.0, 2.0, 6.0] },
    PartDef { name: "UpperJaw1", parent: 6, tex: [6, 54], mirror: false, inflate: 0.0, origin: [-2.5, -1.7, -5.8], size: [5.0, 3.0, 6.0] },
    PartDef { name: "neckSpike1", parent: 3, tex: [40, 0], mirror: false, inflate: 0.0, origin: [-0.5, -0.5, 0.0], size: [1.0, 1.0, 3.0] },
];

pub static POSE: [Pose; 14] = [
    [-0.0, 1.5, -0.2, -0.349066, 0.0, 0.0],
    [0.0, 0.2, -6.8, -0.523599, 0.0, 0.0],
    [0.0, -0.5, -6.7, -0.122173, -0.0, 0.0],
    [0.0, 0.0, -7.4, 0.471239, 0.0, 0.0],
    [0.0, -0.9, -3.7, 0.682947, -0.0, 0.0],
    [0.0, -0.2, -8.3, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.785398, -0.0, 0.0],
    [0.0, 1.9, -0.8, 0.0, 0.0, 0.0],
    [0.0, 0.9, -2.8, 0.045553, -0.0, -3.141593],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, -0.4, -3.6, -0.091106, -0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, -2.4, 0.091106, -0.0, 0.0],
    [0.0, -1.2, -6.0, 0.774054, 0.0, 0.0],
];

pub const NECK1: usize = 0;
pub const NECK2: usize = 1;
pub const NECK3: usize = 2;
pub const NECK4: usize = 3;
pub const NECKSPIKE2: usize = 4;
pub const HEADPIVOT: usize = 5;
pub const HEAD1: usize = 6;
pub const LOWERJAW1: usize = 7;
pub const TEETHL1: usize = 8;
pub const TEETHR1: usize = 9;
pub const TEETHTR1: usize = 10;
pub const TEETHTL1: usize = 11;
pub const UPPERJAW1: usize = 12;
pub const NECKSPIKE1: usize = 13;
