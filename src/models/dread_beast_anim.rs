//! Animation tables of Ice and Fire's `ModelDreadBeast` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::dread_beast::*;
use crate::anim::Keyframe;

/// `ANIMATION_BITE`: 15 ticks.
pub static BITE: [Keyframe; 3] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(NECK1, -0.680678408, 0.0, 0.0), (HEADBASE, 0.698131701, 0.0, -0.261799388), (JAW, -0.872664626, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(NECK1, -0.331612558, 0.0, 0.0), (HEADBASE, 0.34906585, 0.0, 0.174532925), (JAW, 0.174532925, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_SPAWN`: 35 ticks.
pub static SPAWN: [Keyframe; 3] = [
    Keyframe { ticks: 0, stationary: false, rotate: &[], moves: &[(BODY, 0.0, 35.0, 0.0)] },
    Keyframe { ticks: 30, stationary: false, rotate: &[], moves: &[(BODY, 0.0, 0.0, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

