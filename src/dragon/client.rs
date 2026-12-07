//! Drawing dragons: Ice and Fire's Tabula models, posed as its `DragonTabulaModelAnimator`
//! poses them, with its textures for each colour and stage.
//!
//! A renderer has no `Host`, so the client tick reads every dragon's synced [`DragonData`]
//! and keeps it here with the dragon's animation progress (how far it has turned into its
//! flying, hovering, sitting and sleeping poses), by entity id.
use super::anim::{self, Library};
use crate::anim::Anim;
use super::egg::{self, EggData, EGG};
use super::{flag, DragonData, DragonKind, DRAGON};
use crate::models::{fire_dragon, ice_dragon, lightning_dragon};
use crate::tabula::{self, PartDef, Pose};
use mod_api::{
    AttachmentHolder, AttachmentQueries, BlockEntityDrawContext, ClientHost, EntityRenderState,
    EntityRenderer, ItemDisplayContext, ItemStack, ModelPart,
};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

/// What the client knows of one dragon this tick.
#[derive(Clone)]
struct Seen {
    data: DragonData,
    /// Animation progress, 0 to 1, now and one tick ago: flying, hovering, sitting, sleeping,
    /// breathing, tackling, dead.
    progress: [f32; 7],
    previous: [f32; 7],
    /// Its body's pitch in degrees (from its climb or dive), now and a tick ago.
    pitch: f32,
    previous_pitch: f32,
    last_pos: Option<[f64; 3]>,
    /// The client tick it was last seen on.
    seen: u64,
    /// The banner it carries, made from its data's saved stack.
    banner: Option<ItemStack>,
    /// The one-shot animation the server gave it, its serial, and the ticks since the client saw
    /// it begin; and a speaking animation of the client's own (ticks since it began).
    anim: u8,
    anim_serial: u8,
    anim_tick: u32,
    speak: Option<u32>,
    /// Its turn the tick before (`yBodyRotO`; the client keeps no body turn for it, so its yaw).
    last_yaw: Option<f32>,
    /// `roll_buffer` (`IFChainBuffer`), `turn_buffer` (`ReversedBuffer`), `tail_buffer` (`ChainBuffer`).
    roll: Buffer,
    turn: Buffer,
    tail: Buffer,
}

/// One of a dragon's chain buffers: how far a part leans out of a turn, a tick ago and now
/// (degrees), and how long it has held.
#[derive(Clone, Default)]
struct Buffer {
    var: f32,
    prev: f32,
    timer: i32,
}

impl Buffer {
    /// Back towards nothing by `dec` a tick once it held `hold` ticks beyond `edge`; nothing once
    /// under `dec`.
    fn settle(&mut self, hold: i32, dec: f32, edge: f32) {
        if self.var > edge {
            if self.timer > hold {
                self.var -= dec;
                if self.var.abs() < dec {
                    self.var = 0.0;
                    self.timer = 0;
                }
            } else {
                self.timer += 1;
            }
        } else if self.var < -edge {
            if self.timer > hold {
                self.var += dec;
                if self.var.abs() < dec {
                    self.var = 0.0;
                    self.timer = 0;
                }
            } else {
                self.timer += 1;
            }
        }
    }

    /// `IFChainBuffer.calculateChainFlapBuffer` (`compareDouble` skips a turn of exactly one degree).
    fn flap(&mut self, body: f32, body_o: f32, max: f32, hold: i32, dec: f32, divisor: f32) {
        self.prev = self.var;
        if ((body - body_o) - 1.0).abs() > 0.01 && self.var.abs() < max {
            self.var += ((body_o - body) / divisor).clamp(-max, max);
        }
        self.settle(hold, dec, dec);
    }

    /// `ReversedBuffer.calculateChainSwingBuffer`.
    fn swing(&mut self, body: f32, body_o: f32, max: f32, hold: i32, dec: f32, divisor: f32) {
        self.prev = self.var;
        if body != body_o && self.var.abs() < max {
            self.var += (body_o - body) / divisor;
        }
        self.settle(hold, dec, 0.7 * dec);
    }

    /// Ice and Fire's `ChainBuffer.calculateChainSwingBuffer`: only a turn of under 0.1 of a degree
    /// a tick counts, so in 2.1.13 a dragon's tail hardly swings out of a turn.
    fn tail_swing(&mut self, body: f32, body_o: f32, max: f32, hold: i32, dec: f32, divisor: f32) {
        self.prev = self.var;
        if body != body_o && (body_o - body).abs() < 0.1 && self.var.abs() < max {
            self.var += (body_o - body) / divisor;
        }
        self.settle(hold, dec, 0.7 * dec);
    }

    /// Radians at `partial`.
    fn at(&self, partial: f32) -> f32 {
        (self.prev + (self.var - self.prev) * partial).to_radians()
    }
}

static SEEN: LazyLock<Mutex<HashMap<u32, Seen>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static TICK: Mutex<u64> = Mutex::new(0);
/// The eggs the client sees: their colour and whether they incubate.
static EGGS: LazyLock<Mutex<HashMap<u32, EggData>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// `EntityDragonBase.updatePitch` (`verticalDelta` = the last y less this one): in the air a climb
/// noses it up and a dive down by ten times the drop (not while hovering), within -60 to 40, and
/// it levels out by its plane speed and a degree a tick beyond 2; on the ground it settles by a
/// third a tick. The server keeps it in Ice and Fire and sends it; here the client works it out
/// from the positions it gets, which are the server's.
fn next_pitch(pitch: f32, data: &DragonData, pos: Option<[f64; 3]>, last: Option<[f64; 3]>) -> f32 {
    let mut pitch = pitch;
    let in_air = data.has(flag::FLYING) || data.has(flag::HOVERING);
    if in_air && let (Some(p), Some(l)) = (pos, last) {
        if !data.has(flag::HOVERING) {
            pitch += ((l[1] - p[1]) * 10.0) as f32;
        }
        pitch = pitch.clamp(-60.0, 40.0);
        let plane = (((p[0] - l[0]).abs() + (p[2] - l[2]).abs()) * 6.0) as f32;
        if pitch > 2.0 {
            pitch -= plane * pitch.abs() / 90.0;
        }
        if pitch < -2.0 {
            pitch += plane * pitch.abs() / 90.0;
        }
        if pitch > 2.0 {
            pitch -= 1.0;
        } else if pitch < -2.0 {
            pitch += 1.0;
        }
        pitch
    } else if pitch.abs() < 1.0 {
        0.0
    } else {
        pitch / 1.5
    }
}

fn approach(value: f32, target: f32, step: f32) -> f32 {
    if value < target {
        (value + step).min(target)
    } else {
        (value - step).max(target)
    }
}

/// The dragon makes a sound (its voice or its cry: `playAmbientSound`, `playHurtSound`): it speaks,
/// unless it sleeps or has an animation already. Speaking only shows, so the client starts it.
pub fn speak(id: u32) {
    let mut seen = SEEN.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(s) = seen.get_mut(&id)
        && !s.data.has(flag::SLEEPING)
        && s.anim == anim::NONE
        && s.speak.is_none()
    {
        s.speak = Some(0);
    }
}

/// What the client last read of dragon `id`.
pub fn seen_data(id: u32) -> Option<DragonData> {
    SEEN.lock().ok().and_then(|s| s.get(&id).map(|e| e.data.clone()))
}

/// The dragons the client has read.
pub fn seen_ids() -> Vec<u32> {
    SEEN.lock().map(|s| s.keys().copied().collect()).unwrap_or_default()
}

/// Once a client tick: read the dragons the client tracks and advance their animations.
pub fn client_tick(host: &mut dyn ClientHost) {
    let tick = {
        let mut t = TICK.lock().unwrap_or_else(|p| p.into_inner());
        *t += 1;
        *t
    };
    if let Ok(query) = host.query(&EGG) {
        let mut eggs = EGGS.lock().unwrap_or_else(|p| p.into_inner());
        eggs.clear();
        for row in query.iter().flatten() {
            if let AttachmentHolder::Entity(entity) = row.holder {
                eggs.insert(entity.id(), row.value.clone());
            }
        }
    }
    let Ok(query) = host.query(&DRAGON) else { return };
    let mut rows: Vec<(u32, DragonData)> = Vec::new();
    for row in query.iter().flatten() {
        if let AttachmentHolder::Entity(entity) = row.holder {
            rows.push((entity.id(), row.value.clone()));
        }
    }
    drop(query);
    let positions: Vec<Option<[f64; 3]>> = rows
        .iter()
        .map(|(id, _)| host.entity(*id).and_then(|e| e.position(host)))
        .collect();
    let yaws: Vec<Option<f32>> = rows.iter().map(|(id, _)| host.entity(*id).and_then(|e| e.rotation(host)).map(|r| r[0])).collect();
    let mut seen = SEEN.lock().unwrap_or_else(|p| p.into_inner());
    for (((id, data), pos), yaw) in rows.into_iter().zip(positions).zip(yaws) {
        let entry = seen.entry(id).or_insert_with(|| Seen {
            data: data.clone(),
            // A body seen for the first time lies dead already (`modelDeadProgress` is saved), unless
            // it has just fallen (2).
            progress: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, if data.dead == 1 { 1.0 } else { 0.0 }],
            previous: [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, if data.dead == 1 { 1.0 } else { 0.0 }],
            pitch: 0.0,
            previous_pitch: 0.0,
            last_pos: None,
            seen: tick,
            banner: None,
            anim: 0,
            anim_serial: data.anim_serial,
            anim_tick: 0,
            speak: None,
            last_yaw: None,
            roll: Buffer::default(),
            turn: Buffer::default(),
            tail: Buffer::default(),
        });
        // Its animation: started over when the server's serial changes, counted here, and ended at
        // its length or when the server ends it.
        let kind = host
            .entity(id)
            .and_then(|e| e.kind(&*host))
            .map(|k| k.id(&*host))
            .and_then(|t| DragonKind::of_type(&t))
            .unwrap_or(DragonKind::Fire);
        if data.anim_serial != entry.anim_serial {
            entry.anim_serial = data.anim_serial;
            entry.anim = data.anim;
            entry.anim_tick = 0;
            if data.anim != anim::NONE {
                entry.speak = None;
            }
        } else if entry.anim != anim::NONE {
            entry.anim_tick += 1;
            if data.anim == anim::NONE || entry.anim_tick >= anim::length(kind, entry.anim) {
                entry.anim = anim::NONE;
            }
        }
        if let Some(t) = entry.speak.as_mut() {
            *t += 1;
            if *t >= anim::length(kind, anim::SPEAK) {
                entry.speak = None;
            }
        }
        if entry.banner.is_none() != data.banner.is_none() || data.banner != entry.data.banner {
            entry.banner = data.banner.as_ref().and_then(|nbt| ItemStack::from_nbt(&*host, nbt));
        }
        let targets = [
            data.has(flag::FLYING) as u8 as f32,
            (data.has(flag::FLYING) && data.has(flag::HOVERING)) as u8 as f32,
            data.has(flag::SITTING) as u8 as f32,
            data.has(flag::SLEEPING) as u8 as f32,
            data.has(flag::BREATHING) as u8 as f32,
            data.has(flag::TACKLING) as u8 as f32,
            (data.dead != 0) as u8 as f32,
        ];
        entry.previous = entry.progress;
        for k in 0..7 {
            // Ice and Fire moves each progress by 0.5 of 20 a tick: 40 ticks end to end; the
            // mouth opens faster; the tackle comes by 0.5 of 5 and goes by 1.5 of 5.
            let step = match k {
                4 => 0.25,
                5 if targets[5] > entry.progress[5] => 0.1,
                5 => 0.3,
                // `modelDeadProgress`: 0.5 of 20 a tick.
                6 => 0.025,
                _ => 0.05,
            };
            entry.progress[k] = approach(entry.progress[k], targets[k], step);
        }
        entry.previous_pitch = entry.pitch;
        entry.pitch = next_pitch(entry.pitch, &data, pos, entry.last_pos);
        entry.last_pos = pos;
        // `updateDragonClient`: the buffers, from its turn (the yaw stands in for `yBodyRot`, which
        // follows it while it moves); the roll only off the ground.
        if let (Some(y), Some(last)) = (yaw, entry.last_yaw)
            && data.dead == 0
        {
            entry.turn.swing(y, last, 50.0, 0, 4.0, 1.0);
            entry.tail.tail_swing(y, last, 90.0, 20, 5.0, 1.0);
            if data.has(flag::FLYING) || data.has(flag::HOVERING) {
                entry.roll.flap(y, last, 55.0, 1, 2.0, 0.5);
            }
        }
        entry.last_yaw = yaw;
        entry.data = data;
        entry.seen = tick;
    }
    seen.retain(|_, s| tick.saturating_sub(s.seen) < 40);
}

/// A dragon type's renderer: its baked model, the pose tables, and the texture names.
pub struct DragonRenderer {
    kind: DragonKind,
    poses: &'static [&'static [Pose]],
    ground: usize,
    sitting: usize,
    sleeping: usize,
    hovering: usize,
    flying: usize,
    breath: usize,
    /// `attack_blast_charge3`: the breath's first half.
    charge3: usize,
    /// The parts the breath never turns (`isWing` and the `Finger`s) and the hover never turns
    /// (`isWing` and the `Tail`s).
    breath_spared: Vec<usize>,
    hover_spared: Vec<usize>,
    /// `attack_tackle`.
    tackle: usize,
    /// `dead`.
    dead: usize,
    walk: [usize; 4],
    flight: [usize; 6],
    /// Its one-shot animations' keyframes.
    library: Library,
    /// The parts `DragonTabulaModelAnimator` moves itself.
    rig: Option<Rig>,
    model: Mutex<ModelPart>,
    /// `[variant][stage - 1][sleeping]` sprite ids.
    sprites: Vec<[[String; 2]; 5]>,
    /// `[stage - 1]`: a dead dragon's bones (`EnumDragonTextures` `*SKELETONTEXTURE`).
    skeleton: [String; 5],
    /// `[piece][ordinal - 1]`: the armour sprites (`EnumDragonTextures.Armor`).
    armor: [[String; 8]; 4],
}

macro_rules! renderer_for {
    ($module:ident, $kind:expr) => {{
        static POSES: LazyLock<Vec<&'static [Pose]>> =
            LazyLock::new(|| $module::POSES.iter().map(|p| &p[..]).collect());
        let poses: &'static [&'static [Pose]] = &POSES;
        DragonRenderer::new(
            $kind,
            &$module::PARTS,
            poses,
            $module::TEX_W,
            $module::TEX_H,
            [
                $module::GROUND,
                $module::SITTING,
                $module::SLEEPING,
                $module::HOVERING,
                $module::FLYING,
                $module::ATTACK_STREAM_BREATH,
                $module::ATTACK_TACKLE,
                $module::DEAD,
                $module::ATTACK_BLAST_CHARGE3,
            ],
            [$module::WALK1, $module::WALK2, $module::WALK3, $module::WALK4],
            [
                $module::FLIGHT1,
                $module::FLIGHT2,
                $module::FLIGHT3,
                $module::FLIGHT4,
                $module::FLIGHT5,
                $module::FLIGHT6,
            ],
            anim::Indices {
                bite: [$module::BITE1, $module::BITE2, $module::BITE3],
                grab: [$module::GRAB1, $module::GRAB2, $module::GRAB_SHAKE1, $module::GRAB_SHAKE2, $module::GRAB_SHAKE3],
                tail: [$module::TAIL1, $module::TAIL2, $module::TAIL3],
                wing: [
                    $module::WING_BLAST1,
                    $module::WING_BLAST2,
                    $module::WING_BLAST3,
                    $module::WING_BLAST4,
                    $module::WING_BLAST5,
                    $module::WING_BLAST6,
                    $module::WING_BLAST7,
                ],
                roar: [$module::ROAR1, $module::ROAR2, $module::ROAR3],
                epic: [$module::EPIC_ROAR1, $module::EPIC_ROAR2, $module::EPIC_ROAR3],
                charge: [$module::ATTACK_BLAST_CHARGE1, $module::ATTACK_BLAST_CHARGE2, $module::ATTACK_BLAST_CHARGE3],
            },
        )
    }};
}

/// The three dragon renderers, by entity type id.
pub fn renderers() -> Vec<(&'static str, Arc<dyn EntityRenderer>)> {
    vec![
        (DragonKind::Fire.entity_type(), Arc::new(renderer_for!(fire_dragon, DragonKind::Fire)) as Arc<dyn EntityRenderer>),
        (DragonKind::Ice.entity_type(), Arc::new(renderer_for!(ice_dragon, DragonKind::Ice))),
        (DragonKind::Lightning.entity_type(), Arc::new(renderer_for!(lightning_dragon, DragonKind::Lightning))),
        (egg::EGG_TYPE, Arc::new(EggRenderer::new())),
    ]
}

impl DragonRenderer {
    #[allow(clippy::too_many_arguments)]
    fn new(
        kind: DragonKind,
        parts: &'static [PartDef],
        poses: &'static [&'static [Pose]],
        tex_w: u32,
        tex_h: u32,
        named: [usize; 9],
        walk: [usize; 4],
        flight: [usize; 6],
        indices: anim::Indices,
    ) -> Self {
        let [ground, sitting, sleeping, hovering, flying, breath, tackle, dead, charge3] = named;
        let model = tabula::build(parts, poses[ground], tex_w, tex_h);
        let library = Library::build(parts, poses, ground, &indices);
        let rig = Rig::find(parts);
        let named_like = |word: &str| -> Vec<usize> {
            parts.iter().enumerate().filter(|(_, p)| p.name.contains(word)).map(|(i, _)| i).collect()
        };
        let mut breath_spared: Vec<usize> = library.wings.clone();
        breath_spared.extend(named_like("Finger"));
        let mut hover_spared: Vec<usize> = library.wings.clone();
        hover_spared.extend(named_like("Tail"));
        let folder = kind.texture_folder();
        let sprites = kind
            .variants()
            .iter()
            .map(|v| {
                std::array::from_fn(|stage| {
                    [
                        format!("iceandfire:entity/{folder}/{v}_{}", stage + 1),
                        format!("iceandfire:entity/{folder}/{v}_{}_sleeping", stage + 1),
                    ]
                })
            })
            .collect();
        DragonRenderer {
            kind,
            poses,
            ground,
            sitting,
            sleeping,
            hovering,
            flying,
            breath,
            charge3,
            breath_spared,
            hover_spared,
            tackle,
            dead,
            walk,
            flight,
            library,
            rig,
            model: Mutex::new(model),
            sprites,
            skeleton: std::array::from_fn(|stage| {
                let word = match kind {
                    DragonKind::Fire => "fire",
                    DragonKind::Ice => "ice",
                    DragonKind::Lightning => "lightning",
                };
                format!("iceandfire:entity/{folder}/{word}_skeleton_{}", stage + 1)
            }),
            armor: std::array::from_fn(|piece| {
                std::array::from_fn(|o| format!("iceandfire:entity/{folder}/armor_{}_{}", super::inventory::PARTS[piece], o + 1))
            }),
        }
    }

    /// Interpolates keyframes `frames` at `phase` (one unit a frame, looping).
    fn cycle(&self, frames: &[usize], phase: f32, out: &mut [Pose]) {
        let n = frames.len();
        let phase = phase.rem_euclid(n as f32);
        let k = phase.floor() as usize % n;
        let t = phase - phase.floor();
        let a = self.poses[frames[k]];
        let b = self.poses[frames[(k + 1) % n]];
        for ((o, x), y) in out.iter_mut().zip(a).zip(b) {
            for i in 0..6 {
                o[i] = x[i] + (y[i] - x[i]) * t;
            }
        }
    }

    fn pose(&self, seen: Option<&Seen>, entity: &EntityRenderState) -> Vec<Pose> {
        let mut pose = self.poses[self.ground].to_vec();
        let partial = entity.partial;
        let p = |k: usize| -> f32 {
            seen.map(|s| s.previous[k] + (s.progress[k] - s.previous[k]) * partial)
                .unwrap_or(0.0)
        };
        // A dead dragon only lies down (`setRotationsLoopDeath`): the parts its dead pose turns,
        // and an ice dragon's body lowered to the ground (Ice and Fire's "ugly hack", 0.35 of its
        // 20 a step).
        if seen.is_some_and(|s| s.data.dead != 0) {
            let dead = p(6);
            tabula::blend_changed(&mut pose, self.poses[self.dead], self.poses[self.ground], dead);
            if self.kind == DragonKind::Ice
                && let Some(body) = pose.first_mut()
            {
                body[1] += 7.0 * dead;
            }
            return pose;
        }
        let (fly, hover, sit, sleep, breathe, tackle) = (p(0), p(1), p(2), p(3), p(4), p(5));
        let mut frame = vec![[0.0f32; 6]; pose.len()];
        // Its one-shot animation, and how far into it it is.
        let (anim_now, anim_tick) = match seen {
            Some(s) if s.anim != anim::NONE => (s.anim, s.anim_tick as f32 + partial),
            Some(s) if s.speak.is_some() => (anim::SPEAK, s.speak.unwrap_or(0) as f32 + partial),
            _ => (anim::NONE, 0.0),
        };
        // On the ground: walk cycle, as far as the legs swing. The horns never follow it, and the
        // wings don't during a wing blast or an epic roar (`setRotationsLoop`).
        if let Some(living) = &entity.living {
            let speed = (living.walk_animation_speed * 2.0).min(1.0) * (1.0 - fly);
            if speed > 0.01 {
                self.cycle(&self.walk, living.walk_animation_pos * 0.35, &mut frame);
                for &h in &self.library.horns {
                    frame[h] = pose[h];
                }
                if anim_now == anim::WING_BLAST || anim_now == anim::EPIC_ROAR {
                    for &w in &self.library.wings {
                        frame[w] = pose[w];
                    }
                }
                tabula::blend(&mut pose, &frame, speed);
            }
        }
        // `animate`: the animation's keyframes over the pose (the walk adds to them in Ice and Fire,
        // so they go on after it here, where the walk replaces what it covers).
        if anim_now != anim::NONE {
            self.library.apply(anim_now, anim_tick, &mut pose);
        }
        // Sitting, sleeping, gliding and hovering turn only the parts their poses turn
        // (`!isRotationEqual`), so an animation shows through them on the rest (a sitting dragon's jaw).
        let rest = self.poses[self.ground];
        tabula::blend_changed(&mut pose, self.poses[self.sitting], rest, sit);
        tabula::blend_changed(&mut pose, self.poses[self.sleeping], rest, sleep);
        // In the air: the gliding pose, the hover, and the wing beats over them.
        tabula::blend_changed(&mut pose, self.poses[self.flying], rest, fly * (1.0 - hover));
        // The hover turns neither the wings nor the tail (`!isWing`, no `Tail`).
        if hover > 0.0 {
            let (to, t) = (self.poses[self.hovering], hover.min(1.0));
            for (k, part) in pose.iter_mut().enumerate() {
                if self.hover_spared.contains(&k) || to[k][3..6] == rest[k][3..6] {
                    continue;
                }
                for i in 0..6 {
                    part[i] += (to[k][i] - part[i]) * t;
                }
            }
        }
        // Diving at its target: the parts the tackle turns other than the flying pose does, not
        // the wings.
        if tackle > 0.0 {
            let (to, flying) = (self.poses[self.tackle], self.poses[self.flying]);
            for (k, part) in pose.iter_mut().enumerate() {
                if self.library.wings.contains(&k) || to[k][3..6] == flying[k][3..6] {
                    continue;
                }
                for i in 0..6 {
                    part[i] += (to[k][i] - part[i]) * tackle;
                }
            }
        }
        // The breath (`fireBreathProgress` 0 to 10, here 0 to 1): the parts the stream pose turns,
        // other than the wings and fingers, go to the third blast charge in its first half while it
        // grows, then to the stream in its second.
        if breathe > 0.0 {
            let growing = seen.is_some_and(|s| s.previous[4] <= s.progress[4]);
            let (charge, stream) = (self.poses[self.charge3], self.poses[self.breath]);
            let (first, second) = ((breathe * 2.0).clamp(0.0, 1.0), (breathe * 2.0 - 1.0).clamp(0.0, 1.0));
            for (k, part) in pose.iter_mut().enumerate() {
                if self.breath_spared.contains(&k) || stream[k][3..6] == rest[k][3..6] {
                    continue;
                }
                if growing {
                    for i in 0..6 {
                        part[i] += (charge[k][i] - part[i]) * first;
                    }
                }
                for i in 0..6 {
                    part[i] += (stream[k][i] - part[i]) * second;
                }
            }
        }
        // Off the ground (`!walking`) the flight cycle sets every part it turns other than the flying
        // pose does, outright (`setRotateAngle` with 1), a pose every five ticks (`flightCycle` goes
        // up by 2 of each pose's 10).
        let aloft = seen.is_some_and(|s| s.data.has(flag::FLYING) || s.data.has(flag::HOVERING));
        if aloft || fly > 0.0 || hover > 0.0 {
            self.cycle(&self.flight, entity.age * 0.2, &mut frame);
            let flying = self.poses[self.flying];
            for (k, part) in pose.iter_mut().enumerate() {
                if frame[k][3..6] != flying[k][3..6] {
                    part[3..6].copy_from_slice(&frame[k][3..6]);
                }
            }
        }
        if let (Some(rig), Some(living)) = (&self.rig, &entity.living) {
            let data = seen.map(|s| &s.data);
            let sleeping = data.is_some_and(|d| d.has(flag::SLEEPING));
            let aloft = data.is_some_and(|d| d.has(flag::FLYING) || d.has(flag::HOVERING));
            let breathing = data.is_some_and(|d| d.has(flag::BREATHING));
            let walking = !aloft && fly <= 0.0 && hover <= 0.0;
            pose = rig.move_on(&pose, entity.age, living, walking, sleeping, breathing);
            if let Some(s) = seen {
                let partial = entity.partial;
                let shoulder = super::shoulder::render_offset(entity.id, partial).is_some();
                // The neck turns out of a turn while it breathes fire (`turn_buffer`, reversed).
                if breathing && !shoulder {
                    let a = s.turn.at(partial) / rig.neck.len() as f32;
                    for &k in &rig.neck {
                        pose[k][4] -= a;
                    }
                }
                if !shoulder {
                    let a = s.tail.at(partial) / rig.tail_body.len() as f32;
                    for &k in &rig.tail_body {
                        pose[k][4] += a;
                    }
                }
                // In the air the body rolls into a turn (`roll_buffer`).
                if fly > 0.0 || hover > 0.0 {
                    pose[rig.body][5] += s.roll.at(partial);
                }
            }
        }
        pose
    }
}

/// The parts `DragonTabulaModelAnimator.init` names: neck and head, the tail (with the lower body),
/// the toes, the thighs, the upper arms and the upper body.
struct Rig {
    neck: [usize; 4],
    tail: [usize; 4],
    tail_body: [usize; 5],
    toes_l: [usize; 3],
    toes_r: [usize; 3],
    body: usize,
    thigh_r: usize,
    thigh_l: usize,
    arm_r: usize,
    arm_l: usize,
}

impl Rig {
    fn find(parts: &[PartDef]) -> Option<Rig> {
        let f = |name: &str| parts.iter().position(|p| p.name == name);
        Some(Rig {
            neck: [f("Neck1")?, f("Neck2")?, f("Neck3")?, f("Head")?],
            tail: [f("Tail1")?, f("Tail2")?, f("Tail3")?, f("Tail4")?],
            tail_body: [f("BodyLower")?, f("Tail1")?, f("Tail2")?, f("Tail3")?, f("Tail4")?],
            toes_l: [f("ToeL1")?, f("ToeL2")?, f("ToeL3")?],
            toes_r: [f("ToeR1")?, f("ToeR2")?, f("ToeR3")?],
            body: f("BodyUpper")?,
            thigh_r: f("ThighR")?,
            thigh_l: f("ThighL")?,
            arm_r: f("armR1")?,
            arm_l: f("armL1")?,
        })
    }

    /// `DragonTabulaModelAnimator.setRotationAngles` after its poses: the neck and head turn to
    /// where it looks (`faceTarget`); in the air the body bobs and rocks with the wing beats and the
    /// tail, neck and toes wave; on the ground the walk sways the tail and neck, and at rest they
    /// drift; the body, thighs and arms breathe; breathing fire shakes the neck. The chain buffers
    /// go on after this (`pose`); its leg articulator is left out: the legs keep their poses.
    fn move_on(&self, pose: &[Pose], age: f32, living: &mod_api::LivingRenderState, walking: bool, sleeping: bool, breathing: bool) -> Vec<Pose> {
        let (speed_walk, degree_walk, speed_fly, degree_fly) = (0.2, 0.5, 0.2, 0.5);
        let speed_idle = if sleeping { 0.025 } else { 0.05 };
        let degree_idle = if sleeping { 0.25 } else { 0.5 };
        let (limb, amount) = (living.walk_animation_pos, living.walk_animation_speed);
        let mut a = Anim::new(pose);
        a.face_target(living.y_rot, living.x_rot, 2.0, &self.neck);
        if !walking {
            a.bob(self.body, -speed_fly, degree_fly * 5.0, false, age, 1.0);
            a.walk(self.body, -speed_fly, degree_fly * 0.1, false, 0.0, 0.0, age, 1.0);
            a.chain_wave(&self.tail_body, speed_fly, degree_fly * -0.1, 0.0, age, 1.0);
            a.chain_wave(&self.neck, speed_fly, degree_fly * 0.2, -4.0, age, 1.0);
            a.chain_wave(&self.toes_l, speed_fly, degree_fly * 0.2, -2.0, age, 1.0);
            a.chain_wave(&self.toes_r, speed_fly, degree_fly * 0.2, -2.0, age, 1.0);
            a.walk(self.thigh_r, -speed_fly, degree_fly * 0.1, false, 0.0, 0.0, age, 1.0);
            a.walk(self.thigh_l, -speed_fly, degree_fly * 0.1, true, 0.0, 0.0, age, 1.0);
        } else {
            a.bob(self.body, speed_walk * 2.0, degree_walk * 1.7, false, limb, amount);
            a.bob(self.thigh_r, speed_walk, degree_walk * 1.7, false, limb, amount);
            a.bob(self.thigh_l, speed_walk, degree_walk * 1.7, false, limb, amount);
            a.chain_swing(&self.tail, speed_walk, degree_walk * 0.25, -2.0, limb, amount);
            a.chain_wave(&self.tail, speed_walk, degree_walk * 0.15, 2.0, limb, amount);
            a.chain_swing(&self.neck, speed_walk, degree_walk * 0.15, 2.0, limb, amount);
            a.chain_wave(&self.neck, speed_walk, degree_walk * 0.05, -2.0, limb, amount);
            a.chain_swing(&self.tail, speed_idle, degree_idle * 0.25, -2.0, age, 1.0);
            a.chain_wave(&self.tail, speed_idle, degree_idle * 0.15, -2.0, age, 1.0);
            a.chain_wave(&self.neck, speed_idle, degree_idle * -0.15, -3.0, age, 1.0);
            a.walk(self.neck[0], speed_idle, degree_idle * 0.05, false, 0.0, 0.0, age, 1.0);
        }
        a.bob(self.body, speed_idle, degree_idle * 1.3, false, age, 1.0);
        a.bob(self.thigh_r, speed_idle, -degree_idle * 1.3, false, age, 1.0);
        a.bob(self.thigh_l, speed_idle, -degree_idle * 1.3, false, age, 1.0);
        a.bob(self.arm_r, speed_idle, -degree_idle * 1.3, false, age, 1.0);
        a.bob(self.arm_l, speed_idle, -degree_idle * 1.3, false, age, 1.0);
        if breathing {
            let (speed_shake, degree_shake) = (0.7, 0.1);
            a.chain_flap(&self.neck, speed_shake, degree_shake, 2.0, age, 1.0);
            a.chain_swing(&self.neck, speed_shake * 0.65, degree_shake * 0.1, 1.0, age, 1.0);
        }
        a.pose
    }
}

impl EntityRenderer for DragonRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        // Its death runs on a body the client doesn't draw: the one left lying is a copy (`corpse`).
        if entity.living.as_ref().is_some_and(|l| l.death_time > 0.0) {
            return Ok(());
        }
        let seen = SEEN.lock().ok().and_then(|s| s.get(&entity.id).cloned());
        let data = seen.as_ref().map(|s| s.data.clone());
        let (variant, stage, size, sleeping) = match &data {
            Some(d) if d.ready != 0 => (d.variant as usize, d.stage() as usize, d.render_size(), d.has(flag::SLEEPING)),
            // Not synced yet: a young adult red.
            _ => (0, 3, 9.0, false),
        };
        let pitch = seen
            .as_ref()
            .map(|s| s.previous_pitch + (s.pitch - s.previous_pitch) * entity.partial)
            .unwrap_or(0.0);
        let pose = self.pose(seen.as_ref(), entity);
        let mut body = entity.living.as_ref().map(|l| l.body_rot).unwrap_or(entity.yaw);
        // A body shuts its eyes; half harvested it is bones (`getFireDragonTextures` with
        // `isModelDead`).
        let dead = data.as_ref().is_some_and(|d| d.dead != 0);
        let bones = data.as_ref().is_some_and(super::corpse::skeletal);
        let sprite = if bones {
            &self.skeleton[stage.clamp(1, 5) - 1]
        } else {
            &self.sprites[variant.min(self.sprites.len() - 1)][(stage.clamp(1, 5)) - 1][(sleeping || dead) as usize]
        };

        draw.push();
        // On a shoulder: drawn at its place on the carrier as he is drawn, facing his look.
        if let Some((offset, yaw)) = super::shoulder::render_offset(entity.id, entity.partial) {
            draw.translate([offset[0] as f32, offset[1] as f32, offset[2] as f32]);
            body = yaw;
        }
        // LivingEntityRenderer: turn with the body, flip into the model's frame.
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - body, [0.0; 3]);
        draw.scale([-1.0, -1.0, 1.0]);
        // RenderDragonBase.scale: the dragon's pitch, then its size.
        draw.rotate_about([1.0, 0.0, 0.0], pitch, [0.0; 3]);
        let s = size / 3.0;
        draw.scale([s, s, s]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "dragon model lock poisoned".to_string())?;
            tabula::apply(&mut model, &pose);
            let drawn = draw.model_part(&model, sprite, 0xFFFFFF);
            // Its armour, the whole model again in each piece's texture (`LayerDragonArmor`).
            if let Some(d) = &data {
                for (piece, &o) in d.armor.iter().enumerate() {
                    if (1..=8).contains(&o) {
                        let _ = draw.model_part(&model, &self.armor[piece][o as usize - 1], 0xFFFFFF);
                    }
                }
            }
            drawn
        };
        // Its banner, hung from its upper body (`LayerDragonBanner`): that part's pivot and
        // turn, then the layer's own offset, upside down, at a dragon-sized item's scale.
        if let Some(banner) = seen.as_ref().and_then(|s| s.banner.as_ref()) {
            let p = pose[0];
            draw.push();
            draw.translate([p[0] / 16.0, p[1] / 16.0, p[2] / 16.0]);
            draw.rotate_about([0.0, 0.0, 1.0], p[5].to_degrees(), [0.0; 3]);
            draw.rotate_about([0.0, 1.0, 0.0], p[4].to_degrees(), [0.0; 3]);
            draw.rotate_about([1.0, 0.0, 0.0], p[3].to_degrees(), [0.0; 3]);
            draw.translate([0.0, -0.2, 0.4]);
            draw.rotate_about([1.0, 0.0, 0.0], 180.0, [0.0; 3]);
            let f2 = 3.0 / size.max(0.01);
            draw.scale([f2, f2, f2]);
            let _ = draw.item(banner, ItemDisplayContext::None, None, 0);
            draw.pop();
        }
        draw.pop();
        if !drawn {
            return Err(format!("{} texture {sprite} is missing", self.kind.entity_type()));
        }
        Ok(())
    }
}

/// A dragon egg: `ModelDragonEgg`, its colour's texture, wobbling while it incubates.
pub struct EggRenderer {
    model: Mutex<ModelPart>,
    sprites: Vec<String>,
}

impl EggRenderer {
    fn new() -> Self {
        EggRenderer {
            model: Mutex::new(tabula::build(&egg::EGG_PARTS, &egg::EGG_POSE, 64, 32)),
            sprites: egg::COLOURS.iter().map(|c| format!("iceandfire:entity/dragon_egg/egg_{c}")).collect(),
        }
    }
}

impl EntityRenderer for EggRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let data = EGGS.lock().ok().and_then(|e| e.get(&entity.id).cloned());
        let (colour, warm) = data.map(|d| (d.colour as usize, d.warm)).unwrap_or((0, false));
        let mut pose = egg::EGG_POSE.to_vec();
        if warm {
            // Citadel's walk and flap on Egg1: a rocking egg about to hatch.
            let t = entity.age;
            pose[0][3] = (t * 0.3 + 1.0).cos() * 0.3 * 0.5;
            pose[0][5] = (t * 0.3).cos() * 0.3 * 0.5;
        }
        let sprite = &self.sprites[colour.min(self.sprites.len() - 1)];
        draw.push();
        draw.scale([-1.0, -1.0, 1.0]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "egg model lock poisoned".to_string())?;
            tabula::apply(&mut model, &pose);
            draw.model_part(&model, sprite, 0xFFFFFF)
        };
        draw.pop();
        if !drawn {
            return Err(format!("egg texture {sprite} is missing"));
        }
        Ok(())
    }
}
