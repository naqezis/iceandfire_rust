//! Animation tables of Ice and Fire's `ModelTroll` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::troll::*;
use crate::anim::Keyframe;

/// `ANIMATION_SPEAK`: 10 ticks.
pub static SPEAK: [Keyframe; 2] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(JAW, 0.436332313, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(JAW, 0.0, 0.0, 0.0)], moves: &[] },
];

/// `ANIMATION_ROAR`: 25 ticks.
pub static ROAR: [Keyframe; 4] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(LEFTLEG, -0.27925268, -0.453785606, 0.0), (RIGHTLEG, -0.27925268, 0.453785606, 0.0), (UPPERBODY, 0.314159265, 0.0, 0.087266463), (LEFTLEG2, 0.366519143, 0.0, 0.0), (RIGHTLEG2, 0.366519143, 0.0, 0.0), (LEFTARM, -0.317126325, -0.767944871, 0.13962634), (LEFTARM2, -0.72850043, 0.0, 0.0), (RIGHTARM, -0.635125315, 0.721693646, 0.0), (RIGHTARM2, 0.865857842, -0.000698132, 0.014486233), (HEAD, -0.994837674, 0.0, 0.0), (JAW, 1.047197551, 0.0, 0.0)], moves: &[(BODY, 0.0, 2.0, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(LEFTLEG, -0.27925268, -0.453785606, 0.0), (RIGHTLEG, -0.27925268, 0.453785606, 0.0), (UPPERBODY, 0.314159265, 0.0, 0.087266463), (LEFTLEG2, 0.366519143, 0.0, 0.0), (RIGHTLEG2, 0.366519143, 0.0, 0.0), (LEFTARM, -0.317126325, -0.767944871, 0.13962634), (LEFTARM2, -0.72850043, 0.0, 0.0), (RIGHTARM, -0.635125315, 0.721693646, 0.0), (RIGHTARM2, 0.865857842, -0.000698132, 0.014486233), (HEAD, -0.994837674, -0.488692191, 0.0), (JAW, 1.047197551, 0.0, 0.0)], moves: &[(BODY, 0.0, 2.0, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(LEFTLEG, -0.27925268, -0.453785606, 0.0), (RIGHTLEG, -0.27925268, 0.453785606, 0.0), (UPPERBODY, 0.314159265, 0.0, 0.087266463), (LEFTLEG2, 0.366519143, 0.0, 0.0), (RIGHTLEG2, 0.366519143, 0.0, 0.0), (LEFTARM, -0.317126325, -0.767944871, 0.13962634), (LEFTARM2, -0.72850043, 0.0, 0.0), (RIGHTARM, -0.635125315, 0.721693646, 0.0), (RIGHTARM2, 0.865857842, -0.000698132, 0.014486233), (HEAD, -0.994837674, 0.488692191, 0.0), (JAW, 1.047197551, 0.0, 0.0)], moves: &[(BODY, 0.0, 2.0, 0.0)] },
    Keyframe { ticks: 10, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_STRIKE_HORIZONTAL`: 20 ticks.
pub static STRIKE_HORIZONTAL: [Keyframe; 3] = [
    Keyframe { ticks: 10, stationary: false, rotate: &[(BODY, 0.0, 0.541052068, 0.0), (UPPERBODY, 0.314159265, 0.680678408, 0.0), (LEFTARM, 0.314159265, 0.0, -0.174532925), (RIGHTARM, 0.715584993, 0.994837674, 1.134464014), (RIGHTARM2, 0.872664626, 0.0, 0.0), (RIGHTLEG, -0.261799388, 0.994837674, 0.087266463), (LEFTLEG, -0.226892803, -0.767944871, -0.087266463)], moves: &[(BODY, 0.0, 3.0, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, 0.0, 0.541052068, 0.0), (UPPERBODY, 0.314159265, -0.680678408, 0.0), (LEFTARM, 0.314159265, 0.0, -0.174532925), (RIGHTARM, -1.047197551, -0.698131701, -0.610865238), (RIGHTARM2, 1.396263402, -0.785398163, 0.698131701), (RIGHTLEG, -0.261799388, 0.994837674, 0.087266463), (LEFTLEG, -0.226892803, -0.767944871, -0.087266463), (LOG1, 0.261799388, 0.0, 0.0)], moves: &[(BODY, 0.0, 3.0, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_STRIKE_VERTICAL`: 20 ticks.
pub static STRIKE_VERTICAL: [Keyframe; 4] = [
    Keyframe { ticks: 7, stationary: false, rotate: &[(UPPERBODY, -0.523598776, 0.0, 0.0), (RIGHTLEG, -0.261799388, 0.994837674, 0.087266463), (LEFTLEG, -0.226892803, -0.767944871, -0.087266463), (LEFTARM, -3.543018382, 0.610865238, -0.261799388), (RIGHTARM, -3.700098014, -0.698131701, 0.436332313), (LEFTARM2, 0.314159265, 0.0, 0.0), (RIGHTARM2, 2.129301687, -0.226892803, 0.122173048), (LOG1, 0.0, -0.698131701, 0.0)], moves: &[(BODY, 0.0, 3.0, 0.0), (LOG1, 5.0, 0.0, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, 0.087266463, 0.0, 0.0), (UPPERBODY, 0.610865238, 0.0, 0.0), (RIGHTLEG, -0.261799388, 0.994837674, 0.087266463), (LEFTLEG, -0.226892803, -0.767944871, -0.087266463), (LEFTARM, -1.79768913, 0.34906585, -0.261799388), (RIGHTARM, -1.954768762, -0.34906585, 0.436332313), (LEFTARM2, 0.314159265, 0.0, 0.0), (RIGHTARM2, 2.129301687, -0.226892803, 0.122173048), (LOG1, 1.570796327, 0.436332313, 0.34906585)], moves: &[(BODY, 0.0, 3.0, 0.0), (LOG1, 2.0, 0.0, 0.0)] },
    Keyframe { ticks: 3, stationary: true, rotate: &[], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

