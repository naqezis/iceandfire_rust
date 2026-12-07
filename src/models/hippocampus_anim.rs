//! Animation tables of Ice and Fire's `ModelHippocampus` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::hippocampus::*;
use crate::anim::Keyframe;

/// Lines 265-268: `progressRotation` targets (radians).
pub static LAND: [(usize, f32, f32, f32); 3] = [
    (BODY, -0.087266463, 0.0, 0.0),
    (FRONTTHIGHL, 0.0, 0.0, -1.134464014),
    (FRONTTHIGHR, 0.0, 0.0, 1.134464014),
];
/// Lines 265-268: `progressPositionPrev` offsets (texels).
pub static LAND_MOVE: [(usize, f32, f32, f32); 0] = [
];

/// Lines 270-275: `progressRotation` targets (radians).
pub static SIT: [(usize, f32, f32, f32); 6] = [
    (BODY, -0.087266463, 0.0, 0.0),
    (TAIL_1, 0.959931089, 0.0, 0.0),
    (TAIL_2, -0.453785606, 0.0, 0.0),
    (TAIL_3, -0.575958653, 0.0, 0.0),
    (FLUKER, -0.872664626, 0.087266463, 0.523598776),
    (FLUKEL, -0.872664626, -0.087266463, -0.523598776),
];
/// Lines 270-275: `progressPositionPrev` offsets (texels).
pub static SIT_MOVE: [(usize, f32, f32, f32); 0] = [
];

/// Lines 276-277: `progressRotation` targets (radians).
pub static SIT_LAND: [(usize, f32, f32, f32); 1] = [
    (BODY, -0.087266463, -0.087266463, 1.483529864),
];
/// Lines 276-277: `progressPositionPrev` offsets (texels).
pub static SIT_LAND_MOVE: [(usize, f32, f32, f32); 0] = [
];

/// Lines 279-280: `progressRotation` targets (radians).
pub static SIT_GROUND: [(usize, f32, f32, f32); 2] = [
    (FRONTTHIGHL, 0.0, 0.0, 1.047197551),
    (FRONTTHIGHR, 0.0, 0.0, -1.047197551),
];
/// Lines 279-280: `progressPositionPrev` offsets (texels).
pub static SIT_GROUND_MOVE: [(usize, f32, f32, f32); 0] = [
];

/// Lines 282-283: `progressRotation` targets (radians).
pub static SIT_LAND2: [(usize, f32, f32, f32); 2] = [
    (TAIL_2, -0.122173048, -0.436332313, 0.017453293),
    (TAIL_3, 0.34906585, -0.628318531, 0.628318531),
];
/// Lines 282-283: `progressPositionPrev` offsets (texels).
pub static SIT_LAND2_MOVE: [(usize, f32, f32, f32); 0] = [
];

/// `ANIMATION_SPEAK`: 15 ticks.
pub static SPEAK: [Keyframe; 2] = [
    Keyframe { ticks: 10, stationary: false, rotate: &[(HEAD, -0.174532925, 0.0, 0.0), (BOTTOMJAW, 0.34906585, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

