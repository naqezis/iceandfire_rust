//! The dragon's charges (`EntityDragonCharge`: `EntityDragonFireCharge`, `EntityDragonIceCharge`,
//! `EntityDragonLightningCharge`), their blast (`IafDragonDestructionManager.destroyAreaCharge`) and
//! their look (`RenderDragonFireCharge`, `RenderDragonLightningCharge`).
//!
//! A charge is a fireball: shot from the dragon's head at rest, it pulls 0.07 a tick along its aim, and
//! each tick it moves by its speed, then its speed becomes (speed + pull) × 0.95 (0.8 in water). Here
//! it is a thrown type of the mod's own on the snowball, without gravity, flown by the mod as the
//! lich's skull is.
use super::{breath, DragonKind};
use crate::ride::unit;
use crate::tabula;
use crate::models::dread_lich_skull as skull_model;
use mod_api::{
    BlockEntityDrawContext, BlockKey, Compound, EntityRef, EntityRenderState, EntityRenderer, ModelPart, ParticleKey, ParticleOptions,
    ProjectileImpactEvent, ServerHost, SoundSource, Tag,
};
use std::sync::{LazyLock, Mutex, OnceLock};

pub const FIRE: &str = "iceandfire:fire_dragon_charge";
pub const ICE: &str = "iceandfire:ice_dragon_charge";
pub const LIGHTNING: &str = "iceandfire:lightning_dragon_charge";

pub fn type_of(kind: DragonKind) -> &'static str {
    match kind {
        DragonKind::Fire => FIRE,
        DragonKind::Ice => ICE,
        DragonKind::Lightning => LIGHTNING,
    }
}

pub fn kind_of_type(t: &str) -> Option<DragonKind> {
    match t {
        FIRE => Some(DragonKind::Fire),
        ICE => Some(DragonKind::Ice),
        LIGHTNING => Some(DragonKind::Lightning),
        _ => None,
    }
}

/// The smoke behind every charge (`Fireball.getTrailParticle`), and the blocks the fire and ice
/// charges are drawn as.
static SMOKE: OnceLock<ParticleKey> = OnceLock::new();
static MAGMA: OnceLock<BlockKey> = OnceLock::new();
static DRAGON_ICE: OnceLock<BlockKey> = OnceLock::new();

pub fn register(r: &mut dyn mod_api::Registrar) {
    let _ = SMOKE.set(r.particle_key("minecraft:smoke"));
    let _ = MAGMA.set(r.block_key("minecraft:magma_block"));
    let _ = DRAGON_ICE.set(r.block_key("iceandfire:dragon_ice"));
}

/// A charge in flight, as the server flies it.
struct Charge {
    id: u32,
    kind: DragonKind,
    /// Its speed after its last tick, and its pull (`xPower`...).
    v: [f64; 3],
    power: [f64; 3],
    /// The dragon that shot it, and its rider then (whose the damage is).
    owner: u32,
    rider: Option<u32>,
    /// The game time of the last tick it flew in.
    last: i64,
    rng: u64,
    /// Where it was at the end of the last tick: where it stands when this tick's move meets
    /// something (the fireball tests its move before it moves, `BlockPos.containing` of it is the
    /// blast's centre).
    pos: [f64; 3],
    /// What its move met this tick: a block (`Some(None)`) or an entity. Inside the impact hook the
    /// game no longer resolves the projectile, so the hit is handled at the tick's end ([`steer`]).
    hit: Option<Option<u32>>,
    /// An entity it goes through this tick (its dragon, their own, another charge): a cancelled hit
    /// leaves a projectile where its move began, so it is moved past at the tick's end.
    pass: Option<u32>,
}

static CHARGES: LazyLock<Mutex<Vec<Charge>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn gaussian(rng: &mut u64) -> f64 {
    let a = unit(rng).max(1e-12);
    let b = unit(rng);
    (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
}

/// Who shoots a charge, for the sound it is shot with.
#[derive(Clone, Copy, PartialEq)]
pub enum Shot {
    /// `shootFireAtMob`.
    Ground,
    /// `riderShootFire`.
    Rider,
    /// `stimulateFire` with a hovering blast.
    Hover,
}

/// The sound a charge is shot with (volume 4): the dragon's breath; the lightning dragon's crackle
/// for its rider's and its hovering blasts; and, as Ice and Fire has it, the fire dragon's breath for
/// the ice dragon's hovering blast.
fn shot_sound(kind: DragonKind, shot: Shot) -> &'static str {
    match (kind, shot) {
        (DragonKind::Fire, _) | (DragonKind::Ice, Shot::Hover) => "iceandfire:firedragon_breath",
        (DragonKind::Ice, _) => "iceandfire:icedragon_breath",
        (DragonKind::Lightning, Shot::Ground) => "iceandfire:lightningdragon_breath",
        (DragonKind::Lightning, _) => "iceandfire:lightningdragon_breath_crackle",
    }
}

/// The sound of a stream of breath, every fifth tick of it (every seventh for lightning), volume 4.
pub fn stream_sound(host: &mut dyn ServerHost, dragon: EntityRef, kind: DragonKind, tick: u32) {
    let (every, sound) = match kind {
        DragonKind::Fire => (5, "iceandfire:firedragon_breath"),
        DragonKind::Ice => (5, "iceandfire:icedragon_breath"),
        DragonKind::Lightning => (7, "iceandfire:lightningdragon_breath"),
    };
    if tick % every == 0
        && let (Some(level), Some(at)) = (dragon.level(&*host), dragon.position(&*host))
    {
        let _ = level.play_sound(host, sound, at, SoundSource::Neutral, 4.0, 1.0);
    }
}

/// Shoots a charge of `kind` from `from` (the dragon's head) towards `aim`, a little astray (a
/// Gaussian × 0.0075 on each axis): `new EntityDragon*Charge(..., dragon, dx, dy, dz)` and `setPos`,
/// with its sound ([`shot_sound`]).
#[allow(clippy::too_many_arguments)]
pub fn shoot(host: &mut dyn ServerHost, dragon: EntityRef, kind: DragonKind, from: [f64; 3], aim: [f64; 3], rider: Option<EntityRef>, shot: Shot, rng: &mut u64) -> Option<u32> {
    let mut d = [aim[0] - from[0], aim[1] - from[1], aim[2] - from[2]];
    for k in d.iter_mut() {
        *k += gaussian(rng) * 0.007_499_999_832_361_937;
    }
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    if len < 1e-9 {
        return None;
    }
    let power = [d[0] / len * 0.07, d[1] / len * 0.07, d[2] / len * 0.07];
    let level = dragon.level(&*host)?;
    let dimension = level.dimension_id().to_string();
    let mut nbt = Compound::new();
    if let Some(uuid) = dragon.uuid(host) {
        nbt.insert("Owner".into(), Tag::IntArray(super::egg::uuid_ints(uuid).to_vec()));
    }
    nbt.insert("NoGravity".into(), Tag::Byte(1));
    nbt.insert("Motion".into(), Tag::List(vec![Tag::Double(0f64.to_bits()); 3]));
    let id = host.summon(&dimension, type_of(kind), from, nbt)?;
    if let Some(p) = host.entity(id).and_then(|e| host.projectile(e)) {
        let _ = p.set_owner(host, Some(dragon));
    }
    if let Some(at) = dragon.position(&*host) {
        let _ = level.play_sound(host, shot_sound(kind, shot), at, SoundSource::Neutral, 4.0, 1.0);
    }
    let born = level.game_time(&*host).unwrap_or(0);
    let mut charges = CHARGES.lock().unwrap_or_else(|p| p.into_inner());
    charges.retain(|c| c.id != id);
    charges.push(Charge {
        id,
        kind,
        v: [0.0; 3],
        power,
        owner: dragon.id(),
        rider: rider.map(|r| r.id()),
        last: born,
        rng: *rng | 1,
        pos: from,
        hit: None,
        pass: None,
    });
    Some(id)
}

/// A charge joined its level that the mod isn't flying (saved in flight, loaded again): taken up at
/// its speed, pulling along it.
pub fn adopt(host: &mut dyn ServerHost, id: u32, kind: DragonKind) {
    if CHARGES.lock().unwrap_or_else(|p| p.into_inner()).iter().any(|c| c.id == id) {
        return;
    }
    let Some(e) = host.entity(id) else { return };
    let v = e.velocity(&*host).unwrap_or([0.0; 3]);
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let owner = host.projectile(e).and_then(|p| p.owner(&*host));
    if len < 1e-6 || owner.is_none() {
        let _ = e.discard(host);
        return;
    }
    let power = [v[0] / len * 0.07, v[1] / len * 0.07, v[2] / len * 0.07];
    let born = e.level(&*host).and_then(|l| l.game_time(&*host)).unwrap_or(0);
    let pos = e.position(&*host).unwrap_or([0.0; 3]);
    CHARGES.lock().unwrap_or_else(|p| p.into_inner()).push(Charge {
        pos,
        hit: None,
        pass: None,
        id,
        kind,
        v,
        power,
        owner: owner.map_or(0, |o| o.id()),
        rider: None,
        last: born,
        rng: (id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
    });
}

/// Each server tick: every charge flies on. One whose dragon is gone goes too, a fire charge in water
/// goes out.
pub fn steer(host: &mut dyn ServerHost) {
    let charges = std::mem::take(&mut *CHARGES.lock().unwrap_or_else(|p| p.into_inner()));
    if charges.is_empty() {
        return;
    }
    let mut flying = Vec::with_capacity(charges.len());
    for mut c in charges {
        let Some(entity) = host.entity(c.id) else { continue };
        // What it met this tick: its hurt and its blast, and it goes.
        if let Some(victim) = c.hit.take() {
            land(host, &c, entity, victim);
            let _ = entity.discard(host);
            continue;
        }
        if let Some(victim) = c.pass.take() {
            pass_by(host, entity, &c, victim);
        }
        let Some(pos) = entity.position(&*host) else { continue };
        let now = entity.level(&*host).and_then(|l| l.game_time(&*host)).unwrap_or(c.last + 1);
        if now <= c.last {
            flying.push(c);
            continue;
        }
        c.last = now;
        // `shootingEntity == null || shootingEntity.isAlive()`.
        let owner = host.entity(c.owner).filter(|o| host.living(*o).and_then(|l| l.alive(&*host)) == Some(true));
        if owner.is_none() {
            let _ = entity.discard(host);
            continue;
        }
        let in_water = entity.is_in_water(&*host).unwrap_or(false);
        if c.kind == DragonKind::Fire && in_water {
            let _ = entity.discard(host);
            continue;
        }
        if let Some(level) = entity.level(&*host) {
            // The trail: smoke half a block up.
            if let Some(&smoke) = SMOKE.get() {
                let _ = level.send_particles(host, &ParticleOptions::simple(smoke), None, [pos[0], pos[1] + 0.5, pos[2]], [0.0; 3], 0.0, 1);
            }
            let keys = breath::PARTICLES.get().copied();
            match c.kind {
                // Four flames within its box, and it burns.
                DragonKind::Fire => {
                    if let Some(keys) = keys {
                        for _ in 0..4 {
                            let at = [pos[0] + (unit(&mut c.rng) - 0.5) * 0.9, pos[1] + (unit(&mut c.rng) - 0.5) * 0.9, pos[2] + (unit(&mut c.rng) - 0.5) * 0.9];
                            let _ = level.send_particles(host, &ParticleOptions::simple(keys[0]), None, at, [0.0; 3], 0.0, 1);
                        }
                    }
                    let _ = entity.set_remaining_fire_ticks(host, 20);
                }
                // Ten flakes within a block of it.
                DragonKind::Ice => {
                    if let Some(keys) = keys {
                        for _ in 0..10 {
                            let mut off = || unit(&mut c.rng) * if unit(&mut c.rng) < 0.5 { -1.0 } else { 1.0 };
                            let at = [pos[0] + off(), pos[1] + off(), pos[2] + off()];
                            let _ = level.send_particles(host, &ParticleOptions::simple(keys[1]), None, at, [0.0; 3], 0.0, 1);
                        }
                    }
                }
                DragonKind::Lightning => {}
            }
        }
        c.pos = pos;
        crate::creature::fly_projectile(host, entity, owner, c.v);
        let f = if in_water { 0.8 } else { 0.95 };
        for k in 0..3 {
            c.v[k] = (c.v[k] + c.power[k]) * f;
        }
        flying.push(c);
    }
    CHARGES.lock().unwrap_or_else(|p| p.into_inner()).extend(flying);
}

/// A charge meets something (`onHit`). It goes through another dragon's charge, its own dragon, that
/// dragon's owner and the owner's tame animals (`isAlliedTo`); anything else, a block or an entity,
/// is its hit, handled at the tick's end ([`land`]). True to cancel the snowball's own impact (it would
/// break into item crumbs); false for a charge the mod isn't flying.
pub fn impact(host: &mut dyn ServerHost, event: &ProjectileImpactEvent<'_>) -> bool {
    let found = {
        let charges = CHARGES.lock().unwrap_or_else(|p| p.into_inner());
        charges.iter().find(|c| c.id == event.projectile).map(|c| (c.owner, c.hit.is_some()))
    };
    let Some((owner_id, already)) = found else { return false };
    if already {
        return true;
    }
    let passes = match event.entity {
        None => false,
        Some(victim) => {
            kind_of_type(event.entity_kind).is_some()
                || victim == owner_id
                || host.entity(owner_id).and_then(|d| host.living(d)).and_then(|l| l.owner(&*host)).is_some_and(|owner| {
                    host.entity(victim).is_some_and(|v| v.uuid(host) == Some(owner) || host.living(v).and_then(|l| l.owner(&*host)) == Some(owner))
                })
        }
    };
    let mut charges = CHARGES.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(c) = charges.iter_mut().find(|c| c.id == event.projectile) {
        if passes {
            c.pass = event.entity;
        } else {
            c.hit = Some(event.entity);
        }
    }
    true
}

/// The end of a tick in which charge `c` met `victim` (`None`: a block). An entity takes the
/// element's hurt (fire 2, ice 2.5, lightning 3.5, times the dragon's stage) from the dragon's rider
/// when it was shot ridden, else from the dragon, and the dragon picks new attacks (again if that
/// killed it). Whatever it met, the blast follows ([`breath::destroy_area_charge`]) about where it
/// stood before its move.
fn land(host: &mut dyn ServerHost, c: &Charge, charge: EntityRef, victim: Option<u32>) {
    let Some(dragon) = host.entity(c.owner) else { return };
    let rider = c.rider.and_then(|r| host.entity(r));
    let stage = super::DRAGON.get(host, mod_api::Holder::Entity(dragon.id())).ok().map_or(1, |d| d.stage());
    if let Some(v) = victim.and_then(|v| host.entity(v)) {
        super::server::reroll(dragon.id());
        let (scale, damage_type) = match c.kind {
            DragonKind::Fire => (2.0, "iceandfire:dragon_fire"),
            DragonKind::Ice => (2.5, "iceandfire:dragon_ice"),
            DragonKind::Lightning => (3.5, "iceandfire:dragon_lightning"),
        };
        let source = rider.unwrap_or(dragon);
        let _ = v.hurt(host, damage_type, scale * stage as f32, Some(source), Some(source));
        if host.living(v).and_then(|l| l.health(&*host)).is_some_and(|h| h <= 0.0) {
            super::server::reroll(dragon.id());
        }
    }
    let level = charge.level(&*host).or_else(|| dragon.level(&*host));
    if let Some(level) = level {
        let center = [c.pos[0].floor() as i32, c.pos[1].floor() as i32, c.pos[2].floor() as i32];
        breath::destroy_area_charge(host, level, dragon, c.kind, center, stage, rider);
    }
}

/// Moves a charge that went through `victim` past it: to where its line leaves the victim's box
/// (grown by the 0.3 a projectile's entity test adds), a little beyond.
fn pass_by(host: &mut dyn ServerHost, charge: EntityRef, c: &Charge, victim: u32) {
    let (Some(at), Some(bb)) = (charge.position(&*host), host.entity(victim).and_then(|v| v.bounding_box(&*host))) else { return };
    let len = (c.v[0] * c.v[0] + c.v[1] * c.v[1] + c.v[2] * c.v[2]).sqrt();
    let dir = if len > 1e-6 {
        [c.v[0] / len, c.v[1] / len, c.v[2] / len]
    } else {
        let p = (c.power[0] * c.power[0] + c.power[1] * c.power[1] + c.power[2] * c.power[2]).sqrt().max(1e-9);
        [c.power[0] / p, c.power[1] / p, c.power[2] / p]
    };
    // The far side of the box along the line (slabs).
    let mut exit = f64::INFINITY;
    for k in 0..3 {
        let lo = bb[0][k] - 0.3;
        let hi = bb[1][k] + 0.3;
        if dir[k].abs() > 1e-9 {
            let t = if dir[k] > 0.0 { (hi - at[k]) / dir[k] } else { (lo - at[k]) / dir[k] };
            exit = exit.min(t);
        }
    }
    if !exit.is_finite() || exit < 0.0 {
        return;
    }
    let t = exit + 0.05;
    let _ = charge.teleport_to(host, [at[0] + dir[0] * t, at[1] + dir[1] * t, at[2] + dir[2] * t], None);
}

/// A world closed.
pub fn forget_all() {
    CHARGES.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

// ---- drawing ----------------------------------------------------------------------------------

/// `RenderDragonFireCharge` (a magma block for fire, dragon ice for ice, a whole block from the
/// charge's feet) and `RenderDragonLightningCharge` (the lich skull's model three times, spinning
/// about x: a glowing core, then two shells of the charge's texture 1.5 and 2.5 times as big).
pub struct ChargeRenderer {
    kind: DragonKind,
    model: Mutex<ModelPart>,
}

impl ChargeRenderer {
    pub fn new(kind: DragonKind) -> Self {
        ChargeRenderer {
            kind,
            model: Mutex::new(tabula::build(&skull_model::PARTS, &skull_model::POSE, skull_model::TEX[0], skull_model::TEX[1])),
        }
    }
}

impl EntityRenderer for ChargeRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        match self.kind {
            DragonKind::Fire | DragonKind::Ice => {
                let key = if self.kind == DragonKind::Fire { MAGMA.get() } else { DRAGON_ICE.get() };
                let Some(&key) = key else { return Ok(()) };
                draw.push();
                draw.translate([-0.5, 0.0, -0.5]);
                let _ = draw.block(key, &[]);
                draw.pop();
            }
            DragonKind::Lightning => {
                let f = entity.age;
                let model = self.model.lock().map_err(|_| "charge model lock poisoned".to_string())?;
                // (lift, spin a tick, scale, texture)
                let layers = [
                    (0.5f32, 20.0f32, 1.0f32, "iceandfire:entity/lightningdragon/charge_core"),
                    (0.5, 15.0, 1.5, "iceandfire:entity/lightningdragon/charge"),
                    (0.75, 10.0, 2.5, "iceandfire:entity/lightningdragon/charge"),
                ];
                for (i, (lift, spin, scale, sprite)) in layers.iter().enumerate() {
                    draw.push();
                    draw.translate([0.0, lift - 0.25, 0.0]);
                    draw.rotate_about([0.0, 1.0, 0.0], entity.yaw - 180.0, [0.0; 3]);
                    draw.rotate_about([1.0, 0.0, 0.0], f * spin, [0.0; 3]);
                    draw.translate([0.0, if i == 2 { 0.75 } else { 0.25 }, 0.0]);
                    draw.scale([*scale, *scale, *scale]);
                    draw.set_light(0xF0F0);
                    let _ = draw.model_part(&model, sprite, 0xFFFFFF);
                    draw.pop();
                }
            }
        }
        Ok(())
    }
}
