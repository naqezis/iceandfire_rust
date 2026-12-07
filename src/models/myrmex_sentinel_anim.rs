//! Animation tables of Ice and Fire's `ModelMyrmexSentinel` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::myrmex_sentinel::*;
use crate::anim::Keyframe;

/// Lines 397-402: `progressRotation` targets (radians).
pub static HOLDING: [(usize, f32, f32, f32); 6] = [
    (LEGTOPR1, 0.610865238, 0.523598776, 0.174532925),
    (LEGTOPR1_1, 0.610865238, -0.523598776, -0.174532925),
    (LEGMIDR1, -2.321287905, 0.0, 0.0),
    (LEGMIDR1_1, -2.321287905, 0.0, 0.0),
    (LEGBOTTOMR1, 2.443460953, 0.34906585, 0.0),
    (LEGBOTTOMR1_1, 2.443460953, -0.34906585, 0.0),
];
/// Lines 397-402: `progressPositionPrev` offsets (texels).
pub static HOLDING_MOVE: [(usize, f32, f32, f32); 0] = [
];

/// Lines 405-435: `progressRotation` targets (radians).
pub static HIDING: [(usize, f32, f32, f32); 25] = [
    (LEGTOPR1, 1.221730476, 0.0, 1.221730476),
    (LEGTOPR1_1, 1.221730476, 0.0, -1.221730476),
    (BODY1, -0.034906585, 0.0, 0.0),
    (BODY2, 0.087266463, 0.0, 0.0),
    (LEGTOPR2, 0.959931089, 0.523598776, -0.122173048),
    (LEGTOPR2_1, 0.959931089, -0.523598776, 0.122173048),
    (LEGTOPR3, 0.785398163, 0.174532925, 0.698131701),
    (LEGTOPR3_1, 0.785398163, -0.174532925, -0.698131701),
    (LEGMIDR2, 0.0, 0.0, -2.443460953),
    (LEGMIDR2_1, 0.0, 0.0, 2.443460953),
    (LEGMIDR3, 0.0, 0.0, 2.548180708),
    (LEGMIDR3_1, 0.0, 0.0, -2.548180708),
    (LEGBOTTOMR2, 0.0, 0.0, 2.548180708),
    (LEGBOTTOMR2_1, 0.0, 0.0, -2.548180708),
    (LEGBOTTOMR3, 0.0, 0.0, -2.722713633),
    (LEGBOTTOMR3_1, 0.0, 0.0, 2.722713633),
    (HEADBASE, -0.261799388, 0.0, 0.0),
    (TAIL1, -0.34906585, 0.0, -0.802851456),
    (TAIL2, 0.453785606, 0.0, 0.0),
    (TAIL3, 0.698131701, 0.0, -0.523598776),
    (TAIL4, 0.436332313, 0.0, -0.314159265),
    (TAIL5, 0.401425728, 0.0, 0.0),
    (TAIL6, 0.174532925, -0.261799388, 0.575958653),
    (TAIL7, 0.401425728, 0.0, 0.0),
    (TAIL8, -0.34906585, -0.785398163, 1.483529864),
];
/// Lines 405-435: `progressPositionPrev` offsets (texels).
pub static HIDING_MOVE: [(usize, f32, f32, f32); 0] = [
];
/// Lines 405-435: `progressPosition` targets (texels, absolute pivots).
pub static HIDING_POS: [(usize, f32, f32, f32); 3] = [
    (BODY1, 0.0, 1.7, -4.0),
    (BODY2, 0.0, 17.0, 0.0),
    (HEADBASE, 0.0, 0.0, -4.4),
];

/// `ANIMATION_GRAB`: 10 ticks.
pub static GRAB: [Keyframe; 2] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY1, -0.314857397, 0.0, 0.0), (NECK1, -0.364250215, 0.0, 0.0), (LEGTOPR1, -1.466076572, 0.087266463, -0.007504916), (LEGTOPR1_1, -1.466076572, -0.087266463, 0.007504916), (LEGMIDR1, 2.07694181, 0.0, 0.0), (LEGMIDR1_1, 2.07694181, 0.0, 0.0), (LEGBOTTOMR1, -1.79768913, 0.34906585, 0.0), (LEGBOTTOMR1_1, -1.79768913, -0.34906585, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_STING`: 25 ticks.
pub static STING: [Keyframe; 4] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY1, 0.191288086, -0.261799388, 0.0), (BODY2, 0.045553093, -0.541052068, 0.0), (BODY3, 0.0, -0.226892803, 0.0), (TAIL1, 0.394618944, 0.541052068, 0.0), (TAIL2, 0.452214809, 0.261799388, 0.0), (TAIL3, 0.311890337, 0.034906585, 0.0), (TAIL4, 0.041015237, 0.0, 0.0), (TAIL5, -0.00837758, 0.0, 0.0), (TAIL6, -0.094771378, 0.0, 0.0), (TAIL7, -0.00837758, 0.0, 0.0), (TAIL8, -0.682947336, 0.0, 0.0), (TAIL9, -0.007504916, 0.0, 0.0), (STINGER, -1.000946326, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY1, 0.191288086, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY1, 0.191288086, 0.261799388, 0.0), (BODY2, 0.045553093, 0.541052068, 0.0), (BODY3, 0.0, 0.226892803, 0.0), (TAIL1, 0.394618944, -0.541052068, 0.0), (TAIL2, 0.452214809, -0.261799388, 0.0), (TAIL3, 0.311890337, -0.034906585, 0.0), (TAIL4, 0.041015237, 0.0, 0.0), (TAIL5, -0.00837758, 0.0, 0.0), (TAIL6, -0.094771378, 0.0, 0.0), (TAIL7, -0.00837758, 0.0, 0.0), (TAIL8, -0.682947336, 0.0, 0.0), (TAIL9, -0.007504916, 0.0, 0.0), (STINGER, -1.000946326, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 10, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_NIBBLE`: 10 ticks.
pub static NIBBLE: [Keyframe; 2] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(NECK1, -0.872664626, 0.0, 0.0), (HEADBASE, 0.872664626, 0.0, 0.0), (MANDIBLER, 0.0, 0.610865238, 0.0), (MANDIBLEL, 0.0, -0.610865238, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(NECK1, 0.523598776, 0.0, 0.0), (HEADBASE, -0.523598776, 0.0, 0.0), (MANDIBLER, 0.0, -0.872664626, 0.0), (MANDIBLEL, 0.0, 0.872664626, 0.0)], moves: &[] },
];

/// `ANIMATION_SLASH`: 25 ticks.
pub static SLASH: [Keyframe; 5] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY1, -0.314857397, 0.0, 0.0), (NECK1, -0.364250215, 0.0, 0.0), (LEGTOPR1, -0.802851456, 0.34906585, 0.341560935), (LEGMIDR1, 1.082104136, 0.0, 0.0), (LEGBOTTOMR1, -1.745329252, 0.34906585, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY1, -0.314857397, 0.0, 0.0), (NECK1, -0.364250215, 0.0, 0.0), (LEGTOPR1_1, -0.802851456, -0.34906585, -0.341560935), (LEGMIDR1_1, 1.082104136, 0.0, 0.0), (LEGBOTTOMR1_1, -1.745329252, -0.34906585, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY1, -0.314857397, 0.0, 0.0), (NECK1, -0.364250215, 0.0, 0.0), (LEGTOPR1, -0.802851456, 0.34906585, 0.341560935), (LEGMIDR1, 1.082104136, 0.0, 0.0), (LEGBOTTOMR1, -1.745329252, 0.34906585, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY1, -0.314857397, 0.0, 0.0), (NECK1, -0.364250215, 0.0, 0.0), (LEGTOPR1_1, -0.802851456, -0.34906585, -0.341560935), (LEGMIDR1_1, 1.082104136, 0.0, 0.0), (LEGBOTTOMR1_1, -1.745329252, -0.34906585, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

