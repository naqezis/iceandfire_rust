//! Animation tables of Ice and Fire's `ModelMyrmexRoyal` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::myrmex_royal::*;
use crate::anim::Keyframe;

/// Lines 352-382: `progressRotation` targets (radians).
pub static FLY: [(usize, f32, f32, f32); 28] = [
    (HEADBASE, 0.907571211, 0.0, 0.0),
    (BODY4, -0.314159265, 0.0, 0.0),
    (BODY5, -0.034906585, 0.0, 0.0),
    (TAIL1, -0.087266463, 0.0, 0.0),
    (TAIL2, -0.226892803, 0.0, 0.0),
    (STINGER, 0.628318531, 0.0, 0.0),
    (LEGTOPR1, -0.488692191, -0.226892803, 0.698131701),
    (LEGTOPR1_1, -0.488692191, 0.226892803, -0.698131701),
    (LEGTOPR2, 0.0, 0.0, -0.698131701),
    (LEGTOPR2_1, 0.0, 0.0, 0.698131701),
    (LEGTOPR3, 0.488692191, 0.226892803, 0.767944871),
    (LEGTOPR3_1, 0.488692191, -0.226892803, -0.767944871),
    (LEGMIDR1, 0.0, 0.0, -0.523598776),
    (LEGMIDR2, 0.0, 0.0, 0.523598776),
    (LEGMIDR3, 0.0, 0.0, -0.523598776),
    (LEGMIDR1_1, 0.0, 0.0, 0.523598776),
    (LEGMIDR2_1, 0.0, 0.0, -0.523598776),
    (LEGMIDR3_1, 0.0, 0.0, 0.523598776),
    (LEGBOTTOMR1, 0.0, 0.0, -0.261799388),
    (LEGBOTTOMR2, 0.0, 0.0, 0.261799388),
    (LEGBOTTOMR3, 0.0, 0.0, -0.261799388),
    (LEGBOTTOMR1_1, 0.0, 0.0, 0.261799388),
    (LEGBOTTOMR2_1, 0.0, 0.0, -0.261799388),
    (LEGBOTTOMR3_1, 0.0, 0.0, 0.261799388),
    (WINGL, 0.104719755, 1.047197551, -0.20943951),
    (WINGR, 0.104719755, -1.047197551, 0.20943951),
    (WINGR2, 0.0, 0.698131701, 0.20943951),
    (WINGL2, 0.0, -0.698131701, -0.20943951),
];
/// Lines 352-382: `progressPositionPrev` offsets (texels).
pub static FLY_MOVE: [(usize, f32, f32, f32); 0] = [
];
/// Lines 352-382: `progressPosition` targets (texels, absolute pivots).
pub static FLY_POS: [(usize, f32, f32, f32); 1] = [
    (BODY2, 0.0, -8.0, 0.0),
];

/// `ANIMATION_BITE`: 15 ticks.
pub static BITE: [Keyframe; 3] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(NECK1, -0.872664626, 0.0, 0.0), (HEADBASE, 0.872664626, 0.0, 0.0), (MANDIBLER, 0.0, 0.610865238, 0.0), (MANDIBLEL, 0.0, -0.610865238, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(NECK1, 0.523598776, 0.0, 0.0), (HEADBASE, -0.523598776, 0.0, 0.0), (MANDIBLER, 0.0, -0.872664626, 0.0), (MANDIBLEL, 0.0, 0.872664626, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_STING`: 15 ticks.
pub static STING: [Keyframe; 2] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY3, -0.610865238, 0.0, 0.0), (BODY4, -0.855211333, 0.0, 0.0), (BODY5, -0.087266463, 0.0, 0.0), (TAIL1, -0.994837674, 0.0, 0.0), (TAIL2, -0.698131701, 0.0, 0.0), (STINGER, 1.570796327, 0.0, 0.0), (LEGTOPR3, 0.267035376, -0.349763982, -0.006108652), (LEGTOPR3_1, 0.267035376, 0.349763982, 0.006108652), (LEGMIDR3, 0.0, 0.0, -0.265639112), (LEGMIDR2, 0.0, 0.0, 0.352905575), (LEGMIDR1, 0.0, 0.0, -0.352905575), (LEGMIDR3_1, 0.0, 0.0, 0.265639112), (LEGMIDR2_1, 0.0, 0.0, -0.352905575), (LEGMIDR1_1, 0.0, 0.0, 0.352905575)], moves: &[(BODY2, 0.0, -4.0, 0.0)] },
    Keyframe { ticks: 10, stationary: false, rotate: &[], moves: &[] },
];

