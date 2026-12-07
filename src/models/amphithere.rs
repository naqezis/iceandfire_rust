//! Ice and Fire's `ModelAmphithere`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [256, 128];

pub static PARTS: [PartDef; 44] = [
    PartDef { name: "BodyUpper", parent: -1, tex: [67, 47], mirror: false, inflate: 0.0, origin: [-3.5, -2.1, 0.0], size: [7.0, 8.0, 7.0] },
    PartDef { name: "BodyLower", parent: 0, tex: [95, 47], mirror: false, inflate: 0.0, origin: [-3.0, -1.5, -1.6], size: [6.0, 6.0, 10.0] },
    PartDef { name: "Tail1", parent: 1, tex: [69, 34], mirror: false, inflate: 0.0, origin: [-2.0, -2.1, -0.4], size: [4.0, 5.0, 8.0] },
    PartDef { name: "Tail2", parent: 2, tex: [95, 34], mirror: false, inflate: 0.0, origin: [-1.51, -1.7, -0.1], size: [3.0, 4.0, 8.0] },
    PartDef { name: "Tail3", parent: 3, tex: [70, 21], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -0.2], size: [2.0, 3.0, 9.0] },
    PartDef { name: "Tail4", parent: 4, tex: [70, 22], mirror: false, inflate: 0.0, origin: [-1.02, -1.3, -0.6], size: [2.0, 2.0, 9.0] },
    PartDef { name: "Club", parent: 5, tex: [42, 17], mirror: false, inflate: 0.0, origin: [-2.0, -0.4, 0.3], size: [4.0, 2.0, 8.0] },
    PartDef { name: "TailR1", parent: 6, tex: [120, 7], mirror: true, inflate: 0.0, origin: [-0.5, 0.0, 0.0], size: [3.0, 13.0, 1.0] },
    PartDef { name: "TailL2", parent: 6, tex: [100, 8], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, 0.0], size: [4.0, 14.0, 1.0] },
    PartDef { name: "TailL1", parent: 6, tex: [120, 7], mirror: false, inflate: 0.0, origin: [-2.5, 0.0, 0.0], size: [3.0, 13.0, 1.0] },
    PartDef { name: "TailR2", parent: 6, tex: [100, 8], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, 0.0], size: [4.0, 14.0, 1.0] },
    PartDef { name: "WingR", parent: 0, tex: [100, 107], mirror: false, inflate: 0.0, origin: [-0.9, 0.0, -5.0], size: [1.0, 8.0, 12.0] },
    PartDef { name: "WingR2", parent: 11, tex: [80, 90], mirror: false, inflate: 0.0, origin: [-0.4, -2.5, -2.1], size: [1.0, 11.0, 11.0] },
    PartDef { name: "WingR21", parent: 12, tex: [80, 90], mirror: false, inflate: 0.0, origin: [-0.78, -2.5, -2.1], size: [1.0, 11.0, 11.0] },
    PartDef { name: "WingR3", parent: 12, tex: [96, 67], mirror: false, inflate: 0.0, origin: [-0.3, -0.1, -2.0], size: [1.0, 14.0, 10.0] },
    PartDef { name: "FingerR3", parent: 14, tex: [40, 80], mirror: true, inflate: 0.0, origin: [-0.2, -0.1, -2.0], size: [1.0, 16.0, 3.0] },
    PartDef { name: "FingerR1", parent: 14, tex: [60, 80], mirror: true, inflate: 0.0, origin: [-0.2, -0.1, -2.0], size: [1.0, 11.0, 3.0] },
    PartDef { name: "FingerR4", parent: 14, tex: [30, 80], mirror: true, inflate: 0.0, origin: [-0.1, -0.1, -2.0], size: [1.0, 11.0, 3.0] },
    PartDef { name: "FingerR2", parent: 14, tex: [50, 80], mirror: true, inflate: 0.0, origin: [-0.2, -0.1, -2.0], size: [1.0, 14.0, 3.0] },
    PartDef { name: "WingL", parent: 0, tex: [100, 107], mirror: true, inflate: 0.0, origin: [-0.1, 0.0, -5.0], size: [1.0, 8.0, 12.0] },
    PartDef { name: "WingL2", parent: 19, tex: [80, 90], mirror: true, inflate: 0.0, origin: [-0.6, -2.5, -2.1], size: [1.0, 11.0, 11.0] },
    PartDef { name: "WingL3", parent: 20, tex: [96, 67], mirror: true, inflate: 0.0, origin: [-0.7, -0.1, -2.0], size: [1.0, 14.0, 10.0] },
    PartDef { name: "FingerL2", parent: 21, tex: [50, 80], mirror: false, inflate: 0.0, origin: [-0.8, -0.1, -2.0], size: [1.0, 14.0, 3.0] },
    PartDef { name: "FingerL3", parent: 21, tex: [40, 80], mirror: false, inflate: 0.0, origin: [-0.8, -0.1, -2.0], size: [1.0, 16.0, 3.0] },
    PartDef { name: "FingerL1", parent: 21, tex: [60, 80], mirror: false, inflate: 0.0, origin: [-0.8, -0.1, -2.0], size: [1.0, 11.0, 3.0] },
    PartDef { name: "FingerL4", parent: 21, tex: [30, 80], mirror: false, inflate: 0.0, origin: [-0.9, -0.1, -2.0], size: [1.0, 11.0, 3.0] },
    PartDef { name: "WingL21", parent: 20, tex: [80, 90], mirror: true, inflate: 0.0, origin: [-0.22, -2.5, -2.1], size: [1.0, 11.0, 11.0] },
    PartDef { name: "Neck1", parent: 0, tex: [57, 64], mirror: false, inflate: 0.0, origin: [-2.0, -2.3, -5.0], size: [4.0, 6.0, 6.0] },
    PartDef { name: "Neck2", parent: 27, tex: [37, 44], mirror: false, inflate: 0.0, origin: [-1.5, -1.7, -6.4], size: [3.0, 5.0, 7.0] },
    PartDef { name: "Neck3", parent: 28, tex: [25, 64], mirror: false, inflate: 0.0, origin: [-1.5, -1.1, -7.0], size: [3.0, 4.0, 8.0] },
    PartDef { name: "Head", parent: 29, tex: [6, 54], mirror: false, inflate: 0.0, origin: [-2.0, -3.0, -4.0], size: [4.0, 4.0, 4.0] },
    PartDef { name: "HeadFront", parent: 30, tex: [8, 32], mirror: false, inflate: 0.0, origin: [-1.5, -2.8, -8.8], size: [3.0, 3.0, 5.0] },
    PartDef { name: "Teeth2", parent: 31, tex: [6, 16], mirror: true, inflate: 0.0, origin: [-0.6, 0.5, -4.62], size: [2.0, 1.0, 5.0] },
    PartDef { name: "Teeth1", parent: 31, tex: [6, 16], mirror: false, inflate: 0.0, origin: [-1.2, 0.5, -4.62], size: [2.0, 1.0, 5.0] },
    PartDef { name: "Beak", parent: 31, tex: [7, 45], mirror: false, inflate: 0.0, origin: [-1.0, -1.4, -3.0], size: [2.0, 3.0, 3.0] },
    PartDef { name: "CrestL3", parent: 30, tex: [134, 12], mirror: true, inflate: 0.0, origin: [-1.0, -1.3, 0.0], size: [2.0, 5.0, 1.0] },
    PartDef { name: "CrestLB", parent: 30, tex: [134, 12], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, 0.0], size: [2.0, 5.0, 1.0] },
    PartDef { name: "CrestR3", parent: 30, tex: [134, 12], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, 0.0], size: [2.0, 5.0, 1.0] },
    PartDef { name: "Jaw", parent: 30, tex: [34, 56], mirror: false, inflate: 0.0, origin: [-1.5, -0.5, -5.5], size: [3.0, 1.0, 5.0] },
    PartDef { name: "CrestR2", parent: 30, tex: [134, 12], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, 0.0], size: [2.0, 5.0, 1.0] },
    PartDef { name: "CrestL2", parent: 30, tex: [134, 12], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, 0.0], size: [2.0, 5.0, 1.0] },
    PartDef { name: "CrestL1", parent: 30, tex: [134, 12], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, 0.0], size: [2.0, 5.0, 1.0] },
    PartDef { name: "CrestR1", parent: 30, tex: [134, 12], mirror: true, inflate: 0.0, origin: [-1.0, 0.0, 0.0], size: [2.0, 5.0, 1.0] },
    PartDef { name: "CrestRB", parent: 30, tex: [134, 12], mirror: false, inflate: 0.0, origin: [-1.0, 0.0, 0.0], size: [2.0, 5.0, 1.0] },
];

pub static POSE: [Pose; 44] = [
    [0.0, 15.8, -10.0, 0.0, 0.0, 0.0],
    [0.0, 0.3, 6.7, 0.045553, 0.0, 0.0],
    [0.0, 1.1, 7.0, -0.045553, 0.0, 0.0],
    [0.0, -0.1, 6.6, -0.091106, 0.0, 0.0],
    [0.0, -0.1, 7.7, 0.091106, 0.0, 0.0],
    [0.0, 0.3, 9.0, -0.045553, 0.0, 0.0],
    [0.0, -0.7, 7.5, 0.091106, 0.0, 0.0],
    [0.0, 0.8, 8.0, 1.396263, 0.069813, 0.0],
    [0.0, 0.7, 1.7, 1.396263, 0.318697, 0.0],
    [0.0, 0.8, 8.0, 1.396263, -0.069813, 0.0],
    [-2.0, 0.7, 1.7, 1.396263, -0.318697, 0.0],
    [-3.0, -0.5, 5.0, 0.087266, 0.0, 1.396263],
    [-0.4, 7.6, -2.8, -0.349066, 0.0, 0.0],
    [0.5, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 7.6, 0.0, 0.523599, 0.0, 0.0],
    [0.0, 11.0, 4.5, 0.139626, 0.0, 0.0],
    [0.0, 11.0, 0.1, 0.034907, 0.0, 0.0],
    [0.0, 11.6, 6.6, 0.261799, 0.0, 0.0],
    [0.1, 11.0, 2.0, 0.069813, 0.0, 0.0],
    [3.0, -0.5, 5.0, 0.087266, 0.0, -1.396263],
    [0.4, 7.6, -2.8, -0.349066, 0.0, 0.0],
    [0.0, 7.6, 0.0, 0.523599, 0.0, 0.0],
    [-0.1, 11.0, 2.0, 0.069813, 0.0, 0.0],
    [0.0, 11.0, 4.4, 0.139626, 0.0, 0.0],
    [0.0, 11.0, 0.1, 0.034907, 0.0, 0.0],
    [0.0, 11.0, 6.6, 0.261799, 0.0, 0.0],
    [-0.5, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 0.6, 1.8, 0.136659, -0.0, -0.045553],
    [0.0, -0.1, -3.8, -0.091106, -0.0, 0.0],
    [0.0, 0.0, -5.1, -0.182038, -0.0, 0.0],
    [0.0, 1.7, -5.5, 0.546288, -0.0, 0.0],
    [0.0, 0.7, 0.0, -0.227591, -0.0, 0.0],
    [0.0, -0.4, -3.5, 0.0, 0.0, 0.0],
    [0.0, -0.4, -3.5, 0.0, 0.0, 0.0],
    [0.0, -1.7, -7.7, 0.698132, -0.0, 0.0],
    [1.1, -1.3, -1.0, 1.745329, 0.872665, 0.785398],
    [1.1, -1.4, 1.2, 1.745329, 0.273144, 0.0],
    [-1.1, -1.3, -1.0, 1.745329, -0.872665, -0.7285],
    [0.0, 0.7, -3.1, -0.314159, -0.0, 0.0],
    [-1.1, -1.3, -1.0, 1.745329, -0.610865, -0.314159],
    [1.1, -1.3, -1.0, 1.745329, 0.610865, 0.314159],
    [0.9, -2.0, -1.0, 1.745329, 0.087266, 0.0],
    [-0.9, -2.0, -1.0, 1.745329, -0.087266, 0.0],
    [-1.1, -1.4, 1.2, 1.745329, -0.273144, 0.0],
];

pub const BODYUPPER: usize = 0;
pub const BODYLOWER: usize = 1;
pub const TAIL1: usize = 2;
pub const TAIL2: usize = 3;
pub const TAIL3: usize = 4;
pub const TAIL4: usize = 5;
pub const CLUB: usize = 6;
pub const TAILR1: usize = 7;
pub const TAILL2: usize = 8;
pub const TAILL1: usize = 9;
pub const TAILR2: usize = 10;
pub const WINGR: usize = 11;
pub const WINGR2: usize = 12;
pub const WINGR21: usize = 13;
pub const WINGR3: usize = 14;
pub const FINGERR3: usize = 15;
pub const FINGERR1: usize = 16;
pub const FINGERR4: usize = 17;
pub const FINGERR2: usize = 18;
pub const WINGL: usize = 19;
pub const WINGL2: usize = 20;
pub const WINGL3: usize = 21;
pub const FINGERL2: usize = 22;
pub const FINGERL3: usize = 23;
pub const FINGERL1: usize = 24;
pub const FINGERL4: usize = 25;
pub const WINGL21: usize = 26;
pub const NECK1: usize = 27;
pub const NECK2: usize = 28;
pub const NECK3: usize = 29;
pub const HEAD: usize = 30;
pub const HEADFRONT: usize = 31;
pub const TEETH2: usize = 32;
pub const TEETH1: usize = 33;
pub const BEAK: usize = 34;
pub const CRESTL3: usize = 35;
pub const CRESTLB: usize = 36;
pub const CRESTR3: usize = 37;
pub const JAW: usize = 38;
pub const CRESTR2: usize = 39;
pub const CRESTL2: usize = 40;
pub const CRESTL1: usize = 41;
pub const CRESTR1: usize = 42;
pub const CRESTRB: usize = 43;
