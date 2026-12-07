//! Animation tables of Ice and Fire's `ModelStymphalianBird` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::stymphalian_bird::*;
use crate::anim::Keyframe;

/// Lines 394-435: `progressRotation` targets (radians).
pub static FLY: [(usize, f32, f32, f32); 41] = [
    (WINGR, 0.087266463, 0.0, 1.396263402),
    (WINGR2, -0.34906585, 0.0, 0.174532925),
    (WINGR3, 0.523598776, 0.0, 0.0),
    (WINGL, 0.087266463, 0.0, -1.396263402),
    (WINGL2, -0.34906585, 0.0, -0.174532925),
    (WINGL3, 0.523598776, 0.0, 0.0),
    (TAILL1, 1.570796327, -0.034906585, 0.0),
    (TOER1, -0.409803308, 3.141592654, 0.0),
    (TAILR1, 1.570796327, 0.034906585, 0.0),
    (UPPERNAIL, 1.684591794, -0.0, 0.0),
    (FINGERR1, 0.034906585, 0.0, 0.0),
    (FINGERR2, 0.157079633, 0.0, 0.0),
    (TOEL4_1, -0.227590934, 0.610865238, 0.0),
    (CREST3, -0.227590934, 0.0, 0.0),
    (HEADFRONT, 0.045553093, 0.0, 0.0),
    (TAILR2, 1.570796327, 0.34906585, 0.122173048),
    (TOER2, -0.227590934, -0.610865238, 0.0),
    (FINGERR4, 0.401425728, 0.0, 0.0),
    (FINGERL2, 0.157079633, 0.0, 0.0),
    (TOEL2, -0.227590934, 0.610865238, 0.0),
    (CREST2, -0.227590934, 0.0, 0.0),
    (FINGERL3, 0.261799388, 0.0, 0.0),
    (BACKLEGR2, -0.182037841, 0.0, 0.0),
    (JAW, -0.091106187, 0.0, 0.0),
    (TOER3, -0.227590934, 0.0, 0.0),
    (BACKLEGL2, -0.182037841, 0.0, 0.0),
    (TOEL1, -0.409803308, 3.141592654, 0.0),
    (TAILL2, 1.570796327, -0.34906585, -0.122173048),
    (LOWERBODYTILT, 1.730144888, 0.0, 0.0),
    (FINGERR3, 0.261799388, 0.0, 0.0),
    (LOWERBODY, -0.091106187, 0.0, 0.0),
    (FINGERL1, 0.034906585, 0.0, 0.0),
    (FINGERL4, 0.401425728, 0.0, 0.0),
    (BACKLEGR1, 1.639038701, 0.0, 0.087266463),
    (HEADPIVOT, 0.591841149, 0.0, 0.0),
    (CREST1, 0.182037841, 0.0, 0.0),
    (TOEL3, -0.227590934, 0.0, 0.0),
    (NECK1, 0.182037841, 0.0, 0.0),
    (BACKLEGL1, 1.639038701, 0.0, -0.087266463),
    (NECKPIVOT, -0.318697121, 0.0, 0.0),
    (TOEL4, -0.227590934, -0.610865238, 0.0),
];
/// Lines 394-435: `progressPositionPrev` offsets (texels).
pub static FLY_MOVE: [(usize, f32, f32, f32); 0] = [
];

/// `ANIMATION_PECK`: 15 ticks.
pub static PECK: [Keyframe; 3] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(NECK1, -0.820304748, 0.0, 0.0), (NECKPIVOT, 0.296705973, 0.0, 0.0), (HEADPIVOT, 0.802851456, 0.0, 0.0), (JAW, 0.174532925, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(NECK1, 0.453785606, 0.0, 0.0), (NECKPIVOT, -0.314159265, 0.0, 0.0), (HEADPIVOT, 0.034906585, 0.0, 0.0), (JAW, 0.575958653, 0.0, 0.0), (HEADFRONT, -0.34906585, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_SPEAK`: 10 ticks.
pub static SPEAK: [Keyframe; 2] = [
    Keyframe { ticks: 5, stationary: true, rotate: &[], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(JAW, 0.610865238, 0.0, 0.0), (JAW, 0.0, 0.0, 0.0)], moves: &[] },
];

/// `ANIMATION_SHOOT_ARROWS`: 30 ticks.
pub static SHOOT_ARROWS: [Keyframe; 2] = [
    Keyframe { ticks: 20, stationary: false, rotate: &[(BODY, -0.907571211, 0.0, 0.0), (NECK1, 0.575958653, 0.0, 0.0), (NECKPIVOT, -0.122173048, 0.0, 0.0), (HEADPIVOT, 1.221730476, 0.0, 0.0), (HEADFRONT, -0.261799388, 0.0, 0.0), (JAW, 0.628318531, 0.0, 0.0), (CREST1, 0.698131701, 0.0, 0.0), (CREST2, -0.453785606, 0.0, 0.0), (CREST3, -0.575958653, 0.0, 0.0), (BACKLEGR1, -0.436332313, 0.0, 0.261799388), (BACKLEGL1, -0.436332313, 0.0, -0.261799388), (WINGL, 0.087266463, -0.174532925, -1.047197551), (WINGL2, -0.34906585, 0.0, 0.872664626), (WINGL3, 0.523598776, 0.0, 0.34906585), (WINGR, 0.087266463, 0.174532925, 1.047197551), (WINGR2, -0.34906585, 0.0, -0.872664626), (WINGR3, 0.523598776, 0.0, -0.34906585), (TOER1, -0.401425728, 3.141592654, 0.0), (TOER2, -1.308996939, -0.785398163, 0.0), (TOER3, -1.308996939, 0.0, 0.0), (TOEL1, -0.401425728, 3.141592654, 0.0), (TOEL2, -1.308996939, 0.785398163, 0.0), (TOEL3, -1.308996939, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 10, stationary: false, rotate: &[], moves: &[] },
];

