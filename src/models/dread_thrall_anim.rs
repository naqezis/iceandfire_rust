//! Animation tables of Ice and Fire's `ModelDreadBase` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::dread_thrall::*;
use crate::anim::Keyframe;

/// `ANIMATION_SPAWN`: 35 ticks.
pub static SPAWN: [Keyframe; 3] = [
    Keyframe { ticks: 0, stationary: false, rotate: &[(ARMLEFT, -3.141592654, 0.0, 0.0), (ARMRIGHT, -3.141592654, 0.0, 0.0)], moves: &[(BODY, 0.0, 35.0, 0.0)] },
    Keyframe { ticks: 30, stationary: false, rotate: &[(ARMLEFT, -3.141592654, 0.0, 0.0), (ARMRIGHT, -3.141592654, 0.0, 0.0)], moves: &[(BODY, 0.0, 0.0, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

