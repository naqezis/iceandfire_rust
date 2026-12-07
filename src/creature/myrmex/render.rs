//! Drawing the myrmex (`RenderMyrmexBase`, `RenderMyrmexEgg` and the models' `setupAnim`).
//!
//! A caste is drawn with its own model when grown and with `ModelMyrmexPupa` as larva and pupa
//! (the renderer's two baby models are both pupae), scaled by its model scale (halved for a
//! larva, two thirds for a pupa), in its colour's and stage's skin. The keyframed animations
//! play from the time the server started them; the sentinel's holding pose, and the hiding and
//! flying poses of 6b, ease in and out over 20 client ticks. A larva or pupa a worker carries is
//! turned a quarter about (`RenderMyrmexBase.scale`), and a worker draws what it holds in its jaws
//! (`LayerMyrmexItem`).
use super::{anim_id, flag_bits, Caste};
use crate::anim::Anim;
use crate::models::{
    myrmex_pupa as pupa, myrmex_queen as queen, myrmex_queen_anim as queen_anim, myrmex_royal as royal,
    myrmex_royal_anim as royal_anim, myrmex_sentinel as sentinel, myrmex_sentinel_anim as sentinel_anim,
    myrmex_soldier as soldier, myrmex_soldier_anim as soldier_anim, myrmex_worker as worker,
    myrmex_worker_anim as worker_anim,
};
use crate::tabula::{self, Pose};
use mod_api::{
    AttachmentHolder, AttachmentQueries, BlockEntityDrawContext, ClientHost, EntityRenderState, EntityRenderer,
    ItemDisplayContext, ItemStack, ModelPart,
};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

/// A myrmex's eased poses on this client: the sentinel's holding and hiding, the royal's flight.
#[derive(Default, Clone, Copy)]
struct Look {
    holding: f32,
    prev_holding: f32,
    hiding: f32,
    prev_hiding: f32,
    fly: f32,
    prev_fly: f32,
}

static LOOKS: LazyLock<Mutex<HashMap<u32, Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// The myrmex this client sees riding something (`isPassenger`).
static RIDING: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// What the workers this client sees hold in their jaws, and whether it is a block's item.
static HELD: LazyLock<Mutex<HashMap<u32, (ItemStack, bool)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Each client tick: the eased poses move a step towards what the synced flags say.
pub fn client_tick(host: &mut dyn ClientHost) {
    let ids: Vec<u32> = LOOKS.lock().unwrap_or_else(|p| p.into_inner()).keys().copied().collect();
    for id in ids {
        if host.entity(id).is_none() {
            LOOKS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            continue;
        }
        let data = crate::creature::seen(id).unwrap_or_default();
        let step = |v: &mut f32, prev: &mut f32, on: bool| {
            *prev = *v;
            if on && *v < 20.0 {
                *v += 1.0;
            } else if !on && *v > 0.0 {
                *v -= 1.0;
            }
        };
        let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
        let Some(l) = looks.get_mut(&id) else { continue };
        step(&mut l.holding, &mut l.prev_holding, data.has(flag_bits::HOLDING));
        step(&mut l.hiding, &mut l.prev_hiding, data.has(flag_bits::HIDING) && !data.has(flag_bits::TRADING));
        step(&mut l.fly, &mut l.prev_fly, data.has(crate::creature::flag::FLYING) && data.has(crate::creature::flag::AIRBORNE));
        drop(looks);
        let rides = host.entity(id).and_then(|e| e.vehicle(&*host)).is_some();
        let mut riding = RIDING.lock().unwrap_or_else(|p| p.into_inner());
        if rides {
            riding.insert(id);
        } else {
            riding.remove(&id);
        }
    }
    // What the workers hold, from their synced item ids.
    let Ok(query) = host.query(&super::life::HELD_ITEM) else { return };
    let mut held = HELD.lock().unwrap_or_else(|p| p.into_inner());
    held.clear();
    for row in query.iter().flatten() {
        let AttachmentHolder::Entity(entity) = row.holder else { continue };
        if row.value.0.is_empty() {
            continue;
        }
        let Ok(id) = mod_api::Identifier::parse(&row.value.0) else { continue };
        if let Some(key) = host.item_key(&id)
            && let Some(stack) = ItemStack::new(key, 1)
        {
            let block = host.item_block(key).is_some();
            held.insert(entity.id(), (stack, block));
        }
    }
}

pub fn forget_all() {
    LOOKS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    RIDING.lock().unwrap_or_else(|p| p.into_inner()).clear();
    HELD.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// `animateLeg`: the top of a leg swings and the middle bends as it walks.
#[allow(clippy::too_many_arguments)]
fn leg(a: &mut Anim, l: [usize; 3], speed: f32, degree: f32, reverse: bool, offset: f32, weight: f32, f: f32, f1: f32) {
    a.flap(l[0], speed, degree * 0.4, reverse, offset, weight * 0.2, f, f1);
    a.flap(l[1], speed, degree * 2.0, reverse, offset, weight * -0.4, f, f1);
    a.flap(l[1], speed, -degree * 1.2, reverse, offset, weight * 0.5, f, f1);
    a.walk(l[0], speed, degree, reverse, offset, 0.0, f, f1);
}

/// The six legs as every caste's model walks them (R1, R3, R2, L1, L3, L2).
fn six_legs(a: &mut Anim, legs: [[usize; 3]; 6], speed: f32, degree: f32, f: f32, f1: f32) {
    let [r1, r2, r3, l1, l2, l3] = legs;
    leg(a, r1, speed, degree, false, 0.0, 1.0, f, f1);
    leg(a, r3, speed, degree, false, 0.0, 1.0, f, f1);
    leg(a, r2, speed, degree, true, 0.0, 1.0, f, f1);
    leg(a, l1, speed, degree, false, 1.0, -1.0, f, f1);
    leg(a, l3, speed, degree, false, 1.0, -1.0, f, f1);
    leg(a, l2, speed, degree, true, 1.0, -1.0, f, f1);
}

/// What a frame needs of the myrmex.
struct Frame {
    /// The animation playing and its tick (with the partial tick), if one plays.
    anim: Option<(u8, f32)>,
    f: f32,
    f1: f32,
    f2: f32,
    yaw: f32,
    pitch: f32,
    /// Something rides or is held by it (no `faceTarget`).
    carrying: bool,
    look: Look,
    /// Hiding now (`isHiding`), not the progress that eases after it.
    hiding: bool,
    partial: f32,
    flying: bool,
    /// `tickCount` for the queen's swelling gaster.
    tick_count: f32,
}

fn lerp(prev: f32, now: f32, p: f32) -> f32 {
    prev + (now - prev) * p
}

fn worker_pose(fr: &Frame) -> Vec<Pose> {
    use worker::*;
    let mut a = Anim::new(&POSE);
    match fr.anim {
        Some((anim_id::BITE, t)) => a.keyframes(&worker_anim::BITE, t),
        Some((anim_id::STING, t)) => a.keyframes(&worker_anim::STING, t),
        _ => {}
    }
    if !fr.carrying {
        a.face_target(fr.yaw, fr.pitch, 2.0, &[NECK1, HEADBASE]);
    }
    let (speed_idle, degree_idle) = (0.05f32, 0.25f32);
    a.chain_wave(&[BODY4, BODY5, TAIL1, TAIL2, STINGER], speed_idle, degree_idle * 0.15, 0.0, fr.f2, 1.0);
    a.chain_wave(&[NECK1, HEADBASE], speed_idle, degree_idle * -0.15, 2.0, fr.f2, 1.0);
    a.swing(MANDIBLER, speed_idle, degree_idle * -0.5, false, 1.0, 0.2, fr.f2, 1.0);
    a.swing(MANDIBLEL, speed_idle, degree_idle * -0.5, true, 1.0, 0.2, fr.f2, 1.0);
    let legs = [
        [LEGTOPR1, LEGMIDR1, LEGBOTTOMR1],
        [LEGTOPR2, LEGMIDR2, LEGBOTTOMR2],
        [LEGTOPR3, LEGMIDR3, LEGBOTTOMR3],
        [LEGTOPR1_1, LEGMIDR1_1, LEGBOTTOMR1_1],
        [LEGTOPR2_1, LEGMIDR2_1, LEGBOTTOMR2_1],
        [LEGTOPR3_1, LEGMIDR3_1, LEGBOTTOMR3_1],
    ];
    six_legs(&mut a, legs, 0.9, 0.3, fr.f, fr.f1);
    a.pose
}

fn soldier_pose(fr: &Frame) -> Vec<Pose> {
    use soldier::*;
    let mut a = Anim::new(&POSE);
    match fr.anim {
        Some((anim_id::BITE, t)) => a.keyframes(&soldier_anim::BITE, t),
        Some((anim_id::STING, t)) => a.keyframes(&soldier_anim::STING, t),
        _ => {}
    }
    if !fr.carrying {
        a.face_target(fr.yaw, fr.pitch, 2.0, &[NECK1, HEADBASE]);
    }
    let (speed_idle, degree_idle) = (0.05f32, 0.25f32);
    a.chain_wave(&[BODY4, BODY5, TAIL1, TAIL2, STINGER], speed_idle, degree_idle * 0.25, 0.0, fr.f2, 1.0);
    a.chain_wave(&[NECK1, HEADBASE], speed_idle, degree_idle * -0.15, 2.0, fr.f2, 1.0);
    a.swing(MANDIBLER, speed_idle * 2.0, degree_idle * -0.75, false, 1.0, 0.2, fr.f2, 1.0);
    a.swing(MANDIBLEL, speed_idle * 2.0, degree_idle * -0.75, true, 1.0, 0.2, fr.f2, 1.0);
    let legs = [
        [LEGTOPR1, LEGMIDR1, LEGBOTTOMR1],
        [LEGTOPR2, LEGMIDR2, LEGBOTTOMR2],
        [LEGTOPR3, LEGMIDR3, LEGBOTTOMR3],
        [LEGTOPR1_1, LEGMIDR1_1, LEGBOTTOMR1_1],
        [LEGTOPR2_1, LEGMIDR2_1, LEGBOTTOMR2_1],
        [LEGTOPR3_1, LEGMIDR3_1, LEGBOTTOMR3_1],
    ];
    six_legs(&mut a, legs, 0.9, 0.3, fr.f, fr.f1);
    a.pose
}

fn sentinel_pose(fr: &Frame) -> Vec<Pose> {
    use sentinel::*;
    let mut a = Anim::new(&POSE);
    match fr.anim {
        Some((anim_id::GRAB, t)) => a.keyframes(&sentinel_anim::GRAB, t),
        Some((anim_id::STING, t)) => a.keyframes(&sentinel_anim::STING, t),
        Some((anim_id::NIBBLE, t)) => a.keyframes(&sentinel_anim::NIBBLE, t),
        Some((anim_id::SLASH, t)) => a.keyframes(&sentinel_anim::SLASH, t),
        _ => {}
    }
    let hiding = fr.hiding;
    let speed_idle = if hiding { 0.015f32 } else { 0.035 };
    let degree_idle = if hiding { 0.1f32 } else { 0.25 };
    let (speed_walk, degree_walk) = (0.9f32, 0.5f32);
    if !fr.carrying {
        a.face_target(fr.yaw, fr.pitch, 2.0, &[NECK1, HEADBASE]);
    }
    a.chain_wave(&[TAIL1, TAIL2, TAIL3, TAIL4, TAIL5, TAIL6, TAIL7, TAIL8, TAIL9, STINGER], speed_idle, degree_idle * 0.15, 0.0, fr.f2, 1.0);
    a.chain_wave(&[NECK1, HEADBASE], speed_idle, degree_idle * -0.15, 2.0, fr.f2, 1.0);
    a.swing(MANDIBLER, speed_idle * 2.0, degree_idle * -0.75, false, 1.0, 0.2, fr.f2, 1.0);
    a.swing(MANDIBLEL, speed_idle * 2.0, degree_idle * -0.75, true, 1.0, 0.2, fr.f2, 1.0);
    leg(&mut a, [LEGTOPR3, LEGMIDR3, LEGBOTTOMR3], speed_walk, degree_walk, false, 0.0, 1.0, fr.f, fr.f1);
    leg(&mut a, [LEGTOPR2, LEGMIDR2, LEGBOTTOMR2], speed_walk, degree_walk, true, 0.0, 1.0, fr.f, fr.f1);
    leg(&mut a, [LEGTOPR3_1, LEGMIDR3_1, LEGBOTTOMR3_1], speed_walk, degree_walk, false, 1.0, -1.0, fr.f, fr.f1);
    leg(&mut a, [LEGTOPR2_1, LEGMIDR2_1, LEGBOTTOMR2_1], speed_walk, degree_walk, true, 1.0, -1.0, fr.f, fr.f1);
    a.bob(BODY2, speed_walk, degree_walk, false, fr.f, fr.f1);
    a.chain_wave(&[LEGTOPR1, LEGMIDR1, LEGBOTTOMR1], speed_idle, degree_idle * -0.25, 0.0, fr.f2, 1.0);
    a.chain_wave(&[LEGTOPR1_1, LEGMIDR1_1, LEGBOTTOMR1_1], speed_idle, degree_idle * -0.25, 0.0, fr.f2, 1.0);
    let holding = lerp(fr.look.prev_holding, fr.look.holding, fr.partial);
    a.progress_rotations(&sentinel_anim::HOLDING, holding);
    let hide = lerp(fr.look.prev_hiding, fr.look.hiding, fr.partial);
    a.progress_rotations(&sentinel_anim::HIDING, hide);
    if hide > 0.0 {
        for &(part, x, y, z) in sentinel_anim::HIDING_POS.iter() {
            a.progress_position(part, hide, x, y, z);
        }
    }
    a.pose
}

fn royal_pose(fr: &Frame) -> Vec<Pose> {
    use royal::*;
    let mut a = Anim::new(&POSE);
    match fr.anim {
        Some((anim_id::BITE, t)) => a.keyframes(&royal_anim::BITE, t),
        Some((anim_id::STING, t)) => a.keyframes(&royal_anim::STING, t),
        _ => {}
    }
    let (speed_idle, degree_idle) = (0.05f32, 0.25f32);
    if !fr.carrying {
        a.face_target(fr.yaw, fr.pitch, 2.0, &[NECK1, HEADBASE]);
    }
    a.chain_wave(&[BODY4, BODY5, TAIL1, TAIL2, STINGER], speed_idle, degree_idle * 0.25, 0.0, fr.f2, 1.0);
    a.chain_wave(&[NECK1, HEADBASE], speed_idle, degree_idle * -0.15, 2.0, fr.f2, 1.0);
    a.swing(MANDIBLER, speed_idle * 2.0, degree_idle * -0.75, false, 1.0, 0.2, fr.f2, 1.0);
    a.swing(MANDIBLEL, speed_idle * 2.0, degree_idle * -0.75, true, 1.0, 0.2, fr.f2, 1.0);
    if fr.flying {
        a.chain_wave(&[WINGL, WINGL2], 1.1, 0.75, 2.0, fr.f2, 1.0);
        a.chain_wave(&[WINGR, WINGR2], 1.1, 0.75, 2.0, fr.f2, 1.0);
        // `bob(Body2, speed_fly, degree_fly * 10, false, 0, 0)`: with no swing it moves nothing.
    } else {
        let legs = [
            [LEGTOPR1, LEGMIDR1, LEGBOTTOMR1],
            [LEGTOPR2, LEGMIDR2, LEGBOTTOMR2],
            [LEGTOPR3, LEGMIDR3, LEGBOTTOMR3],
            [LEGTOPR1_1, LEGMIDR1_1, LEGBOTTOMR1_1],
            [LEGTOPR2_1, LEGMIDR2_1, LEGBOTTOMR2_1],
            [LEGTOPR3_1, LEGMIDR3_1, LEGBOTTOMR3_1],
        ];
        six_legs(&mut a, legs, 0.9, 0.3, fr.f, fr.f1);
    }
    let fly = lerp(fr.look.prev_fly, fr.look.fly, fr.partial);
    a.progress_rotations(&royal_anim::FLY, fly);
    if fly > 0.0 {
        for &(part, x, y, z) in royal_anim::FLY_POS.iter() {
            a.progress_position(part, fly, x, y, z);
        }
    }
    a.pose
}

/// The queen's pose and the extra size of her gaster's three tail parts (`increaseScale`).
fn queen_pose(fr: &Frame) -> (Vec<Pose>, [f32; 3]) {
    use queen::*;
    let mut a = Anim::new(&POSE);
    let mut egg = None;
    match fr.anim {
        Some((anim_id::DIGNEST, t)) => a.keyframes(&queen_anim::DIGNEST, t),
        Some((anim_id::BITE, t)) => a.keyframes(&queen_anim::BITE, t),
        Some((anim_id::STING, t)) => a.keyframes(&queen_anim::STING, t),
        Some((anim_id::EGG, t)) => egg = Some(t),
        _ => {}
    }
    // `animate`'s egg: the gaster's swelling is undone by `setupAnim` (the parts' scales are set
    // back to 1 after it), only the stinger's push survives.
    if let Some(t) = egg {
        let s = t.floor().clamp(0.0, 20.0) / 20.0 * std::f32::consts::PI;
        a.pose[STINGER][2] += 10.0 * (s - 1.0).sin().abs();
    }
    let (speed_walk, speed_idle, degree_walk, degree_idle) = (1.8f32, 0.05f32, 0.7f32, 0.15f32);
    let tc = fr.tick_count;
    let swell1 = -0.05 + 0.2 * (tc * 0.15 + 1.0).sin().abs();
    let swell2 = -0.05 + 0.2 * (tc * 0.15 + 0.5).sin().abs();
    let swell3 = -0.05 + 0.2 * (tc * 0.15).sin().abs();
    let mut scale = [0.0; 3];
    if egg.is_none() {
        scale = [swell1, swell2, swell3];
        a.pose[STINGER][2] += 20.0 * swell3;
    }
    let legs = [
        [LEGTOPR1, LEGMIDR1, LEGBOTTOMR1],
        [LEGTOPR2, LEGMIDR2, LEGBOTTOMR2],
        [LEGTOPR3, LEGMIDR3, LEGBOTTOMR3],
        [LEGTOPR1_1, LEGMIDR1_1, LEGBOTTOMR1_1],
        [LEGTOPR2_1, LEGMIDR2_1, LEGBOTTOMR2_1],
        [LEGTOPR3_1, LEGMIDR3_1, LEGBOTTOMR3_1],
    ];
    if matches!(fr.anim, Some((anim_id::DIGNEST, _))) {
        six_legs(&mut a, legs, speed_walk * 0.5, degree_walk * 0.5, fr.f2, 1.0);
    }
    if !fr.carrying {
        a.face_target(fr.yaw, fr.pitch, 2.0, &[NECK1, HEADBASE]);
    }
    a.chain_wave(&[BODY4, BODY5, TAIL1, TAIL2, TAIL3, STINGER], speed_idle, degree_idle * 0.15, 0.0, fr.f2, 1.0);
    a.chain_wave(&[NECK1, HEADBASE], speed_idle, degree_idle * -0.15, 2.0, fr.f2, 1.0);
    a.swing(MANDIBLER, speed_idle * 2.0, degree_idle * -0.75, false, 1.0, 0.2, fr.f2, 1.0);
    a.swing(MANDIBLEL, speed_idle * 2.0, degree_idle * -0.75, true, 1.0, 0.2, fr.f2, 1.0);
    six_legs(&mut a, legs, speed_walk, degree_walk, fr.f, fr.f1);
    (a.pose, scale)
}

/// `ModelMyrmexPupa.setupAnim`: its wiggle is drawn over by the reset that follows it, so it only
/// breathes.
fn pupa_pose(fr: &Frame) -> Vec<Pose> {
    use pupa::*;
    let mut a = Anim::new(&POSE);
    let (speed_idle, degree_idle) = (0.025f32, 0.25f32);
    let parts = [BODY1, BODY2, BODY3, BODY4, BODY5];
    a.bob(BODY2, speed_idle, degree_idle * 2.5, true, fr.f2, 1.0);
    a.chain_swing(&parts, speed_idle, degree_idle * 0.15, 1.0, fr.f2, 1.0);
    a.chain_flap(&parts, speed_idle, degree_idle * 0.15, 1.0, fr.f2, 1.0);
    a.pose
}

/// The part at `index` in pre-order.
fn part_at(root: &mut ModelPart, index: usize) -> Option<&mut ModelPart> {
    fn walk<'a>(part: &'a mut ModelPart, index: usize, next: &mut usize) -> Option<&'a mut ModelPart> {
        if *next == index {
            return Some(part);
        }
        *next += 1;
        for (_, child) in part.children_mut() {
            if let Some(found) = walk(child, index, next) {
                return Some(found);
            }
        }
        None
    }
    let mut next = 0usize;
    for (_, child) in root.children_mut() {
        if let Some(found) = walk(child, index, &mut next) {
            return Some(found);
        }
    }
    None
}

fn set_scale(root: &mut ModelPart, index: usize, s: f32) {
    if let Some(p) = part_at(root, index) {
        p.x_scale = s;
        p.y_scale = s;
        p.z_scale = s;
    }
}

pub struct MyrmexRenderer {
    caste: Caste,
    adult: Mutex<ModelPart>,
    baby: Mutex<ModelPart>,
    /// The model's scale when it isn't the caste's (a swarmer: the royal's model at 0.25).
    scale: Option<f32>,
}

impl MyrmexRenderer {
    pub fn new(caste: Caste) -> Self {
        let adult = match caste {
            Caste::Worker => tabula::build(&worker::PARTS, &worker::POSE, worker::TEX[0], worker::TEX[1]),
            Caste::Soldier => tabula::build(&soldier::PARTS, &soldier::POSE, soldier::TEX[0], soldier::TEX[1]),
            Caste::Sentinel => tabula::build(&sentinel::PARTS, &sentinel::POSE, sentinel::TEX[0], sentinel::TEX[1]),
            Caste::Royal => tabula::build(&royal::PARTS, &royal::POSE, royal::TEX[0], royal::TEX[1]),
            Caste::Queen => tabula::build(&queen::PARTS, &queen::POSE, queen::TEX[0], queen::TEX[1]),
        };
        MyrmexRenderer {
            caste,
            adult: Mutex::new(adult),
            baby: Mutex::new(tabula::build(&pupa::PARTS, &pupa::POSE, pupa::TEX[0], pupa::TEX[1])),
            scale: None,
        }
    }

    /// The swarmer (`RenderMyrmexBase` with `ModelMyrmexRoyal`): the royal's model and skin, at
    /// its model scale 0.25.
    pub fn swarmer() -> Self {
        MyrmexRenderer { scale: Some(0.25), ..Self::new(Caste::Royal) }
    }
}

/// `EntityMyrmexBase.getTexture`.
fn skin(caste: Caste, jungle: bool, stage: u8, hidden: bool) -> String {
    let colour = if jungle { "jungle" } else { "desert" };
    let what = match stage {
        0 => "larva",
        1 => "pupa",
        _ if hidden && caste == Caste::Sentinel => "sentinel_hidden",
        _ => caste.name(),
    };
    format!("iceandfire:entity/myrmex/myrmex_{colour}_{what}")
}

impl EntityRenderer for MyrmexRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(living) = entity.living else { return Ok(()) };
        let data = crate::creature::seen(entity.id).unwrap_or_default();
        let look = *LOOKS.lock().unwrap_or_else(|p| p.into_inner()).entry(entity.id).or_default();
        let stage = data.count.min(2);
        let game_time = draw.game_time();
        let id = data.anim & 15;
        let anim = (id != anim_id::NONE)
            .then(|| (id, crate::creature::elapsed(game_time, data.anim_at, entity.partial)))
            .filter(|(id, t)| *t >= 0.0 && *t < super::anim_length(self.caste, *id) as f32);
        let fr = Frame {
            anim,
            f: living.walk_animation_pos,
            f1: living.walk_animation_speed,
            f2: entity.age,
            yaw: living.y_rot,
            pitch: living.x_rot,
            carrying: data.has(flag_bits::HOLDING),
            look,
            partial: entity.partial,
            flying: data.has(crate::creature::flag::FLYING) && data.has(crate::creature::flag::AIRBORNE),
            tick_count: entity.age.floor(),
            hiding: data.has(flag_bits::HIDING),
        };
        let hidden = data.has(flag_bits::HIDING) || look.hiding > 0.0;
        let sprite = skin(self.caste, data.variant == 1, stage, hidden);
        let mut s = self.scale.unwrap_or(self.caste.model_scale());
        if stage == 0 {
            s /= 2.0;
        } else if stage == 1 {
            s /= 1.5;
        }
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if living.death_time > 0.0 {
            let t = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], t * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.scale([s, s, s]);
        if stage < 2 && RIDING.lock().is_ok_and(|r| r.contains(&entity.id)) {
            draw.rotate_about([0.0, 1.0, 0.0], 90.0, [0.0; 3]);
        }
        draw.translate([0.0, -1.501, 0.0]);
        let mut head: Option<[Pose; 2]> = None;
        let drawn = if stage < 2 {
            let mut model = self.baby.lock().map_err(|_| "myrmex pupa lock poisoned".to_string())?;
            tabula::apply(&mut model, &pupa_pose(&fr));
            draw.model_part(&model, &sprite, tint)
        } else {
            let mut model = self.adult.lock().map_err(|_| "myrmex model lock poisoned".to_string())?;
            match self.caste {
                Caste::Worker => {
                    let pose = worker_pose(&fr);
                    head = Some([pose[worker::NECK1], pose[worker::HEADBASE]]);
                    tabula::apply(&mut model, &pose);
                }
                Caste::Soldier => tabula::apply(&mut model, &soldier_pose(&fr)),
                Caste::Sentinel => tabula::apply(&mut model, &sentinel_pose(&fr)),
                Caste::Royal => tabula::apply(&mut model, &royal_pose(&fr)),
                Caste::Queen => {
                    let (mut pose, swell) = queen_pose(&fr);
                    // Citadel's scale is each tail part's own (its children keep their unscaled
                    // frame); here a part's scale reaches its children, so each child takes its
                    // own over its parent's and sits where it would unscaled.
                    let own = [1.0 + swell[0], 1.0 + swell[1], 1.0 + swell[2], 1.0];
                    let chain = [queen::TAIL1, queen::TAIL2, queen::TAIL3, queen::STINGER];
                    for i in 1..4 {
                        for c in &mut pose[chain[i]][0..3] {
                            *c /= own[i - 1];
                        }
                    }
                    tabula::apply(&mut model, &pose);
                    set_scale(&mut model, queen::TAIL1, own[0]);
                    for i in 1..4 {
                        set_scale(&mut model, chain[i], own[i] / own[i - 1]);
                    }
                }
            }
            draw.model_part(&model, &sprite, tint)
        };
        // `LayerMyrmexItem`: from the neck and head (`postRenderArm`), before the jaws.
        if let Some([neck, headbase]) = head
            && let Some((stack, block)) = HELD.lock().ok().and_then(|h| h.get(&entity.id).cloned())
        {
            draw.push();
            part_transform(draw, &neck);
            part_transform(draw, &headbase);
            draw.translate([0.0, 0.3, -1.6]);
            if block {
                draw.translate([0.0, 0.0, 0.2]);
            } else {
                draw.translate([0.0, 0.2, 0.3]);
            }
            draw.rotate_about([1.0, 0.0, 0.0], 160.0, [0.0; 3]);
            draw.rotate_about([0.0, 1.0, 0.0], 180.0, [0.0; 3]);
            draw.item(&stack, ItemDisplayContext::Fixed, None, entity.id as i32);
            draw.pop();
        }
        draw.pop();
        if !drawn {
            return Err(format!("myrmex texture {sprite} is missing"));
        }
        Ok(())
    }
}

/// `ModelPart.translateAndRotate` of one posed part: to its pivot, then its turns (z, y, x).
fn part_transform(draw: &mut dyn BlockEntityDrawContext, p: &Pose) {
    draw.translate([p[0] / 16.0, p[1] / 16.0, p[2] / 16.0]);
    if p[5] != 0.0 {
        draw.rotate_about([0.0, 0.0, 1.0], p[5].to_degrees(), [0.0; 3]);
    }
    if p[4] != 0.0 {
        draw.rotate_about([0.0, 1.0, 0.0], p[4].to_degrees(), [0.0; 3]);
    }
    if p[3] != 0.0 {
        draw.rotate_about([1.0, 0.0, 0.0], p[3].to_degrees(), [0.0; 3]);
    }
}

/// `RenderMyrmexEgg`: the dragon egg's model in the myrmex egg's skin, still.
pub struct EggRenderer {
    model: Mutex<ModelPart>,
}

impl EggRenderer {
    pub fn new() -> Self {
        EggRenderer { model: Mutex::new(tabula::build(&crate::dragon::egg::EGG_PARTS, &crate::dragon::egg::EGG_POSE, 64, 32)) }
    }
}

impl Default for EggRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl EntityRenderer for EggRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let data = crate::creature::seen(entity.id).unwrap_or_default();
        let sprite = format!("iceandfire:entity/myrmex/myrmex_{}_egg", if data.variant == 1 { "jungle" } else { "desert" });
        let body = entity.living.map(|l| l.body_rot).unwrap_or(0.0);
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - body, [0.0; 3]);
        draw.scale([-1.0, -1.0, 1.0]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "myrmex egg lock poisoned".to_string())?;
            tabula::apply(&mut model, &crate::dragon::egg::EGG_POSE);
            draw.model_part(&model, &sprite, 0xFFFFFF)
        };
        draw.pop();
        if !drawn {
            return Err(format!("myrmex egg texture {sprite} is missing"));
        }
        Ok(())
    }
}
