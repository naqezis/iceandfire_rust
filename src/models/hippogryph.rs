//! Ice and Fire's `ModelHippogryph`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [256, 128];

pub static PARTS: [PartDef; 62] = [
    PartDef { name: "Body", parent: -1, tex: [0, 34], mirror: false, inflate: 0.0, origin: [-5.0, -8.0, -19.0], size: [10.0, 10.0, 24.0] },
    PartDef { name: "HindThighL", parent: 0, tex: [96, 29], mirror: true, inflate: 0.0, origin: [-2.5, -2.0, -2.5], size: [4.0, 9.0, 5.0] },
    PartDef { name: "HindLegL", parent: 1, tex: [96, 43], mirror: true, inflate: 0.0, origin: [-2.0, 0.0, -1.5], size: [3.0, 5.0, 3.0] },
    PartDef { name: "HindFootL", parent: 2, tex: [96, 51], mirror: true, inflate: 0.0, origin: [-2.5, 0.0, -2.0], size: [4.0, 3.0, 4.0] },
    PartDef { name: "BackLegR1_1", parent: 0, tex: [66, 40], mirror: true, inflate: 0.0, origin: [-1.5, 0.0, -1.5], size: [3.0, 8.0, 4.0] },
    PartDef { name: "BackLegR2_1", parent: 4, tex: [81, 42], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, -0.7], size: [2.0, 10.0, 3.0] },
    PartDef { name: "ToeL4_1", parent: 5, tex: [51, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0] },
    PartDef { name: "ToeR3_1", parent: 5, tex: [51, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0] },
    PartDef { name: "ToeR1_1", parent: 5, tex: [51, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0] },
    PartDef { name: "ToeR2_1", parent: 5, tex: [51, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0] },
    PartDef { name: "WingL", parent: 0, tex: [100, 107], mirror: true, inflate: 0.0, origin: [-0.1, 0.0, -5.0], size: [1.0, 8.0, 12.0] },
    PartDef { name: "WingL2", parent: 10, tex: [80, 90], mirror: true, inflate: 0.0, origin: [-0.6, -2.5, -2.1], size: [1.0, 11.0, 11.0] },
    PartDef { name: "WingL21", parent: 11, tex: [80, 90], mirror: true, inflate: 0.0, origin: [-0.4, -2.5, -2.1], size: [1.0, 11.0, 11.0] },
    PartDef { name: "WingL3", parent: 11, tex: [124, 86], mirror: true, inflate: 0.0, origin: [-0.7, -0.1, -2.0], size: [1.0, 18.0, 10.0] },
    PartDef { name: "FingerL2", parent: 13, tex: [50, 80], mirror: false, inflate: 0.0, origin: [-0.8, -0.1, -2.0], size: [1.0, 14.0, 3.0] },
    PartDef { name: "FingerL3", parent: 13, tex: [40, 80], mirror: false, inflate: 0.0, origin: [-0.8, -0.1, -2.0], size: [1.0, 16.0, 3.0] },
    PartDef { name: "FingerL1", parent: 13, tex: [60, 80], mirror: false, inflate: 0.0, origin: [-0.8, -0.1, -2.0], size: [1.0, 11.0, 3.0] },
    PartDef { name: "FingerL4", parent: 13, tex: [30, 80], mirror: false, inflate: 0.0, origin: [-0.9, -0.1, -2.0], size: [1.0, 11.0, 3.0] },
    PartDef { name: "Saddle", parent: 0, tex: [80, 0], mirror: false, inflate: 0.0, origin: [-5.0, 0.0, -3.0], size: [10.0, 1.0, 8.0] },
    PartDef { name: "StirrupL", parent: 18, tex: [70, 0], mirror: false, inflate: 0.0, origin: [-0.5, 0.0, -0.5], size: [1.0, 6.0, 1.0] },
    PartDef { name: "StirrupIronL", parent: 19, tex: [74, 0], mirror: false, inflate: 0.0, origin: [-0.5, 6.0, -1.0], size: [1.0, 2.0, 2.0] },
    PartDef { name: "Saddleback", parent: 18, tex: [80, 9], mirror: false, inflate: 0.0, origin: [-4.0, -1.0, 3.0], size: [8.0, 1.0, 2.0] },
    PartDef { name: "SaddleFront", parent: 18, tex: [106, 9], mirror: false, inflate: 0.0, origin: [-1.5, -1.0, -3.0], size: [3.0, 1.0, 2.0] },
    PartDef { name: "StirrupR", parent: 18, tex: [80, 0], mirror: false, inflate: 0.0, origin: [-0.5, 0.0, -0.5], size: [1.0, 6.0, 1.0] },
    PartDef { name: "StirrupIronR", parent: 23, tex: [74, 4], mirror: false, inflate: 0.0, origin: [-0.5, 6.0, -1.0], size: [1.0, 2.0, 2.0] },
    PartDef { name: "ChestR", parent: 18, tex: [0, 34], mirror: false, inflate: 0.0, origin: [-3.0, 0.0, -3.0], size: [8.0, 8.0, 3.0] },
    PartDef { name: "ChestL", parent: 18, tex: [0, 47], mirror: false, inflate: 0.0, origin: [-3.0, 0.0, 0.0], size: [8.0, 8.0, 3.0] },
    PartDef { name: "Neck", parent: 0, tex: [1, 109], mirror: false, inflate: 0.0, origin: [-3.0, -6.6, -2.2], size: [6.0, 9.0, 9.0] },
    PartDef { name: "Crest1", parent: 27, tex: [30, 100], mirror: false, inflate: 0.0, origin: [0.0, -8.0, 0.1], size: [1.0, 8.0, 6.0] },
    PartDef { name: "Neck2", parent: 27, tex: [36, 108], mirror: false, inflate: 0.0, origin: [-2.02, -8.5, -1.6], size: [4.0, 10.0, 7.0] },
    PartDef { name: "HeadPivot", parent: 29, tex: [0, 68], mirror: false, inflate: 0.0, origin: [0.0, 0.0, 0.0], size: [0.0, 0.0, 0.0] },
    PartDef { name: "Head", parent: 30, tex: [0, 68], mirror: false, inflate: 0.0, origin: [-2.5, -4.7, -3.9], size: [5.0, 6.0, 8.0] },
    PartDef { name: "NoseBand", parent: 31, tex: [85, 60], mirror: false, inflate: 0.0, origin: [-3.0, -11.1, -7.0], size: [6.0, 6.0, 12.0] },
    PartDef { name: "ReinR", parent: 32, tex: [46, 55], mirror: true, inflate: 0.0, origin: [-3.1, -6.0, -3.4], size: [0.0, 3.0, 19.0] },
    PartDef { name: "ReinL", parent: 32, tex: [46, 55], mirror: false, inflate: 0.0, origin: [3.1, -6.3, -3.4], size: [0.0, 3.0, 19.0] },
    PartDef { name: "Jaw", parent: 31, tex: [24, 68], mirror: false, inflate: 0.0, origin: [-2.0, -0.3, -5.4], size: [4.0, 1.0, 7.0] },
    PartDef { name: "Quill_L", parent: 31, tex: [22, 99], mirror: true, inflate: 0.0, origin: [-0.5, -4.5, -0.6], size: [1.0, 5.0, 2.0] },
    PartDef { name: "Crest1_1", parent: 31, tex: [30, 100], mirror: false, inflate: 0.0, origin: [0.0, -8.0, 0.1], size: [1.0, 8.0, 6.0] },
    PartDef { name: "Beak", parent: 31, tex: [0, 84], mirror: false, inflate: 0.0, origin: [-2.01, -3.2, -4.0], size: [4.0, 4.0, 5.0] },
    PartDef { name: "BeakTip", parent: 38, tex: [14, 99], mirror: false, inflate: 0.0, origin: [-1.0, -2.8, -1.7], size: [2.0, 5.0, 1.0] },
    PartDef { name: "Beak2", parent: 38, tex: [0, 84], mirror: false, inflate: 0.0, origin: [-1.99, -3.2, -4.0], size: [4.0, 4.0, 5.0] },
    PartDef { name: "Quill_R", parent: 31, tex: [22, 99], mirror: false, inflate: 0.0, origin: [-0.5, -4.5, -0.6], size: [1.0, 5.0, 2.0] },
    PartDef { name: "Tail1", parent: 0, tex: [44, 0], mirror: false, inflate: 0.0, origin: [-1.0, -1.0, 0.0], size: [2.0, 2.0, 3.0] },
    PartDef { name: "Tail2", parent: 42, tex: [38, 7], mirror: false, inflate: 0.0, origin: [-1.5, -2.0, 0.0], size: [3.0, 4.0, 7.0] },
    PartDef { name: "Tail3", parent: 43, tex: [24, 3], mirror: false, inflate: 0.0, origin: [-1.5, -2.0, 0.0], size: [3.0, 4.0, 7.0] },
    PartDef { name: "HindThighR", parent: 0, tex: [96, 29], mirror: false, inflate: 0.0, origin: [-1.5, -2.0, -2.5], size: [4.0, 9.0, 5.0] },
    PartDef { name: "HindLegR", parent: 45, tex: [96, 43], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [3.0, 5.0, 3.0] },
    PartDef { name: "HindFootR", parent: 46, tex: [96, 51], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -2.0], size: [4.0, 3.0, 4.0] },
    PartDef { name: "BackLegR1", parent: 0, tex: [66, 40], mirror: false, inflate: 0.0, origin: [-1.5, 0.0, -1.5], size: [3.0, 8.0, 4.0] },
    PartDef { name: "BackLegR2", parent: 48, tex: [81, 42], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -0.7], size: [2.0, 10.0, 3.0] },
    PartDef { name: "ToeR1", parent: 49, tex: [51, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0] },
    PartDef { name: "ToeL4", parent: 49, tex: [51, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0] },
    PartDef { name: "ToeR3", parent: 49, tex: [51, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0] },
    PartDef { name: "ToeR2", parent: 49, tex: [51, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 5.0, 2.0] },
    PartDef { name: "WingR", parent: 0, tex: [100, 107], mirror: false, inflate: 0.0, origin: [-0.9, 0.0, -5.0], size: [1.0, 8.0, 12.0] },
    PartDef { name: "WingR2", parent: 54, tex: [80, 90], mirror: false, inflate: 0.0, origin: [-0.4, -2.5, -2.1], size: [1.0, 11.0, 11.0] },
    PartDef { name: "WingR21", parent: 55, tex: [80, 90], mirror: false, inflate: 0.0, origin: [-0.6, -2.5, -2.1], size: [1.0, 11.0, 11.0] },
    PartDef { name: "WingR3", parent: 55, tex: [124, 86], mirror: false, inflate: 0.0, origin: [-0.3, -0.1, -2.0], size: [1.0, 18.0, 10.0] },
    PartDef { name: "FingerR3", parent: 57, tex: [40, 80], mirror: true, inflate: 0.0, origin: [-0.2, -0.1, -2.0], size: [1.0, 16.0, 3.0] },
    PartDef { name: "FingerR2", parent: 57, tex: [50, 80], mirror: true, inflate: 0.0, origin: [-0.2, -0.1, -2.0], size: [1.0, 14.0, 3.0] },
    PartDef { name: "FingerR4", parent: 57, tex: [30, 80], mirror: true, inflate: 0.0, origin: [-0.1, -0.1, -2.0], size: [1.0, 11.0, 3.0] },
    PartDef { name: "FingerR1", parent: 57, tex: [60, 80], mirror: true, inflate: 0.0, origin: [-0.2, -0.1, -2.0], size: [1.0, 11.0, 3.0] },
];

pub static POSE: [Pose; 62] = [
    [0.0, 11.0, 9.0, 0.0, 0.0, 0.0],
    [4.0, -1.0, 2.0, 0.0, 0.0, 0.0],
    [0.0, 7.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 5.0, 0.0, 0.0, 0.0, 0.0],
    [4.2, -3.9, -17.0, 0.0, 0.0, 0.0],
    [0.0, 6.9, 0.8, -0.318697, 0.0, 0.0],
    [-0.6, 9.8, 0.2, -1.229235, 0.610865, 0.0],
    [0.0, 9.8, -0.7, -1.092751, 0.0, 0.0],
    [0.0, 9.8, 0.9, -1.821251, 3.141593, 0.0],
    [0.6, 9.8, 0.2, -1.183857, -0.956091, 0.0],
    [4.2, -6.6, -13.2, 0.122173, 0.383972, -0.698132],
    [0.4, 7.6, -2.8, 1.548107, 0.0, -0.174533],
    [-0.5, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 7.6, 0.0, 0.0, 0.0, 0.0],
    [-0.1, 15.0, 2.0, 0.10472, 0.0, 0.0],
    [0.0, 15.0, 4.4, 0.087266, 0.0, 0.0],
    [0.0, 15.0, 0.1, 0.122173, 0.0, 0.0],
    [0.0, 15.0, 6.6, 0.0, 0.0, 0.0],
    [0.0, -8.9, -7.0, 0.0, 0.0, 0.0],
    [5.0, 1.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-5.0, 1.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-4.5, 1.0, 8.0, 0.0, 1.570796, 0.0],
    [4.5, 1.0, 8.0, 0.0, 1.570796, 0.0],
    [0.0, -1.1, -18.2, 0.774054, 0.0, 0.0],
    [0.0, -10.4, 6.1, -2.458645, 0.0, 0.0],
    [0.0, -6.8, 0.2, -0.682947, 0.0, 0.0],
    [0.0, -7.8, 1.2, 0.36425, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 6.5, -2.2, 0.091106, 0.0, 0.0],
    [0.0, 0.0, 0.0, -0.043633, 0.0, 0.0],
    [0.0, 0.0, 0.0, -0.043633, 0.0, 0.0],
    [0.0, 0.4, -3.0, -0.045553, 0.0, 0.0],
    [2.0, -4.3, 1.9, -1.183857, 0.174533, 0.0],
    [0.0, -5.4, 3.1, -2.231054, 0.0, 0.0],
    [0.0, -0.6, -4.8, 0.0, 0.0, 0.0],
    [0.0, 0.6, -2.7, 0.0, 0.0, 0.0],
    [0.0, 0.1, 0.0, 0.0, 0.0, 0.0],
    [-2.0, -4.2, 1.9, -1.183857, -0.174533, 0.0],
    [0.0, -8.1, 5.0, -1.134464, 0.0, 0.0],
    [0.0, 0.0, 2.6, 0.0, 0.0, 0.0],
    [0.0, -0.2, 6.3, -0.349066, 0.0, 0.0],
    [-4.0, -1.0, 2.0, 0.0, 0.0, 0.0],
    [0.0, 7.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 5.0, 0.0, 0.0, 0.0, 0.0],
    [-4.2, -3.9, -17.0, 0.0, 0.0, 0.0],
    [0.0, 6.9, 0.8, -0.318697, 0.0, 0.0],
    [0.0, 9.8, 0.9, -1.821251, 3.141593, 0.0],
    [-0.6, 9.8, 0.2, -1.229235, 0.956091, 0.0],
    [0.0, 9.8, -0.7, -1.092751, 0.0, 0.0],
    [0.6, 9.8, 0.2, -1.183857, -0.610865, 0.0],
    [-4.2, -6.6, -13.2, 0.122173, -0.383972, 0.698132],
    [-0.4, 7.6, -2.8, 1.548107, 0.0, 0.174533],
    [0.5, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 7.6, 0.0, 0.0, 0.0, 0.0],
    [0.0, 15.0, 4.5, 0.087266, 0.0, 0.0],
    [0.1, 15.0, 2.0, 0.10472, 0.0, 0.0],
    [0.0, 15.6, 6.6, 0.0, 0.0, 0.0],
    [0.0, 15.0, 0.1, 0.122173, 0.0, 0.0],
];

pub const BODY: usize = 0;
pub const HINDTHIGHL: usize = 1;
pub const HINDLEGL: usize = 2;
pub const HINDFOOTL: usize = 3;
pub const BACKLEGR1_1: usize = 4;
pub const BACKLEGR2_1: usize = 5;
pub const TOEL4_1: usize = 6;
pub const TOER3_1: usize = 7;
pub const TOER1_1: usize = 8;
pub const TOER2_1: usize = 9;
pub const WINGL: usize = 10;
pub const WINGL2: usize = 11;
pub const WINGL21: usize = 12;
pub const WINGL3: usize = 13;
pub const FINGERL2: usize = 14;
pub const FINGERL3: usize = 15;
pub const FINGERL1: usize = 16;
pub const FINGERL4: usize = 17;
pub const SADDLE: usize = 18;
pub const STIRRUPL: usize = 19;
pub const STIRRUPIRONL: usize = 20;
pub const SADDLEBACK: usize = 21;
pub const SADDLEFRONT: usize = 22;
pub const STIRRUPR: usize = 23;
pub const STIRRUPIRONR: usize = 24;
pub const CHESTR: usize = 25;
pub const CHESTL: usize = 26;
pub const NECK: usize = 27;
pub const CREST1: usize = 28;
pub const NECK2: usize = 29;
pub const HEADPIVOT: usize = 30;
pub const HEAD: usize = 31;
pub const NOSEBAND: usize = 32;
pub const REINR: usize = 33;
pub const REINL: usize = 34;
pub const JAW: usize = 35;
pub const QUILL_L: usize = 36;
pub const CREST1_1: usize = 37;
pub const BEAK: usize = 38;
pub const BEAKTIP: usize = 39;
pub const BEAK2: usize = 40;
pub const QUILL_R: usize = 41;
pub const TAIL1: usize = 42;
pub const TAIL2: usize = 43;
pub const TAIL3: usize = 44;
pub const HINDTHIGHR: usize = 45;
pub const HINDLEGR: usize = 46;
pub const HINDFOOTR: usize = 47;
pub const BACKLEGR1: usize = 48;
pub const BACKLEGR2: usize = 49;
pub const TOER1: usize = 50;
pub const TOEL4: usize = 51;
pub const TOER3: usize = 52;
pub const TOER2: usize = 53;
pub const WINGR: usize = 54;
pub const WINGR2: usize = 55;
pub const WINGR21: usize = 56;
pub const WINGR3: usize = 57;
pub const FINGERR3: usize = 58;
pub const FINGERR2: usize = 59;
pub const FINGERR4: usize = 60;
pub const FINGERR1: usize = 61;
