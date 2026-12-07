//! Ice and Fire's `ModelDeathWorm`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 64];

pub static PARTS: [PartDef; 38] = [
    PartDef { name: "Body", parent: -1, tex: [38, 45], mirror: false, inflate: 0.0, origin: [-4.5, -4.5, -0.1], size: [9.0, 9.0, 10.0] },
    PartDef { name: "Head", parent: 0, tex: [0, 29], mirror: false, inflate: 0.0, origin: [-5.0, -5.0, -8.0], size: [10.0, 10.0, 8.0] },
    PartDef { name: "ToothL", parent: 1, tex: [52, 34], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "ToothB", parent: 1, tex: [52, 34], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "ToothT", parent: 1, tex: [52, 34], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "HeadInner", parent: 1, tex: [0, 48], mirror: false, inflate: 0.0, origin: [-4.0, -4.0, -8.0], size: [8.0, 8.0, 8.0] },
    PartDef { name: "ToothL_1", parent: 1, tex: [52, 34], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "Body2", parent: 0, tex: [78, 51], mirror: false, inflate: 0.0, origin: [-4.0, -4.0, -0.1], size: [8.0, 8.0, 5.0] },
    PartDef { name: "Body3", parent: 7, tex: [38, 45], mirror: false, inflate: 0.0, origin: [-4.5, -4.5, -0.1], size: [9.0, 9.0, 10.0] },
    PartDef { name: "Spine3", parent: 8, tex: [34, 28], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 2.0] },
    PartDef { name: "Body4", parent: 8, tex: [78, 51], mirror: false, inflate: 0.0, origin: [-4.0, -4.0, -0.1], size: [8.0, 8.0, 5.0] },
    PartDef { name: "Spine4", parent: 10, tex: [34, 32], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "Body5", parent: 10, tex: [38, 45], mirror: false, inflate: 0.0, origin: [-4.5, -4.5, -0.1], size: [9.0, 9.0, 10.0] },
    PartDef { name: "Spine5", parent: 12, tex: [34, 28], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 2.0] },
    PartDef { name: "Body6", parent: 12, tex: [78, 51], mirror: false, inflate: 0.0, origin: [-4.0, -4.0, -0.1], size: [8.0, 8.0, 5.0] },
    PartDef { name: "Spine6", parent: 14, tex: [34, 32], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "Body7", parent: 14, tex: [38, 45], mirror: false, inflate: 0.0, origin: [-4.5, -4.5, -0.1], size: [9.0, 9.0, 10.0] },
    PartDef { name: "Spine7", parent: 16, tex: [34, 28], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 2.0] },
    PartDef { name: "Body8", parent: 16, tex: [78, 51], mirror: false, inflate: 0.0, origin: [-4.0, -4.0, -0.1], size: [8.0, 8.0, 5.0] },
    PartDef { name: "Body9", parent: 18, tex: [38, 45], mirror: false, inflate: 0.0, origin: [-4.5, -4.5, -0.1], size: [9.0, 9.0, 10.0] },
    PartDef { name: "Spine9", parent: 19, tex: [34, 28], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 2.0] },
    PartDef { name: "Tail1", parent: 19, tex: [96, 33], mirror: false, inflate: 0.0, origin: [-4.0, -4.0, -0.1], size: [8.0, 8.0, 8.0] },
    PartDef { name: "TailSpine1", parent: 21, tex: [34, 32], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "Tail2", parent: 21, tex: [66, 32], mirror: false, inflate: 0.0, origin: [-3.5, -3.5, -0.1], size: [7.0, 7.0, 8.0] },
    PartDef { name: "Tail3", parent: 23, tex: [94, 15], mirror: false, inflate: 0.0, origin: [-3.0, -3.0, -0.1], size: [6.0, 6.0, 10.0] },
    PartDef { name: "TailSpine3", parent: 24, tex: [34, 28], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 2.0] },
    PartDef { name: "Tail4", parent: 24, tex: [62, 15], mirror: false, inflate: 0.0, origin: [-2.5, -2.5, -0.1], size: [5.0, 5.0, 10.0] },
    PartDef { name: "TailSpine4", parent: 26, tex: [34, 32], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "TailSpine5", parent: 26, tex: [34, 28], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 2.0] },
    PartDef { name: "TailSpine2", parent: 23, tex: [34, 32], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "Spine8", parent: 18, tex: [34, 32], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "Spine2", parent: 7, tex: [34, 32], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "JawExtender", parent: 0, tex: [0, 7], mirror: false, inflate: 0.0, origin: [-1.5, -1.5, -13.0], size: [3.0, 3.0, 13.0] },
    PartDef { name: "JawExtender2", parent: 32, tex: [0, 7], mirror: false, inflate: 0.0, origin: [-1.5, -1.5, -13.0], size: [3.0, 3.0, 13.0] },
    PartDef { name: "TopJaw", parent: 33, tex: [19, 7], mirror: false, inflate: 0.0, origin: [-2.0, -1.5, -6.4], size: [4.0, 2.0, 6.0] },
    PartDef { name: "JawHook", parent: 34, tex: [0, 7], mirror: false, inflate: 0.0, origin: [-0.5, -0.7, -2.0], size: [1.0, 1.0, 3.0] },
    PartDef { name: "BottomJaw", parent: 33, tex: [40, 7], mirror: false, inflate: 0.0, origin: [-2.0, 0.2, -4.9], size: [4.0, 1.0, 5.0] },
    PartDef { name: "Spine1", parent: 0, tex: [34, 28], mirror: false, inflate: 0.0, origin: [-0.5, -0.4, 0.0], size: [1.0, 1.0, 2.0] },
];

pub static POSE: [Pose; 38] = [
    [0.0, 18.0, -0.2, 0.0, 0.0, 0.0],
    [0.0, 0.0, 1.5, 0.0, 0.0, 0.0],
    [4.5, 0.0, -7.5, -3.141593, 0.349066, 0.0],
    [0.0, 4.5, -7.5, 2.79305, -0.0, 0.0],
    [0.0, -4.5, -7.5, -2.79305, -0.0, 0.0],
    [0.0, 0.0, -0.3, 0.0, 0.0, 0.0],
    [-4.5, 0.0, -7.5, -3.141593, -0.349066, 0.0],
    [0.0, 0.0, 9.2, 0.0, 0.0, 0.0],
    [0.0, 0.0, 4.2, 0.0, 0.0, 0.0],
    [0.0, -4.5, 4.5, 1.274788, -0.0, 0.0],
    [0.0, 0.0, 9.2, 0.0, 0.0, 0.0],
    [0.0, -3.5, 2.0, 1.274788, -0.0, 0.0],
    [0.0, 0.0, 4.2, 0.0, 0.0, 0.0],
    [0.0, -4.5, 4.5, 1.274788, -0.0, 0.0],
    [0.0, 0.0, 9.2, 0.0, 0.0, 0.0],
    [0.0, -3.5, 2.0, 1.274788, -0.0, 0.0],
    [0.0, 0.0, 4.2, 0.0, 0.0, 0.0],
    [0.0, -4.5, 4.5, 1.274788, -0.0, 0.0],
    [0.0, 0.0, 9.2, 0.0, 0.0, 0.0],
    [0.0, 0.0, 4.2, 0.0, 0.0, 0.0],
    [0.0, -4.5, 4.5, 1.274788, -0.0, 0.0],
    [0.0, 0.0, 9.8, 0.0, 0.0, 0.0],
    [0.0, -3.5, 4.0, 1.274788, -0.0, 0.0],
    [0.0, 0.0, 7.2, 0.0, 0.0, 0.0],
    [0.0, 0.0, 7.2, 0.0, 0.0, 0.0],
    [0.0, -3.0, 5.0, 1.274788, -0.0, 0.0],
    [0.0, 0.0, 9.2, 0.0, 0.0, 0.0],
    [0.0, -2.1, 2.7, 1.274788, -0.0, 0.0],
    [0.0, -2.1, 8.0, 1.274788, -0.0, 0.0],
    [0.0, -3.0, 4.0, 1.274788, -0.0, 0.0],
    [0.0, -3.5, 2.0, 1.274788, -0.0, 0.0],
    [0.0, -3.5, 2.0, 1.274788, -0.0, 0.0],
    [0.0, 0.0, 10.0, 0.0, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, -0.2, -11.4, 0.091106, 0.0, 0.0],
    [0.0, -0.3, -6.0, 1.730145, 0.0, 0.0],
    [0.0, 0.8, -12.3, -0.045553, 0.0, 0.0],
    [0.0, -4.5, 4.5, 1.274788, -0.0, 0.0],
];

pub const BODY: usize = 0;
pub const HEAD: usize = 1;
pub const TOOTHL: usize = 2;
pub const TOOTHB: usize = 3;
pub const TOOTHT: usize = 4;
pub const HEADINNER: usize = 5;
pub const TOOTHL_1: usize = 6;
pub const BODY2: usize = 7;
pub const BODY3: usize = 8;
pub const SPINE3: usize = 9;
pub const BODY4: usize = 10;
pub const SPINE4: usize = 11;
pub const BODY5: usize = 12;
pub const SPINE5: usize = 13;
pub const BODY6: usize = 14;
pub const SPINE6: usize = 15;
pub const BODY7: usize = 16;
pub const SPINE7: usize = 17;
pub const BODY8: usize = 18;
pub const BODY9: usize = 19;
pub const SPINE9: usize = 20;
pub const TAIL1: usize = 21;
pub const TAILSPINE1: usize = 22;
pub const TAIL2: usize = 23;
pub const TAIL3: usize = 24;
pub const TAILSPINE3: usize = 25;
pub const TAIL4: usize = 26;
pub const TAILSPINE4: usize = 27;
pub const TAILSPINE5: usize = 28;
pub const TAILSPINE2: usize = 29;
pub const SPINE8: usize = 30;
pub const SPINE2: usize = 31;
pub const JAWEXTENDER: usize = 32;
pub const JAWEXTENDER2: usize = 33;
pub const TOPJAW: usize = 34;
pub const JAWHOOK: usize = 35;
pub const BOTTOMJAW: usize = 36;
pub const SPINE1: usize = 37;
