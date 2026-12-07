//! Animation tables of Ice and Fire's `ModelCyclops` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::cyclops::*;
use crate::anim::Keyframe;

/// `ANIMATION_STOMP`: 27 ticks.
pub static STOMP: [Keyframe; 4] = [
    Keyframe { ticks: 7, stationary: false, rotate: &[(RIGHTLEG, -1.082104136, 0.0, 0.0), (RIGHTLEG2, 0.802851456, 0.0, 0.0), (LEFTLEG, 0.174532925, 0.0, 0.0), (LEFTLEG2, 0.174532925, 0.0, 0.0), (BODY, -0.261799388, 0.0, 0.0), (UPPERBODY, 0.122173048, 0.0, 0.0)], moves: &[(RIGHTLEG2, 0.0, 1.1, -1.7), (LEFTLEG2, 0.0, 0.0, -0.3)] },
    Keyframe { ticks: 5, stationary: true, rotate: &[], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, 0.087266463, 0.0, 0.0), (UPPERBODY, 0.130899694, 0.0, 0.0), (RIGHTLEG, -0.802851456, 0.0, 0.0), (RIGHTLEG2, 0.628318531, 0.0, 0.0), (LEFTLEG, 0.122173048, 0.0, 0.0), (LEFTLEG2, 0.034906585, 0.0, 0.0)], moves: &[(RIGHTLEG2, 0.0, 1.1, -0.9), (BODY, 0.0, 1.0, 0.0)] },
    Keyframe { ticks: 10, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_KICK`: 20 ticks.
pub static KICK: [Keyframe; 3] = [
    Keyframe { ticks: 10, stationary: false, rotate: &[(BODY, 0.052359878, 0.0, 0.0), (LEFTLEG, 0.226892803, 0.0, 0.0), (LEFTLEG2, 0.314159265, 0.0, 0.0), (RIGHTLEG, -0.453785606, 0.0, 0.0), (RIGHTLEG2, 0.401425728, 0.0, 0.0)], moves: &[(LEFTLEG2, 0.0, 1.0, -0.9), (LEFTLEG2, 0.0, 1.2, -1.1)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, -0.034906585, 0.0, 0.0), (RIGHTLEG, -0.959931089, 0.0, 0.0), (RIGHTLEG2, 0.314159265, 0.0, 0.0), (LEFTLEG, 0.174532925, 0.0, 0.0)], moves: &[(LEFTLEG2, 0.0, 2.0, -0.5)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_EATPLAYER`: 40 ticks.
pub static EATPLAYER: [Keyframe; 5] = [
    Keyframe { ticks: 10, stationary: false, rotate: &[(BODY, 0.436332313, 0.0, 0.0), (LEFTLEG, -0.122173048, 0.0, 0.0), (RIGHTLEG, -1.483529864, 0.0, 0.0), (RIGHTLEG2, 0.872664626, 0.0, 0.0), (LEFTLEG2, 0.907571211, 0.0, 0.0), (UPPERBODY, 0.698131701, 0.0, 0.0), (RIGHTARM, -1.396263402, 0.0, 0.0), (LEFTARM, -1.396263402, 0.0, 0.0), (RIGHTARM2, 0.0, 0.0, -0.401425728), (LEFTARM2, 0.0, 0.0, 0.401425728)], moves: &[(BODY, 0.0, 7.0, 0.0), (LEFTLEG2, 0.0, 1.1, -2.0), (RIGHTLEG2, 0.0, 1.0, -2.0), (UPPERBODY, 0.0, 1.7, 0.0)] },
    Keyframe { ticks: 15, stationary: false, rotate: &[(RIGHTARM, -0.698131701, -0.436332313, 0.698131701), (RIGHTARM2, -2.094395102, 0.0, 0.0), (LEFTARM, -0.698131701, 0.436332313, -0.698131701), (LEFTARM2, -2.094395102, 0.0, 0.0), (HEAD, -0.436332313, 0.0, 0.0), (JAW, 0.087266463, 0.0, 0.0)], moves: &[(RIGHTARM2, 0.0, 1.2, 1.4), (LEFTARM2, 0.0, 1.2, 1.4), (HEAD, 0.0, -0.5, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(RIGHTARM, -0.698131701, -0.436332313, 0.698131701), (RIGHTARM2, -2.094395102, 0.0, 0.0), (LEFTARM, -0.698131701, 0.436332313, -0.698131701), (LEFTARM2, -2.094395102, 0.0, 0.0), (HEAD, -0.837758041, 0.0, 0.0), (JAW, 0.994837674, 0.0, 0.0)], moves: &[(RIGHTARM2, 0.0, 1.2, 1.4), (LEFTARM2, 0.0, 1.2, 1.4), (HEAD, 0.0, -0.8, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(RIGHTARM, -0.698131701, -0.436332313, 0.698131701), (RIGHTARM2, -2.094395102, 0.0, 0.0), (LEFTARM, -0.698131701, 0.436332313, -0.698131701), (LEFTARM2, -2.094395102, 0.0, 0.0), (HEAD, -0.436332313, 0.0, 0.0), (JAW, 0.087266463, 0.0, 0.0)], moves: &[(RIGHTARM2, 0.0, 1.2, 1.4), (LEFTARM2, 0.0, 1.2, 1.4), (HEAD, 0.0, -0.5, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_ROAR`: 30 ticks.
pub static ROAR: [Keyframe; 6] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, 0.261799388, 0.0, 0.0), (LEFTLEG, -0.34906585, -0.261799388, -0.261799388), (LEFTLEG2, 0.261799388, 0.0, 0.261799388), (RIGHTLEG, -0.34906585, 0.261799388, 0.261799388), (RIGHTLEG2, 0.261799388, 0.0, -0.261799388), (UPPERBODY, 0.174532925, 0.0, 0.0), (HEAD, -0.436332313, 0.0, 0.0), (RIGHTARM, -0.436332313, 0.610865238, 0.436332313), (LEFTARM, -0.436332313, -0.610865238, -0.436332313), (RIGHTARM2, -0.488692191, 0.0, 0.0), (LEFTARM2, -0.488692191, 0.0, 0.0)], moves: &[(LEFTLEG2, -0.4, 1.5, -0.5), (RIGHTLEG2, 0.4, 1.5, -0.5), (HEAD, 0.0, 0.0, -0.5)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, 0.261799388, 0.0, 0.0), (LEFTLEG, -0.34906585, -0.261799388, -0.261799388), (LEFTLEG2, 0.261799388, 0.0, 0.261799388), (RIGHTLEG, -0.34906585, 0.261799388, 0.261799388), (RIGHTLEG2, 0.261799388, 0.0, -0.261799388), (UPPERBODY, 0.174532925, 0.0, 0.0), (RIGHTARM, -0.436332313, 0.610865238, 0.436332313), (LEFTARM, -0.436332313, -0.610865238, -0.436332313), (RIGHTARM2, -0.488692191, 0.0, 0.0), (LEFTARM2, -0.488692191, 0.0, 0.0), (HEAD, -0.785398163, 0.34906585, 0.0), (JAW, 0.785398163, 0.0, 0.0)], moves: &[(LEFTLEG2, -0.4, 1.5, -0.5), (RIGHTLEG2, 0.4, 1.5, -0.5), (HEAD, 0.0, 0.0, -0.5)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, 0.261799388, 0.0, 0.0), (LEFTLEG, -0.34906585, -0.261799388, -0.261799388), (LEFTLEG2, 0.261799388, 0.0, 0.261799388), (RIGHTLEG, -0.34906585, 0.261799388, 0.261799388), (RIGHTLEG2, 0.261799388, 0.0, -0.261799388), (UPPERBODY, 0.174532925, 0.0, 0.0), (RIGHTARM, -0.436332313, 0.610865238, 0.436332313), (LEFTARM, -0.436332313, -0.610865238, -0.436332313), (RIGHTARM2, -0.488692191, 0.0, 0.0), (LEFTARM2, -0.488692191, 0.0, 0.0), (HEAD, -0.785398163, -0.34906585, 0.0), (JAW, 0.785398163, 0.0, 0.0)], moves: &[(LEFTLEG2, -0.4, 1.5, -0.5), (RIGHTLEG2, 0.4, 1.5, -0.5), (HEAD, 0.0, 0.0, -0.5)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, 0.261799388, 0.0, 0.0), (LEFTLEG, -0.34906585, -0.261799388, -0.261799388), (LEFTLEG2, 0.261799388, 0.0, 0.261799388), (RIGHTLEG, -0.34906585, 0.261799388, 0.261799388), (RIGHTLEG2, 0.261799388, 0.0, -0.261799388), (UPPERBODY, 0.174532925, 0.0, 0.0), (RIGHTARM, -0.436332313, 0.610865238, 0.436332313), (LEFTARM, -0.436332313, -0.610865238, -0.436332313), (RIGHTARM2, -0.488692191, 0.0, 0.0), (LEFTARM2, -0.488692191, 0.0, 0.0), (HEAD, -0.785398163, 0.34906585, 0.0), (JAW, 0.785398163, 0.0, 0.0)], moves: &[(LEFTLEG2, -0.4, 1.5, -0.5), (RIGHTLEG2, 0.4, 1.5, -0.5), (HEAD, 0.0, 0.0, -0.5)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, 0.261799388, 0.0, 0.0), (LEFTLEG, -0.34906585, -0.261799388, -0.261799388), (LEFTLEG2, 0.261799388, 0.0, 0.261799388), (RIGHTLEG, -0.34906585, 0.261799388, 0.261799388), (RIGHTLEG2, 0.261799388, 0.0, -0.261799388), (UPPERBODY, 0.174532925, 0.0, 0.0), (RIGHTARM, -0.436332313, 0.610865238, 0.436332313), (LEFTARM, -0.436332313, -0.610865238, -0.436332313), (RIGHTARM2, -0.488692191, 0.0, 0.0), (LEFTARM2, -0.488692191, 0.0, 0.0), (HEAD, -0.785398163, -0.34906585, 0.0), (JAW, 0.785398163, 0.0, 0.0)], moves: &[(LEFTLEG2, -0.4, 1.5, -0.5), (RIGHTLEG2, 0.4, 1.5, -0.5), (HEAD, 0.0, 0.0, -0.5)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

