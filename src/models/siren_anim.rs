//! Animation tables of Ice and Fire's `ModelSiren` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::siren::*;
use crate::anim::Keyframe;

/// Lines 186-189: `progressRotation` targets (radians).
pub static SWIM: [(usize, f32, f32, f32); 4] = [
    (BODY, -0.034906585, 0.0, 0.0),
    (HEAD, -1.221730476, 0.0, 0.0),
    (LEFT_ARM, -0.261799388, 0.0, 0.0),
    (RIGHT_ARM, -0.261799388, 0.0, 0.0),
];
/// Lines 186-189: `progressPositionPrev` offsets (texels).
pub static SWIM_MOVE: [(usize, f32, f32, f32); 0] = [
];

/// Lines 204-210: `progressRotation` targets (radians).
pub static SING_2: [(usize, f32, f32, f32); 7] = [
    (BODY, -0.802851456, 0.0, 0.0),
    (TAIL_1, 1.570796327, 0.0, 0.34906585),
    (TAIL_2, 0.0, -0.226892803, 0.0),
    (TAIL_3, 0.0, -0.122173048, 0.0),
    (HEAD, -0.907571211, 0.034906585, -0.453785606),
    (LEFT_ARM, -0.698131701, -0.488692191, -0.453785606),
    (RIGHT_ARM, 0.226892803, 1.274090354, 2.268928028),
];
/// Lines 204-210: `progressPositionPrev` offsets (texels).
pub static SING_2_MOVE: [(usize, f32, f32, f32); 0] = [
];

/// Lines 221-227: `progressRotation` targets (radians).
pub static SING_1: [(usize, f32, f32, f32); 7] = [
    (BODY, -0.994837674, 0.0, 0.0),
    (HEAD, -0.226892803, 0.0, 0.0),
    (LEFT_ARM, -3.490658504, -1.047197551, 1.221730476),
    (RIGHT_ARM, -3.490658504, 1.047197551, -1.221730476),
    (TAIL_1, 1.221730476, 0.0, 0.0),
    (TAIL_2, 0.34906585, 0.0, 0.436332313),
    (TAIL_3, 0.0, 0.0, 0.314159265),
];
/// Lines 221-227: `progressPositionPrev` offsets (texels).
pub static SING_1_MOVE: [(usize, f32, f32, f32); 0] = [
];

/// Lines 236-243: `progressRotation` targets (radians).
pub static SING_0: [(usize, f32, f32, f32); 7] = [
    (BODY, -0.802851456, 0.0, 0.364250215),
    (HEAD, -0.942477796, 0.0, 0.364250215),
    (TAIL_1, 1.570796327, 0.364250215, 0.0),
    (TAIL_2, 0.0, 0.0, -0.575958653),
    (TAIL_2, 0.0, 0.0, -0.261799388),
    (RIGHT_ARM, -0.698131701, 0.034906585, 0.925024504),
    (LEFT_ARM, -1.396263402, -1.221730476, 0.0),
];
/// Lines 236-243: `progressPositionPrev` offsets (texels).
pub static SING_0_MOVE: [(usize, f32, f32, f32); 0] = [
];

/// `ANIMATION_BITE`: 10 ticks.
pub static BITE: [Keyframe; 2] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(MOUTH, -0.488692191, 0.0, 0.0), (JAW, 0.122173048, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_PULL`: 15 ticks.
pub static PULL: [Keyframe; 3] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(LEFT_ARM, -1.79768913, 0.087266463, 0.0), (RIGHT_ARM, -1.79768913, -0.087266463, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(LEFT_ARM, 1.79768913, 0.087266463, 0.0), (RIGHT_ARM, 1.79768913, -0.087266463, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

