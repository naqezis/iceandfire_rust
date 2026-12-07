//! Animation tables of Ice and Fire's `ModelDreadGhoul` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::dread_ghoul::*;
use crate::anim::Keyframe;

/// `ANIMATION_SLASH`: 25 ticks.
pub static SLASH: [Keyframe; 5] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(ARMRIGHT, 0.34906585, 0.785398163, 1.396263402), (BODY, 0.0, 0.523598776, 0.0), (HEAD, 0.0, -0.34906585, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(ARMRIGHT, -1.396263402, -0.261799388, 0.174532925), (BODY, 0.0, -1.221730476, 0.0), (HEAD, 0.0, 1.047197551, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(ARMLEFT, 0.34906585, -0.785398163, -1.396263402), (BODY, 0.0, -0.523598776, 0.0), (HEAD, 0.0, 0.34906585, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(ARMLEFT, -1.396263402, 0.261799388, -0.174532925), (BODY, 0.0, 1.221730476, 0.0), (HEAD, 0.0, -1.047197551, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_SPAWN`: 35 ticks.
pub static SPAWN: [Keyframe; 3] = [
    Keyframe { ticks: 0, stationary: false, rotate: &[(ARMLEFT, -3.004933373, -1.661902514, 1.10025556), (HEAD, -1.092750645, 0.0, 0.0), (ARMRIGHT, -3.004933373, 1.47969014, -1.10025556)], moves: &[(BODY, 0.0, 35.0, 0.0)] },
    Keyframe { ticks: 30, stationary: false, rotate: &[(ARMLEFT, -0.523598776, -1.570796327, 0.0), (ARMRIGHT, -0.523598776, 1.570796327, 0.0)], moves: &[(BODY, 0.0, 0.0, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

