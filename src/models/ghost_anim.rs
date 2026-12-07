//! Animation tables of Ice and Fire's `ModelGhost` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::ghost::*;
use crate::anim::Keyframe;

/// `ANIMATION_SCARE`: 30 ticks.
pub static SCARE: [Keyframe; 5] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(HEAD, 0.0, 0.34906585, 0.0), (JAW, 0.212406571, 0.174532925, 0.0), (ARMLEFT, 1.980599694, -0.318173523, -1.12172311), (ARMRIGHT, 0.933402143, 0.318173523, 1.12172311)], moves: &[(HEAD, 0.0, -2.0, 0.0), (ARMLEFT, 0.0, 1.0, 0.0), (ARMRIGHT, 0.0, 1.0, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(HEAD, 0.0, -0.34906585, 0.0), (JAW, 0.212406571, -0.174532925, 0.0), (ARMLEFT, 1.107935068, -0.536339679, -2.343453586), (ARMRIGHT, 1.806066769, 0.536339679, 2.343453586)], moves: &[(HEAD, 0.0, -1.0, 0.0), (ARMLEFT, 0.0, -1.0, 0.0), (ARMRIGHT, 0.0, -1.0, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(HEAD, 0.0, 0.34906585, 0.0), (JAW, 0.212406571, 0.174532925, 0.0), (ARMLEFT, 1.980599694, -0.536339679, -2.343453586), (ARMRIGHT, 0.933402143, 0.536339679, 2.343453586)], moves: &[(HEAD, 0.0, -2.0, 0.0), (ARMLEFT, 0.0, 1.0, 0.0), (ARMRIGHT, 0.0, 1.0, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(HEAD, 0.0, -0.34906585, 0.0), (JAW, 0.212406571, -0.174532925, 0.0), (ARMLEFT, 1.107935068, -0.536339679, -2.343453586), (ARMRIGHT, 1.806066769, 0.536339679, 2.343453586)], moves: &[(HEAD, 0.0, -1.0, 0.0), (ARMLEFT, 0.0, -1.0, 0.0), (ARMRIGHT, 0.0, -1.0, 0.0)] },
    Keyframe { ticks: 10, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_HIT`: 10 ticks.
pub static HIT: [Keyframe; 2] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, 0.0, 0.0, 0.0), (HEAD, -0.34906585, 0.0, 0.0), (JAW, 1.085071197, 0.0, 0.0), (ARMRIGHT, -1.684591735, 0.100007366, -0.623606142), (ARMLEFT, -1.684591735, -0.100007366, 0.623606142)], moves: &[(HEAD, 0.0, -1.0, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

