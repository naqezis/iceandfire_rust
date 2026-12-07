//! Ice and Fire's `ModelHippocampus`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 128];

pub static PARTS: [PartDef; 34] = [
    PartDef { name: "Body", parent: -1, tex: [0, 34], mirror: false, inflate: 0.0, origin: [-5.0, -8.0, -19.0], size: [10.0, 10.0, 24.0] },
    PartDef { name: "Saddle", parent: 0, tex: [80, 0], mirror: false, inflate: 0.0, origin: [-5.0, 0.0, -3.0], size: [10.0, 1.0, 8.0] },
    PartDef { name: "Saddleback", parent: 1, tex: [80, 9], mirror: false, inflate: 0.0, origin: [-4.0, -1.0, 3.0], size: [8.0, 1.0, 2.0] },
    PartDef { name: "StirrupR", parent: 1, tex: [80, 0], mirror: false, inflate: 0.0, origin: [-0.5, 0.0, -0.5], size: [1.0, 6.0, 1.0] },
    PartDef { name: "StirrupIronR", parent: 3, tex: [74, 4], mirror: false, inflate: 0.0, origin: [-0.5, 6.0, -1.0], size: [1.0, 2.0, 2.0] },
    PartDef { name: "ChestL", parent: 1, tex: [0, 47], mirror: false, inflate: 0.0, origin: [-3.0, 0.0, 0.0], size: [8.0, 8.0, 3.0] },
    PartDef { name: "StirrupL", parent: 1, tex: [70, 0], mirror: false, inflate: 0.0, origin: [-0.5, 0.0, -0.5], size: [1.0, 6.0, 1.0] },
    PartDef { name: "StirrupIronL", parent: 6, tex: [74, 0], mirror: false, inflate: 0.0, origin: [-0.5, 6.0, -1.0], size: [1.0, 2.0, 2.0] },
    PartDef { name: "SaddleFront", parent: 1, tex: [106, 9], mirror: false, inflate: 0.0, origin: [-1.5, -1.0, -3.0], size: [3.0, 1.0, 2.0] },
    PartDef { name: "ChestR", parent: 1, tex: [0, 34], mirror: false, inflate: 0.0, origin: [-3.0, 0.0, -3.0], size: [8.0, 8.0, 3.0] },
    PartDef { name: "FrontThighL", parent: 0, tex: [96, 29], mirror: true, inflate: 0.0, origin: [-2.5, -2.0, -2.5], size: [4.0, 9.0, 5.0] },
    PartDef { name: "FrontLegL", parent: 10, tex: [96, 43], mirror: true, inflate: 0.0, origin: [-2.0, 0.0, -1.5], size: [3.0, 5.0, 3.0] },
    PartDef { name: "FrontFootL", parent: 11, tex: [96, 51], mirror: true, inflate: 0.0, origin: [-2.5, 0.0, -2.0], size: [4.0, 3.0, 4.0] },
    PartDef { name: "FinL", parent: 12, tex: [80, 43], mirror: true, inflate: 0.0, origin: [-0.5, -7.6, 2.2], size: [1.0, 9.0, 5.0] },
    PartDef { name: "FinRBack", parent: 0, tex: [80, 43], mirror: false, inflate: 0.0, origin: [-2.0, -4.5, 0.4], size: [1.0, 6.0, 7.0] },
    PartDef { name: "Neck", parent: 0, tex: [0, 12], mirror: false, inflate: 0.0, origin: [-2.05, -13.1, -4.0], size: [4.0, 14.0, 8.0] },
    PartDef { name: "Mane", parent: 15, tex: [57, 33], mirror: false, inflate: 0.0, origin: [0.0, -8.6, 3.5], size: [1.0, 18.0, 6.0] },
    PartDef { name: "Head", parent: 15, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-2.5, -2.9, -7.0], size: [5.0, 5.0, 7.0] },
    PartDef { name: "BottomJaw", parent: 17, tex: [24, 27], mirror: false, inflate: 0.0, origin: [-2.0, 0.0, -6.5], size: [4.0, 2.0, 5.0] },
    PartDef { name: "NoseBand", parent: 17, tex: [85, 60], mirror: false, inflate: 0.0, origin: [-3.0, -11.1, -7.0], size: [6.0, 6.0, 12.0] },
    PartDef { name: "ReinL", parent: 19, tex: [46, 55], mirror: false, inflate: 0.0, origin: [3.1, -6.3, -3.4], size: [0.0, 3.0, 19.0] },
    PartDef { name: "ReinR", parent: 19, tex: [46, 55], mirror: true, inflate: 0.0, origin: [-3.1, -6.0, -3.4], size: [0.0, 3.0, 19.0] },
    PartDef { name: "TopJaw", parent: 17, tex: [24, 18], mirror: false, inflate: 0.0, origin: [-2.0, -2.6, -7.0], size: [4.0, 3.0, 6.0] },
    PartDef { name: "FrontThighR", parent: 0, tex: [96, 29], mirror: false, inflate: 0.0, origin: [-1.5, -2.0, -2.5], size: [4.0, 9.0, 5.0] },
    PartDef { name: "FrontLegR", parent: 23, tex: [96, 43], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [3.0, 5.0, 3.0] },
    PartDef { name: "FrontFootR", parent: 24, tex: [96, 51], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -2.0], size: [4.0, 3.0, 4.0] },
    PartDef { name: "FinR", parent: 25, tex: [80, 43], mirror: false, inflate: 0.0, origin: [-0.5, -7.6, 2.2], size: [1.0, 9.0, 5.0] },
    PartDef { name: "FinLBack", parent: 0, tex: [80, 43], mirror: true, inflate: 0.0, origin: [1.0, -4.5, 0.4], size: [1.0, 6.0, 7.0] },
    PartDef { name: "Tail_1", parent: 0, tex: [0, 80], mirror: false, inflate: 0.0, origin: [-4.0, 0.0, -4.0], size: [8.0, 13.0, 8.0] },
    PartDef { name: "Fin", parent: 28, tex: [57, 33], mirror: false, inflate: 0.0, origin: [0.0, -10.1, 3.7], size: [1.0, 18.0, 5.0] },
    PartDef { name: "Tail_2", parent: 28, tex: [37, 80], mirror: false, inflate: 0.0, origin: [-3.5, 0.0, -3.0], size: [7.0, 11.0, 6.0] },
    PartDef { name: "Tail_3", parent: 30, tex: [44, 102], mirror: false, inflate: 0.0, origin: [-3.0, 0.0, -1.9], size: [6.0, 16.0, 4.0] },
    PartDef { name: "FlukeL", parent: 31, tex: [106, 90], mirror: false, inflate: 0.0, origin: [-3.5, -0.1, -0.5], size: [7.0, 18.0, 1.0] },
    PartDef { name: "FlukeR", parent: 31, tex: [106, 90], mirror: true, inflate: 0.0, origin: [-3.5, -0.1, -0.5], size: [7.0, 18.0, 1.0] },
];

pub static POSE: [Pose; 34] = [
    [0.0, 11.0, 9.0, 0.0, 0.0, 0.0],
    [0.0, -8.9, -7.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-5.0, 1.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [4.5, 1.0, 8.0, 0.0, 1.570796, 0.0],
    [5.0, 1.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-4.5, 1.0, 8.0, 0.0, 1.570796, 0.0],
    [4.0, -2.0, -16.7, 0.0, 0.0, -0.226893],
    [0.0, 7.0, 0.0, 0.628319, 0.0, 0.0],
    [0.0, 5.0, 0.0, 0.0, 0.0, 0.0],
    [-0.5, 1.0, -0.7, 0.0, 0.0, 0.0],
    [-3.1, 0.0, -0.7, -0.523599, -0.174533, 0.174533],
    [0.0, -4.4, -16.3, 0.682947, 0.0, 0.0],
    [0.0, -5.6, -0.3, 0.0, 0.0, 0.0],
    [0.0, -10.6, 2.7, -0.091106, 0.0, 0.0],
    [0.0, 0.3, -5.5, 0.0, 0.0, 0.0],
    [0.0, 7.9, -4.5, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, -0.043633, 0.0, 0.0],
    [0.0, 0.0, 0.0, -0.043633, 0.0, 0.0],
    [0.0, -0.1, -5.6, 0.0, 0.0, 0.0],
    [-4.0, -2.0, -16.7, 0.0, 0.0, 0.226893],
    [0.0, 7.0, 0.0, 0.628319, 0.0, 0.0],
    [0.0, 5.0, 0.0, 0.0, 0.0, 0.0],
    [0.5, 1.0, -0.7, 0.0, 0.0, 0.0],
    [3.1, 0.0, -0.7, -0.523599, 0.174533, -0.174533],
    [0.0, -3.3, 2.5, 1.502554, 0.0, 0.0],
    [0.0, 8.2, -0.7, -0.091106, 0.0, 0.0],
    [0.0, 11.8, 0.1, -0.091106, 0.0, 0.0],
    [0.0, 10.4, 0.1, 0.227591, 0.0, 0.0],
    [0.0, 16.2, 0.1, -0.034907, -0.087266, -0.523599],
    [0.0, 16.2, 0.1, -0.034907, 0.087266, 0.523599],
];

pub const BODY: usize = 0;
pub const SADDLE: usize = 1;
pub const SADDLEBACK: usize = 2;
pub const STIRRUPR: usize = 3;
pub const STIRRUPIRONR: usize = 4;
pub const CHESTL: usize = 5;
pub const STIRRUPL: usize = 6;
pub const STIRRUPIRONL: usize = 7;
pub const SADDLEFRONT: usize = 8;
pub const CHESTR: usize = 9;
pub const FRONTTHIGHL: usize = 10;
pub const FRONTLEGL: usize = 11;
pub const FRONTFOOTL: usize = 12;
pub const FINL: usize = 13;
pub const FINRBACK: usize = 14;
pub const NECK: usize = 15;
pub const MANE: usize = 16;
pub const HEAD: usize = 17;
pub const BOTTOMJAW: usize = 18;
pub const NOSEBAND: usize = 19;
pub const REINL: usize = 20;
pub const REINR: usize = 21;
pub const TOPJAW: usize = 22;
pub const FRONTTHIGHR: usize = 23;
pub const FRONTLEGR: usize = 24;
pub const FRONTFOOTR: usize = 25;
pub const FINR: usize = 26;
pub const FINLBACK: usize = 27;
pub const TAIL_1: usize = 28;
pub const FIN: usize = 29;
pub const TAIL_2: usize = 30;
pub const TAIL_3: usize = 31;
pub const FLUKEL: usize = 32;
pub const FLUKER: usize = 33;
