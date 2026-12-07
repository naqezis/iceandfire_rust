//! The pixie wand (`ItemPixieWand`) and its charge (`EntityPixieCharge`, drawn as nothing but its
//! motes, `RenderNothing`).
//!
//! The wand shoots a charge for a pixie dust (none in creative or with Infinity), from a block
//! above the player's feet along their look; it wears by one and rests five ticks. The charge
//! is Ice and Fire's fireball: pushed along by a power that fades by a twentieth each tick, it
//! goes through blocks, lifts and lights up what it hits (levitation and glowing for five
//! seconds), hurts it by 5 as magic, and one time in three leaves a pixie dust; it is gone after
//! 30 ticks, or at a hit after its fourth.
//!
//! Here it is a thrown type of the mod's own (`entity_type/pixie_charge.json`, on the snowball,
//! without gravity), flown by the mod as the lich's skull is: each server tick sets the move Ice
//! and Fire's tick gives it. Its item is the wand, whose use is the shot, so that no hand throws
//! it as a snowball (pixie dust, its first item, was thrown instead of eaten).
use crate::creature::pixie;
use crate::ride::{look, next, unit};
use mod_api::{
    ActiveEffect, BlockEntityDrawContext, Compound, EntityRef, EntityRenderState, EntityRenderer, Hand, HostSide,
    InteractionResult, ItemPart, ItemStack, ProjectileImpactEvent, ServerHost, SoundSource, Tag, UseItemEvent,
};
use std::sync::{LazyLock, Mutex};

pub const CHARGE: &str = "iceandfire:pixie_charge";
pub const WAND: &str = "iceandfire:pixie_wand";
const DUST: &str = "iceandfire:pixie_dust";
/// `sized(0.5F, 0.5F)`.
pub const SIZE: [f32; 3] = [0.5, 0.5, 0.425];

/// A charge in flight, as the server flies it.
struct Charge {
    id: u32,
    /// The move it makes in its next tick.
    v: [f64; 3],
    /// `xPower`, `yPower`, `zPower`.
    power: [f64; 3],
    /// `tickCount`.
    age: u32,
    /// The game time of the last tick it was flown in (first, the tick it was shot in): it flies
    /// once a tick of its level, and not while the game is frozen.
    last: i64,
    owner: u32,
    /// Its shooter is a player in creative: it leaves no dust.
    creative: bool,
    /// Its motes' colour (`PARTICLE_RGB[nextInt(4)]`).
    color: usize,
    /// What it hit this tick, for the end of the tick.
    hits: Vec<u32>,
    rng: u64,
}

static CHARGES: LazyLock<Mutex<Vec<Charge>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn gaussian(rng: &mut u64) -> f64 {
    let a = unit(rng).max(1e-12);
    let b = unit(rng);
    (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
}

/// The wand (`ItemPixieWand.use`).
pub struct WandPart;

#[mod_api::horizon_part]
impl ItemPart for WandPart {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
        shoot(host, event.player, event.hand, event.stack);
        Some(InteractionResult::Success)
    }
}

/// `findAmmo`: pixie dust in the off hand, the main hand, then the first in the inventory.
fn ammo(host: &dyn ServerHost, player: mod_api::PlayerRef) -> Option<(Option<Hand>, u32, ItemStack)> {
    let l = host.living(player.entity())?;
    for hand in [Hand::Off, Hand::Main] {
        if let Some(s) = l.hand_item(host, hand)
            && s.item().id(host) == DUST
        {
            return Some((Some(hand), 0, s));
        }
    }
    player
        .inventory_slots(host)
        .unwrap_or_default()
        .into_iter()
        .find(|(_, s)| s.item().id(host) == DUST)
        .map(|(slot, s)| (None, slot, s))
}

fn shoot(host: &mut dyn ServerHost, player: u128, hand: Hand, held: &ItemStack) {
    let Some(p) = host.player(player) else { return };
    let pe = p.entity();
    let (Some(level), Some(pos), Some([yaw, pitch])) = (pe.level(&*host), pe.position(&*host), pe.rotation(&*host)) else { return };
    let Some(l) = host.living(pe) else { return };
    let _ = l.swing(host, hand, false);
    let creative = p.is_creative(&*host).unwrap_or(false);
    let infinity = crate::creature::statue::enchantment_level(&*host, held, "minecraft:infinity") > 0;
    let found = ammo(&*host, p);
    if found.is_none() && !(creative || infinity) {
        return;
    }
    // `isInfinite`: Infinity spares the dust.
    if let Some((in_hand, slot, stack)) = found
        && !creative
        && !infinity
    {
        let rest = stack.shrink(1);
        match in_hand {
            Some(h) => {
                let _ = l.set_hand_item(host, h, rest);
            }
            None => {
                let _ = p.set_inventory_slot(host, slot, rest);
            }
        }
    }
    let now = level.game_time(&*host).unwrap_or(0);
    let mut rng = (now as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ pe.id() as u64 | 1;
    let (dir, _) = look(yaw, pitch);
    let d = [
        dir[0] + gaussian(&mut rng) * 0.0075,
        dir[1] + gaussian(&mut rng) * 0.0075,
        dir[2] + gaussian(&mut rng) * 0.0075,
    ];
    let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-9);
    let power = [d[0] / n * 0.07, d[1] / n * 0.07, d[2] / n * 0.07];
    let at = [pos[0], pos[1] + 1.0, pos[2]];
    let dimension = level.dimension_id().to_string();
    let mut nbt = Compound::new();
    if let Some(uuid) = pe.uuid(host) {
        nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(uuid).to_vec()));
    }
    nbt.insert("NoGravity".into(), Tag::Byte(1));
    if let Some(id) = host.summon(&dimension, CHARGE, at, nbt) {
        if let Some(proj) = host.entity(id).and_then(|e| host.projectile(e)) {
            let _ = proj.set_owner(host, Some(pe));
        }
        let color = (next(&mut rng) % 4) as usize;
        let mut charges = CHARGES.lock().unwrap_or_else(|p| p.into_inner());
        charges.retain(|c| c.id != id);
        charges.push(Charge { id, v: [0.0; 3], power, age: 0, last: now, owner: pe.id(), creative, color, hits: Vec::new(), rng: next(&mut rng) | 1 });
    }
    let pitch = 0.75 + 0.5 * unit(&mut rng) as f32;
    let _ = level.play_sound(host, "iceandfire:pixie_wand", pos, SoundSource::Players, 1.0, pitch);
    // `hurtAndBreak(1)`: worn by one, broken at its last point.
    if !creative {
        let mut worn = held.clone();
        worn.set_damage(held.damage() + 1);
        let max = host.max_damage(held.item()).unwrap_or(500);
        if worn.damage() >= max {
            let _ = l.set_hand_item(host, hand, None);
            let _ = pe.broadcast_event(host, if hand == Hand::Main { 47 } else { 48 });
        } else {
            let _ = l.set_hand_item(host, hand, Some(worn));
        }
    }
    let _ = p.set_item_cooldown(host, WAND, 5);
}

/// A charge joined its level that the mod is not flying (saved in flight): it was about to fade,
/// and goes.
pub fn adopt(host: &mut dyn ServerHost, id: u32) {
    if CHARGES.lock().unwrap_or_else(|p| p.into_inner()).iter().any(|c| c.id == id) {
        return;
    }
    if let Some(e) = host.entity(id) {
        let _ = e.discard(host);
    }
}

/// The end of a server tick: each charge's hits, its motes and its next move.
pub fn steer(host: &mut dyn ServerHost) {
    let charges = std::mem::take(&mut *CHARGES.lock().unwrap_or_else(|p| p.into_inner()));
    if charges.is_empty() {
        return;
    }
    let mut flying = Vec::with_capacity(charges.len());
    'each: for mut c in charges {
        let Some(entity) = host.entity(c.id) else { continue };
        let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host)) else { continue };
        let now = level.game_time(&*host).unwrap_or(c.last + 1);
        if now <= c.last {
            flying.push(c);
            continue;
        }
        c.last = now;
        c.age += 1;
        for victim in std::mem::take(&mut c.hits) {
            if strike(host, &mut c, entity, victim) {
                continue 'each;
            }
        }
        if c.age > 30 {
            let _ = entity.discard(host);
            continue;
        }
        // Its motes, five a tick close about it.
        if let Some(&key) = pixie::PARTICLE.get() {
            let mut options = mod_api::ParticleOptions::simple(key);
            let [r, g, b] = pixie::RGB[c.color];
            options.color = [r, g, b, 1.0];
            options.scale = 0.75;
            for _ in 0..5 {
                let mut off = || unit(&mut c.rng) * 0.15 * if next(&mut c.rng) & 1 == 0 { -1.0 } else { 1.0 };
                let at = [pos[0] + off(), pos[1] + off(), pos[2] + off()];
                let _ = level.send_particles(host, &options, None, at, [0.0; 3], 0.0, 1);
            }
        }
        // `tick`: its move this tick was its velocity; then the velocity takes the power, a
        // twentieth goes (`getInertia`), the power fades by a twentieth and pushes once more.
        for k in 0..3 {
            c.v[k] = (c.v[k] + c.power[k]) * 0.95;
            c.power[k] *= 0.95;
            c.v[k] += c.power[k];
        }
        // The snowball slows by a hundredth before it moves: it is handed the move over 0.99.
        let _ = entity.set_velocity(host, [c.v[0] / 0.99, c.v[1] / 0.99, c.v[2] / 0.99]);
        flying.push(c);
    }
    CHARGES.lock().unwrap_or_else(|p| p.into_inner()).extend(flying);
}

/// `onHit` on something that isn't its shooter: lifted and lit for five seconds, hurt by 5 as
/// magic, and one time in three a pixie dust where the charge is (not for a creative shooter).
/// True when the charge is gone (it goes at a hit after its fourth tick).
fn strike(host: &mut dyn ServerHost, c: &mut Charge, charge: EntityRef, victim: u32) -> bool {
    let Some(target) = host.entity(victim) else { return false };
    if let Some(l) = host.living(target) {
        for effect in ["minecraft:levitation", "minecraft:glowing"] {
            if let Some(key) = host.effect_key(effect) {
                let _ = l.add_effect(host, &ActiveEffect::new(key, 100, 0, false, true, true));
            }
        }
        let owner = host.entity(c.owner);
        let _ = target.hurt(host, "minecraft:indirect_magic", 5.0, owner, None);
    }
    if !c.creative
        && next(&mut c.rng) % 3 == 0
        && let (Some(level), Some(pos)) = (charge.level(&*host), charge.position(&*host))
        && let Some(dust) = crate::creature::stack(&*host, DUST, 1)
    {
        let _ = level.spawn_item(host, pos[0], pos[1] + 0.45, pos[2], dust, 10);
    }
    if c.age > 4 {
        let _ = charge.discard(host);
        return true;
    }
    false
}

/// A charge meets something: blocks it goes through, its shooter it passes; anything else is
/// struck at the end of the tick. True to cancel the impact (the charge flies on).
pub fn impact(event: &ProjectileImpactEvent<'_>) -> bool {
    let mut charges = CHARGES.lock().unwrap_or_else(|p| p.into_inner());
    let Some(c) = charges.iter_mut().find(|c| c.id == event.projectile) else { return true };
    if let Some(victim) = event.entity
        && victim != c.owner
        && !c.hits.contains(&victim)
    {
        c.hits.push(victim);
    }
    true
}

pub fn forget_all() {
    CHARGES.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// `RenderNothing`: only its motes show.
pub struct ChargeRenderer;

impl EntityRenderer for ChargeRenderer {
    fn submit(&self, _entity: &EntityRenderState, _draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        Ok(())
    }
}
