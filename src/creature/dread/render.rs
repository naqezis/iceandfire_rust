//! How the dread mobs look (`RenderDreadLich`, `RenderDreadThrall`, `RenderDreadGhoul`,
//! `RenderDreadBeast`, `RenderDreadScuttler` and their models): Ice and Fire's models posed as
//! their `setupAnim` poses them, their skins with glowing eyes over them
//! (`LayerGenericGlowing`), what the lich and thrall hold (`ItemInHandLayer`, hidden while they
//! rise from the ground) and a thrall's armour (`LayerBipedArmorMultiple`).
use super::{anim_id, anim_length, SWING_TICKS};
use crate::anim::{Anim, Keyframe};
use crate::creature::{seen, CreatureData};
use crate::models::{
    dread_beast, dread_beast_anim, dread_ghoul, dread_ghoul_anim, dread_knight, dread_lich, dread_lich_anim,
    dread_scuttler, dread_scuttler_anim, dread_thrall, dread_thrall_anim, dread_thrall_armor, dread_thrall_legs,
};
use crate::tabula::{self, PartDef, Pose};
use mod_api::{
    BlockEntityDrawContext, ClientHost, EntityRenderState, EntityRenderer, ItemDisplayContext, ItemStack, ModelPart,
};
use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::{LazyLock, Mutex};

/// The stacks a dread mob may be drawn holding (`super::held`), made once the client knows its
/// items.
static HELD: LazyLock<Mutex<HashMap<u8, ItemStack>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// The dread knight's shield, as the clients draw it.
static SHIELD_STACK: LazyLock<Mutex<Option<ItemStack>>> = LazyLock::new(|| Mutex::new(None));

/// The dread horse's model (`HorseModel` on `ModelLayers.HORSE`, unscaled as Ice and Fire draws
/// it: in this version the skeleton horse's layer), baked once the client can.
static HORSE_MODEL: LazyLock<Mutex<Option<ModelPart>>> = LazyLock::new(|| Mutex::new(None));

/// Each client tick: the stacks the dread mobs are drawn holding, and the horse's model, once.
pub fn client_tick(host: &mut dyn ClientHost) {
    {
        let mut horse = HORSE_MODEL.lock().unwrap_or_else(|p| p.into_inner());
        if horse.is_none() {
            *horse = host.bake_layer("minecraft:skeleton_horse#main");
        }
    }
    let mut held = HELD.lock().unwrap_or_else(|p| p.into_inner());
    if !held.is_empty() {
        return;
    }
    *SHIELD_STACK.lock().unwrap_or_else(|p| p.into_inner()) = super::knight_shield(&*host);
    for code in [super::held::DREAD_SWORD, super::held::LICH_STAFF, super::held::KNIGHT_SWORD] {
        let Some(id) = super::held::item(code).and_then(|i| mod_api::Identifier::parse(i).ok()) else { continue };
        if let Some(stack) = host.item_key(&id).and_then(|k| ItemStack::new(k, 1)) {
            held.insert(code, stack);
        }
    }
}

/// An animation's tick at the frame, if it plays now.
fn playing(data: &CreatureData, id: u8, now: (i64, f32)) -> Option<f32> {
    let t = crate::creature::elapsed(now.0, data.anim_at, now.1);
    (data.anim & 15 == id && t >= 0.0 && t < anim_length(id) as f32).then_some(t)
}

/// The parts `ModelBipedBase` poses, by index in a model's table.
struct Biped {
    body: usize,
    head: usize,
    arm_right: usize,
    arm_left: usize,
    leg_right: usize,
    leg_left: usize,
}

const LICH_BIPED: Biped = Biped {
    body: dread_lich::BODY,
    head: dread_lich::HEAD,
    arm_right: dread_lich::ARMRIGHT,
    arm_left: dread_lich::ARMLEFT,
    leg_right: dread_lich::LEGRIGHT,
    leg_left: dread_lich::LEGLEFT,
};

const KNIGHT_BIPED: Biped = Biped {
    body: dread_knight::BODY,
    head: dread_knight::HEAD,
    arm_right: dread_knight::ARMRIGHT,
    arm_left: dread_knight::ARMLEFT,
    leg_right: dread_knight::LEGRIGHT,
    leg_left: dread_knight::LEGLEFT,
};

const THRALL_BIPED: Biped = Biped {
    body: dread_thrall::BODY,
    head: dread_thrall::HEAD,
    arm_right: dread_thrall::ARMRIGHT,
    arm_left: dread_thrall::ARMLEFT,
    leg_right: dread_thrall::LEGRIGHT,
    leg_left: dread_thrall::LEGLEFT,
};

/// What a frame's pose is made of.
struct Frame {
    walk: f32,
    amount: f32,
    age: f32,
    yaw: f32,
    pitch: f32,
    /// The arm's swing, 0 to 1 (`attackTime`), 0 for none.
    attack: f32,
    /// `ANIMATION_SPAWN`'s tick, if it rises now.
    spawn: Option<f32>,
    /// Riding (`isPassenger`).
    riding: bool,
    /// Left-handed: the swing and the held item are the left arm's (`getMainHand`).
    left: bool,
}

fn frame_copy(f: &Frame) -> Frame {
    Frame { walk: f.walk, amount: f.amount, age: f.age, yaw: f.yaw, pitch: f.pitch, attack: f.attack, spawn: f.spawn, riding: f.riding, left: f.left }
}

/// `ModelBipedBase.setupAnim` with `ModelDreadBase`'s rising (its keyframes and its arms' flailing
/// in the first 30 ticks).
fn biped_pose(rest: &[Pose], b: &Biped, spawn_frames: &[Keyframe], f: &Frame) -> Vec<Pose> {
    let mut a = Anim::new(rest);
    if let Some(t) = f.spawn {
        a.keyframes(spawn_frames, t);
    }
    a.face_target(f.yaw, f.pitch, 1.0, &[b.head]);
    let (w, amt) = (f.walk, f.amount);
    a.pose[b.arm_right][3] += (w * 0.6662 + PI).cos() * 2.0 * amt * 0.5;
    a.pose[b.arm_left][3] += (w * 0.6662).cos() * 2.0 * amt * 0.5;
    a.pose[b.leg_right][3] = (w * 0.6662).cos() * 1.4 * amt;
    a.pose[b.leg_left][3] = (w * 0.6662 + PI).cos() * 1.4 * amt;
    for leg in [b.leg_right, b.leg_left] {
        a.pose[leg][4] = 0.0;
        a.pose[leg][5] = 0.0;
    }
    if f.riding {
        // Seated: arms forward, legs out to the sides.
        a.pose[b.arm_right][3] -= PI / 5.0;
        a.pose[b.arm_left][3] -= PI / 5.0;
        a.pose[b.leg_right][3] = -1.413_716_7;
        a.pose[b.leg_right][4] = PI / 10.0;
        a.pose[b.leg_right][5] = 0.078_539_82;
        a.pose[b.leg_left][3] = -1.413_716_7;
        a.pose[b.leg_left][4] = -PI / 10.0;
        a.pose[b.leg_left][5] = -0.078_539_82;
    }
    if f.attack > 0.0 {
        // Its main arm swings, the right one unless it is left-handed.
        let main = if f.left { b.arm_left } else { b.arm_right };
        let mut body_y = (f.attack.sqrt() * PI * 2.0).sin() * 0.2;
        if f.left {
            body_y = -body_y;
        }
        a.pose[b.body][4] = body_y;
        a.pose[b.arm_right][2] = body_y.sin() * 5.0;
        a.pose[b.arm_right][0] = -body_y.cos() * 5.0;
        a.pose[b.arm_left][2] = -body_y.sin() * 5.0;
        a.pose[b.arm_left][0] = body_y.cos() * 5.0;
        a.pose[b.arm_right][4] += body_y;
        a.pose[b.arm_left][4] += body_y;
        a.pose[b.arm_left][3] += a.pose[b.body][3];
        let mut f1 = 1.0 - f.attack;
        f1 *= f1;
        f1 *= f1;
        f1 = 1.0 - f1;
        let f2 = (f1 * PI).sin();
        let f3 = (f.attack * PI).sin() * -(a.pose[b.head][3] - 0.7) * 0.75;
        a.pose[main][3] -= f2 * 1.2 + f3;
        a.pose[main][4] += body_y * 2.0;
        a.pose[main][5] += (f.attack * PI).sin() * -0.4;
    }
    // Not sneaking.
    a.pose[b.body][3] = 0.0;
    a.pose[b.leg_right][2] = 0.1;
    a.pose[b.leg_left][2] = 0.1;
    a.pose[b.leg_right][1] = 12.0;
    a.pose[b.leg_left][1] = 12.0;
    a.pose[b.head][1] = 0.0;
    // Its arms sway as it breathes.
    a.pose[b.arm_right][5] += (f.age * 0.09).cos() * 0.05 + 0.05;
    a.pose[b.arm_left][5] -= (f.age * 0.09).cos() * 0.05 + 0.05;
    a.pose[b.arm_right][3] += (f.age * 0.067).sin() * 0.05;
    a.pose[b.arm_left][3] -= (f.age * 0.067).sin() * 0.05;
    // `setRotationAnglesSpawn`: flailing up out of the ground, in whole ticks (`tickCount`).
    if f.spawn.is_some_and(|t| t < 30.0) {
        let tc = f.age.floor();
        a.flap(b.arm_right, 0.5, 0.5, false, 2.0, -0.7, tc, 1.0);
        a.flap(b.arm_left, 0.5, 0.5, true, 2.0, -0.7, tc, 1.0);
        a.walk(b.arm_right, 0.5, 0.5, true, 1.0, 0.0, tc, 1.0);
        a.walk(b.arm_left, 0.5, 0.5, true, 1.0, 0.0, tc, 1.0);
    }
    a.pose
}

/// `ModelDreadGhoul.setupAnim`: its own walk and claws (no `ModelBipedBase` pose; its head's
/// turn to the look is undone by `animate`'s reset).
fn ghoul_pose(f: &Frame, slash: Option<f32>) -> Vec<Pose> {
    use dread_ghoul::*;
    let mut a = Anim::new(&POSE);
    if let Some(t) = slash {
        a.keyframes(&dread_ghoul_anim::SLASH, t);
    }
    if let Some(t) = f.spawn {
        a.keyframes(&dread_ghoul_anim::SPAWN, t);
    }
    let (sw, si, dw) = (0.6, 0.05, 1.0);
    // Its flailing and idle motion go by whole ticks (`tickCount`).
    let (w, amt, age) = (f.walk, f.amount, f.age.floor());
    if f.spawn.is_some_and(|t| t < 30.0) {
        a.swing(ARMRIGHT, 0.5, 0.5, false, 2.0, -0.7, age, 1.0);
        a.swing(ARMLEFT, 0.5, 0.5, true, 2.0, -0.7, age, 1.0);
        a.flap(ARMRIGHT, 0.5, 0.5, true, 1.0, 0.0, age, 1.0);
        a.flap(ARMLEFT, 0.5, 0.5, true, 1.0, 0.0, age, 1.0);
    }
    a.flap(ARMLEFT, si, 0.15, false, 2.0, -0.1, age, 1.0);
    a.flap(ARMRIGHT, si, 0.15, true, 2.0, -0.1, age, 1.0);
    a.walk(HEAD, si, 0.1, true, 1.0, -0.05, age, 1.0);
    a.walk(LEGRIGHT, sw, dw, false, 0.0, 0.0, w, amt);
    a.walk(LEGLEFT, sw, dw, true, 0.0, 0.0, w, amt);
    a.flap(LEGRIGHT, sw, dw * 0.1, true, 3.0, -0.05, w, amt);
    a.flap(LEGLEFT, sw, dw * 0.1, true, 3.0, 0.05, w, amt);
    a.flap(BODY, sw, dw * 0.1, true, 1.0, 0.0, w, amt);
    a.walk(ARMRIGHT, sw, dw, true, -2.0, 0.0, w, amt);
    a.walk(ARMLEFT, sw, dw, false, -2.0, 0.0, w, amt);
    a.flap(ARMRIGHT, sw, dw * 0.8, true, -2.0, -0.1, w, amt);
    a.flap(ARMLEFT, sw, dw * 0.8, true, -2.0, 0.1, w, amt);
    a.flap(HEAD, sw, dw * 0.2, false, 0.0, 0.0, w, amt);
    a.pose
}

/// `ModelDreadBeast.setupAnim`: its neck, jaw, pelt and tail at rest and walking.
fn beast_pose(f: &Frame, bite: Option<f32>) -> Vec<Pose> {
    use dread_beast::*;
    let mut a = Anim::new(&POSE);
    if let Some(t) = bite {
        a.keyframes(&dread_beast_anim::BITE, t);
    }
    if let Some(t) = f.spawn {
        a.keyframes(&dread_beast_anim::SPAWN, t);
    }
    let (sw, si, dw, di) = (0.45, 0.05, 1.0, 0.5);
    let (w, amt, age) = (f.walk, f.amount, f.age);
    let neck = [NECK1, HEADBASE];
    let tail = [TAIL, TAIL2, TAIL3];
    a.chain_wave(&neck, si, di * 0.15, -1.0, age, 1.0);
    a.walk(JAW, si, di * 0.35, true, 1.0, -0.1, age, 1.0);
    for pelt in [PELT, PELT_1, PELT_2, PELT_3, PELT_4] {
        a.walk(pelt, si, di * 0.2, false, 3.0, -0.1, age, 1.0);
    }
    a.chain_swing(&tail, si, di * 0.75, -2.0, age, 1.0);
    a.chain_wave(&tail, si, di * 0.15, 0.0, age, 1.0);
    a.chain_wave(&neck, sw, dw * 0.15, -1.0, w, amt);
    a.chain_wave(&tail, sw, dw * 0.15, 2.0, w, amt);
    a.bob(BODY, sw, dw * 1.15, false, w, amt);
    a.walk(BACKLEGR1, sw, dw * -0.75, true, 0.0, 0.0, w, amt);
    a.walk(BACKLEGL1, sw, dw * -0.75, true, 0.0, 0.0, w, amt);
    a.walk(BACKLEGR2, sw, dw * -0.5, true, 1.0, 0.3, w, amt);
    a.walk(BACKLEGL2, sw, dw * -0.5, true, 1.0, 0.3, w, amt);
    a.walk(LEGR1, sw, dw * -0.75, false, 0.0, 0.0, w, amt);
    a.walk(LEGL1, sw, dw * -0.75, false, 0.0, 0.0, w, amt);
    a.walk(LEGR2, sw, dw * -0.5, false, -1.0, 0.3, w, amt);
    a.walk(LEGL2, sw, dw * -0.5, false, -1.0, 0.3, w, amt);
    // Its tail lifts as it walks, never above twenty degrees down.
    a.pose[TAIL][3] = (-0.9560913642424937 + amt).min((-20.0f32).to_radians());
    a.pose
}

/// `ModelDreadScuttler.setupAnim`: its body, neck and palps at rest, its six legs walking (and
/// scrabbling while it climbs out of the ground).
fn scuttler_pose(f: &Frame, bite: Option<f32>) -> Vec<Pose> {
    use dread_scuttler::*;
    let mut a = Anim::new(&POSE);
    if let Some(t) = bite {
        a.keyframes(&dread_scuttler_anim::BITE, t);
    }
    if let Some(t) = f.spawn {
        a.keyframes(&dread_scuttler_anim::SPAWN, t);
    }
    let (si, di, sw, dw) = (0.05, 0.5, 0.9, 0.3);
    let age = f.age;
    a.chain_wave(&[BODY4, BODY5, TAIL1, TAIL2], si, di * 0.25, 0.0, age, 1.0);
    a.chain_wave(&[NECK1, HEADBASE], si, di * -0.15, 2.0, age, 1.0);
    a.swing(PALPTOPR1, si * 2.0, di * -0.5, false, 1.0, 0.2, age, 1.0);
    a.swing(PALPTOPL1, si * 2.0, di * -0.5, true, 1.0, 0.2, age, 1.0);
    a.walk(PALPTOPR1, si * 2.0, di * -0.5, true, 1.0, 0.2, age, 1.0);
    a.walk(PALPTOPL1, si * 2.0, di * -0.5, true, 1.0, 0.2, age, 1.0);
    a.walk(PALPMIDR1, si * 2.0, di * -0.5, true, 1.0, 0.2, age, 1.0);
    a.walk(PALPMIDL1, si * 2.0, di * -0.5, true, 1.0, 0.2, age, 1.0);
    let (w, amt) = if f.spawn.is_some_and(|t| t < 39.0) { (age, 1.0) } else { (f.walk, f.amount) };
    let mut leg = |parts: [usize; 3], reverse: bool, offset: f32, weight: f32| {
        a.flap(parts[0], sw, dw * 0.4, reverse, offset, weight * 0.2, w, amt);
        a.flap(parts[1], sw, dw * 2.0, reverse, offset, weight * -0.4, w, amt);
        a.flap(parts[1], sw, -dw * 1.2, reverse, offset, weight * 0.5, w, amt);
        a.walk(parts[0], sw, dw, reverse, offset, 0.0, w, amt);
    };
    leg([LEGTOPR1, LEGMIDR1_2, LEGBOTTOMR1], false, 0.0, 1.0);
    leg([LEGTOPR3, LEGMIDR3, LEGBOTTOMR3], false, 0.0, 1.0);
    leg([LEGTOPR2, LEGMIDR2, LEGBOTTOMR2], true, 0.0, 1.0);
    leg([LEGTOPR1_1, LEGMIDR1_1, LEGBOTTOMR1_1], false, 1.0, -1.0);
    leg([LEGTOPR3_1, LEGMIDR3_1, LEGBOTTOMR3_1], false, 1.0, -1.0);
    leg([LEGTOPR2_1, LEGMIDR2_1, LEGBOTTOMR2_1], true, 1.0, -1.0);
    a.pose
}

/// Which dread mob a renderer draws.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Lich,
    Thrall,
    Ghoul,
    Beast,
    Scuttler,
    Knight,
}

pub struct DreadRenderer {
    kind: Kind,
    model: Mutex<ModelPart>,
    /// A thrall's armour: its legs' model (`ModelDreadThrall(0.5F, true)`) and the rest's
    /// (`ModelDreadThrall(1.0F, true)`).
    armour: Option<(Mutex<ModelPart>, Mutex<ModelPart>)>,
}

fn build(parts: &[PartDef], pose: &[Pose], tex: [u32; 2]) -> ModelPart {
    tabula::build(parts, pose, tex[0], tex[1])
}

impl DreadRenderer {
    pub fn lich() -> Self {
        DreadRenderer { kind: Kind::Lich, model: Mutex::new(build(&dread_lich::PARTS, &dread_lich::POSE, dread_lich::TEX)), armour: None }
    }

    pub fn knight() -> Self {
        DreadRenderer { kind: Kind::Knight, model: Mutex::new(build(&dread_knight::PARTS, &dread_knight::POSE, dread_knight::TEX)), armour: None }
    }

    pub fn ghoul() -> Self {
        DreadRenderer { kind: Kind::Ghoul, model: Mutex::new(build(&dread_ghoul::PARTS, &dread_ghoul::POSE, dread_ghoul::TEX)), armour: None }
    }

    pub fn beast() -> Self {
        DreadRenderer { kind: Kind::Beast, model: Mutex::new(build(&dread_beast::PARTS, &dread_beast::POSE, dread_beast::TEX)), armour: None }
    }

    pub fn scuttler() -> Self {
        DreadRenderer {
            kind: Kind::Scuttler,
            model: Mutex::new(build(&dread_scuttler::PARTS, &dread_scuttler::POSE, dread_scuttler::TEX)),
            armour: None,
        }
    }

    pub fn thrall() -> Self {
        DreadRenderer {
            kind: Kind::Thrall,
            model: Mutex::new(build(&dread_thrall::PARTS, &dread_thrall::POSE, dread_thrall::TEX)),
            armour: Some((
                Mutex::new(build(&dread_thrall_legs::PARTS, &dread_thrall_legs::POSE, dread_thrall_legs::TEX)),
                Mutex::new(build(&dread_thrall_armor::PARTS, &dread_thrall_armor::POSE, dread_thrall_armor::TEX)),
            )),
        }
    }
}

/// Sets each part's `skip_draw` from `skip`, in the table's pre-order: a skipped part draws only
/// what hangs from it (`HideableModelRenderer.invisible`).
fn skip_parts(root: &mut ModelPart, skip: &[bool]) {
    fn walk(part: &mut ModelPart, skip: &[bool], next: &mut usize) {
        part.skip_draw = skip.get(*next).copied().unwrap_or(false);
        *next += 1;
        for (_, child) in part.children_mut() {
            walk(child, skip, next);
        }
    }
    let mut next = 0;
    for (_, child) in root.children_mut() {
        walk(child, skip, &mut next);
    }
}

/// `ModelPart.translateAndRotate` of one part: to its pivot, turned about z, y, then x.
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

impl EntityRenderer for DreadRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(living) = entity.living else { return Ok(()) };
        let data = seen(entity.id).unwrap_or_default();
        let hand = HELD.lock().ok().and_then(|h| h.get(&data.command).cloned());
        let armour = [0, 1, 2, 3].map(|i| data.gear & (1 << i) != 0);
        let now = (draw.game_time(), entity.partial);
        let swing = crate::creature::elapsed(now.0, data.until, now.1) / SWING_TICKS as f32;
        let frame = Frame {
            walk: living.walk_animation_pos,
            amount: living.walk_animation_speed,
            age: entity.age,
            yaw: living.y_rot,
            pitch: living.x_rot,
            attack: if data.until > 0 && (0.0..1.0).contains(&swing) { swing } else { 0.0 },
            spawn: playing(&data, anim_id::SPAWN, now),
            riding: data.has(crate::creature::flag::RIDING),
            left: data.has(crate::creature::flag::LEFT_HANDED),
        };
        let (pose, skin, eyes, scale) = match self.kind {
            Kind::Lich => {
                let mut pose = biped_pose(&dread_lich::POSE, &LICH_BIPED, &dread_lich_anim::SPAWN, &frame);
                if playing(&data, anim_id::SUMMON, now).is_some() {
                    // `ANIMATION_SUMMON`: both arms raised, swaying.
                    use dread_lich::{ARMLEFT, ARMRIGHT};
                    pose[ARMRIGHT][2] = 0.0;
                    pose[ARMRIGHT][0] = -5.0;
                    pose[ARMLEFT][2] = 0.0;
                    pose[ARMLEFT][0] = 5.0;
                    pose[ARMRIGHT][3] = (entity.age * 0.6662).cos() * 0.25;
                    pose[ARMLEFT][3] = (entity.age * 0.6662).cos() * 0.25;
                    pose[ARMRIGHT][5] = 2.3561945;
                    pose[ARMLEFT][5] = -2.3561945;
                    pose[ARMRIGHT][4] = 0.0;
                    pose[ARMLEFT][4] = 0.0;
                }
                let skin = format!("iceandfire:entity/dread/dread_lich_{}", (data.variant as usize).min(4));
                (pose, skin, "iceandfire:entity/dread/dread_lich_eyes", 0.95)
            }
            Kind::Thrall => {
                // `ModelDreadThrall.setupAnim`: its body rocks as it walks.
                let mut a = Anim::new(&dread_thrall::POSE);
                a.pose = biped_pose(&dread_thrall::POSE, &THRALL_BIPED, &dread_thrall_anim::SPAWN, &frame);
                a.flap(dread_thrall::BODY, 0.5, 0.15, false, 1.0, 0.0, frame.walk, frame.amount);
                (a.pose, "iceandfire:entity/dread/dread_thrall".to_string(), "iceandfire:entity/dread/dread_thrall_eyes", 0.95)
            }
            Kind::Ghoul => {
                // Its mouth shut, half open or gaping as it screams (`getScreamStage`).
                let mouth = ["closed", "mid", "open"][(data.count as usize).min(2)];
                let skin = format!("iceandfire:entity/dread/dread_ghoul_{mouth}_{}", (data.variant as usize).min(2) + 1);
                (ghoul_pose(&frame, playing(&data, anim_id::SLASH, now)), skin, "iceandfire:entity/dread/dread_ghoul_eyes", 1.0)
            }
            Kind::Beast => {
                let skin = format!("iceandfire:entity/dread/dread_beast_{}", if data.variant == 1 { 2 } else { 1 });
                (beast_pose(&frame, playing(&data, anim_id::BITE, now)), skin, "iceandfire:entity/dread/dread_beast_eyes", living.scale)
            }
            Kind::Knight => {
                // `ModelDreadKnight`: the biped's pose, without the rising (its `animate` and
                // `setRotationAnglesSpawn` do nothing).
                let still = Frame { spawn: None, ..frame_copy(&frame) };
                let skin = format!("iceandfire:entity/dread/dread_knight_{}", (data.variant as usize).min(2) + 1);
                (biped_pose(&dread_knight::POSE, &KNIGHT_BIPED, &[], &still), skin, "iceandfire:entity/dread/dread_knight_eyes", 0.95)
            }
            Kind::Scuttler => (
                scuttler_pose(&frame, playing(&data, anim_id::BITE, now)),
                "iceandfire:entity/dread/dread_scuttler".to_string(),
                "iceandfire:entity/dread/dread_scuttler_eyes",
                living.scale,
            ),
        };
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        let light = draw.light();
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if living.death_time > 0.0 {
            // LivingEntityRenderer.setupRotations: it tips over as it dies.
            let f = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.scale([scale, scale, scale]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "dread model lock poisoned".to_string())?;
            tabula::apply(&mut model, &pose);
            let drawn = draw.model_part(&model, &skin, tint);
            draw.set_light(0xF0F0);
            draw.model_part(&model, eyes, 0xFFFFFF);
            draw.set_light(light);
            drawn
        };
        // A thrall's chainmail, drawn with its own armour's skins whatever piece it is.
        if let Some((legs, outer)) = &self.armour {
            let chest = format!("iceandfire:entity/dread/thrall_chest_{}", (data.variant as usize).min(7) + 1);
            // Head, chest, legs, feet: the parts each slot shows (body, head, headware, arms, legs).
            const SHOWN: [[bool; 7]; 4] = [
                [false, true, true, false, false, false, false],
                [true, false, false, true, true, false, false],
                [true, false, false, false, false, true, true],
                [false, false, false, false, false, true, true],
            ];
            for slot in [1usize, 2, 3, 0] {
                if !armour[slot] {
                    continue;
                }
                let lock = if slot == 2 { legs } else { outer };
                let mut model = lock.lock().map_err(|_| "thrall armour lock poisoned".to_string())?;
                tabula::apply(&mut model, &pose);
                let skip: Vec<bool> = SHOWN[slot].iter().map(|s| !s).collect();
                skip_parts(&mut model, &skip);
                let sprite = if slot == 2 { "iceandfire:entity/dread/thrall_legs" } else { chest.as_str() };
                draw.model_part(&model, sprite, tint);
            }
        }
        // What it holds, in its right hand, but not while it is still coming up (a knight's are
        // never hidden); a knight's shield in its left.
        let hidden = self.kind != Kind::Knight && frame.spawn.is_some_and(|t| t <= (anim_length(anim_id::SPAWN) - 10) as f32);
        // The main hand's arm, and the other one (`ItemInHandLayer`).
        let left = frame.left;
        let arm = match self.kind {
            Kind::Lich => Some(if left { dread_lich::ARMLEFT } else { dread_lich::ARMRIGHT }),
            Kind::Thrall => Some(if left { dread_thrall::ARMLEFT } else { dread_thrall::ARMRIGHT }),
            Kind::Knight => Some(if left { dread_knight::ARMLEFT } else { dread_knight::ARMRIGHT }),
            _ => None,
        };
        let side = if left { -1.0 } else { 1.0 };
        let (main_ctx, off_ctx) = if left {
            (ItemDisplayContext::ThirdPersonLeftHand, ItemDisplayContext::ThirdPersonRightHand)
        } else {
            (ItemDisplayContext::ThirdPersonRightHand, ItemDisplayContext::ThirdPersonLeftHand)
        };
        if self.kind == Kind::Knight
            && data.has(super::SHIELD)
            && let Some(shield) = SHIELD_STACK.lock().ok().and_then(|s| s.clone())
        {
            draw.push();
            part_transform(draw, &pose[if left { dread_knight::ARMRIGHT } else { dread_knight::ARMLEFT }]);
            draw.rotate_about([1.0, 0.0, 0.0], -90.0, [0.0; 3]);
            draw.rotate_about([0.0, 1.0, 0.0], 180.0, [0.0; 3]);
            draw.translate([-side / 16.0, 0.125, -0.625]);
            draw.item(&shield, off_ctx, None, entity.id as i32);
            draw.pop();
        }
        if !hidden
            && let (Some(arm), Some(stack)) = (arm, hand.as_ref())
        {
            draw.push();
            part_transform(draw, &pose[arm]);
            draw.rotate_about([1.0, 0.0, 0.0], -90.0, [0.0; 3]);
            draw.rotate_about([0.0, 1.0, 0.0], 180.0, [0.0; 3]);
            draw.translate([side / 16.0, 0.125, -0.625]);
            draw.item(stack, main_ctx, None, entity.id as i32);
            draw.pop();
        }
        draw.pop();
        if !drawn {
            return Err(format!("dread texture {skin} is missing"));
        }
        Ok(())
    }
}

/// `RenderDreadHorse`: the horse model (`AbstractEquineModel.setupAnim`) walking, grazing,
/// rearing and swishing its tail, its skin with glowing eyes over it.
pub struct HorseRenderer;

/// What the client keeps of a dread horse: its grazing and rearing eased in tick by tick
/// (`AbstractHorse.tick`'s `eatAnim` and `standAnim`), and its tail's swish (`tailCounter`).
#[derive(Default)]
struct HorseLook {
    tick: i64,
    eat: f32,
    eat_o: f32,
    stand: f32,
    stand_o: f32,
    tail: i32,
    rng: u64,
}

static HORSE_LOOKS: LazyLock<Mutex<HashMap<u32, HorseLook>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// The left front leg's rest place (y, z) in the baked model: rearing lifts both front legs
/// from it.
static FRONT_LEG: std::sync::OnceLock<[f32; 2]> = std::sync::OnceLock::new();

/// One client tick of a horse's animations: they follow its grazing and rearing flags, and one
/// tick in 200 its tail swishes for 8 (`moveTail`, which a client rolls on its own).
fn horse_step(l: &mut HorseLook, eating: bool, standing: bool) {
    l.eat_o = l.eat;
    l.stand_o = l.stand;
    if standing {
        l.eat = 0.0;
        l.eat_o = 0.0;
        l.stand = (l.stand + (1.0 - l.stand) * 0.4 + 0.05).min(1.0);
    } else {
        l.eat = if eating { (l.eat + (1.0 - l.eat) * 0.4 + 0.05).min(1.0) } else { (l.eat - l.eat * 0.4 - 0.05).max(0.0) };
        let s = l.stand;
        l.stand = (s + (0.8 * s * s * s - s) * 0.6 - 0.05).max(0.0);
    }
    l.rng ^= l.rng << 13;
    l.rng ^= l.rng >> 7;
    l.rng ^= l.rng << 17;
    if l.rng % 200 == 0 {
        l.tail = 1;
    }
    if l.tail > 0 {
        l.tail += 1;
        if l.tail > 8 {
            l.tail = 0;
        }
    }
}

/// `AbstractEquineModel.setupAnim` of a grown horse: `eat` and `stand` from 0 to 1, `tail` while
/// it swishes, `age` its ticks.
fn horse_pose(model: &mut ModelPart, living: &mod_api::LivingRenderState, eat: f32, stand: f32, tail: bool, age: f32) {
    let rest = *FRONT_LEG.get_or_init(|| model.get_child_mut("left_front_leg").map(|p| [p.y, p.z]).unwrap_or([14.0, -10.0]));
    let walk = living.walk_animation_pos;
    let amount = living.walk_animation_speed.min(1.0);
    let turn = living.y_rot.clamp(-20.0, 20.0).to_radians();
    let mut nod = living.x_rot.to_radians();
    if amount > 0.2 {
        nod += (walk * 0.8).cos() * 0.15 * amount;
    }
    let up = 1.0 - stand;
    let idle = 1.0 - stand.max(eat);
    let lerp = |t: f32, a: f32, b: f32| a + (b - a) * t;
    let swing = ((if living.is_in_water { 0.2 } else { 1.0 }) * walk * 0.6662 + PI).cos();
    let front = swing * 0.8 * amount;
    if let Some(head) = model.get_child_mut("head_parts") {
        head.x_rot = stand * (PI / 12.0 + nod) + eat * (2.181_661_6 + age.sin() * 0.05) + idle * (PI / 6.0 + nod);
        head.y_rot = stand * turn + idle * turn;
        // `animateHeadPartsPlacement`: down to the grass, or up and back on its hind legs.
        head.y = 4.0 + lerp(eat, lerp(stand, 0.0, -8.0), 7.0);
        head.z = lerp(stand, -12.0, -4.0);
    }
    if let Some(body) = model.get_child_mut("body") {
        body.x_rot = stand * (-PI / 4.0);
        if let Some(t) = body.get_child_mut("tail") {
            t.x_rot = PI / 6.0 + amount * 0.75;
            t.y = -5.0 + amount;
            t.z = 2.0 + amount * 2.0;
            t.y_rot = if tail { (age * 0.7).cos() } else { 0.0 };
        }
    }
    let bob = (age * 0.6 + PI).cos();
    for (leg, x_rot) in [
        ("left_front_leg", (-PI / 3.0 + bob) * stand + front * up),
        ("right_front_leg", (-PI / 3.0 - bob) * stand - front * up),
    ] {
        if let Some(part) = model.get_child_mut(leg) {
            part.x_rot = x_rot;
            // Both front legs go where the left one is lifted to.
            part.y = rest[0] - 12.0 * stand;
            part.z = rest[1] + 4.0 * stand;
        }
    }
    for (leg, x_rot) in [
        ("left_hind_leg", PI / 12.0 * stand - swing * 0.5 * amount * up),
        ("right_hind_leg", PI / 12.0 * stand + swing * 0.5 * amount * up),
    ] {
        if let Some(part) = model.get_child_mut(leg) {
            part.x_rot = x_rot;
        }
    }
}

impl EntityRenderer for HorseRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(living) = entity.living else { return Ok(()) };
        let mut guard = HORSE_MODEL.lock().map_err(|_| "dread horse model lock poisoned".to_string())?;
        let Some(model) = guard.as_mut() else { return Ok(()) };
        let data = seen(entity.id).unwrap_or_default();
        let (eat, stand, tail) = {
            let tick = entity.age.floor() as i64;
            let mut looks = HORSE_LOOKS.lock().unwrap_or_else(|p| p.into_inner());
            let l = looks.entry(entity.id).or_insert_with(|| HorseLook {
                tick,
                rng: (entity.id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
                ..Default::default()
            });
            for _ in 0..(tick - l.tick).clamp(0, 20) {
                horse_step(l, data.has(crate::creature::flag::GRAZING), data.has(crate::creature::flag::REARING));
            }
            l.tick = tick;
            let p = entity.age - entity.age.floor();
            (l.eat_o + (l.eat - l.eat_o) * p, l.stand_o + (l.stand - l.stand_o) * p, l.tail > 0)
        };
        horse_pose(model, &living, eat, stand, tail, entity.age);
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        let light = draw.light();
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if living.death_time > 0.0 {
            let f = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = draw.model_part(model, "iceandfire:entity/dread/dread_knight_horse", tint);
        draw.set_light(0xF0F0);
        draw.model_part(model, "iceandfire:entity/dread/dread_knight_horse_eyes", 0xFFFFFF);
        draw.set_light(light);
        draw.pop();
        if !drawn {
            return Err("dread horse texture is missing".to_string());
        }
        Ok(())
    }
}
