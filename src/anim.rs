//! Citadel's animation primitives (`AdvancedEntityModel` and `AdvancedModelBox`: walk, swing,
//! flap, bob, the chains, faceTarget, and Ice and Fire's `ModelDragonBase` progress helpers),
//! taken from Citadel's source, over a model's pose table so that each model's `setupAnim`
//! carries over line for line. A frame starts from the rest pose (`resetToDefaultPose`).
#![allow(dead_code)]
use crate::tabula::Pose;

/// A model's pose this frame: every part's pivot `[x, y, z]` and rotation `[x, y, z]`.
pub struct Anim<'a> {
    pub pose: Vec<Pose>,
    rest: &'a [Pose],
}

/// `calculateRotation`, with the movement scale at Citadel's default 1.
fn rotation(speed: f32, degree: f32, invert: bool, offset: f32, weight: f32, f: f32, f1: f32) -> f32 {
    let r = (f * speed + offset).cos() * degree * f1 + weight * f1;
    if invert { -r } else { r }
}

impl<'a> Anim<'a> {
    pub fn new(rest: &'a [Pose]) -> Self {
        Anim { pose: rest.to_vec(), rest }
    }

    /// `walk`: about x.
    pub fn walk(&mut self, part: usize, speed: f32, degree: f32, invert: bool, offset: f32, weight: f32, f: f32, f1: f32) {
        self.pose[part][3] += rotation(speed, degree, invert, offset, weight, f, f1);
    }

    /// `swing`: about y.
    pub fn swing(&mut self, part: usize, speed: f32, degree: f32, invert: bool, offset: f32, weight: f32, f: f32, f1: f32) {
        self.pose[part][4] += rotation(speed, degree, invert, offset, weight, f, f1);
    }

    /// `flap`: about z.
    pub fn flap(&mut self, part: usize, speed: f32, degree: f32, invert: bool, offset: f32, weight: f32, f: f32, f1: f32) {
        self.pose[part][5] += rotation(speed, degree, invert, offset, weight, f, f1);
    }

    /// `bob`: up and down at its pivot.
    pub fn bob(&mut self, part: usize, speed: f32, degree: f32, bounce: bool, f: f32, f1: f32) {
        let s = (f * speed).sin() * f1 * degree;
        self.pose[part][1] += if bounce { -s.abs() } else { s - f1 * degree };
    }

    fn chain(&mut self, axis: usize, parts: &[usize], speed: f32, degree: f32, root_offset: f64, f: f32, f1: f32) {
        let offset = (root_offset * std::f64::consts::PI / (2.0 * parts.len() as f64)) as f32;
        for (i, p) in parts.iter().enumerate() {
            self.pose[*p][axis] += (f * speed + offset * i as f32).cos() * f1 * degree;
        }
    }

    /// `chainWave`: each part of a chain about x, a step behind the one before.
    pub fn chain_wave(&mut self, parts: &[usize], speed: f32, degree: f32, root_offset: f64, f: f32, f1: f32) {
        self.chain(3, parts, speed, degree, root_offset, f, f1);
    }

    /// `chainSwing`: about y.
    pub fn chain_swing(&mut self, parts: &[usize], speed: f32, degree: f32, root_offset: f64, f: f32, f1: f32) {
        self.chain(4, parts, speed, degree, root_offset, f, f1);
    }

    /// `chainFlap`: about z.
    pub fn chain_flap(&mut self, parts: &[usize], speed: f32, degree: f32, root_offset: f64, f: f32, f1: f32) {
        self.chain(5, parts, speed, degree, root_offset, f, f1);
    }

    /// `faceTarget`: the head turns to `yaw` and `pitch` (degrees), shared by `parts`.
    pub fn face_target(&mut self, yaw: f32, pitch: f32, divisor: f32, parts: &[usize]) {
        let d = divisor * parts.len() as f32;
        let (y, x) = (yaw.to_radians() / d, pitch.to_radians() / d);
        for p in parts {
            self.pose[*p][4] += y;
            self.pose[*p][3] += x;
        }
    }

    /// `ModelDragonBase.progressRotation`: towards a rotation as `progress` goes 0 to 20.
    pub fn progress_rotation(&mut self, part: usize, progress: f32, x: f32, y: f32, z: f32) {
        let rest = self.rest[part];
        self.pose[part][3] += progress * (x - rest[3]) / 20.0;
        self.pose[part][4] += progress * (y - rest[4]) / 20.0;
        self.pose[part][5] += progress * (z - rest[5]) / 20.0;
    }

    /// `ModelDragonBase.progressPosition`: towards a pivot as `progress` goes 0 to 20.
    pub fn progress_position(&mut self, part: usize, progress: f32, x: f32, y: f32, z: f32) {
        let rest = self.rest[part];
        self.pose[part][0] += progress * (x - rest[0]) / 20.0;
        self.pose[part][1] += progress * (y - rest[1]) / 20.0;
        self.pose[part][2] += progress * (z - rest[2]) / 20.0;
    }

    /// `progressPositionPrev`: moves a part by `progress` twentieths of an offset.
    pub fn progress_position_prev(&mut self, part: usize, progress: f32, x: f32, y: f32, z: f32) {
        self.pose[part][0] += progress * x / 20.0;
        self.pose[part][1] += progress * y / 20.0;
        self.pose[part][2] += progress * z / 20.0;
    }

    /// Every row of a `progressRotation` table at `progress`.
    pub fn progress_rotations(&mut self, rows: &[(usize, f32, f32, f32)], progress: f32) {
        if progress <= 0.0 {
            return;
        }
        for &(part, x, y, z) in rows {
            self.progress_rotation(part, progress, x, y, z);
        }
    }

    /// Every row of a `progressPositionPrev` table at `progress`.
    pub fn progress_moves(&mut self, rows: &[(usize, f32, f32, f32)], progress: f32) {
        if progress <= 0.0 {
            return;
        }
        for &(part, x, y, z) in rows {
            self.progress_position_prev(part, progress, x, y, z);
        }
    }

    /// Citadel's `ModelAnimator` at `tick` (ticks since the animation began, with the partial
    /// tick): within each keyframe a part eases from the last keyframe's offsets to this one's
    /// along a quarter sine (`endKeyframe`); a static keyframe holds the last one's.
    pub fn keyframes(&mut self, frames: &[Keyframe], tick: f32) {
        let whole = tick.floor() as i32;
        let mut start = 0i32;
        let mut prev: (&[(usize, f32, f32, f32)], &[(usize, f32, f32, f32)]) = (&[], &[]);
        for f in frames {
            let end = start + f.ticks as i32;
            if whole >= start && whole < end {
                let (dec, inc) = if f.stationary {
                    (1.0, 0.0)
                } else {
                    let t = (tick - start as f32) / (end - start).max(1) as f32;
                    let inc = (t * std::f32::consts::FRAC_PI_2).sin();
                    (1.0 - inc, inc)
                };
                for &(part, x, y, z) in prev.0 {
                    self.pose[part][3] += dec * x;
                    self.pose[part][4] += dec * y;
                    self.pose[part][5] += dec * z;
                }
                for &(part, x, y, z) in prev.1 {
                    self.pose[part][0] += dec * x;
                    self.pose[part][1] += dec * y;
                    self.pose[part][2] += dec * z;
                }
                if !f.stationary {
                    for &(part, x, y, z) in f.rotate {
                        self.pose[part][3] += inc * x;
                        self.pose[part][4] += inc * y;
                        self.pose[part][5] += inc * z;
                    }
                    for &(part, x, y, z) in f.moves {
                        self.pose[part][0] += inc * x;
                        self.pose[part][1] += inc * y;
                        self.pose[part][2] += inc * z;
                    }
                }
                return;
            }
            if !f.stationary {
                prev = (f.rotate, f.moves);
            }
            start = end;
        }
    }
}

/// One keyframe of a Citadel animation (`startKeyframe` ... `endKeyframe`, `resetKeyframe` or
/// `setStaticKeyframe`): its length, and each part's rotation (radians) and move (texels).
pub struct Keyframe {
    pub ticks: u8,
    pub stationary: bool,
    pub rotate: &'static [(usize, f32, f32, f32)],
    pub moves: &'static [(usize, f32, f32, f32)],
}

/// How long `frames` last, in ticks.
pub fn length(frames: &[Keyframe]) -> u32 {
    frames.iter().map(|f| f.ticks as u32).sum()
}
