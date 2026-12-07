//! Animation tables of Ice and Fire's `ModelGorgon` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::gorgon::*;
use crate::anim::Keyframe;

/// `ANIMATION_SCARE`: 30 ticks.
pub static SCARE: [Keyframe; 5] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(HEAD, 0.0, 0.34906585, 0.0), (LEFT_ARM, 0.0, -0.218166156, -1.221730476), (RIGHT_ARM, 0.0, 0.218166156, 1.221730476)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(HEAD, 0.0, -0.34906585, 0.0), (LEFT_ARM, 0.0, -0.436332313, -2.443460953), (RIGHT_ARM, 0.0, 0.436332313, 2.443460953)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(HEAD, 0.0, 0.34906585, 0.0), (LEFT_ARM, 0.0, -0.436332313, -2.443460953), (RIGHT_ARM, 0.0, 0.436332313, 2.443460953)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(HEAD, 0.0, -0.34906585, 0.0), (LEFT_ARM, 0.0, -0.436332313, -2.443460953), (RIGHT_ARM, 0.0, 0.436332313, 2.443460953)], moves: &[] },
    Keyframe { ticks: 10, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_HIT`: 10 ticks.
pub static HIT: [Keyframe; 2] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, 0.174532925, 0.0, 0.0), (LEFT_ARM, -2.094395102, 0.0, 0.0), (RIGHT_ARM, -2.094395102, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

