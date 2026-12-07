//! Ice and Fire's `ModelStymphalianBird`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 128];

pub static PARTS: [PartDef; 46] = [
    PartDef { name: "Body", parent: -1, tex: [34, 47], mirror: false, inflate: 0.0, origin: [-4.0, -3.0, -6.0], size: [8.0, 7.0, 7.0] },
    PartDef { name: "WingR", parent: 0, tex: [100, 107], mirror: false, inflate: 0.0, origin: [-0.9, 0.0, -5.0], size: [1.0, 8.0, 12.0] },
    PartDef { name: "WingR2", parent: 1, tex: [80, 90], mirror: false, inflate: 0.0, origin: [-0.4, -2.5, -2.1], size: [1.0, 11.0, 11.0] },
    PartDef { name: "WingR21", parent: 2, tex: [80, 90], mirror: false, inflate: 0.0, origin: [-0.4, -2.5, -2.1], size: [1.0, 11.0, 11.0] },
    PartDef { name: "WingR3", parent: 2, tex: [96, 60], mirror: false, inflate: 0.0, origin: [-0.3, -0.1, -2.0], size: [1.0, 14.0, 10.0] },
    PartDef { name: "FingerR2", parent: 4, tex: [50, 80], mirror: true, inflate: 0.0, origin: [-0.2, -0.1, -2.0], size: [1.0, 14.0, 3.0] },
    PartDef { name: "FingerR1", parent: 4, tex: [60, 80], mirror: true, inflate: 0.0, origin: [-0.2, -0.1, -2.0], size: [1.0, 11.0, 3.0] },
    PartDef { name: "FingerR4", parent: 4, tex: [30, 80], mirror: true, inflate: 0.0, origin: [-0.1, -0.1, -2.0], size: [1.0, 11.0, 3.0] },
    PartDef { name: "FingerR3", parent: 4, tex: [40, 80], mirror: true, inflate: 0.0, origin: [-0.2, -0.1, -2.0], size: [1.0, 16.0, 3.0] },
    PartDef { name: "Neck1", parent: 0, tex: [0, 27], mirror: false, inflate: 0.0, origin: [-2.5, -1.8, -3.9], size: [5.0, 5.0, 5.0] },
    PartDef { name: "NeckPivot", parent: 9, tex: [21, 25], mirror: false, inflate: 0.0, origin: [0.0, 0.0, 0.0], size: [0.0, 0.0, 0.0] },
    PartDef { name: "Neck2", parent: 10, tex: [21, 25], mirror: false, inflate: 0.0, origin: [-1.5, -2.21, -9.61], size: [3.0, 4.0, 10.0] },
    PartDef { name: "HeadPivot", parent: 11, tex: [0, 16], mirror: false, inflate: 0.0, origin: [0.0, 0.0, 0.0], size: [0.0, 0.0, 0.0] },
    PartDef { name: "HeadBase", parent: 12, tex: [0, 16], mirror: false, inflate: 0.0, origin: [-2.0, -2.91, -2.8], size: [4.0, 4.0, 5.0] },
    PartDef { name: "Jaw", parent: 13, tex: [14, 11], mirror: false, inflate: 0.0, origin: [-1.0, -0.7, -4.5], size: [2.0, 1.0, 6.0] },
    PartDef { name: "HeadFront", parent: 13, tex: [0, 9], mirror: false, inflate: 0.0, origin: [-1.0, -2.4, -4.6], size: [2.0, 2.0, 5.0] },
    PartDef { name: "uppernail", parent: 15, tex: [11, 4], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, -2.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "Crest1", parent: 13, tex: [68, 20], mirror: false, inflate: 0.0, origin: [-0.5, -1.21, 1.39], size: [1.0, 3.0, 8.0] },
    PartDef { name: "Crest2", parent: 17, tex: [68, 20], mirror: false, inflate: 0.0, origin: [-0.5, -1.21, 0.39], size: [1.0, 3.0, 8.0] },
    PartDef { name: "Crest3", parent: 18, tex: [68, 20], mirror: false, inflate: 0.0, origin: [-0.5, -1.21, 0.39], size: [1.0, 3.0, 8.0] },
    PartDef { name: "LowerBody", parent: 0, tex: [23, 12], mirror: false, inflate: 0.0, origin: [-3.5, -2.7, -0.1], size: [7.0, 4.0, 7.0] },
    PartDef { name: "TailR1", parent: 20, tex: [54, 5], mirror: true, inflate: 0.0, origin: [-0.5, 0.0, 0.0], size: [3.0, 16.0, 1.0] },
    PartDef { name: "BackLegR1", parent: 20, tex: [20, 52], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 5.0, 3.0] },
    PartDef { name: "BackLegR2", parent: 22, tex: [17, 42], mirror: false, inflate: 0.0, origin: [-0.5, 0.0, -0.7], size: [1.0, 11.0, 2.0] },
    PartDef { name: "ToeL4_1", parent: 23, tex: [0, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0] },
    PartDef { name: "ToeR2", parent: 23, tex: [0, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0] },
    PartDef { name: "ToeR3", parent: 23, tex: [0, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0] },
    PartDef { name: "ToeR1", parent: 23, tex: [0, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0] },
    PartDef { name: "TailL2", parent: 20, tex: [52, 25], mirror: false, inflate: 0.0, origin: [-3.5, 0.0, 0.0], size: [5.0, 12.0, 1.0] },
    PartDef { name: "BackLegL1", parent: 20, tex: [20, 52], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, -1.5], size: [2.0, 5.0, 3.0] },
    PartDef { name: "BackLegL2", parent: 29, tex: [17, 42], mirror: true, inflate: 0.0, origin: [-0.5, 0.0, -0.7], size: [1.0, 11.0, 2.0] },
    PartDef { name: "ToeL1", parent: 30, tex: [0, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0] },
    PartDef { name: "ToeL2", parent: 30, tex: [0, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0] },
    PartDef { name: "ToeL3", parent: 30, tex: [0, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0] },
    PartDef { name: "ToeL4", parent: 30, tex: [0, 43], mirror: true, inflate: 0.0, origin: [-0.5, -0.5, -0.7], size: [1.0, 4.0, 2.0] },
    PartDef { name: "TailL1", parent: 20, tex: [54, 5], mirror: false, inflate: 0.0, origin: [-2.5, 0.0, 0.0], size: [3.0, 16.0, 1.0] },
    PartDef { name: "Lowerbodytilt", parent: 20, tex: [0, 54], mirror: false, inflate: 0.0, origin: [-3.0, 2.4, -0.9], size: [6.0, 8.0, 4.0] },
    PartDef { name: "TailR2", parent: 20, tex: [52, 25], mirror: true, inflate: 0.0, origin: [-1.5, 0.0, 0.0], size: [5.0, 12.0, 1.0] },
    PartDef { name: "WingL", parent: 0, tex: [100, 107], mirror: true, inflate: 0.0, origin: [-0.1, 0.0, -5.0], size: [1.0, 8.0, 12.0] },
    PartDef { name: "WingL2", parent: 38, tex: [80, 90], mirror: true, inflate: 0.0, origin: [-0.6, -2.5, -2.1], size: [1.0, 11.0, 11.0] },
    PartDef { name: "WingL3", parent: 39, tex: [96, 60], mirror: true, inflate: 0.0, origin: [-0.7, -0.1, -2.0], size: [1.0, 14.0, 10.0] },
    PartDef { name: "FingerL2", parent: 40, tex: [50, 80], mirror: false, inflate: 0.0, origin: [-0.8, -0.1, -2.0], size: [1.0, 14.0, 3.0] },
    PartDef { name: "FingerL1", parent: 40, tex: [60, 80], mirror: false, inflate: 0.0, origin: [-0.8, -0.1, -2.0], size: [1.0, 11.0, 3.0] },
    PartDef { name: "FingerL4", parent: 40, tex: [30, 80], mirror: false, inflate: 0.0, origin: [-0.9, -0.1, -2.0], size: [1.0, 11.0, 3.0] },
    PartDef { name: "FingerL3", parent: 40, tex: [40, 80], mirror: false, inflate: 0.0, origin: [-0.8, -0.1, -2.0], size: [1.0, 16.0, 3.0] },
    PartDef { name: "WingL21", parent: 39, tex: [80, 90], mirror: true, inflate: 0.0, origin: [-0.4, -2.5, -2.1], size: [1.0, 11.0, 11.0] },
];

pub static POSE: [Pose; 46] = [
    [0.0, 7.0, -4.0, -0.182038, 0.0, 0.0],
    [-3.0, -1.6, -1.2, 0.087266, 0.0, 0.174533],
    [-0.4, 7.6, -2.8, 1.48353, 0.0, 0.174533],
    [0.5, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 7.6, 0.0, 0.122173, -0.174533, -0.087266],
    [0.1, 11.0, 2.0, 0.244346, 0.0, 0.0],
    [0.0, 11.0, 0.1, 0.279253, 0.0, 0.0],
    [0.0, 11.6, 6.6, 0.0, 0.0, 0.0],
    [0.0, 11.0, 4.5, 0.139626, 0.0, 0.0],
    [0.0, -0.5, -5.0, -0.455356, 0.0, 0.0],
    [0.0, 1.4, -2.0, -0.682947, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.2, -8.2, 1.502554, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, -2.6, -0.182038, 0.0, 0.0],
    [0.0, -0.4, -2.5, 0.045553, 0.0, 0.0],
    [0.0, -0.8, -4.8, 1.684592, -0.0, 0.0],
    [0.0, -1.6, -2.0, 0.591841, 0.0, 0.0],
    [0.0, 0.4, 0.2, -0.318697, 0.0, 0.0],
    [0.0, 0.4, 0.2, -0.318697, 0.0, 0.0],
    [0.0, 0.0, 0.7, -0.091106, 0.0, 0.0],
    [0.0, -0.2, 6.1, 1.570796, 0.034907, 0.0],
    [-2.5, 1.1, 1.6, 0.546288, 0.0, 0.087266],
    [0.0, 4.4, 0.2, -0.436332, 0.0, 0.0],
    [0.0, 10.8, 0.2, -1.593486, 0.610865, 0.0],
    [0.0, 10.8, 0.2, -1.593486, -0.610865, 0.0],
    [0.0, 10.8, -0.7, -1.548107, 0.0, 0.0],
    [0.0, 11.1, 0.2, -2.003289, 3.141593, 0.0],
    [0.0, 0.1, 7.0, 1.570796, 0.087266, -0.122173],
    [2.5, 1.1, 1.6, 0.546288, 0.0, -0.087266],
    [0.0, 4.4, 0.2, -0.436332, 0.0, 0.0],
    [0.0, 11.1, 0.2, -2.003289, 3.141593, 0.0],
    [0.0, 10.8, 0.2, -1.593486, 0.610865, 0.0],
    [0.0, 10.8, -0.7, -1.593486, 0.0, 0.0],
    [0.0, 10.8, 0.2, -1.593486, -0.610865, 0.0],
    [0.0, -0.2, 6.1, 1.570796, -0.034907, 0.0],
    [0.0, 3.2, -3.5, 1.730145, 0.0, 0.0],
    [0.0, 0.1, 7.0, 1.570796, -0.087266, 0.122173],
    [3.0, -1.6, -1.2, 0.087266, 0.0, -0.174533],
    [0.4, 7.6, -2.8, 1.48353, 0.0, -0.174533],
    [0.0, 7.6, 0.0, 0.122173, 0.174533, 0.091106],
    [-0.1, 11.0, 2.0, 0.244346, 0.0, 0.0],
    [0.0, 11.0, 0.1, 0.279253, 0.0, 0.0],
    [0.0, 11.0, 6.6, 0.0, 0.0, 0.0],
    [0.0, 11.0, 4.4, 0.139626, 0.0, 0.0],
    [-0.5, 0.0, 0.0, 0.0, 0.0, 0.0],
];

pub const BODY: usize = 0;
pub const WINGR: usize = 1;
pub const WINGR2: usize = 2;
pub const WINGR21: usize = 3;
pub const WINGR3: usize = 4;
pub const FINGERR2: usize = 5;
pub const FINGERR1: usize = 6;
pub const FINGERR4: usize = 7;
pub const FINGERR3: usize = 8;
pub const NECK1: usize = 9;
pub const NECKPIVOT: usize = 10;
pub const NECK2: usize = 11;
pub const HEADPIVOT: usize = 12;
pub const HEADBASE: usize = 13;
pub const JAW: usize = 14;
pub const HEADFRONT: usize = 15;
pub const UPPERNAIL: usize = 16;
pub const CREST1: usize = 17;
pub const CREST2: usize = 18;
pub const CREST3: usize = 19;
pub const LOWERBODY: usize = 20;
pub const TAILR1: usize = 21;
pub const BACKLEGR1: usize = 22;
pub const BACKLEGR2: usize = 23;
pub const TOEL4_1: usize = 24;
pub const TOER2: usize = 25;
pub const TOER3: usize = 26;
pub const TOER1: usize = 27;
pub const TAILL2: usize = 28;
pub const BACKLEGL1: usize = 29;
pub const BACKLEGL2: usize = 30;
pub const TOEL1: usize = 31;
pub const TOEL2: usize = 32;
pub const TOEL3: usize = 33;
pub const TOEL4: usize = 34;
pub const TAILL1: usize = 35;
pub const LOWERBODYTILT: usize = 36;
pub const TAILR2: usize = 37;
pub const WINGL: usize = 38;
pub const WINGL2: usize = 39;
pub const WINGL3: usize = 40;
pub const FINGERL2: usize = 41;
pub const FINGERL1: usize = 42;
pub const FINGERL4: usize = 43;
pub const FINGERL3: usize = 44;
pub const WINGL21: usize = 45;
