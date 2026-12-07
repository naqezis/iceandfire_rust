//! The dread lich's skull (`EntityDreadLichSkull`, `RenderDreadLichSkull`) and the lich staff
//! that shoots one for a player (`ItemLichStaff`).
//!
//! The skull is Ice and Fire's arrow without gravity: a lich's seeks its shooter's target,
//! speeding towards it a little more each tick, and a player's seeks whoever last hurt them,
//! else the nearest monster; one that seeks nothing and slows down fades away. It passes through
//! its shooter's allies and hurts what it hits by its speed, as an arrow does.
//!
//! Here it is a thrown type of the mod's own (`entity_type/dread_lich_skull.json`, on the
//! snowball), flown by the mod: each server tick sets the velocity Ice and Fire's tick gives it.
use super::is_dread;
use crate::ride::{look, next, unit};
use crate::tabula;
use crate::models::dread_lich_skull as model;
use mod_api::{
    BlockEntityDrawContext, Compound, EntityRef, EntityRenderState, EntityRenderer, Hand, HostSide, InteractionResult,
    ItemPart, ItemStack, MobCategory, ModelPart, ProjectileImpactEvent, ServerHost, SoundSource, Tag, UseItemEvent,
};
use std::sync::{LazyLock, Mutex, OnceLock};

pub const TYPE: &str = "iceandfire:dread_lich_skull";
pub const STAFF: &str = "iceandfire:lich_staff";

/// The trail's particle (`EnumParticles.Dread_Torch`, a snowflake), resolved at load.
pub static PARTICLE: OnceLock<mod_api::ParticleKey> = OnceLock::new();

/// A skull in flight, as the server flies it.
struct Skull {
    id: u32,
    /// Its `getDeltaMovement` after its last tick.
    v: [f64; 3],
    /// `tickCount`: how many ticks it has flown.
    age: u32,
    /// The game time of the last tick it was steered in (first, the tick it was shot in): it flies
    /// once a tick of its level, and not while the game is frozen.
    last: i64,
    /// Who shot it, by entity id.
    owner: u32,
    /// A player shot it with a staff.
    by_player: bool,
    /// Its `baseDamage`.
    damage: f64,
    /// The move asked of the snowball for its latest tick: what a hit's speed is.
    asked: [f64; 3],
    /// What it hit this tick, by entity id: hurt at the end of the tick, when the skull itself
    /// can be named as the arrow (in its own impact the game has it out of its list).
    hit: Option<u32>,
    rng: u64,
}

static SKULLS: LazyLock<Mutex<Vec<Skull>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn gaussian(rng: &mut u64) -> f64 {
    let a = unit(rng).max(1e-12);
    let b = unit(rng);
    (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
}

/// Puts a skull into the level at `at`, moving at `v`, shot by `owner`.
fn spawn(host: &mut dyn ServerHost, owner: EntityRef, dimension: &str, at: [f64; 3], v: [f64; 3], by_player: bool, damage: f64, rng: u64) -> Option<u32> {
    let born = owner.level(&*host).and_then(|l| l.game_time(&*host)).unwrap_or(0);
    let mut nbt = Compound::new();
    if let Some(uuid) = owner.uuid(host) {
        nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(uuid).to_vec()));
    }
    nbt.insert("NoGravity".into(), Tag::Byte(1));
    nbt.insert("Motion".into(), Tag::List(v.iter().map(|x| Tag::Double((x / 0.99).to_bits())).collect()));
    let id = host.summon(dimension, TYPE, at, nbt)?;
    if let Some(p) = host.entity(id).and_then(|e| host.projectile(e)) {
        let _ = p.set_owner(host, Some(owner));
    }
    // Its first move is the snowball's own, from `Motion`; after it, Ice and Fire's arrow has
    // slowed by a hundredth. (Its join has taken it up already, as any skull: this replaces that.)
    let mut skulls = SKULLS.lock().unwrap_or_else(|p| p.into_inner());
    skulls.retain(|s| s.id != id);
    skulls.push(Skull {
        id,
        v: [v[0] * 0.99, v[1] * 0.99, v[2] * 0.99],
        age: 1,
        last: born,
        owner: owner.id(),
        by_player,
        damage,
        asked: v,
        hit: None,
        rng: rng | 1,
    });
    Some(id)
}

/// A skull joined its level: one the mod is not flying (saved in flight, loaded again) is taken
/// up where it is, at its speed, for its shooter.
pub fn adopt(host: &mut dyn ServerHost, id: u32) {
    if SKULLS.lock().unwrap_or_else(|p| p.into_inner()).iter().any(|s| s.id == id) {
        return;
    }
    let Some(e) = host.entity(id) else { return };
    let v = e.velocity(&*host).unwrap_or([0.0; 3]).map(|x| x * 0.99);
    let owner = host.projectile(e).and_then(|p| p.owner(&*host));
    let by_player = owner.and_then(|o| o.kind(&*host)).is_some_and(|k| k.id(&*host) == "minecraft:player");
    let born = e.level(&*host).and_then(|l| l.game_time(&*host)).unwrap_or(0);
    SKULLS.lock().unwrap_or_else(|p| p.into_inner()).push(Skull {
        id,
        v,
        age: 6,
        last: born,
        owner: owner.map_or(0, |o| o.id()),
        by_player,
        damage: 6.0,
        asked: v,
        hit: None,
        rng: (id as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1,
    });
}

/// `EntityDreadLich.performRangedAttack`'s skull: from the lich's eyes, standing still at first
/// (it is shot at speed 0), seeking the lich's target.
pub fn shoot_from_mob(host: &mut dyn ServerHost, lich: EntityRef, rng: u64) -> Option<u32> {
    let (Some(level), Some(eye)) = (lich.level(&*host), lich.eye_position(&*host)) else { return None };
    let dimension = level.dimension_id().to_string();
    spawn(host, lich, &dimension, [eye[0], eye[1] - 0.1, eye[2]], [0.0; 3], false, 6.0, rng)
}

/// `ItemLichStaff.use`: a skull from a block above the player's feet, along their look (a little
/// astray), at speed 1, then the staff wears by one and rests 4 ticks.
fn shoot_from_player(host: &mut dyn ServerHost, player: u128, hand: Hand, held: &ItemStack) {
    let Some(p) = host.player(player) else { return };
    let pe = p.entity();
    let (Some(level), Some(pos), Some([yaw, pitch])) = (pe.level(&*host), pe.position(&*host), pe.rotation(&*host)) else { return };
    let now = level.game_time(&*host).unwrap_or(0) as u64;
    let mut rng = now.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ pe.id() as u64 | 1;
    let (dir, _) = look(yaw, pitch);
    let d = [
        dir[0] + gaussian(&mut rng) * 0.0075,
        dir[1] + gaussian(&mut rng) * 0.0075,
        dir[2] + gaussian(&mut rng) * 0.0075,
    ];
    // `shoot(x, y, z, 1, 1)`: the direction made whole, turned astray once more, at speed 1.
    let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
    let v = [
        d[0] / n + gaussian(&mut rng) * 0.0075,
        d[1] / n + gaussian(&mut rng) * 0.0075,
        d[2] / n + gaussian(&mut rng) * 0.0075,
    ];
    let dimension = level.dimension_id().to_string();
    spawn(host, pe, &dimension, [pos[0], pos[1] + 1.0, pos[2]], v, true, 6.0, next(&mut rng));
    let pitch = 0.75 + 0.5 * unit(&mut rng) as f32;
    let _ = level.play_sound(host, "minecraft:entity.zombie.infect", pos, SoundSource::Players, 1.0, pitch);
    if let Some(l) = host.living(pe) {
        let _ = l.swing(host, hand, false);
        // `hurtAndBreak(1)`: worn by one, broken at its last point.
        if !p.is_creative(&*host).unwrap_or(false) {
            let mut worn = held.clone();
            worn.set_damage(held.damage() + 1);
            let max = host.max_damage(held.item()).unwrap_or(100);
            if worn.damage() >= max {
                let _ = l.set_hand_item(host, hand, None);
                // `broadcastBreakEvent`: the main hand's or the off hand's break.
                let _ = pe.broadcast_event(host, if hand == Hand::Main { 47 } else { 48 });
            } else {
                let _ = l.set_hand_item(host, hand, Some(worn));
            }
        }
    }
    let _ = p.set_item_cooldown(host, STAFF, 4);
}

/// The lich staff (`ItemLichStaff`): its use shoots a skull, never the snowball its skull's
/// type would throw.
pub struct StaffPart;

#[mod_api::horizon_part]
impl ItemPart for StaffPart {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
        shoot_from_player(host, event.player, event.hand, event.stack);
        Some(InteractionResult::Success)
    }
}

/// The target a player's skull seeks (`EntityDreadLichSkull.tick`): whoever last hurt the
/// player, else the monster nearest the player within ten blocks of the skull.
fn player_target(host: &mut dyn ServerHost, owner: EntityRef, at: [f64; 3]) -> Option<EntityRef> {
    if let Some(l) = host.living(owner)
        && let Some(t) = l.kill_credit(&*host)
        && host.living(t).and_then(|tl| tl.alive(&*host)).unwrap_or(false)
    {
        return Some(t);
    }
    let level = owner.level(&*host)?;
    let op = owner.position(&*host)?;
    let lo = [at[0] - 10.0, at[1] - 10.0, at[2] - 10.0];
    let hi = [at[0] + 11.0, at[1] + 11.0, at[2] + 11.0];
    let mut best: Option<(f64, EntityRef)> = None;
    for e in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if e.id() == owner.id() || e.classification(&*host) != Some(MobCategory::Monster) {
            continue;
        }
        if !host.living(e).and_then(|l| l.alive(&*host)).unwrap_or(false) {
            continue;
        }
        let Some(p) = e.position(&*host) else { continue };
        let d = (p[0] - op[0]).powi(2) + (p[1] - op[1]).powi(2) + (p[2] - op[2]).powi(2);
        if best.as_ref().is_none_or(|(b, _)| d < *b) {
            best = Some((d, e));
        }
    }
    best.map(|(_, e)| e)
}

/// Each server tick: every skull's tick as Ice and Fire runs it, the move it gives handed to
/// its snowball for the next.
pub fn steer(host: &mut dyn ServerHost) {
    let skulls = std::mem::take(&mut *SKULLS.lock().unwrap_or_else(|p| p.into_inner()));
    if skulls.is_empty() {
        return;
    }
    let mut flying = Vec::with_capacity(skulls.len());
    for mut s in skulls {
        let Some(entity) = host.entity(s.id) else {
            continue;
        };
        let Some(pos) = entity.position(&*host) else { continue };
        // Steered from the tick after the one it was shot in, once a tick.
        let now = entity.level(&*host).and_then(|l| l.game_time(&*host)).unwrap_or(s.last + 1);
        if now <= s.last {
            flying.push(s);
            continue;
        }
        s.last = now;
        if let Some(victim) = s.hit.take()
            && !hurt_hit(host, &mut s, entity, victim)
        {
            continue;
        }
        // Its next tick (`tickCount` counts it before it runs).
        s.age += 1;
        let sqrt = (s.v[0] * s.v[0] + s.v[2] * s.v[2]).sqrt();
        let mut seeking = false;
        let owner = host.entity(s.owner).filter(|o| o.position(&*host).is_some());
        if let Some(owner) = owner {
            if !s.by_player {
                // A mob's: towards its target's feet, faster the farther it is.
                if let Some(t) = host.mob(owner).and_then(|m| m.target(&*host))
                    && let Some(tp) = t.entity().position(&*host)
                {
                    for k in 0..3 {
                        s.v[k] += (tp[k] - pos[k]) * 0.15 * 0.1;
                    }
                }
            } else if let Some(t) = player_target(host, owner, pos)
                && let Some(tp) = t.position(&*host)
            {
                // A player's: half a block a tick along each axis towards the target's eyes.
                let eye = t.eye_height(&*host).unwrap_or(1.0);
                let d = [tp[0] - pos[0], tp[1] + eye - pos[1], tp[2] - pos[2]];
                for k in 0..3 {
                    s.v[k] += (d[k].signum() * 0.5 - s.v[k]) * 0.1;
                }
                seeking = true;
            }
        }
        if sqrt < 0.1 && s.age > 5 && !seeking {
            let _ = entity.discard(host);
            continue;
        }
        // The trail (`Dread_Torch`): one a tick, somewhere about it.
        if let (Some(level), Some(key)) = (entity.level(&*host), PARTICLE.get()) {
            let at = [
                pos[0] + unit(&mut s.rng) - 0.5,
                pos[1] + unit(&mut s.rng) * 0.5,
                pos[2] + unit(&mut s.rng) - 0.5,
            ];
            let options = mod_api::ParticleOptions::simple(*key);
            let _ = level.send_particles(host, &options, None, at, [0.0, 0.01, 0.0], 1.0, 0);
        }
        // The snowball slows by a hundredth before it moves (its `applyInertia`): it is handed
        // the move over 0.99, so that it goes where Ice and Fire's skull goes, and its watchers
        // are told each tick.
        let owner = host.entity(s.owner);
        super::super::fly_projectile(host, entity, owner, s.v);
        s.asked = s.v;
        // After that move, Ice and Fire's arrow slows by a hundredth.
        for k in 0..3 {
            s.v[k] *= 0.99;
        }
        flying.push(s);
    }
    SKULLS.lock().unwrap_or_else(|p| p.into_inner()).extend(flying);
}

/// A skull meets something (`onHitEntity`): its shooter, and its shooter's allies, it passes
/// through; anything else is noted for the end of the tick ([`hurt_hit`]), the skull flying on
/// till then. A block breaks it, as the snowball breaks. True to cancel the impact.
pub fn impact(host: &mut dyn ServerHost, event: &ProjectileImpactEvent<'_>) -> bool {
    let Some(victim) = event.entity else {
        SKULLS.lock().unwrap_or_else(|p| p.into_inner()).retain(|s| s.id != event.projectile);
        return false;
    };
    let owner = SKULLS
        .lock()
        .unwrap_or_else(|p| p.into_inner())
        .iter()
        .find(|s| s.id == event.projectile)
        .map_or(event.owner, |s| s.owner);
    if victim == owner {
        return true;
    }
    let owner_kind = host.entity(owner).and_then(|o| o.kind(&*host)).map(|k| k.id(&*host)).unwrap_or_default();
    if is_dread(&owner_kind) && is_dread(event.entity_kind) {
        return true;
    }
    let mut skulls = SKULLS.lock().unwrap_or_else(|p| p.into_inner());
    let Some(s) = skulls.iter_mut().find(|s| s.id == event.projectile) else {
        // One the mod is not flying breaks as its snowball does.
        return false;
    };
    if s.hit.is_none() {
        s.hit = Some(victim);
    }
    true
}

/// The end of a tick in which skull `s` hit `victim`: an arrow's hurt from its shooter, its speed
/// times its damage rounded up, one more arrow stuck in the victim and the skull gone; or, if the
/// victim took no hurt, the skull glances off, back a tenth as fast. False when it is gone.
fn hurt_hit(host: &mut dyn ServerHost, s: &mut Skull, skull: EntityRef, victim: u32) -> bool {
    let Some(target) = host.entity(victim) else { return true };
    let owner = host.entity(s.owner);
    let v = s.asked;
    let speed = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let amount = (speed * s.damage).ceil().max(0.0) as f32;
    if target.hurt(host, "minecraft:arrow", amount, Some(skull), owner).unwrap_or(false) {
        if let Some(l) = host.living(target) {
            let n = l.arrow_count(host).unwrap_or(0);
            let _ = l.set_arrow_count(host, n + 1);
        }
        let _ = skull.discard(host);
        return false;
    }
    for k in 0..3 {
        s.v[k] *= -0.1;
    }
    true
}

/// A world closed.
pub fn forget_all() {
    SKULLS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

// ---- drawing ----------------------------------------------------------------------------------

/// `RenderDreadLichSkull`: from its fourth tick, the skull half again as big, turned the way it
/// flies, glowing (`RenderType.eyes`).
pub struct SkullRenderer {
    model: Mutex<ModelPart>,
}

impl SkullRenderer {
    pub fn new() -> Self {
        SkullRenderer { model: Mutex::new(tabula::build(&model::PARTS, &model::POSE, model::TEX[0], model::TEX[1])) }
    }
}

impl EntityRenderer for SkullRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        // Drawn from its fourth whole tick (`tickCount > 3`).
        if entity.age.floor() <= 3.0 {
            return Ok(());
        }
        draw.push();
        draw.scale([1.5, -1.5, 1.5]);
        draw.rotate_about([0.0, 1.0, 0.0], entity.yaw - 180.0, [0.0; 3]);
        draw.set_light(0xF0F0);
        let drawn = {
            let model = self.model.lock().map_err(|_| "skull model lock poisoned".to_string())?;
            draw.model_part(&model, "iceandfire:entity/dread/dread_lich_skull", 0xFFFFFF)
        };
        draw.pop();
        if !drawn {
            return Err("dread lich skull texture is missing".into());
        }
        Ok(())
    }
}
