//! Animation tables of Ice and Fire's `ModelDeathWorm` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::deathworm::*;
use crate::anim::Keyframe;

/// Lines 279-291: `progressRotation` targets (radians).
pub static JUMP: [(usize, f32, f32, f32); 13] = [
    (HEAD, 0.436332313, 0.0, 0.0),
    (BODY, 1.134464014, 0.0, 0.0),
    (BODY2, -0.366519143, 0.0, 0.0),
    (BODY3, -0.366519143, 0.0, 0.0),
    (BODY4, -0.366519143, 0.0, 0.0),
    (BODY5, -0.366519143, 0.0, 0.0),
    (BODY6, -0.366519143, 0.0, 0.0),
    (BODY8, -0.366519143, 0.0, 0.0),
    (BODY9, -0.366519143, 0.0, 0.0),
    (TAIL1, -0.366519143, 0.0, 0.0),
    (TAIL2, -0.366519143, 0.0, 0.0),
    (TAIL3, -0.366519143, 0.0, 0.0),
    (TAIL4, -0.366519143, 0.0, 0.0),
];
/// Lines 279-291: `progressPositionPrev` offsets (texels).
pub static JUMP_MOVE: [(usize, f32, f32, f32); 0] = [
];

/// `ANIMATION_BITE`: 10 ticks.
pub static BITE: [Keyframe; 4] = [
    Keyframe { ticks: 3, stationary: false, rotate: &[(TOPJAW, -0.34906585, 0.0, 0.0), (BOTTOMJAW, 0.34906585, 0.0, 0.0)], moves: &[(JAWEXTENDER, 0.0, 0.0, -8.0), (JAWEXTENDER2, 0.0, 0.0, -8.0)] },
    Keyframe { ticks: 3, stationary: false, rotate: &[(TOPJAW, -0.698131701, 0.0, 0.0), (BOTTOMJAW, 0.698131701, 0.0, 0.0)], moves: &[(JAWEXTENDER, 0.0, 0.0, -10.0), (JAWEXTENDER2, 0.0, 0.0, -10.0)] },
    Keyframe { ticks: 2, stationary: false, rotate: &[(TOPJAW, 0.087266463, 0.0, 0.0), (BOTTOMJAW, -0.087266463, 0.0, 0.0)], moves: &[(JAWEXTENDER, 0.0, 0.0, -7.0), (JAWEXTENDER2, 0.0, 0.0, -7.0)] },
    Keyframe { ticks: 2, stationary: false, rotate: &[], moves: &[] },
];

