//! Animation tables of Ice and Fire's `ModelHippogryph` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::hippogryph::*;
use crate::anim::Keyframe;

/// Lines 563-628: `progressRotation` targets (radians).
pub static AIR: [(usize, f32, f32, f32); 61] = [
    (BEAK, 0.0, 0.0, 0.0),
    (HINDLEGR, -0.174532925, 0.0, 0.0),
    (FINGERR3, 0.401425728, 0.0, 0.0),
    (FINGERL1, 0.034906585, 0.0, 0.0),
    (SADDLEFRONT, 0.0, 0.0, 0.0),
    (JAW, -0.045553093, 0.0, 0.0),
    (FINGERL4, 0.698131701, 0.0, 0.0),
    (WINGL, 0.087266463, 0.0, -1.396263402),
    (TOER2_1, 0.453785606, -0.453785606, -0.453785606),
    (FINGERR2, 0.226892803, 0.0, 0.0),
    (TOER3_1, 0.453785606, 0.0, 0.0),
    (FINGERR1, 0.034906585, 0.0, 0.0),
    (STIRRUPR, 0.0, 0.0, 0.0),
    (BACKLEGR1_1, 0.698131701, 0.0, 0.0),
    (CREST1, -2.458645317, 0.0, 0.0),
    (CHESTL, 0.0, 1.570796327, 0.0),
    (CREST1_1, -2.231054383, 0.0, 0.0),
    (WINGL3, 0.523598776, 0.0, 0.0),
    (BACKLEGR1, 0.698131701, 0.0, 0.0),
    (HINDLEGL, -0.174532925, 0.0, 0.0),
    (HINDTHIGHR, 0.767944871, 0.0, 0.0),
    (BODY, 0.0, 0.0, 0.0),
    (QUILL_R, -1.183856832, -0.174532925, 0.0),
    (NECK2, -0.591841149, 0.0, 0.0),
    (WINGL21, 0.0, 0.0, 0.0),
    (REINL, -0.043633231, 0.0, 0.0),
    (FINGERL3, 0.401425728, 0.0, 0.0),
    (TOER1, -0.767944871, 3.141592654, 0.0),
    (SADDLEBACK, 0.0, 0.0, 0.0),
    (WINGR2, -0.34906585, 0.0, 0.174532925),
    (TOEL4, 0.453785606, 0.453785606, 0.453785606),
    (WINGL2, -0.34906585, 0.0, -0.174532925),
    (REINR, -0.043633231, 0.0, 0.0),
    (TOER3, 0.453785606, 0.0, 0.0),
    (FINGERR4, 0.698131701, 0.0, 0.0),
    (BEAK2, 0.0, 0.0, 0.0),
    (WINGR, 0.087266463, 0.0, 1.396263402),
    (CHESTR, 0.0, 1.570796327, 0.0),
    (TOEL4_1, 0.453785606, 0.453785606, 0.453785606),
    (SADDLE, 0.0, 0.0, 0.0),
    (NOSEBAND, 0.091106187, 0.0, 0.0),
    (STIRRUPIRONR, 0.0, 0.0, 0.0),
    (TAIL3, 0.273144028, 0.0, 0.0),
    (FINGERL2, 0.226892803, 0.0, 0.0),
    (WINGR3, 0.523598776, 0.0, 0.0),
    (TOER1_1, -0.767944871, 3.141592654, 0.0),
    (STIRRUPL, 0.0, 0.0, 0.0),
    (TAIL1, -0.72850043, 0.0, 0.0),
    (BACKLEGR2_1, -1.396263402, 0.0, 0.0),
    (STIRRUPIRONL, 0.0, 0.0, 0.0),
    (TOER2, 0.453785606, -0.453785606, -0.453785606),
    (HINDFOOTR, 0.0, 0.0, 0.0),
    (HINDTHIGHL, 0.767944871, 0.0, 0.0),
    (BACKLEGR2, -1.396263402, 0.0, 0.0),
    (WINGR21, 0.0, 0.0, 0.0),
    (NECK, 1.183856832, 0.0, 0.0),
    (BEAKTIP, 0.0, 0.0, 0.0),
    (TAIL2, 0.0, 0.0, 0.0),
    (HEADPIVOT, -0.13665928, 0.0, 0.0),
    (QUILL_L, -1.183856832, 0.174532925, 0.0),
    (HINDFOOTL, 0.0, 0.0, 0.0),
];
/// Lines 563-628: `progressPositionPrev` offsets (texels).
pub static AIR_MOVE: [(usize, f32, f32, f32); 2] = [
    (HINDTHIGHL, 0.0, -0.75, 0.0),
    (HINDTHIGHR, 0.0, -0.75, 0.0),
];

/// Lines 629-696: `progressRotation` targets (radians).
pub static SIT: [(usize, f32, f32, f32); 62] = [
    (HEADPIVOT, -0.13665928, 0.0, 0.0),
    (HINDLEGR, 1.548107047, 0.0, 0.0),
    (FINGERL4, 0.0, 0.0, 0.0),
    (STIRRUPL, 0.0, 0.0, 0.0),
    (TOER1_1, -2.443460953, 3.141592654, 0.0),
    (JAW, -0.045553093, 0.0, 0.0),
    (BACKLEGR2_1, -2.139948196, 0.0, 0.0),
    (TOER2_1, -0.226892803, -0.226892803, -0.34906585),
    (REINR, -0.043633231, 0.0, 0.0),
    (STIRRUPR, 0.0, 0.0, 0.0),
    (TOER1, -2.443460953, 3.141592654, 0.0),
    (TOER3, -0.261799388, 0.0, 0.0),
    (BACKLEGR1_1, 1.138303738, 0.0, 0.0),
    (WINGL21, 0.0, 0.0, 0.0),
    (BEAKTIP, 0.0, 0.0, 0.0),
    (TAIL2, 0.0, 0.0, 0.0),
    (FINGERR3, 0.087266463, 0.0, 0.0),
    (HEAD, 0.364250215, 0.0, 0.0),
    (BACKLEGR1, 1.183856832, 0.0, 0.0),
    (HINDFOOTR, 0.0, 0.0, 0.0),
    (FINGERL1, 0.122173048, 0.0, 0.0),
    (FINGERL3, 0.087266463, 0.0, 0.0),
    (WINGR21, 0.0, 0.0, 0.0),
    (TOEL4, -0.226892803, 0.226892803, 0.34906585),
    (HINDLEGL, 1.548107047, 0.0, 0.0),
    (SADDLEBACK, 0.0, 0.0, 0.0),
    (FINGERR1, 0.122173048, 0.0, 0.0),
    (WINGR, -0.261799388, -0.261799388, 0.453785606),
    (WINGR2, 1.548107047, 0.0, 0.174532925),
    (NOSEBAND, 0.091106187, 0.0, 0.0),
    (WINGL, -0.261799388, 0.261799388, -0.453785606),
    (FINGERL2, 0.104719755, 0.0, 0.0),
    (REINL, -0.043633231, 0.0, 0.0),
    (WINGL3, 0.0, 0.0, 0.0),
    (TAIL3, -0.34906585, 0.0, 0.0),
    (SADDLE, 0.0, 0.0, 0.0),
    (FINGERR2, 0.104719755, 0.0, 0.0),
    (HINDTHIGHL, 0.0, 0.0, 0.0),
    (WINGR3, 0.0, 0.0, 0.0),
    (NECK2, -0.682947336, 0.0, 0.0),
    (STIRRUPIRONR, 0.0, 0.0, 0.0),
    (BODY, 0.045553093, 0.0, 0.0),
    (NECK, 0.774053523, 0.0, 0.0),
    (TAIL1, -1.134464014, 0.0, 0.0),
    (TOER3_1, -0.261799388, 0.0, 0.0),
    (CHESTR, 0.0, 1.570796327, 0.0),
    (SADDLEFRONT, 0.0, 0.0, 0.0),
    (TOEL4_1, -0.226892803, 0.226892803, 0.34906585),
    (WINGL2, 1.548107047, 0.0, -0.174532925),
    (CREST1_1, -2.231054383, 0.0, 0.0),
    (CHESTL, 0.0, 1.570796327, 0.0),
    (QUILL_L, -1.183856832, 0.174532925, 0.0),
    (QUILL_R, -1.183856832, -0.174532925, 0.0),
    (STIRRUPIRONL, 0.0, 0.0, 0.0),
    (BACKLEGR2, -2.139948196, 0.0, 0.0),
    (BEAK2, 0.0, 0.0, 0.0),
    (CREST1, -2.458645317, 0.0, 0.0),
    (BEAK, 0.0, 0.0, 0.0),
    (FINGERR4, 0.0, 0.0, 0.0),
    (HINDFOOTL, 0.0, 0.0, 0.0),
    (HINDTHIGHR, 0.0, 0.0, 0.0),
    (TOER2, -0.226892803, -0.226892803, -0.34906585),
];
/// Lines 629-696: `progressPositionPrev` offsets (texels).
pub static SIT_MOVE: [(usize, f32, f32, f32); 2] = [
    (HINDTHIGHL, 0.0, -0.75, 0.0),
    (HINDTHIGHR, 0.0, -0.75, 0.0),
];

/// `ANIMATION_SPEAK`: 15 ticks.
pub static SPEAK: [Keyframe; 2] = [
    Keyframe { ticks: 10, stationary: false, rotate: &[(HEAD, -0.174532925, 0.0, 0.0), (JAW, 0.34906585, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_EAT`: 25 ticks.
pub static EAT: [Keyframe; 4] = [
    Keyframe { ticks: 10, stationary: false, rotate: &[(BODY, 0.174532925, 0.0, 0.0), (NECK, 0.785398163, 0.0, 0.0), (NECK2, 0.610865238, 0.0, 0.0), (HEAD, -0.872664626, 0.0, 0.0), (HINDTHIGHR, -0.174532925, 0.0, 0.0), (HINDTHIGHL, -0.174532925, 0.0, 0.0), (BACKLEGR1, -0.174532925, 0.0, 0.0), (BACKLEGR1_1, -0.174532925, 0.0, 0.0), (JAW, 0.34906585, 0.0, 0.0)], moves: &[(BACKLEGR1, 0.0, -2.0, 0.5), (BACKLEGR1_1, 0.0, -2.0, 0.5)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, 0.174532925, 0.0, 0.0), (NECK, 0.785398163, 0.0, 0.0), (NECK2, 0.610865238, 0.0, 0.0), (HEAD, -0.872664626, 0.0, 0.0), (HINDTHIGHR, -0.174532925, 0.0, 0.0), (HINDTHIGHL, -0.174532925, 0.0, 0.0), (BACKLEGR1, -0.174532925, 0.0, 0.0), (BACKLEGR1_1, -0.174532925, 0.0, 0.0), (JAW, 0.0, 0.0, 0.0)], moves: &[(BACKLEGR1, 0.0, -2.0, 0.5), (BACKLEGR1_1, 0.0, -2.0, 0.5)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, 0.174532925, 0.0, 0.0), (NECK, 0.785398163, 0.0, 0.0), (NECK2, 0.610865238, 0.0, 0.0), (HEAD, -0.872664626, 0.0, 0.0), (HINDTHIGHR, -0.174532925, 0.0, 0.0), (HINDTHIGHL, -0.174532925, 0.0, 0.0), (BACKLEGR1, -0.174532925, 0.0, 0.0), (BACKLEGR1_1, -0.174532925, 0.0, 0.0), (JAW, 0.34906585, 0.0, 0.0)], moves: &[(BACKLEGR1, 0.0, -2.0, 0.5), (BACKLEGR1_1, 0.0, -2.0, 0.5)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_BITE`: 20 ticks.
pub static BITE: [Keyframe; 4] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(NECK, -0.261799388, 0.0, 0.0), (NECK2, -0.261799388, 0.0, 0.0), (HEAD, 0.401425728, 0.0, 0.0), (JAW, 0.34906585, 0.0, 0.0)], moves: &[(HEADPIVOT, 0.0, -3.0, -0.5)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(NECK, 0.610865238, 0.0, 0.0), (NECK2, 0.174532925, 0.0, 0.0), (HEAD, -0.959931089, 0.0, 0.0), (JAW, 0.785398163, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(NECK, 0.610865238, 0.0, 0.0), (NECK2, 0.174532925, 0.0, 0.0), (HEAD, -1.308996939, 0.0, 0.0), (JAW, 0.087266463, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_SCRATCH`: 25 ticks.
pub static SCRATCH: [Keyframe; 5] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, -0.610865238, 0.0, 0.0), (HINDTHIGHR, 0.610865238, 0.0, 0.0), (HINDTHIGHL, 0.610865238, 0.0, 0.0), (NECK, 0.174532925, 0.0, 0.0), (NECK2, 0.34906585, 0.0, 0.0), (HEAD, 0.087266463, 0.0, 0.0), (BACKLEGR1, -0.872664626, 0.0, 0.0), (BACKLEGR1_1, 0.872664626, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, -0.610865238, 0.0, 0.0), (HINDTHIGHR, 0.610865238, 0.0, 0.0), (HINDTHIGHL, 0.610865238, 0.0, 0.0), (NECK, 0.174532925, 0.0, 0.0), (NECK2, 0.34906585, 0.0, 0.0), (HEAD, 0.087266463, 0.0, 0.0), (BACKLEGR1, 0.872664626, 0.0, 0.0), (BACKLEGR1_1, -0.872664626, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, -0.610865238, 0.0, 0.0), (HINDTHIGHR, 0.610865238, 0.0, 0.0), (HINDTHIGHL, 0.610865238, 0.0, 0.0), (NECK, 0.174532925, 0.0, 0.0), (NECK2, 0.34906585, 0.0, 0.0), (HEAD, 0.087266463, 0.0, 0.0), (BACKLEGR1, -0.872664626, 0.0, 0.0), (BACKLEGR1_1, 0.872664626, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(BODY, -0.610865238, 0.0, 0.0), (HINDTHIGHR, 0.610865238, 0.0, 0.0), (HINDTHIGHL, 0.610865238, 0.0, 0.0), (NECK, 0.174532925, 0.0, 0.0), (NECK2, 0.34906585, 0.0, 0.0), (HEAD, 0.087266463, 0.0, 0.0), (BACKLEGR1, 0.872664626, 0.0, 0.0), (BACKLEGR1_1, -0.872664626, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

