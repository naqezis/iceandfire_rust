//! The dragon's one-shot animations (`EntityDragonBase.ANIMATION_*`): which there are, how long
//! they last, and how its renderer moves the model through them (`DragonTabulaModelAnimator.animate`
//! with Citadel's `ModelAnimator`).
//!
//! The server picks the animation (`DragonData::anim`, with a serial that changes for each new one);
//! the client counts its own ticks from when it sees it, as Citadel's animation message does.
use super::DragonKind;
use crate::tabula::{PartDef, Pose};

pub const NONE: u8 = 0;
pub const EAT: u8 = 1;
pub const SPEAK: u8 = 2;
pub const BITE: u8 = 3;
pub const SHAKE_PREY: u8 = 4;
pub const WING_BLAST: u8 = 5;
pub const ROAR: u8 = 6;
pub const EPIC_ROAR: u8 = 7;
pub const TAIL_WHACK: u8 = 8;
pub const FIRE_CHARGE: u8 = 9;

/// How long an animation lasts, in ticks (each dragon's constructor; the fields are static in Ice
/// and Fire, so the last dragon class built decides the charge's: the port takes each kind's own).
pub fn length(kind: DragonKind, anim: u8) -> u32 {
    match anim {
        EAT | SPEAK => 20,
        BITE => 35,
        SHAKE_PREY => 65,
        WING_BLAST => 50,
        ROAR | TAIL_WHACK => 40,
        EPIC_ROAR => 60,
        FIRE_CHARGE if kind == DragonKind::Ice => 25,
        FIRE_CHARGE => 30,
        _ => 0,
    }
}

/// `isPlayingAttackAnimation`.
pub fn is_attack(anim: u8) -> bool {
    matches!(anim, BITE | SHAKE_PREY | WING_BLAST | TAIL_WHACK)
}

/// One keyframe (`startKeyframe` ... `endKeyframe`, `setStaticKeyframe`, `resetKeyframe`): its
/// length, whether it holds the last one (static), and each part's rotation (radians) and move.
struct Frame {
    ticks: u32,
    stationary: bool,
    rotate: Vec<(usize, [f32; 3])>,
    moves: Vec<(usize, [f32; 3])>,
}

impl Frame {
    fn reset(ticks: u32) -> Self {
        Frame { ticks, stationary: false, rotate: Vec::new(), moves: Vec::new() }
    }

    fn hold(ticks: u32) -> Self {
        Frame { ticks, stationary: true, rotate: Vec::new(), moves: Vec::new() }
    }

    fn turn(mut self, part: Option<usize>, by: [f32; 3]) -> Self {
        if let Some(p) = part {
            match self.rotate.iter_mut().find(|(q, _)| *q == p) {
                Some((_, r)) => (0..3).for_each(|k| r[k] += by[k]),
                None => self.rotate.push((p, by)),
            }
        }
        self
    }

    fn shift(mut self, part: Option<usize>, by: [f32; 3]) -> Self {
        if let Some(p) = part {
            match self.moves.iter_mut().find(|(q, _)| *q == p) {
                Some((_, m)) => (0..3).for_each(|k| m[k] += by[k]),
                None => self.moves.push((p, by)),
            }
        }
        self
    }
}

/// The pose indices one dragon model has for its animations.
pub struct Indices {
    pub bite: [usize; 3],
    pub grab: [usize; 5],
    pub tail: [usize; 3],
    pub wing: [usize; 7],
    pub roar: [usize; 3],
    pub epic: [usize; 3],
    pub charge: [usize; 3],
}

/// A dragon kind's keyframes for each animation, and the parts the walk leaves alone.
pub struct Library {
    frames: Vec<Vec<Frame>>,
    /// `isHorn`: never follow the walk cycle.
    pub horns: Vec<usize>,
    /// `isWing` (armL1, armR1 and their children): don't follow it during a wing blast or an epic roar.
    pub wings: Vec<usize>,
}

/// `IceAndFireTabulaModelAnimator.distance`: the shortest turn from `from` to `to`.
fn distance(from: f32, to: f32) -> f32 {
    (to - from).sin().atan2((to - from).cos())
}

impl Library {
    pub fn build(parts: &[PartDef], poses: &[&[Pose]], ground: usize, ix: &Indices) -> Self {
        let find = |name: &str| parts.iter().position(|p| p.name == name);
        let jaw = find("Jaw");
        let body = find("BodyUpper");
        let neck1 = find("Neck1");
        let neck2 = find("Neck2");
        let g = poses[ground];
        // `moveToPose`, run on the model at rest (the ground pose): a part whose rotation differs
        // from rest turns the shortest way to the pose's, one whose pivot differs moves to it.
        let to = |k: usize, ticks: u32| -> Frame {
            let t = poses[k];
            let mut f = Frame::reset(ticks);
            for i in 0..parts.len().min(t.len()).min(g.len()) {
                if t[i][3..6] != g[i][3..6] {
                    f.rotate.push((i, [distance(g[i][3], t[i][3]), distance(g[i][4], t[i][4]), distance(g[i][5], t[i][5])]));
                }
                if t[i][0..3] != g[i][0..3] {
                    f.moves.push((i, [t[i][0] - g[i][0], t[i][1] - g[i][1], t[i][2] - g[i][2]]));
                }
            }
            f
        };
        let deg = |d: f32| d.to_radians();
        let jaw_open = |ticks: u32| Frame::reset(ticks).turn(jaw, [deg(18.0), 0.0, 0.0]).shift(jaw, [0.0, 0.0, 0.2]);
        let mut frames: Vec<Vec<Frame>> = (0..10).map(|_| Vec::new()).collect();
        frames[BITE as usize] = vec![to(ix.bite[0], 10), to(ix.bite[1], 5), to(ix.bite[2], 5), Frame::reset(10)];
        frames[SHAKE_PREY as usize] = vec![
            to(ix.grab[0], 15),
            to(ix.grab[1], 10),
            to(ix.grab[2], 10),
            to(ix.grab[3], 10),
            to(ix.grab[4], 10),
            Frame::reset(10),
        ];
        frames[TAIL_WHACK as usize] = vec![to(ix.tail[0], 10), to(ix.tail[1], 10), to(ix.tail[2], 10), Frame::reset(10)];
        let lift = [0.0, -2.0, -4.0, -4.0, -4.0, -4.0, -2.0];
        let mut wing: Vec<Frame> = ix.wing.iter().zip(lift).map(|(&k, y)| to(k, 5).shift(body, [0.0, y, 0.0])).collect();
        wing.push(Frame::reset(10));
        frames[WING_BLAST as usize] = wing;
        frames[ROAR as usize] = vec![to(ix.roar[0], 10), to(ix.roar[1], 10), to(ix.roar[2], 10), Frame::reset(10)];
        let lean = [(0usize, -0.1f32), (1, -0.2), (2, -0.2), (1, -0.2), (2, -0.1)];
        let mut epic: Vec<Frame> = lean.iter().map(|&(k, x)| to(ix.epic[k], 10).turn(body, [x, 0.0, 0.0])).collect();
        epic.push(Frame::reset(10));
        frames[EPIC_ROAR as usize] = epic;
        frames[FIRE_CHARGE as usize] = vec![to(ix.charge[0], 10), to(ix.charge[1], 10), to(ix.charge[2], 5), Frame::reset(5)];
        frames[SPEAK as usize] = vec![jaw_open(5), Frame::hold(5), jaw_open(5), Frame::reset(5)];
        let nod = |d: f32| Frame::reset(5).turn(neck1, [deg(d), 0.0, 0.0]).turn(neck2, [deg(d), 0.0, 0.0]);
        // Its last keyframe (the neck back up) begins at tick 20, when the animation has ended.
        frames[EAT as usize] = vec![nod(18.0), jaw_open(5), Frame::hold(5), jaw_open(5), nod(-18.0)];
        let horns = parts.iter().enumerate().filter(|(_, p)| p.name.contains("Horn")).map(|(i, _)| i).collect();
        let arms: Vec<usize> = ["armL1", "armR1"].iter().filter_map(|n| find(n)).collect();
        let wings = parts
            .iter()
            .enumerate()
            .filter(|(i, p)| arms.contains(i) || (p.parent >= 0 && arms.contains(&(p.parent as usize))))
            .map(|(i, _)| i)
            .collect();
        Library { frames, horns, wings }
    }

    /// Citadel's `ModelAnimator` at `tick` (ticks since the animation began, with the partial
    /// tick): within each keyframe a part eases from the last keyframe's offsets to this one's along
    /// a quarter sine (`endKeyframe`); a static keyframe holds the last one's.
    pub fn apply(&self, anim: u8, tick: f32, pose: &mut [Pose]) {
        let Some(frames) = self.frames.get(anim as usize) else { return };
        let whole = tick.floor() as i64;
        let mut start = 0i64;
        let mut prev: Option<&Frame> = None;
        for f in frames {
            let end = start + f.ticks as i64;
            if whole >= start && whole < end {
                let (dec, inc) = if f.stationary {
                    (1.0, 0.0)
                } else {
                    let t = (tick - start as f32) / (end - start).max(1) as f32;
                    let inc = (t * std::f32::consts::FRAC_PI_2).sin();
                    (1.0 - inc, inc)
                };
                if let Some(p) = prev {
                    add(pose, p, dec);
                }
                if !f.stationary {
                    add(pose, f, inc);
                }
                return;
            }
            if !f.stationary {
                prev = Some(f);
            }
            start = end;
        }
    }
}

fn add(pose: &mut [Pose], f: &Frame, w: f32) {
    if w == 0.0 {
        return;
    }
    for &(part, r) in &f.rotate {
        if let Some(p) = pose.get_mut(part) {
            p[3] += w * r[0];
            p[4] += w * r[1];
            p[5] += w * r[2];
        }
    }
    for &(part, m) in &f.moves {
        if let Some(p) = pose.get_mut(part) {
            p[0] += w * m[0];
            p[1] += w * m[1];
            p[2] += w * m[2];
        }
    }
}
