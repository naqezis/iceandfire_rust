//! Animation tables of Ice and Fire's `ModelCockatrice` (written by
//! tools/gen_java_anim.py from the Java model; edit that, not this).
#![allow(dead_code)]
use crate::models::cockatrice::*;
use crate::anim::Keyframe;

/// `ANIMATION_EAT`: 20 ticks.
pub static EAT: [Keyframe; 4] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(NECK2, 0.122173048, 0.0, 0.0), (HEAD, 0.785398163, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(UPPERBODY, 0.261799388, 0.0, 0.0), (NECK, 0.541052068, 0.0, 0.0), (NECK2, 0.122173048, 0.0, 0.0), (HEAD, 0.785398163, 0.0, 0.0), (LOWERJAW, 0.261799388, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(UPPERBODY, 0.087266463, 0.0, 0.0), (NECK, -0.174532925, 0.0, 0.0), (NECK2, 0.017453293, 0.0, 0.0), (HEAD, 0.785398163, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_JUMPAT`: 30 ticks.
pub static JUMPAT: [Keyframe; 8] = [
    Keyframe { ticks: 10, stationary: false, rotate: &[(LOWERBODY, 0.314159265, 0.0, 0.0), (UPPERBODY, 0.087266463, 0.0, 0.0), (NECK, -0.401425728, 0.0, 0.0), (NECK2, 0.314159265, 0.0, 0.0), (HEAD, -0.471238898, 0.0, 0.0), (LEFTUPPERARM, 0.0, 0.523598776, -0.872664626), (RIGHTUPPERARM, 0.0, -0.523598776, 0.872664626)], moves: &[(LOWERBODY, 0.0, 1.7, 0.0)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(LOWERBODY, -0.506145483, 0.0, 0.0), (UPPERBODY, 0.174532925, 0.0, 0.0), (NECK, 0.122173048, 0.0, 0.0), (NECK2, 0.558505361, 0.0, 0.0), (HEAD, 0.628318531, 0.0, 0.0), (LOWERJAW, 0.488692191, 0.0, 0.0), (TAIL1, -0.314159265, 0.0, 0.0), (RIGHTTHIGH, -1.291543646, 0.0, 0.174532925), (RIGHTLEG, 0.0, 0.680678408, 0.0), (RIGHTFOOT, 0.872664626, -0.174532925, 0.0), (LEFTTHIGH, -1.291543646, 0.0, -0.174532925), (LEFTLEG, 0.0, -0.680678408, 0.0), (LEFTFOOT, 0.872664626, 0.174532925, 0.0)], moves: &[(LOWERBODY, 0.0, -1.9, 2.5)] },
    Keyframe { ticks: 2, stationary: false, rotate: &[(LOWERBODY, -0.506145483, 0.0, 0.0), (UPPERBODY, 0.174532925, 0.0, 0.0), (NECK, 0.122173048, 0.0, 0.0), (NECK2, 0.558505361, 0.0, 0.0), (HEAD, 0.628318531, 0.0, 0.0), (LOWERJAW, 0.488692191, 0.0, 0.0), (TAIL1, -0.314159265, 0.0, 0.0), (RIGHTTHIGH, -1.291543646, 0.0, 0.174532925), (RIGHTLEG, 0.0, 0.680678408, 0.0), (RIGHTFOOT, 0.872664626, -0.174532925, 0.0), (LEFTTHIGH, -1.291543646, 0.0, -0.174532925), (LEFTLEG, 0.0, -0.680678408, 0.0), (LEFTFOOT, 0.872664626, 0.174532925, 0.0), (LEFTUPPERARM, 0.0, 0.523598776, -1.308996939), (RIGHTUPPERARM, 0.0, -0.523598776, 1.308996939)], moves: &[(LOWERBODY, 0.0, -1.9, 2.5)] },
    Keyframe { ticks: 2, stationary: false, rotate: &[(LOWERBODY, -0.506145483, 0.0, 0.0), (UPPERBODY, 0.174532925, 0.0, 0.0), (NECK, 0.122173048, 0.0, 0.0), (NECK2, 0.558505361, 0.0, 0.0), (HEAD, 0.628318531, 0.0, 0.0), (LOWERJAW, 0.488692191, 0.0, 0.0), (TAIL1, -0.314159265, 0.0, 0.0), (RIGHTTHIGH, -1.291543646, 0.0, 0.174532925), (RIGHTLEG, 0.0, 0.680678408, 0.0), (RIGHTFOOT, 0.872664626, -0.174532925, 0.0), (LEFTTHIGH, -1.291543646, 0.0, -0.174532925), (LEFTLEG, 0.0, -0.680678408, 0.0), (LEFTFOOT, 0.872664626, 0.174532925, 0.0), (LEFTUPPERARM, 0.0, 0.523598776, -0.331612558), (RIGHTUPPERARM, 0.0, -0.523598776, 0.331612558)], moves: &[(LOWERBODY, 0.0, -1.9, 2.5)] },
    Keyframe { ticks: 2, stationary: false, rotate: &[(LOWERBODY, -0.506145483, 0.0, 0.0), (UPPERBODY, 0.174532925, 0.0, 0.0), (NECK, 0.122173048, 0.0, 0.0), (NECK2, 0.558505361, 0.0, 0.0), (HEAD, 0.628318531, 0.0, 0.0), (LOWERJAW, 0.488692191, 0.0, 0.0), (TAIL1, -0.314159265, 0.0, 0.0), (RIGHTTHIGH, -1.291543646, 0.0, 0.174532925), (RIGHTLEG, 0.0, 0.680678408, 0.0), (RIGHTFOOT, 0.872664626, -0.174532925, 0.0), (LEFTTHIGH, -1.291543646, 0.0, -0.174532925), (LEFTLEG, 0.0, -0.680678408, 0.0), (LEFTFOOT, 0.872664626, 0.174532925, 0.0), (LEFTUPPERARM, 0.0, 0.523598776, -1.308996939), (RIGHTUPPERARM, 0.0, -0.523598776, 1.308996939)], moves: &[(LOWERBODY, 0.0, -1.9, 2.5)] },
    Keyframe { ticks: 2, stationary: false, rotate: &[(LOWERBODY, -0.506145483, 0.0, 0.0), (UPPERBODY, 0.174532925, 0.0, 0.0), (NECK, 0.122173048, 0.0, 0.0), (NECK2, 0.558505361, 0.0, 0.0), (HEAD, 0.628318531, 0.0, 0.0), (LOWERJAW, 0.488692191, 0.0, 0.0), (TAIL1, -0.314159265, 0.0, 0.0), (RIGHTTHIGH, -1.291543646, 0.0, 0.174532925), (RIGHTLEG, 0.0, 0.680678408, 0.0), (RIGHTFOOT, 0.872664626, -0.174532925, 0.0), (LEFTTHIGH, -1.291543646, 0.0, -0.174532925), (LEFTLEG, 0.0, -0.680678408, 0.0), (LEFTFOOT, 0.872664626, 0.174532925, 0.0), (LEFTUPPERARM, 0.0, 0.523598776, -0.331612558), (RIGHTUPPERARM, 0.0, -0.523598776, 0.331612558)], moves: &[(LOWERBODY, 0.0, -1.9, 2.5)] },
    Keyframe { ticks: 2, stationary: false, rotate: &[(LOWERBODY, -0.506145483, 0.0, 0.0), (UPPERBODY, 0.174532925, 0.0, 0.0), (NECK, 0.122173048, 0.0, 0.0), (NECK2, 0.558505361, 0.0, 0.0), (HEAD, 0.628318531, 0.0, 0.0), (LOWERJAW, 0.488692191, 0.0, 0.0), (TAIL1, -0.314159265, 0.0, 0.0), (RIGHTTHIGH, -1.291543646, 0.0, 0.174532925), (RIGHTLEG, 0.0, 0.680678408, 0.0), (RIGHTFOOT, 0.872664626, -0.174532925, 0.0), (LEFTTHIGH, -1.291543646, 0.0, -0.174532925), (LEFTLEG, 0.0, -0.680678408, 0.0), (LEFTFOOT, 0.872664626, 0.174532925, 0.0), (LEFTUPPERARM, 0.0, 0.523598776, -1.308996939), (RIGHTUPPERARM, 0.0, -0.523598776, 1.308996939)], moves: &[(LOWERBODY, 0.0, -1.9, 2.5)] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_WATTLESHAKE`: 20 ticks.
pub static WATTLESHAKE: [Keyframe; 7] = [
    Keyframe { ticks: 3, stationary: false, rotate: &[(NECK, 0.0, 0.0, -0.401425728), (NECK2, 0.0, 0.0, -0.226892803), (HEAD, 0.087266463, 0.0, -0.261799388), (COMB1, 0.0, 0.0, -0.401425728), (COMB2, 0.0, 0.0, -0.471238898), (WATTLE, 0.0, 0.0, -0.401425728)], moves: &[] },
    Keyframe { ticks: 2, stationary: false, rotate: &[(NECK, 0.0, 0.0, -0.401425728), (NECK2, 0.0, 0.0, -0.226892803), (HEAD, 0.087266463, 0.0, -0.261799388), (COMB1, 0.0, 0.0, -0.575958653), (COMB2, 0.0, 0.0, -0.645771823), (WATTLE, 0.0, 0.0, -0.575958653)], moves: &[] },
    Keyframe { ticks: 3, stationary: false, rotate: &[(NECK, 0.0, 0.0, 0.401425728), (NECK2, 0.0, 0.0, 0.226892803), (HEAD, 0.087266463, 0.0, 0.261799388), (COMB1, 0.0, 0.0, 0.401425728), (COMB2, 0.0, 0.0, 0.471238898), (WATTLE, 0.0, 0.0, 0.401425728)], moves: &[] },
    Keyframe { ticks: 2, stationary: false, rotate: &[(NECK, 0.0, 0.0, 0.401425728), (NECK2, 0.0, 0.0, 0.226892803), (HEAD, 0.087266463, 0.0, 0.261799388), (COMB1, 0.0, 0.0, 0.575958653), (COMB2, 0.0, 0.0, 0.645771823), (WATTLE, 0.0, 0.0, 0.575958653)], moves: &[] },
    Keyframe { ticks: 3, stationary: false, rotate: &[(NECK, 0.0, 0.0, -0.401425728), (NECK2, 0.0, 0.0, -0.226892803), (HEAD, 0.087266463, 0.0, -0.261799388), (COMB1, 0.0, 0.0, -0.401425728), (COMB2, 0.0, 0.0, -0.471238898), (WATTLE, 0.0, 0.0, -0.401425728)], moves: &[] },
    Keyframe { ticks: 2, stationary: false, rotate: &[(NECK, 0.0, 0.0, -0.401425728), (NECK2, 0.0, 0.0, -0.226892803), (HEAD, 0.087266463, 0.0, -0.261799388), (COMB1, 0.0, 0.0, -0.575958653), (COMB2, 0.0, 0.0, -0.645771823), (WATTLE, 0.0, 0.0, -0.575958653)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_BITE`: 15 ticks.
pub static BITE: [Keyframe; 3] = [
    Keyframe { ticks: 5, stationary: false, rotate: &[(NECK, -0.820304748, 0.0, 0.0), (NECK2, 0.296705973, 0.0, 0.0), (HEAD, 0.802851456, 0.0, 0.0), (LOWERJAW, 0.174532925, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(NECK, 0.453785606, 0.0, 0.0), (NECK2, -0.314159265, 0.0, 0.0), (HEAD, 0.034906585, 0.0, 0.0), (LOWERJAW, 0.575958653, 0.0, 0.0), (UPPERJAW, -0.34906585, 0.0, 0.0)], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[], moves: &[] },
];

/// `ANIMATION_SPEAK`: 10 ticks.
pub static SPEAK: [Keyframe; 2] = [
    Keyframe { ticks: 5, stationary: true, rotate: &[], moves: &[] },
    Keyframe { ticks: 5, stationary: false, rotate: &[(LOWERJAW, 0.436332313, 0.0, 0.0)], moves: &[] },
];

