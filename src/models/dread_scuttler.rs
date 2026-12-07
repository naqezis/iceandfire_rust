//! Ice and Fire's `ModelDreadScuttler`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 128];

pub static PARTS: [PartDef; 33] = [
    PartDef { name: "Body2", parent: -1, tex: [70, 53], mirror: false, inflate: 0.0, origin: [-3.0, -2.7, -0.1], size: [6.0, 7.0, 4.0] },
    PartDef { name: "Body1", parent: 0, tex: [34, 47], mirror: false, inflate: 0.0, origin: [-3.5, -2.1, -6.3], size: [7.0, 8.0, 9.0] },
    PartDef { name: "legTopR1", parent: 1, tex: [0, 54], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0] },
    PartDef { name: "legMidR1_1", parent: 2, tex: [11, 50], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0] },
    PartDef { name: "legBottomR1", parent: 3, tex: [22, 51], mirror: false, inflate: 0.0, origin: [-1.01, 0.0, -0.9], size: [2.0, 18.0, 2.0] },
    PartDef { name: "Neck1", parent: 1, tex: [33, 22], mirror: false, inflate: 0.0, origin: [-2.5, -4.7, -2.5], size: [5.0, 6.0, 3.0] },
    PartDef { name: "HeadBase", parent: 5, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-4.5, -2.51, -10.1], size: [9.0, 8.0, 10.0] },
    PartDef { name: "palpTopL1", parent: 6, tex: [0, 73], mirror: true, inflate: 0.0, origin: [-1.5, 0.0, -0.5], size: [3.0, 7.0, 3.0] },
    PartDef { name: "palpMidL1", parent: 7, tex: [12, 74], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, -1.0], size: [2.0, 4.0, 3.0] },
    PartDef { name: "palpBottomR1", parent: 8, tex: [22, 72], mirror: true, inflate: 0.0, origin: [-1.01, 0.0, -0.9], size: [2.0, 5.0, 2.0] },
    PartDef { name: "palpTopR1", parent: 6, tex: [0, 73], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -0.5], size: [3.0, 7.0, 3.0] },
    PartDef { name: "palpMidR1", parent: 10, tex: [12, 74], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, -1.0], size: [2.0, 4.0, 3.0] },
    PartDef { name: "palpBottomR1_1", parent: 11, tex: [22, 72], mirror: true, inflate: 0.0, origin: [-1.01, 0.0, -0.9], size: [2.0, 5.0, 2.0] },
    PartDef { name: "legTopR1_1", parent: 1, tex: [0, 54], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0] },
    PartDef { name: "legMidR1_2", parent: 13, tex: [11, 50], mirror: true, inflate: 0.0, origin: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0] },
    PartDef { name: "legBottomR1_1", parent: 14, tex: [22, 51], mirror: true, inflate: 0.0, origin: [-1.01, 0.0, -0.9], size: [2.0, 18.0, 2.0] },
    PartDef { name: "legTopR2", parent: 0, tex: [0, 54], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0] },
    PartDef { name: "legMidR2", parent: 16, tex: [11, 50], mirror: true, inflate: 0.0, origin: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0] },
    PartDef { name: "legBottomR2", parent: 17, tex: [22, 51], mirror: true, inflate: 0.0, origin: [-1.01, 0.0, -0.9], size: [2.0, 18.0, 2.0] },
    PartDef { name: "Body3", parent: 0, tex: [36, 73], mirror: false, inflate: 0.0, origin: [-4.5, -3.4, -1.4], size: [9.0, 8.0, 10.0] },
    PartDef { name: "Body4", parent: 19, tex: [58, 35], mirror: false, inflate: 0.0, origin: [-3.0, -2.7, -1.5], size: [6.0, 7.0, 4.0] },
    PartDef { name: "Body5", parent: 20, tex: [82, 35], mirror: false, inflate: 0.0, origin: [-3.5, -3.7, -4.0], size: [7.0, 8.0, 9.0] },
    PartDef { name: "Tail1", parent: 21, tex: [64, 80], mirror: false, inflate: 0.0, origin: [-6.5, -4.2, -2.1], size: [13.0, 13.0, 17.0] },
    PartDef { name: "Tail2", parent: 22, tex: [60, 17], mirror: false, inflate: 0.0, origin: [-4.0, -2.7, -0.1], size: [8.0, 8.0, 8.0] },
    PartDef { name: "legTopR3_1", parent: 19, tex: [0, 54], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0] },
    PartDef { name: "legMidR3_1", parent: 24, tex: [11, 50], mirror: true, inflate: 0.0, origin: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0] },
    PartDef { name: "legBottomR3_1", parent: 25, tex: [22, 51], mirror: true, inflate: 0.0, origin: [-1.01, 0.0, -0.9], size: [2.0, 18.0, 2.0] },
    PartDef { name: "legTopR3", parent: 19, tex: [0, 54], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0] },
    PartDef { name: "legMidR3", parent: 27, tex: [11, 50], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0] },
    PartDef { name: "legBottomR3", parent: 28, tex: [22, 51], mirror: false, inflate: 0.0, origin: [-1.01, 0.0, -0.9], size: [2.0, 18.0, 2.0] },
    PartDef { name: "legTopR2_1", parent: 0, tex: [0, 54], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 7.0, 3.0] },
    PartDef { name: "legMidR2_1", parent: 30, tex: [11, 50], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -1.0], size: [3.0, 12.0, 2.0] },
    PartDef { name: "legBottomR2_1", parent: 31, tex: [22, 51], mirror: false, inflate: 0.0, origin: [-1.01, 0.0, -0.9], size: [2.0, 18.0, 2.0] },
];

pub static POSE: [Pose; 33] = [
    [0.0, 8.6, -6.0, -0.045553, 0.0, 0.0],
    [0.0, -1.2, 2.0, 0.045553, 0.0, 0.0],
    [-3.3, 1.0, 1.6, -0.453786, -0.698132, 0.994838],
    [0.0, 6.4, 0.1, 0.0, 0.0, 1.138304],
    [0.0, 10.4, 0.0, 0.0, 0.0, -1.320342],
    [0.0, 3.0, -6.0, -0.273144, 0.0, 0.0],
    [0.0, -4.1, 0.6, 1.138304, 0.0, 0.0],
    [2.4, -2.1, -9.4, -0.591841, 0.0, 0.0],
    [0.0, 6.4, 0.1, 1.229235, 0.0, 0.0],
    [0.0, 3.4, 0.0, 0.7285, 0.0, 0.0],
    [-2.4, -2.0, -9.4, -0.591841, 0.0, 0.0],
    [0.0, 6.4, 0.1, 1.229235, 0.0, 0.0],
    [0.0, 3.4, 0.0, 0.7285, 0.0, 0.0],
    [3.3, 1.0, 1.6, -0.453786, 0.698132, -0.994838],
    [0.0, 6.4, 0.1, 0.0, 0.0, -1.138304],
    [0.0, 10.4, 0.0, 0.0, 0.0, 1.320342],
    [3.3, -1.0, 7.6, 0.0, 0.0, -0.698132],
    [0.0, 6.4, 0.1, 0.0, 0.0, -1.138304],
    [0.0, 10.4, 0.0, 0.0, 0.0, 1.320342],
    [0.0, 0.2, 4.1, 0.0, 0.0, 0.0],
    [0.0, -0.4, 7.3, 0.409803, 0.0, 0.0],
    [0.0, -0.4, 4.2, 0.500909, 0.0, 0.0],
    [0.0, -2.4, 2.2, 0.273144, 0.0, 0.0],
    [0.0, 0.6, 12.0, 0.136659, 0.0, 0.0],
    [3.3, -1.0, 6.6, 0.500909, -0.227591, -0.774054],
    [0.0, 6.4, 0.1, 0.0, 0.0, -1.138304],
    [0.0, 10.4, 0.0, 0.0, 0.0, 1.320342],
    [-3.3, -1.0, 6.6, 0.500909, 0.227591, 0.774054],
    [0.0, 6.4, 0.1, 0.0, 0.0, 1.138304],
    [0.0, 10.4, 0.0, 0.0, 0.0, -1.320342],
    [-3.3, -1.0, 7.6, 0.0, 0.0, 0.698132],
    [0.0, 6.4, 0.1, 0.0, 0.0, 1.138304],
    [0.0, 10.4, 0.0, 0.0, 0.0, -1.320342],
];

pub const BODY2: usize = 0;
pub const BODY1: usize = 1;
pub const LEGTOPR1: usize = 2;
pub const LEGMIDR1_1: usize = 3;
pub const LEGBOTTOMR1: usize = 4;
pub const NECK1: usize = 5;
pub const HEADBASE: usize = 6;
pub const PALPTOPL1: usize = 7;
pub const PALPMIDL1: usize = 8;
pub const PALPBOTTOMR1: usize = 9;
pub const PALPTOPR1: usize = 10;
pub const PALPMIDR1: usize = 11;
pub const PALPBOTTOMR1_1: usize = 12;
pub const LEGTOPR1_1: usize = 13;
pub const LEGMIDR1_2: usize = 14;
pub const LEGBOTTOMR1_1: usize = 15;
pub const LEGTOPR2: usize = 16;
pub const LEGMIDR2: usize = 17;
pub const LEGBOTTOMR2: usize = 18;
pub const BODY3: usize = 19;
pub const BODY4: usize = 20;
pub const BODY5: usize = 21;
pub const TAIL1: usize = 22;
pub const TAIL2: usize = 23;
pub const LEGTOPR3_1: usize = 24;
pub const LEGMIDR3_1: usize = 25;
pub const LEGBOTTOMR3_1: usize = 26;
pub const LEGTOPR3: usize = 27;
pub const LEGMIDR3: usize = 28;
pub const LEGBOTTOMR3: usize = 29;
pub const LEGTOPR2_1: usize = 30;
pub const LEGMIDR2_1: usize = 31;
pub const LEGBOTTOMR2_1: usize = 32;
