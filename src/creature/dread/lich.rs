//! The dread lich (`EntityDreadLich`, `DreadLichAIStrife`): with its staff it keeps its distance
//! from what it fights, sidestepping, and while it sees it raises the dead about it (up to five,
//! one every five seconds) and casts a skull that seeks its target, one every five seconds.
use super::{anim_id, dist2, skull, start_anim, Brain, BEAST, GHOUL, PARTICLES, SCUTTLER, THRALL};
use crate::creature::{CreatureData, CREATURE};
use crate::ride::{next, unit};
use mod_api::{Compound, EntityRef, Hand, Holder, LivingRef, MobRef, ServerHost, SoundSource, Tag};

/// `DreadLichAIStrife`'s `maxAttackDistance`, squared.
const MAX_ATTACK: f64 = 15.0 * 15.0;

/// Whether the lich holds its staff (`isStaffInHand`).
pub fn holds_staff(host: &dyn ServerHost, living: LivingRef) -> bool {
    super::main_hand_is(host, living, skull::STAFF)
}

/// The lich's part of its tick (`EntityDreadLich.aiStep` and its strafing goal).
pub(super) fn tick(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain, now: i64) {
    if brain.anim == anim_id::SUMMON {
        summoning_flakes(host, entity, brain);
    }
    let staff = holds_staff(&*host, living);
    let target = mob.target(&*host).filter(|t| t.alive(&*host).unwrap_or(false));
    // `canUse`: a target and the staff; `canContinueToUse`: either, or a path still walked.
    let walking = !mob.is_done(&*host).unwrap_or(true);
    let running = staff && (target.is_some() || (brain.strafing && walking));
    if brain.strafing && !running {
        brain.see_time = 0;
    }
    brain.strafing = running;
    // The goal asks no update each tick: it runs every other one.
    if running
        && brain.ticks % 2 == 0
        && let Some(t) = target
    {
        strife(host, entity, living, mob, data, brain, t, now);
    }
    if brain.fire_cooldown > 0 {
        brain.fire_cooldown -= 1;
    }
    if brain.minion_cooldown > 0 {
        brain.minion_cooldown -= 1;
    }
}

/// `DreadLichAIStrife.tick`: out of range or sight it walks at its target; within fifteen blocks,
/// having seen it for twenty of its goal's ticks, it stops and sidesteps, now and then turning
/// the other way, backing off when near, closing when far; and whenever it sees its target it
/// casts (`performRangedAttack`, which its cooldowns pace).
fn strife(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain, t: LivingRef, now: i64) {
    let (Some(pos), Some(tp)) = (entity.position(&*host), t.entity().position(&*host)) else { return };
    let d0 = dist2(pos, tp);
    let sees = living.has_line_of_sight(&*host, t.entity()).unwrap_or(false);
    if sees != (brain.see_time > 0) {
        brain.see_time = 0;
    }
    brain.see_time += if sees { 1 } else { -1 };
    if d0 <= MAX_ATTACK && brain.see_time >= 20 {
        let _ = mob.stop(host);
        brain.strafing_time += 1;
    } else {
        let _ = mob.move_to(host, tp, 1.0);
        brain.strafing_time = -1;
    }
    if brain.strafing_time >= 20 {
        if unit(&mut brain.rng) < 0.3 {
            brain.clockwise = !brain.clockwise;
        }
        if unit(&mut brain.rng) < 0.3 {
            brain.backwards = !brain.backwards;
        }
        brain.strafing_time = 0;
    }
    let eye = t.entity().eye_position(&*host).unwrap_or(tp);
    if brain.strafing_time > -1 {
        if d0 > MAX_ATTACK * 0.75 {
            brain.backwards = false;
        } else if d0 < MAX_ATTACK * 0.25 {
            brain.backwards = true;
        }
        let forward = if brain.backwards { -0.5 } else { 0.5 };
        let sideways = if brain.clockwise { 0.5 } else { -0.5 };
        sidestep(host, entity, mob, pos, tp, forward, sideways);
    } else {
        let _ = mob.look_at(host, eye);
    }
    if sees {
        cast(host, entity, mob, data, brain, t, now);
    }
}

/// `MoveControl.strafe(forward, sideways)` facing the target (`lookAt(target, 30, 30)`): the API
/// has no strafe, so the lich walks towards a point a block and a half off along that direction.
fn sidestep(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, pos: [f64; 3], tp: [f64; 3], forward: f64, sideways: f64) {
    let (dx, dz) = (tp[0] - pos[0], tp[2] - pos[2]);
    let yaw = dz.atan2(dx) - std::f64::consts::FRAC_PI_2;
    // `moveRelative`: sideways is to the left, forward along the look.
    let wx = sideways * yaw.cos() - forward * yaw.sin();
    let wz = forward * yaw.cos() + sideways * yaw.sin();
    let len = (wx * wx + wz * wz).sqrt().max(1e-6);
    let at = [pos[0] + wx / len * 1.5, pos[1], pos[2] + wz / len * 1.5];
    let _ = mob.set_wanted_position(host, at, 1.0);
    let pitch = -((tp[1] - pos[1]).atan2((dx * dx + dz * dz).sqrt())).to_degrees() as f32;
    let _ = entity.set_rotation(host, yaw.to_degrees() as f32, pitch.clamp(-30.0, 30.0));
}

/// `performRangedAttack`: with fewer than five minions and its summoning rested, it raises one
/// (thrall, ghoul, beast or scuttler) within five blocks, set on its target; else, its casting
/// rested, it swings its staff and casts a skull.
fn cast(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, data: &mut CreatureData, brain: &mut Brain, t: LivingRef, now: i64) {
    let mut raised = false;
    if data.count < 5 && brain.minion_cooldown == 0 {
        start_anim(data, brain, anim_id::SUMMON, now);
        play(host, entity, "iceandfire:dread_lich_summon", &mut brain.rng);
        if raise(host, entity, t, &mut brain.rng) {
            data.count = data.count.saturating_add(1);
        }
        brain.minion_cooldown = 100;
        raised = true;
    }
    if brain.fire_cooldown == 0 && !raised {
        if let Some(l) = host.living(entity) {
            let _ = l.swing(host, Hand::Main, false);
        }
        data.until = now;
        play(host, entity, "minecraft:entity.zombie.infect", &mut brain.rng);
        let seed = next(&mut brain.rng);
        let _ = skull::shoot_from_mob(host, entity, seed);
        brain.fire_cooldown = 100;
    }
    let _ = mob;
}

/// A sound of the lich's, at its voice's pitch (`getVoicePitch`).
fn play(host: &mut dyn ServerHost, entity: EntityRef, sound: &str, rng: &mut u64) {
    let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let pitch = ((unit(rng) - unit(rng)) * 0.2 + 1.0) as f32;
    let _ = level.play_sound(host, sound, at, SoundSource::Hostile, 1.0, pitch);
}

/// `getRandomNewMinion` raised at a block within five of the lich, on the ground below seven
/// blocks above it (`getHeightFromXZ`), facing as it faces, set on `target` and sworn to the lich.
fn raise(host: &mut dyn ServerHost, lich: EntityRef, target: LivingRef, rng: &mut u64) -> bool {
    let (Some(level), Some(pos), Some(rot)) = (lich.level(&*host), lich.position(&*host), lich.rotation(&*host)) else { return false };
    let chance = unit(rng);
    let kind = if chance > 0.5 {
        THRALL
    } else if chance > 0.35 {
        GHOUL
    } else if chance > 0.15 {
        BEAST
    } else {
        SCUTTLER
    };
    // `(int) getX()`: towards zero.
    let x = pos[0] as i32 - 5 + (next(rng) % 10) as i32;
    let z = pos[2] as i32 - 5 + (next(rng) % 10) as i32;
    let mut y = (pos[1] + 7.0) as i32;
    let empty = |host: &dyn ServerHost, y: i32| {
        level.block_state(host, [x, y, z]).and_then(|s| host.block_state_string(s)).is_some_and(|s| s.starts_with("minecraft:air") || s.starts_with("minecraft:cave_air") || s.starts_with("minecraft:void_air"))
    };
    while y > 2 && empty(&*host, y) {
        y -= 1;
    }
    let at = [x as f64 + 0.5, y as f64 + 1.0, z as f64 + 0.5];
    let mut nbt = Compound::new();
    nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(rot[0].to_bits()), Tag::Float(rot[1].to_bits())]));
    let dimension = level.dimension_id().to_string();
    let Some(id) = host.summon(&dimension, kind, at, nbt) else { return false };
    if let Some(m) = host.entity(id).and_then(|e| host.mob(e)) {
        let _ = m.set_target(host, Some(target));
    }
    if let Some(uuid) = lich.uuid(host)
        && let Ok(mut md) = CREATURE.get(host, Holder::Entity(id))
    {
        md.commander = uuid;
        let _ = CREATURE.set(host, Holder::Entity(id), md);
    }
    true
}

/// The summoning's light at the lich's hands (`aiStep` on the client): a snowflake at each, a
/// little above its head, the pair swaying as its arms do.
fn summoning_flakes(host: &mut dyn ServerHost, entity: EntityRef, brain: &mut Brain) {
    let (Some(level), Some(pos), Some(keys)) = (entity.level(&*host), entity.position(&*host), PARTICLES.get()) else { return };
    let body = entity.body_yaw(&*host).unwrap_or(0.0) as f64;
    let age = entity.tick_count(&*host).unwrap_or(0) as f64;
    let f = body.to_radians() + (age * 0.6662).cos() * 0.25;
    let (c, s) = (f.cos(), f.sin());
    let options = mod_api::ParticleOptions::simple(keys[1]);
    for side in [1.0, -1.0] {
        let at = [pos[0] + c * 0.6 * side, pos[1] + 1.8, pos[2] + s * 0.6 * side];
        let _ = level.send_particles(host, &options, None, at, [0.0, 0.01, 0.0], 1.0, 0);
    }
    let _ = brain;
}
