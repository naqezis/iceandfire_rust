//! Ice and Fire's `ModelMyrmexSentinel`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 128];

pub static PARTS: [PartDef; 37] = [
    PartDef { name: "Body2", parent: -1, tex: [91, 57], mirror: false, inflate: 0.0, origin: [-3.0, -2.7, -1.1], size: [6.0, 7.0, 4.0] },
    PartDef { name: "legTopR2_1", parent: 0, tex: [0, 54], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 10.0, 3.0] },
    PartDef { name: "legMidR2_1", parent: 1, tex: [11, 50], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0] },
    PartDef { name: "legBottomR2_1", parent: 2, tex: [22, 51], mirror: false, inflate: 0.0, origin: [-1.01, 0.0, -0.9], size: [2.0, 16.0, 2.0] },
    PartDef { name: "Body1", parent: 0, tex: [34, 47], mirror: false, inflate: 0.0, origin: [-3.5, -4.1, -12.8], size: [7.0, 9.0, 20.0] },
    PartDef { name: "legTopR1", parent: 4, tex: [0, 75], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -1.5], size: [3.0, 17.0, 3.0] },
    PartDef { name: "legMidR1", parent: 5, tex: [12, 75], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -1.0], size: [2.0, 17.0, 4.0] },
    PartDef { name: "legBottomR1", parent: 6, tex: [0, 98], mirror: false, inflate: 0.0, origin: [-1.02, 0.0, -2.9], size: [3.0, 20.0, 6.0] },
    PartDef { name: "legTopR1_1", parent: 4, tex: [0, 75], mirror: true, inflate: 0.0, origin: [-1.5, 0.0, -1.5], size: [3.0, 17.0, 3.0] },
    PartDef { name: "legMidR1_1", parent: 8, tex: [12, 75], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -1.0], size: [2.0, 17.0, 4.0] },
    PartDef { name: "legBottomR1_1", parent: 9, tex: [0, 98], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -2.9], size: [3.0, 20.0, 6.0] },
    PartDef { name: "Neck1", parent: 4, tex: [32, 22], mirror: false, inflate: 0.0, origin: [-2.5, -2.0, -5.5], size: [5.0, 5.0, 7.0] },
    PartDef { name: "HeadBase", parent: 11, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-4.0, -2.51, -10.1], size: [8.0, 6.0, 10.0] },
    PartDef { name: "MandibleR", parent: 12, tex: [0, 25], mirror: true, inflate: 0.0, origin: [-2.0, -2.51, -5.1], size: [4.0, 2.0, 6.0] },
    PartDef { name: "MandibleL", parent: 12, tex: [0, 25], mirror: false, inflate: 0.0, origin: [-2.0, -2.51, -5.1], size: [4.0, 2.0, 6.0] },
    PartDef { name: "EyeL", parent: 12, tex: [39, 0], mirror: false, inflate: 0.0, origin: [-1.5, -1.0, -3.5], size: [3.0, 2.0, 7.0] },
    PartDef { name: "EyeR", parent: 12, tex: [39, 0], mirror: true, inflate: 0.0, origin: [-1.5, -1.0, -3.5], size: [3.0, 2.0, 7.0] },
    PartDef { name: "legTopR2", parent: 0, tex: [0, 54], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 10.0, 3.0] },
    PartDef { name: "legMidR2", parent: 17, tex: [11, 50], mirror: true, inflate: 0.0, origin: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0] },
    PartDef { name: "legBottomR2", parent: 18, tex: [22, 51], mirror: true, inflate: 0.0, origin: [-1.01, 0.0, -0.9], size: [2.0, 16.0, 2.0] },
    PartDef { name: "Body3", parent: 0, tex: [36, 76], mirror: false, inflate: 0.0, origin: [-4.5, -3.4, -1.4], size: [9.0, 9.0, 9.0] },
    PartDef { name: "legTopR3_1", parent: 20, tex: [0, 54], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 10.0, 3.0] },
    PartDef { name: "legMidR3_1", parent: 21, tex: [11, 50], mirror: true, inflate: 0.0, origin: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0] },
    PartDef { name: "legBottomR3_1", parent: 22, tex: [22, 51], mirror: true, inflate: 0.0, origin: [-1.01, 0.0, -0.9], size: [2.0, 16.0, 2.0] },
    PartDef { name: "legTopR3", parent: 20, tex: [0, 54], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 10.0, 3.0] },
    PartDef { name: "legMidR3", parent: 24, tex: [11, 50], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0] },
    PartDef { name: "legBottomR3", parent: 25, tex: [22, 51], mirror: false, inflate: 0.0, origin: [-1.01, 0.0, -0.9], size: [2.0, 16.0, 2.0] },
    PartDef { name: "Tail1", parent: 20, tex: [65, 35], mirror: false, inflate: 0.0, origin: [-2.0, -2.2, -0.1], size: [4.0, 5.0, 5.0] },
    PartDef { name: "Tail2", parent: 27, tex: [100, 20], mirror: false, inflate: 0.0, origin: [-2.5, -3.5, -0.1], size: [5.0, 6.0, 7.0] },
    PartDef { name: "Tail3", parent: 28, tex: [65, 35], mirror: false, inflate: 0.0, origin: [-2.0, -2.2, -1.3], size: [4.0, 5.0, 5.0] },
    PartDef { name: "Tail4", parent: 29, tex: [100, 20], mirror: false, inflate: 0.0, origin: [-2.5, -3.5, -0.1], size: [5.0, 6.0, 7.0] },
    PartDef { name: "Tail5", parent: 30, tex: [65, 35], mirror: false, inflate: 0.0, origin: [-2.0, -2.2, -1.3], size: [4.0, 5.0, 5.0] },
    PartDef { name: "Tail6", parent: 31, tex: [100, 20], mirror: false, inflate: 0.0, origin: [-2.5, -3.5, -0.1], size: [5.0, 6.0, 7.0] },
    PartDef { name: "Tail7", parent: 32, tex: [65, 35], mirror: false, inflate: 0.0, origin: [-2.0, -2.2, -1.3], size: [4.0, 5.0, 5.0] },
    PartDef { name: "Tail8", parent: 33, tex: [80, 38], mirror: false, inflate: 0.0, origin: [-5.5, -3.2, 0.9], size: [11.0, 7.0, 11.0] },
    PartDef { name: "Tail9", parent: 34, tex: [60, 17], mirror: false, inflate: 0.0, origin: [-4.0, -2.7, -0.1], size: [8.0, 6.0, 7.0] },
    PartDef { name: "Stinger", parent: 35, tex: [60, 0], mirror: false, inflate: 0.0, origin: [-1.0, -2.7, -1.7], size: [2.0, 10.0, 2.0] },
];

pub static POSE: [Pose; 37] = [
    [0.0, 4.0, -6.0, -0.045553, 0.0, 0.0],
    [-3.3, 1.0, 1.6, -0.523599, -0.523599, 0.698132],
    [0.0, 8.4, 0.1, 0.0, 0.0, 1.138304],
    [0.0, 10.4, 0.0, 0.0, 0.0, -1.320342],
    [0.0, -3.7, -4.0, -0.819607, 0.0, 0.0],
    [-3.3, 0.0, -8.4, 1.22173, 0.0, 0.182038],
    [0.0, 15.4, 0.1, -2.792527, 0.0, 0.0],
    [0.0, 17.4, 0.0, 2.96706, 0.0, 0.0],
    [3.3, 0.0, -8.4, 1.22173, 0.0, -0.182038],
    [0.0, 15.4, 0.1, -2.792527, 0.0, 0.0],
    [0.0, 17.4, 0.0, 2.96706, 0.0, 0.0],
    [0.0, -2.0, -13.0, 0.36425, 0.0, 0.0],
    [0.0, -1.1, -4.4, 1.092751, 0.0, 0.0],
    [-3.4, 3.7, -7.7, 0.174533, -0.182038, 0.0],
    [3.4, 3.7, -7.7, 0.174533, 0.182038, 0.0],
    [4.0, -0.3, -3.5, 0.226893, -0.087266, 1.570796],
    [-4.0, -0.3, -3.5, 0.226893, 0.087266, -1.570796],
    [3.3, 1.0, 1.6, -0.523599, 0.523599, -0.698132],
    [0.0, 8.4, 0.1, 0.0, 0.0, -1.138304],
    [0.0, 10.4, 0.0, 0.0, 0.0, 1.320342],
    [0.0, 0.2, 4.1, 0.0, 0.0, 0.0],
    [3.3, 1.0, 1.6, 0.500909, -0.227591, -0.645772],
    [0.0, 8.4, 0.1, 0.0, 0.0, -1.138304],
    [0.0, 10.4, 0.0, 0.0, 0.0, 1.320342],
    [-3.3, 1.0, 1.6, 0.500909, 0.227591, 0.645772],
    [0.0, 8.4, 0.1, 0.0, 0.0, 1.138304],
    [0.0, 10.4, 0.0, 0.0, 0.0, -1.320342],
    [0.0, -0.4, 6.4, -0.045553, 0.0, 0.0],
    [0.0, 0.7, 3.2, 0.455356, 0.0, 0.0],
    [0.0, -1.0, 6.4, 0.682947, 0.0, 0.0],
    [0.0, 0.7, 3.2, 0.273144, 0.0, 0.0],
    [0.0, -1.0, 6.4, 0.409803, 0.0, 0.0],
    [0.0, 0.7, 3.2, 0.182038, 0.0, 0.0],
    [0.0, -1.0, 6.4, 0.409803, 0.0, 0.0],
    [0.0, 0.6, 1.2, 0.682947, 0.0, 0.0],
    [0.0, -0.4, 9.0, 0.182038, 0.0, 0.0],
    [0.0, -0.4, 6.0, 2.868449, 0.0, 0.0],
];

pub const BODY2: usize = 0;
pub const LEGTOPR2_1: usize = 1;
pub const LEGMIDR2_1: usize = 2;
pub const LEGBOTTOMR2_1: usize = 3;
pub const BODY1: usize = 4;
pub const LEGTOPR1: usize = 5;
pub const LEGMIDR1: usize = 6;
pub const LEGBOTTOMR1: usize = 7;
pub const LEGTOPR1_1: usize = 8;
pub const LEGMIDR1_1: usize = 9;
pub const LEGBOTTOMR1_1: usize = 10;
pub const NECK1: usize = 11;
pub const HEADBASE: usize = 12;
pub const MANDIBLER: usize = 13;
pub const MANDIBLEL: usize = 14;
pub const EYEL: usize = 15;
pub const EYER: usize = 16;
pub const LEGTOPR2: usize = 17;
pub const LEGMIDR2: usize = 18;
pub const LEGBOTTOMR2: usize = 19;
pub const BODY3: usize = 20;
pub const LEGTOPR3_1: usize = 21;
pub const LEGMIDR3_1: usize = 22;
pub const LEGBOTTOMR3_1: usize = 23;
pub const LEGTOPR3: usize = 24;
pub const LEGMIDR3: usize = 25;
pub const LEGBOTTOMR3: usize = 26;
pub const TAIL1: usize = 27;
pub const TAIL2: usize = 28;
pub const TAIL3: usize = 29;
pub const TAIL4: usize = 30;
pub const TAIL5: usize = 31;
pub const TAIL6: usize = 32;
pub const TAIL7: usize = 33;
pub const TAIL8: usize = 34;
pub const TAIL9: usize = 35;
pub const STINGER: usize = 36;
