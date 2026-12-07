//! Ice and Fire's arrows. Horizon has no arrow template for a mod entity type, so they fly as
//! vanilla arrows carrying their own item (shot, picked up and drawn as arrows); what each one is
//! is read from that item when it is launched, and the rest of its entity class is added here:
//! - its base damage: dragonbone 10, amphithere 2.5, hydra 5, sea serpent 3, stymphalian 3.5;
//! - the amphithere arrow (`EntityAmphithereArrow`) gusts (its sound at its first tick and every
//!   70 in the air) trailing cloud, and throws what it hurts 1.4 along its flight and 0.6 up, in
//!   a burst of cloud;
//! - the hydra arrow (`EntityHydraArrow`) trails green breath, poisons what it hurts (300 ticks)
//!   and heals its shooter by its base damage;
//! - the sea serpent arrow (`EntitySeaSerpentArrow`) trails bubbles and splashes and keeps its
//!   speed in water (`isInWater` is false for it);
//! - the stymphalian arrow (`EntityStymphalianArrow`) has no gravity (an arrow's 0.05 a tick is
//!   given back, since Horizon sets no-gravity on mobs only), and sinks 0.01 a tick once it nearly
//!   stops;
//! - the dragon bow (`ItemDragonBow`) shoots dragonbone arrows only. Horizon's bow is
//!   `minecraft:bow` by id, so the dragon bow is a bow of its own here: drawn for 72000 ticks
//!   with the bow's pose, and loosed as `BowItem.releaseUsing` looses (`getPowerForTime`,
//!   `shootFromRotation`, the bow's wear and the arrow it takes).
use mod_api::{
    ClientHost, Compound, EntityRef, Hand, HostSide, InteractionResult, ItemPart, ItemStack, ParticleKey, ParticleOptions,
    PlayerRef, Registrar, ReleaseUsingEvent, ServerHost, SoundSource, Tag, UseAnimation, UseAnimationEvent,
    UseDurationEvent, UseItemEvent,
};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};

pub const DRAGON_BOW: &str = "iceandfire:dragonbone_bow";
pub const DRAGON_ARROW: &str = "iceandfire:dragonbone_arrow";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Dragonbone,
    Amphithere,
    Hydra,
    SeaSerpent,
    Stymphalian,
}

impl Kind {
    fn of(item: &str) -> Option<Kind> {
        match item {
            "iceandfire:dragonbone_arrow" => Some(Kind::Dragonbone),
            "iceandfire:amphithere_arrow" => Some(Kind::Amphithere),
            "iceandfire:hydra_arrow" => Some(Kind::Hydra),
            "iceandfire:sea_serpent_arrow" => Some(Kind::SeaSerpent),
            "iceandfire:stymphalian_arrow" => Some(Kind::Stymphalian),
            _ => None,
        }
    }

    /// `setBaseDamage` in its constructors.
    fn damage(self) -> f64 {
        match self {
            Kind::Dragonbone => 10.0,
            Kind::Amphithere => 2.5,
            Kind::Hydra => 5.0,
            Kind::SeaSerpent => 3.0,
            Kind::Stymphalian => 3.5,
        }
    }
}

struct Flying {
    kind: Kind,
    age: u32,
    last_pos: Option<[f64; 3]>,
}

/// What one of them hit, for the tick's end, once the hit has hurt or not.
struct Hit {
    target: u32,
    kind: Kind,
    owner: u32,
    velocity: [f64; 3],
    health: f32,
}

static FLYING: LazyLock<Mutex<HashMap<u32, Flying>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static HITS: LazyLock<Mutex<Vec<Hit>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// cloud, dust, bubble, splash.
static PARTICLES: OnceLock<[ParticleKey; 4]> = OnceLock::new();
static RNG: Mutex<u64> = Mutex::new(0x9E37_79B9_7F4A_7C15);

fn unit() -> f64 {
    let mut rng = RNG.lock().unwrap_or_else(|p| p.into_inner());
    crate::ride::unit(&mut rng)
}

fn gaussian() -> f64 {
    // Box-Muller, enough for particle scatter.
    let (a, b) = (unit().max(1e-9), unit());
    (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
}

fn string(c: &Compound, key: &str) -> String {
    match c.get(&key.into()) {
        Some(Tag::String(s)) => s.to_string().unwrap_or_default(),
        _ => String::new(),
    }
}

/// The item an arrow carries (`AbstractArrow.pickupItemStack`), by its saved data.
fn arrow_item(host: &mut dyn ServerHost, arrow: EntityRef) -> Option<String> {
    let nbt = arrow.nbt(host)?;
    match nbt.get(&"item".into()) {
        Some(Tag::Compound(c)) => Some(string(c, "id")),
        _ => None,
    }
}

/// Whether an arrow at `at` (its box, 0.5 high, from there up) is in water: the block about its
/// middle is water, a bubble column or waterlogged.
fn water_at(host: &mut dyn ServerHost, arrow: EntityRef, at: [f64; 3]) -> bool {
    let Some(level) = arrow.level(&*host) else { return false };
    let p = [at[0].floor() as i32, (at[1] + 0.25).floor() as i32, at[2].floor() as i32];
    level
        .block_state(&*host, p)
        .and_then(|s| host.block_state_string(s))
        .is_some_and(|s| s.starts_with("minecraft:water") || s.starts_with("minecraft:bubble_column") || s.contains("waterlogged=true"))
}

fn in_ground(host: &mut dyn ServerHost, arrow: EntityRef) -> bool {
    matches!(arrow.nbt(host).and_then(|n| n.get(&"inGround".into()).cloned()), Some(Tag::Byte(b)) if b != 0)
}

/// A vanilla arrow entered the level: one of Ice and Fire's gets its damage and its ways.
pub fn launched(host: &mut dyn ServerHost, id: u32) {
    let Some(arrow) = host.entity(id) else { return };
    let Some(kind) = arrow_item(host, arrow).as_deref().and_then(Kind::of) else { return };
    if let Some(p) = host.projectile(arrow) {
        let _ = p.set_base_damage(host, kind.damage());
    }
    if kind == Kind::Stymphalian {
        let _ = arrow.set_no_gravity(host, true);
    }
    FLYING.lock().unwrap_or_else(|p| p.into_inner()).insert(id, Flying { kind, age: 0, last_pos: None });
}

/// One of them hit `target`: its effects wait for the tick's end, when the hit has hurt or not.
pub fn impact(host: &mut dyn ServerHost, projectile: u32, owner: u32, target: Option<u32>) {
    let Some(kind) = FLYING.lock().unwrap_or_else(|p| p.into_inner()).get(&projectile).map(|f| f.kind) else { return };
    let Some(target) = target else { return };
    let Some(living) = host.entity(target).and_then(|e| host.living(e)) else { return };
    let velocity = host.entity(projectile).and_then(|e| e.velocity(host)).unwrap_or([0.0; 3]);
    let health = living.health(host).unwrap_or(0.0);
    HITS.lock().unwrap_or_else(|p| p.into_inner()).push(Hit { target, kind, owner, velocity, health });
}

fn send(host: &mut dyn ServerHost, at: EntityRef, which: usize, color: Option<[f32; 4]>, count: usize) {
    let Some(keys) = PARTICLES.get() else { return };
    let (Some(level), Some(pos), Some([w, h])) = (at.level(&*host), at.position(&*host), at.dimensions(&*host)) else { return };
    let velocity = at.velocity(&*host).unwrap_or([0.0; 3]);
    let mut options = ParticleOptions::simple(keys[which]);
    if let Some(c) = color {
        options.color = c;
        options.scale = 1.0;
    }
    for _ in 0..count {
        // `getX() + motion * size + random * width - width - gaussian * 10 * 0.02`, as the classes scatter it.
        let (d0, d1, d2) = (gaussian() * 0.02, gaussian() * 0.02, gaussian() * 0.02);
        let p = [
            pos[0] + velocity[0] * w + unit() * w - w - d0 * 10.0,
            pos[1] + unit() * h - d1 * 10.0,
            pos[2] + velocity[2] * w + unit() * w - w - d2 * 10.0,
        ];
        let _ = level.send_particles(host, &options, None, p, [0.0; 3], 0.0, 1);
    }
}

/// Each server tick: their trails, gusts and flight, and what their hits did.
pub fn tick(host: &mut dyn ServerHost) {
    let ids: Vec<(u32, Kind)> = FLYING.lock().unwrap_or_else(|p| p.into_inner()).iter().map(|(id, f)| (*id, f.kind)).collect();
    let mut gone = Vec::new();
    for (id, kind) in ids {
        let Some(arrow) = host.entity(id) else {
            gone.push(id);
            continue;
        };
        let pos = arrow.position(&*host);
        // Where it was when this tick began (the last tick's end), and whether it has moved since.
        let (moving, prev) = {
            let mut flying = FLYING.lock().unwrap_or_else(|p| p.into_inner());
            let Some(f) = flying.get_mut(&id) else { continue };
            f.age += 1;
            let moved = match (f.last_pos, pos) {
                (Some(a), Some(b)) => (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs() > 1e-6,
                _ => true,
            };
            let prev = f.last_pos;
            f.last_pos = pos;
            (moved.then_some(f.age), prev)
        };
        // Stuck, it does nothing more and is let go (`inGround` is read only once it stops moving).
        let Some(age) = moving.or_else(|| (!in_ground(host, arrow)).then_some(0)) else {
            gone.push(id);
            continue;
        };
        let v = arrow.velocity(&*host).unwrap_or([0.0; 3]);
        match kind {
            Kind::Amphithere => {
                if (age == 1 || age % 70 == 0)
                    && !arrow.on_ground(&*host).unwrap_or(false)
                    && let (Some(level), Some(at)) = (arrow.level(&*host), pos)
                {
                    let _ = level.play_sound(host, "iceandfire:amphithere_gust", at, SoundSource::Neutral, 1.0, 1.0);
                }
                send(host, arrow, 0, None, 1);
            }
            Kind::Hydra => send(host, arrow, 1, Some([0.1, 1.0, 0.1, 1.0]), 2),
            Kind::SeaSerpent => {
                send(host, arrow, 2, None, 1);
                send(host, arrow, 3, None, 1);
                // In water an arrow keeps 0.6 of its speed a tick, elsewhere 0.99: this one never
                // feels the water. The game slows it by whether it touched water where this tick
                // began (`wasTouchingWater`, set at the last tick's end, which the mod's
                // `is_in_water` doesn't read for an arrow); none at its first tick.
                if prev.is_some_and(|p| water_at(host, arrow, p)) {
                    let k = 0.99 / 0.6;
                    let _ = arrow.set_velocity(host, [v[0] * k, v[1] * k, v[2] * k]);
                }
            }
            Kind::Stymphalian => {
                // `isNoGravity`: the tick's gravity given back.
                let mut vy = v[1] + 0.05;
                if (v[0] * v[0] + v[2] * v[2]).sqrt() < 0.1 {
                    vy -= 0.01;
                }
                let _ = arrow.set_velocity(host, [v[0], vy, v[2]]);
            }
            Kind::Dragonbone => {}
        }
    }
    if !gone.is_empty() {
        let mut flying = FLYING.lock().unwrap_or_else(|p| p.into_inner());
        for id in gone {
            flying.remove(&id);
        }
    }
    let hits = std::mem::take(&mut *HITS.lock().unwrap_or_else(|p| p.into_inner()));
    for hit in hits {
        let Some(target) = host.entity(hit.target) else { continue };
        let Some(living) = host.living(target) else { continue };
        // `doPostHurtEffects` follows only a hit that hurt.
        if living.health(&*host).is_none_or(|h| h >= hit.health) {
            continue;
        }
        match hit.kind {
            Kind::Amphithere => {
                let (x, z) = (hit.velocity[0], hit.velocity[2]);
                let f = (x * x + z * z).sqrt();
                if f > 1e-6 {
                    let t = target.velocity(&*host).unwrap_or([0.0; 3]);
                    let strength = -1.4;
                    let nv = [t[0] * 0.5 - x / f * strength, t[1] + 0.6, t[2] * 0.5 - z / f * strength];
                    let _ = target.set_velocity(host, nv);
                }
                for _ in 0..1 + (unit() * 2.0) as usize {
                    send(host, target, 0, None, 20);
                }
            }
            Kind::Hydra => {
                if let Some(key) = host.effect_key("minecraft:poison") {
                    let _ = living.add_effect(host, &mod_api::ActiveEffect::new(key, 300, 0, false, true, true));
                }
                if let Some(shooter) = host.entity(hit.owner).and_then(|e| host.living(e)) {
                    let _ = shooter.heal(host, Kind::Hydra.damage() as f32);
                }
            }
            _ => {}
        }
    }
}

// ---- the dragon bow ----

/// The first dragonbone arrow a player carries, as `ProjectileWeaponItem.getHeldProjectile`
/// and `Player.getProjectile` look: the off hand, the main hand, then the inventory in order.
fn first_dragon_arrow(host: &dyn ServerHost, player: PlayerRef) -> Option<(u32, ItemStack)> {
    let slots = player.inventory_slots(host).unwrap_or_default();
    let is_arrow = |s: &ItemStack| s.item().id(host) == DRAGON_ARROW;
    let selected = player.selected_slot(host).unwrap_or(0) as u32;
    if let Some((slot, stack)) = slots.iter().find(|(slot, s)| *slot == 40 && is_arrow(s)) {
        return Some((*slot, stack.clone()));
    }
    if let Some((slot, stack)) = slots.iter().find(|(slot, s)| *slot == selected && is_arrow(s)) {
        return Some((*slot, stack.clone()));
    }
    slots.iter().find(|(slot, s)| *slot <= 35 && is_arrow(s)).map(|(slot, s)| (*slot, s.clone()))
}

/// Whether `key` is a key anywhere in `tag` (an enchantment in a stack's components).
fn holds_key(tag: &Tag, key: &str) -> bool {
    match tag {
        Tag::Compound(c) => c.iter().any(|(k, v)| k.to_string().is_ok_and(|k| k == key) || holds_key(v, key)),
        Tag::List(l) => l.iter().any(|v| holds_key(v, key)),
        _ => false,
    }
}

/// `RandomSource.triangle(0, spread)`.
fn triangle(spread: f64) -> f64 {
    spread * (unit() - unit())
}

/// `BowItem.releaseUsing` for the dragon bow, drawn `held` ticks: true when it shot.
fn loose(host: &mut dyn ServerHost, player: PlayerRef, bow: &ItemStack, held: i32) -> bool {
    let creative = player.is_creative(&*host).unwrap_or(false);
    let ammo = first_dragon_arrow(&*host, player);
    // In creative with nothing to shoot, it shoots a plain arrow, as any bow does.
    let item = match &ammo {
        Some(_) => DRAGON_ARROW,
        None if creative => "minecraft:arrow",
        None => return false,
    };
    // `BowItem.getPowerForTime`.
    let f = held as f64 / 20.0;
    let power = ((f * f + f * 2.0) / 3.0).min(1.0);
    if power < 0.1 {
        return false;
    }
    let pe = player.entity();
    let (Some(level), Some(at), Some([yaw, pitch])) = (pe.level(&*host), pe.position(&*host), pe.rotation(&*host)) else { return false };
    let eye = pe.eye_height(&*host).unwrap_or(1.62) as f64;
    let bow_nbt = bow.to_nbt(&*host);
    let infinite = bow_nbt.clone().is_some_and(|n| holds_key(&Tag::Compound(n), "minecraft:infinity"));
    // `shootFromRotation(xRot, yRot, 0, power * 3, 1)`: the view, scattered, at its speed, with
    // the shooter's own movement (its fall only when airborne).
    let (y, p) = ((yaw as f64).to_radians(), (pitch as f64).to_radians());
    let dir = [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()];
    let speed = power * 3.0;
    let mut motion = [
        (dir[0] + triangle(0.017_227_5)) * speed,
        (dir[1] + triangle(0.017_227_5)) * speed,
        (dir[2] + triangle(0.017_227_5)) * speed,
    ];
    let own = pe.velocity(&*host).unwrap_or([0.0; 3]);
    motion[0] += own[0];
    motion[2] += own[2];
    if !pe.on_ground(&*host).unwrap_or(true) {
        motion[1] += own[1];
    }
    let horizontal = (motion[0] * motion[0] + motion[2] * motion[2]).sqrt();
    let arrow_yaw = motion[0].atan2(motion[2]).to_degrees() as f32;
    let arrow_pitch = motion[1].atan2(horizontal).to_degrees() as f32;
    let mut nbt = Compound::new();
    nbt.insert("Motion".into(), Tag::List(motion.iter().map(|v| Tag::Double(v.to_bits())).collect()));
    nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(arrow_yaw.to_bits()), Tag::Float(arrow_pitch.to_bits())]));
    nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(player.uuid()).to_vec()));
    let mut stack = Compound::new();
    stack.insert("id".into(), Tag::String(item.into()));
    stack.insert("count".into(), Tag::Int(1));
    nbt.insert("item".into(), Tag::Compound(stack));
    if let Some(weapon) = bow_nbt {
        nbt.insert("weapon".into(), Tag::Compound(weapon));
    }
    if power >= 1.0 {
        nbt.insert("crit".into(), Tag::Byte(1));
    }
    // `pickup`: creative-only from a creative player or an endless bow, else anyone's.
    let endless = creative || (infinite && item == DRAGON_ARROW);
    nbt.insert("pickup".into(), Tag::Byte(if endless { 2 } else { 1 }));
    let dimension = level.dimension_id().to_string();
    let from = [at[0], at[1] + eye - 0.1, at[2]];
    let Some(id) = host.summon(&dimension, "minecraft:arrow", from, nbt) else { return false };
    launched(host, id);
    let pitch_shift = (1.0 / (unit() * 0.4 + 1.2) + power * 0.5) as f32;
    let _ = level.play_sound(host, "minecraft:entity.arrow.shoot", at, SoundSource::Players, 1.0, pitch_shift);
    if !creative {
        if let Some(living) = host.living(pe) {
            let main = living.hand_item(&*host, Hand::Main).is_some_and(|s| s.item().id(&*host) == DRAGON_BOW);
            let slot = if main { mod_api::EquipmentSlot::MainHand } else { mod_api::EquipmentSlot::OffHand };
            let _ = living.hurt_and_break(host, slot, 1);
        }
        if !endless && let Some((slot, stack)) = ammo {
            let _ = player.set_inventory_slot(host, slot, stack.shrink(1));
        }
    }
    true
}

struct DragonBowPart;

#[mod_api::horizon_part]
impl ItemPart for DragonBowPart {
    fn use_duration(&self, _: &dyn mod_api::Host, event: &mut UseDurationEvent<'_>) {
        event.duration = 72_000;
    }

    fn use_animation(&self, _: &dyn ClientHost, event: &mut UseAnimationEvent<'_>) {
        *event.animation = UseAnimation::Bow;
    }

    /// `BowItem.use`: with nothing to shoot, outside creative, it isn't drawn.
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        if let HostSide::Server(host) = host
            && let Some(p) = host.player(event.player)
            && !p.is_creative(&*host).unwrap_or(false)
            && first_dragon_arrow(&*host, p).is_none()
        {
            return Some(InteractionResult::Fail);
        }
        None
    }

    fn release_using(&self, host: HostSide, event: &mut ReleaseUsingEvent<'_>) {
        let HostSide::Server(host) = host else { return };
        if event.entity.is_some() {
            return;
        }
        let Some(player) = host.players().acting_player() else { return };
        let shot = loose(host, player, event.stack, 72_000 - event.time_left);
        event.used = shot;
    }
}

pub fn register(r: &mut dyn Registrar) {
    let key = r.item_key(DRAGON_BOW);
    r.attach_item_part(key, "dragon_bow", Arc::new(DragonBowPart));
    let _ = PARTICLES.set([
        r.particle_key("minecraft:cloud"),
        r.particle_key("minecraft:dust"),
        r.particle_key("minecraft:bubble"),
        r.particle_key("minecraft:splash"),
    ]);
}

/// When the server stops.
pub fn forget_all() {
    FLYING.lock().unwrap_or_else(|p| p.into_inner()).clear();
    HITS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}
