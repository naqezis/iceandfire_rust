//! Ice and Fire's `ModelSiren`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 64];

pub static PARTS: [PartDef; 19] = [
    PartDef { name: "Tail_1", parent: -1, tex: [0, 35], mirror: false, inflate: 0.1, origin: [-4.0, -0.1, -1.8], size: [8.0, 11.0, 5.0] },
    PartDef { name: "Fin1", parent: 0, tex: [84, 34], mirror: false, inflate: 0.0, origin: [-1.0, -5.4, 0.8], size: [1.0, 11.0, 3.0] },
    PartDef { name: "Tail_2", parent: 0, tex: [27, 34], mirror: false, inflate: 0.0, origin: [-3.5, 0.0, -1.9], size: [7.0, 11.0, 5.0] },
    PartDef { name: "Fin2", parent: 2, tex: [72, 34], mirror: false, inflate: 0.0, origin: [-1.0, -5.5, 0.8], size: [1.0, 11.0, 4.0] },
    PartDef { name: "Tail_3", parent: 2, tex: [52, 34], mirror: false, inflate: 0.0, origin: [-3.0, 0.0, -1.9], size: [6.0, 13.0, 4.0] },
    PartDef { name: "Fin3", parent: 4, tex: [72, 15], mirror: false, inflate: 0.0, origin: [-0.9, -5.5, 0.3], size: [1.0, 13.0, 3.0] },
    PartDef { name: "FlukeL", parent: 4, tex: [106, 34], mirror: false, inflate: 0.0, origin: [-3.5, -0.1, -0.5], size: [7.0, 11.0, 1.0] },
    PartDef { name: "FlukeR", parent: 4, tex: [106, 34], mirror: true, inflate: 0.0, origin: [-3.5, -0.1, -0.5], size: [7.0, 11.0, 1.0] },
    PartDef { name: "Body", parent: 0, tex: [16, 16], mirror: false, inflate: 0.0, origin: [-4.0, -12.0, -2.0], size: [8.0, 12.0, 4.0] },
    PartDef { name: "Left_Arm", parent: 8, tex: [40, 16], mirror: true, inflate: 0.0, origin: [-1.0, -2.0, -2.0], size: [3.0, 12.0, 4.0] },
    PartDef { name: "Neck", parent: 8, tex: [40, 8], mirror: false, inflate: 0.0, origin: [-3.0, -3.7, -1.0], size: [6.0, 4.0, 1.0] },
    PartDef { name: "Head", parent: 8, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0] },
    PartDef { name: "HairR", parent: 11, tex: [80, 16], mirror: false, inflate: 0.0, origin: [-1.9, -10.7, -0.3], size: [2.0, 11.0, 4.0] },
    PartDef { name: "Mouth", parent: 11, tex: [38, 0], mirror: false, inflate: 0.0, origin: [-2.5, -0.6, -4.6], size: [4.0, 3.0, 2.0] },
    PartDef { name: "Hair1", parent: 11, tex: [80, 16], mirror: false, inflate: 0.0, origin: [-3.5, -10.7, -0.3], size: [7.0, 11.0, 4.0] },
    PartDef { name: "Hair2", parent: 14, tex: [81, 16], mirror: false, inflate: 0.0, origin: [-3.5, -11.9, 0.2], size: [7.0, 11.0, 3.0] },
    PartDef { name: "Jaw", parent: 11, tex: [24, 0], mirror: false, inflate: 0.0, origin: [-2.0, -0.6, -4.6], size: [4.0, 1.0, 3.0] },
    PartDef { name: "HairL", parent: 11, tex: [80, 16], mirror: true, inflate: 0.0, origin: [0.1, -10.7, -0.3], size: [2.0, 11.0, 4.0] },
    PartDef { name: "Right_Arm", parent: 8, tex: [40, 16], mirror: false, inflate: 0.0, origin: [-2.0, -2.0, -2.0], size: [3.0, 12.0, 4.0] },
];

pub static POSE: [Pose; 19] = [
    [0.0, 22.2, -0.2, 1.570796, 0.0, 0.0],
    [0.0, 6.1, 1.9, 0.0, 0.0, 0.0],
    [0.0, 10.4, 0.1, 0.0, 0.0, 0.0],
    [0.0, 5.8, 1.9, 0.0, 0.0, 0.0],
    [0.0, 10.4, 0.1, 0.0, 0.0, 0.0],
    [0.0, 6.1, 1.9, 0.0, 0.0, 0.0],
    [0.0, 12.3, 0.1, -0.034907, -0.087266, -0.523599],
    [0.0, 12.3, 0.1, -0.034907, 0.087266, 0.523599],
    [0.0, 0.9, 1.0, -0.819607, 0.0, 0.0],
    [5.0, -10.0, 0.0, -0.698132, 0.0, 0.0],
    [0.0, -12.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, -12.0, 0.0, -0.455356, 0.0, 0.0],
    [-1.8, -7.8, 3.2, -2.583087, 0.0, 0.087266],
    [0.5, -1.3, 0.0, -0.36425, 0.0, 0.0],
    [0.0, -7.8, 3.2, -2.185501, 0.0, 0.0],
    [0.0, -1.5, 2.9, -0.227591, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.045553, 0.0, 0.0],
    [1.8, -7.3, 3.2, -2.583087, 0.0, -0.087266],
    [-5.0, -10.0, 0.0, -0.698132, 0.045553, 0.0],
];

pub const TAIL_1: usize = 0;
pub const FIN1: usize = 1;
pub const TAIL_2: usize = 2;
pub const FIN2: usize = 3;
pub const TAIL_3: usize = 4;
pub const FIN3: usize = 5;
pub const FLUKEL: usize = 6;
pub const FLUKER: usize = 7;
pub const BODY: usize = 8;
pub const LEFT_ARM: usize = 9;
pub const NECK: usize = 10;
pub const HEAD: usize = 11;
pub const HAIRR: usize = 12;
pub const MOUTH: usize = 13;
pub const HAIR1: usize = 14;
pub const HAIR2: usize = 15;
pub const JAW: usize = 16;
pub const HAIRL: usize = 17;
pub const RIGHT_ARM: usize = 18;
