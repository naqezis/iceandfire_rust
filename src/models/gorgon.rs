//! Ice and Fire's `ModelGorgon`: its parts in pre-order and their rest pose (written by
//! tools/gen_java_model.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::tabula::{PartDef, Pose};

pub const TEX: [u32; 2] = [128, 128];

pub static PARTS: [PartDef; 99] = [
    PartDef { name: "Tail_1", parent: -1, tex: [2, 72], mirror: false, inflate: 0.1, origin: [-4.0, 0.0, -2.4], size: [8.0, 6.0, 5.0] },
    PartDef { name: "Tail_2", parent: 0, tex: [38, 78], mirror: false, inflate: 0.0, origin: [-4.0, 0.0, -2.4], size: [8.0, 6.0, 7.0] },
    PartDef { name: "Tail_3", parent: 1, tex: [0, 91], mirror: false, inflate: 0.0, origin: [-3.5, 0.0, -2.4], size: [7.0, 7.0, 7.0] },
    PartDef { name: "Tail_4", parent: 2, tex: [38, 94], mirror: false, inflate: 0.0, origin: [-3.52, 0.0, -2.7], size: [7.0, 9.0, 7.0] },
    PartDef { name: "Tail_5", parent: 3, tex: [79, 68], mirror: false, inflate: 0.0, origin: [-3.52, 0.0, -2.7], size: [7.0, 14.0, 7.0] },
    PartDef { name: "Tail_6", parent: 4, tex: [80, 94], mirror: false, inflate: 0.0, origin: [-3.0, -1.0, -2.4], size: [6.0, 13.0, 6.0] },
    PartDef { name: "Tail_7", parent: 5, tex: [88, 48], mirror: false, inflate: 0.0, origin: [-2.5, -0.9, -1.9], size: [5.0, 11.0, 5.0] },
    PartDef { name: "Tail_8", parent: 6, tex: [93, 27], mirror: false, inflate: 0.0, origin: [-2.0, 0.1, -1.9], size: [4.0, 10.0, 4.0] },
    PartDef { name: "Tail_9", parent: 7, tex: [76, 33], mirror: false, inflate: 0.0, origin: [-1.5, 0.1, -1.3], size: [3.0, 10.0, 3.0] },
    PartDef { name: "Body", parent: 0, tex: [16, 16], mirror: false, inflate: 0.0, origin: [-4.0, -12.0, -2.0], size: [8.0, 12.0, 4.0] },
    PartDef { name: "Head", parent: 9, tex: [0, 0], mirror: false, inflate: 0.0, origin: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0] },
    PartDef { name: "Head_Details", parent: 10, tex: [32, 0], mirror: false, inflate: 0.0, origin: [-4.0, -8.0, -4.0], size: [8.0, 8.0, 8.0] },
    PartDef { name: "SnakeBaseR6", parent: 11, tex: [25, 50], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeBodyR6", parent: 12, tex: [43, 52], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeHeadR6", parent: 13, tex: [6, 36], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang2R6", parent: 14, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeFang1R6", parent: 14, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeJawR6", parent: 14, tex: [15, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeBaseR1", parent: 11, tex: [25, 50], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeBodyR1", parent: 18, tex: [43, 52], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeHeadR1", parent: 19, tex: [6, 36], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeJawR1", parent: 20, tex: [15, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang2R1", parent: 20, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeFang1R1", parent: 20, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeBaseL6", parent: 11, tex: [25, 50], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0] },
    PartDef { name: "snakeBodyL6", parent: 24, tex: [43, 52], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeHeadL6", parent: 25, tex: [6, 36], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang2L6", parent: 26, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeJawL6", parent: 26, tex: [15, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang1L6", parent: 26, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeBaseL1", parent: 11, tex: [25, 50], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeBodyL1", parent: 30, tex: [43, 52], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeHeadL1", parent: 31, tex: [6, 36], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeJawL1", parent: 32, tex: [15, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang1L1", parent: 32, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeFang2L1", parent: 32, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeBaseR4", parent: 11, tex: [25, 50], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeBodyR4", parent: 36, tex: [43, 52], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeHeadR4", parent: 37, tex: [6, 36], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeJawR4", parent: 38, tex: [15, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang2R4", parent: 38, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeFang1R4", parent: 38, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeBaseL2", parent: 11, tex: [25, 50], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeBodyL2", parent: 42, tex: [43, 52], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeHeadL2", parent: 43, tex: [6, 36], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeJawL2", parent: 44, tex: [15, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang2L2", parent: 44, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeFang1L2", parent: 44, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeBaseL5", parent: 11, tex: [25, 50], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeBodyL5", parent: 48, tex: [43, 52], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeHeadL5", parent: 49, tex: [6, 36], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeJawL5", parent: 50, tex: [15, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang2L5", parent: 50, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeFang1L5", parent: 50, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeBaseR7", parent: 11, tex: [25, 50], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeBodyR7", parent: 54, tex: [43, 52], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeHeadR7", parent: 55, tex: [6, 36], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang2R7", parent: 56, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeJawR7", parent: 56, tex: [15, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang1R7", parent: 56, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeBaseL7", parent: 11, tex: [25, 50], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeBodyL7", parent: 60, tex: [43, 52], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeHeadL7", parent: 61, tex: [6, 36], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang2L7", parent: 62, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeFang1L7", parent: 62, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeJawL7", parent: 62, tex: [15, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeBaseR5", parent: 11, tex: [25, 50], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeBodyR5", parent: 66, tex: [43, 52], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeHeadR5", parent: 67, tex: [6, 36], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang2R5", parent: 68, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeFang1R5", parent: 68, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeJawR5", parent: 68, tex: [15, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeBaseL4", parent: 11, tex: [25, 50], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeBodyL4", parent: 72, tex: [43, 52], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeHeadR4_1", parent: 73, tex: [6, 36], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang2R4_1", parent: 74, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeFang1R4_1", parent: 74, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeJawR4_1", parent: 74, tex: [15, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeBaseR2", parent: 11, tex: [25, 50], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeBodyR2", parent: 78, tex: [43, 52], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeHeadR2", parent: 79, tex: [6, 36], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang1R2", parent: 80, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeFang2R2", parent: 80, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeJawR2", parent: 80, tex: [15, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeBaseR3", parent: 11, tex: [25, 50], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeBodyR3", parent: 84, tex: [43, 52], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeHeadR3", parent: 85, tex: [6, 36], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeJawR3", parent: 86, tex: [15, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang2R3", parent: 86, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeFang1R3", parent: 86, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeBaseL3", parent: 11, tex: [25, 50], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.8], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeBodyL3", parent: 90, tex: [43, 52], mirror: false, inflate: 0.0, origin: [-0.5, -1.0, -5.0], size: [1.0, 1.0, 6.0] },
    PartDef { name: "SnakeHeadL3", parent: 91, tex: [6, 36], mirror: false, inflate: 0.0, origin: [-1.0, -1.3, -2.5], size: [2.0, 1.0, 3.0] },
    PartDef { name: "SnakeFang1L3", parent: 92, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeFang2L3", parent: 92, tex: [31, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [0.0, 1.0, 1.0] },
    PartDef { name: "SnakeJawL3", parent: 92, tex: [15, 37], mirror: false, inflate: 0.0, origin: [-1.0, -0.3, -2.2], size: [2.0, 1.0, 3.0] },
    PartDef { name: "Right_Arm", parent: 9, tex: [40, 16], mirror: false, inflate: 0.0, origin: [-2.0, -2.0, -2.0], size: [3.0, 12.0, 4.0] },
    PartDef { name: "Left_Arm", parent: 9, tex: [40, 16], mirror: true, inflate: 0.0, origin: [-1.0, -2.0, -2.0], size: [3.0, 12.0, 4.0] },
    PartDef { name: "Neck", parent: 9, tex: [40, 25], mirror: false, inflate: 0.0, origin: [-3.0, -3.7, -1.0], size: [6.0, 4.0, 1.0] },
];

pub static POSE: [Pose; 99] = [
    [0.0, 6.2, -5.0, -0.022515, 0.0, 0.0],
    [0.0, 5.3, -0.5, 0.112923, 0.0, 0.0],
    [0.0, 4.1, -0.9, 0.739845, 0.0, 0.0],
    [0.0, 5.6, 0.1, 0.455356, 0.0, 0.0],
    [0.0, 7.7, -0.1, 0.273144, 0.0, 0.0],
    [0.0, 13.18, -0.09, 0.0, 0.0, 0.0],
    [0.0, 11.2, -0.1, 0.0, 0.0, 0.0],
    [0.0, 8.2, 0.4, 0.045553, 0.0, 0.0],
    [0.0, 8.8, -0.1, 0.045553, 0.0, 0.0],
    [0.0, 0.9, 0.1, 0.022515, 0.0, 0.0],
    [0.0, -12.0, 0.0, 0.067719, 0.0, 0.0],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [-3.0, -6.5, 2.3, -1.797689, 0.0, -1.989675],
    [0.0, 0.4, -5.6, 1.378636, -1.017003, -0.655371],
    [0.0, 0.1, -4.3, 0.767945, -0.610865, 0.872665],
    [1.75, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.25, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.0, 0.11, -0.3, 0.0, 0.0, 0.0],
    [-3.0, -5.5, -2.7, -1.604656, 0.0, -0.226893],
    [0.0, 0.4, -5.6, 1.64986, 0.0, 0.0],
    [0.0, 0.1, -4.3, -0.112923, -0.067719, 0.203331],
    [0.0, 0.11, -0.3, 0.0, 0.0, 0.0],
    [1.75, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.25, -0.09, -0.2, 0.0, 0.0, 0.0],
    [3.0, -6.5, 2.3, -1.797689, 0.0, 1.989675],
    [0.0, 0.4, -5.6, 1.378636, 1.017003, 0.655371],
    [0.0, 0.1, -4.3, 0.767945, 0.610865, -0.872665],
    [1.75, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.0, 0.31, -0.3, 0.0, 0.0, 0.0],
    [0.25, -0.09, -0.2, 0.0, 0.0, 0.0],
    [3.0, -5.5, -2.7, -1.604656, 0.0, 0.226893],
    [0.0, 0.4, -5.6, 1.64986, 0.0, 0.0],
    [0.0, 0.1, -4.3, -0.112923, 0.067719, -0.203331],
    [0.0, 0.31, -0.3, 0.0, 0.0, 0.0],
    [0.25, -0.09, -0.2, 0.0, 0.0, 0.0],
    [1.75, -0.09, -0.2, 0.0, 0.0, 0.0],
    [-1.0, -6.5, 3.3, -2.128254, 0.0, -0.261799],
    [0.0, 0.4, -5.6, 1.515993, 0.0, 0.0],
    [0.0, 0.1, -4.3, 0.519759, 0.0, 0.279253],
    [0.0, 0.11, -0.3, 0.0, 0.0, 0.0],
    [1.75, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.25, -0.09, -0.2, 0.0, 0.0, 0.0],
    [2.0, -7.5, -0.7, -1.570796, 0.0, 2.268928],
    [0.0, 0.4, -5.6, 0.86516, 2.458645, 0.0],
    [0.0, 0.1, -4.3, 0.774926, -0.0, 0.174533],
    [0.0, 0.31, -0.3, 0.0, 0.0, 0.0],
    [1.75, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.25, -0.09, -0.2, 0.0, 0.0, 0.0],
    [1.0, -4.5, 3.3, -2.199464, 0.158127, 2.255838],
    [0.0, 0.4, -5.6, 0.698132, 1.047198, 0.279253],
    [0.0, 0.1, -4.3, 0.767945, 1.017003, -0.872665],
    [0.0, 0.31, -0.3, 0.0, 0.0, 0.0],
    [1.75, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.25, -0.09, -0.2, 0.0, 0.0, 0.0],
    [-4.0, -3.5, 1.3, -1.570796, 0.0, -2.273466],
    [0.0, 0.4, -5.6, 0.872665, -1.469044, 0.0],
    [0.0, 0.1, -4.3, 0.881391, -0.429351, 0.836187],
    [1.75, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.0, 0.11, -0.3, 0.0, 0.0, 0.0],
    [0.25, -0.09, -0.2, 0.0, 0.0, 0.0],
    [4.0, -3.5, 1.3, -1.570796, 0.0, 2.273466],
    [0.0, 0.4, -5.6, 0.872665, 1.469044, 0.0],
    [0.0, 0.1, -4.3, 0.881391, 0.429351, -0.836187],
    [1.75, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.25, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.0, 0.31, -0.3, 0.0, 0.0, 0.0],
    [-1.0, -4.5, 3.3, -2.199464, -0.158127, -2.255838],
    [0.0, 0.4, -5.6, 0.698132, -1.047198, -0.279253],
    [0.0, 0.1, -4.3, 0.767945, -1.017003, 0.872665],
    [1.75, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.25, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.0, 0.11, -0.3, 0.0, 0.0, 0.0],
    [1.0, -6.5, 3.3, -2.128254, 0.0, 0.261799],
    [0.0, 0.4, -5.6, 1.515993, 0.0, 0.0],
    [0.0, 0.1, -4.3, 0.519759, 0.0, -0.279253],
    [1.75, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.25, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.0, 0.31, -0.3, 0.0, 0.0, 0.0],
    [-2.0, -7.5, -0.7, -1.570796, 0.0, -2.268928],
    [0.0, 0.4, -5.6, 0.86516, -2.458645, 0.0],
    [0.0, 0.1, -4.3, 0.774926, -0.0, -0.174533],
    [0.25, -0.09, -0.2, 0.0, 0.0, 0.0],
    [1.75, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.0, 0.11, -0.3, 0.0, 0.0, 0.0],
    [-3.0, -6.5, 1.3, -1.796642, -0.022515, -0.920312],
    [0.0, 0.4, -5.6, 1.062207, -0.745779, 0.0],
    [0.0, 0.1, -4.3, 0.694292, -0.069813, 0.15708],
    [0.0, 0.11, -0.3, 0.0, 0.0, 0.0],
    [1.75, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.25, -0.09, -0.2, 0.0, 0.0, 0.0],
    [3.0, -6.5, 1.3, -1.796642, 0.022515, 0.920312],
    [0.0, 0.4, -5.6, 1.062207, 0.745779, 0.0],
    [0.0, 0.1, -4.3, 0.694292, 0.069813, 0.15708],
    [0.25, -0.09, -0.2, 0.0, 0.0, 0.0],
    [1.75, -0.09, -0.2, 0.0, 0.0, 0.0],
    [0.0, 0.31, -0.3, 0.0, 0.0, 0.0],
    [-5.0, -10.0, 0.0, 0.0, 0.0, 0.0],
    [5.0, -10.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, -12.0, 0.0, 0.0, 0.0, 0.0],
];

pub const TAIL_1: usize = 0;
pub const TAIL_2: usize = 1;
pub const TAIL_3: usize = 2;
pub const TAIL_4: usize = 3;
pub const TAIL_5: usize = 4;
pub const TAIL_6: usize = 5;
pub const TAIL_7: usize = 6;
pub const TAIL_8: usize = 7;
pub const TAIL_9: usize = 8;
pub const BODY: usize = 9;
pub const HEAD: usize = 10;
pub const HEAD_DETAILS: usize = 11;
pub const SNAKEBASER6: usize = 12;
pub const SNAKEBODYR6: usize = 13;
pub const SNAKEHEADR6: usize = 14;
pub const SNAKEFANG2R6: usize = 15;
pub const SNAKEFANG1R6: usize = 16;
pub const SNAKEJAWR6: usize = 17;
pub const SNAKEBASER1: usize = 18;
pub const SNAKEBODYR1: usize = 19;
pub const SNAKEHEADR1: usize = 20;
pub const SNAKEJAWR1: usize = 21;
pub const SNAKEFANG2R1: usize = 22;
pub const SNAKEFANG1R1: usize = 23;
pub const SNAKEBASEL6: usize = 24;
pub const SNAKEBODYL6: usize = 25;
pub const SNAKEHEADL6: usize = 26;
pub const SNAKEFANG2L6: usize = 27;
pub const SNAKEJAWL6: usize = 28;
pub const SNAKEFANG1L6: usize = 29;
pub const SNAKEBASEL1: usize = 30;
pub const SNAKEBODYL1: usize = 31;
pub const SNAKEHEADL1: usize = 32;
pub const SNAKEJAWL1: usize = 33;
pub const SNAKEFANG1L1: usize = 34;
pub const SNAKEFANG2L1: usize = 35;
pub const SNAKEBASER4: usize = 36;
pub const SNAKEBODYR4: usize = 37;
pub const SNAKEHEADR4: usize = 38;
pub const SNAKEJAWR4: usize = 39;
pub const SNAKEFANG2R4: usize = 40;
pub const SNAKEFANG1R4: usize = 41;
pub const SNAKEBASEL2: usize = 42;
pub const SNAKEBODYL2: usize = 43;
pub const SNAKEHEADL2: usize = 44;
pub const SNAKEJAWL2: usize = 45;
pub const SNAKEFANG2L2: usize = 46;
pub const SNAKEFANG1L2: usize = 47;
pub const SNAKEBASEL5: usize = 48;
pub const SNAKEBODYL5: usize = 49;
pub const SNAKEHEADL5: usize = 50;
pub const SNAKEJAWL5: usize = 51;
pub const SNAKEFANG2L5: usize = 52;
pub const SNAKEFANG1L5: usize = 53;
pub const SNAKEBASER7: usize = 54;
pub const SNAKEBODYR7: usize = 55;
pub const SNAKEHEADR7: usize = 56;
pub const SNAKEFANG2R7: usize = 57;
pub const SNAKEJAWR7: usize = 58;
pub const SNAKEFANG1R7: usize = 59;
pub const SNAKEBASEL7: usize = 60;
pub const SNAKEBODYL7: usize = 61;
pub const SNAKEHEADL7: usize = 62;
pub const SNAKEFANG2L7: usize = 63;
pub const SNAKEFANG1L7: usize = 64;
pub const SNAKEJAWL7: usize = 65;
pub const SNAKEBASER5: usize = 66;
pub const SNAKEBODYR5: usize = 67;
pub const SNAKEHEADR5: usize = 68;
pub const SNAKEFANG2R5: usize = 69;
pub const SNAKEFANG1R5: usize = 70;
pub const SNAKEJAWR5: usize = 71;
pub const SNAKEBASEL4: usize = 72;
pub const SNAKEBODYL4: usize = 73;
pub const SNAKEHEADR4_1: usize = 74;
pub const SNAKEFANG2R4_1: usize = 75;
pub const SNAKEFANG1R4_1: usize = 76;
pub const SNAKEJAWR4_1: usize = 77;
pub const SNAKEBASER2: usize = 78;
pub const SNAKEBODYR2: usize = 79;
pub const SNAKEHEADR2: usize = 80;
pub const SNAKEFANG1R2: usize = 81;
pub const SNAKEFANG2R2: usize = 82;
pub const SNAKEJAWR2: usize = 83;
pub const SNAKEBASER3: usize = 84;
pub const SNAKEBODYR3: usize = 85;
pub const SNAKEHEADR3: usize = 86;
pub const SNAKEJAWR3: usize = 87;
pub const SNAKEFANG2R3: usize = 88;
pub const SNAKEFANG1R3: usize = 89;
pub const SNAKEBASEL3: usize = 90;
pub const SNAKEBODYL3: usize = 91;
pub const SNAKEHEADL3: usize = 92;
pub const SNAKEFANG1L3: usize = 93;
pub const SNAKEFANG2L3: usize = 94;
pub const SNAKEJAWL3: usize = 95;
pub const RIGHT_ARM: usize = 96;
pub const LEFT_ARM: usize = 97;
pub const NECK: usize = 98;
