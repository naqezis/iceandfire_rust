//! The ghost sword (`ItemGhostSword`) and the blade it throws (`EntityGhostSword`, drawn by
//! `RenderGhostSword`).
//!
//! Swung at nothing (`PlayerInteractEvent.LeftClickEmpty`, which the client tells the server as
//! `MessageSwingArm`), the sword in the main hand throws a ghostly copy of itself unless it rests:
//! from just below the eyes along the look, at a speed of 1 with a spread of 0.5, carrying half
//! the sword's attack damage. The thrower moans (`ZOMBIE_INFECT`), the sword wears by one and
//! rests ten ticks.
//!
//! The blade flies through blocks without falling and slows by a hundredth a tick. The first thing
//! it meets (ghosts excepted, and the tame creature its thrower rides) is hurt by its speed times
//! its damage, rounded up, as indirect magic from the thrower, and the blade is gone; a blow that
//! doesn't land turns it back at a tenth of its speed. It is gone once it has lived 200 ticks and
//! crosses less than 0.1 a tick. It sheds a sneeze mote each tick and spins as it flies.
//!
//! Here the blade is a thrown type of the mod's own (`entity_type/ghost_sword.json`, on the
//! snowball, without gravity), flown by the mod as the pixie charge is. Its item is the sword,
//! whose use is refused so that no hand throws it as a snowball.
use mod_api::{
    BlockEntityDrawContext, Compound, EntityRef, EntityRenderState, EntityRenderer, EquipmentSlot, HostSide,
    InteractionResult, ItemDisplayContext, ItemPart, ItemStack, ParticleKey, ParticleOptions, PayloadId,
    ProjectileImpactEvent, Registrar, ServerHost, SoundSource, Tag, ToServer, UseItemEvent, VarInt,
};
use std::sync::{LazyLock, Mutex, OnceLock};

/// The blade's entity type.
pub const TYPE: &str = "iceandfire:ghost_sword";
/// The sword.
pub const SWORD: &str = "iceandfire:ghost_sword";
/// `sized(0.5F, 0.5F)`.
pub const SIZE: [f32; 3] = [0.5, 0.5, 0.425];
/// The sword's own attack damage (`SwordItem(GHOST_SWORD_TOOL_MATERIAL, 5, -1)`), for a stack that
/// names none of its own.
const ATTACK: f64 = 10.0;
/// The tag the mod gives the blades it throws: any other is gone as it comes.
const THROWN: &str = "iaf_ghost_sword";

/// A blade in flight, as the server flies it.
struct Blade {
    id: u32,
    /// The move it makes in its next tick (`getDeltaMovement`).
    v: [f64; 3],
    /// `getBaseDamage`.
    damage: f64,
    /// `tickCount`.
    age: u32,
    /// The game time of the last tick it was flown in (first, the tick it was thrown in): it
    /// flies once a tick of its level, and not while the game is frozen.
    last: i64,
    owner: u32,
    /// The thrower is a player: a player it may not harm it passes by.
    by_player: bool,
    /// What it met this tick, nearest first.
    hits: Vec<u32>,
}

static BLADES: LazyLock<Mutex<Vec<Blade>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// The players who swung at nothing since the last tick end.
static SWINGS: LazyLock<Mutex<Vec<u128>>> = LazyLock::new(|| Mutex::new(Vec::new()));
static RNG: LazyLock<Mutex<u64>> = LazyLock::new(|| Mutex::new(0x6705_7A0D_5EED_0001));
static TOKEN: OnceLock<ToServer<VarInt>> = OnceLock::new();
static SNEEZE: OnceLock<ParticleKey> = OnceLock::new();
/// The sword the client draws for a blade.
static DRAWN: Mutex<Option<ItemStack>> = Mutex::new(None);

fn unit() -> f64 {
    let mut r = RNG.lock().unwrap_or_else(|p| p.into_inner());
    let mut z = r.wrapping_add(0x9E37_79B9_7F4A_7C15);
    *r = z;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
}

/// `RandomSource.triangle(0, spread)`.
fn triangle(spread: f64) -> f64 {
    spread * (unit() - unit())
}

/// At load: the sword's part, the mote, and the payload that says a player swung at nothing.
pub fn register(r: &mut dyn Registrar) {
    let sword = r.item_key(SWORD);
    r.attach_item_part(sword, "ghost_sword", std::sync::Arc::new(SwordPart));
    let _ = SNEEZE.set(r.particle_key("minecraft:sneeze"));
    let token = r.payload_handlers().registrar("1").play_to_server_typed::<VarInt>(
        PayloadId("iceandfire:swing_arm".into()),
        |_, cx| {
            let player = cx.player().map_err(|e| format!("{e:?}"))?;
            SWINGS.lock().unwrap_or_else(|p| p.into_inner()).push(player.uuid());
            Ok(())
        },
    );
    let _ = TOKEN.set(token);
}

/// The sword: a sword has no use of its own, and the blade's type must not throw it.
struct SwordPart;

#[mod_api::horizon_part]
impl ItemPart for SwordPart {
    fn use_item(&self, _host: HostSide, _event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        Some(InteractionResult::Fail)
    }
}

/// The local player swung at nothing (`onPlayerLeftClick`): the server is told
/// (`MessageSwingArm`), whatever is in hand, as Ice and Fire does.
pub fn left_click_empty(host: &mut dyn mod_api::ClientHost) {
    if let Some(token) = TOKEN.get() {
        let _ = token.send(host, &VarInt(0));
    }
}

/// Each client tick: the sword a blade is drawn as.
pub fn client_tick(host: &mut dyn mod_api::ClientHost) {
    let mut drawn = DRAWN.lock().unwrap_or_else(|p| p.into_inner());
    if drawn.is_none()
        && let Ok(id) = mod_api::Identifier::parse(SWORD)
    {
        *drawn = host.item_key(&id).and_then(|k| ItemStack::new(k, 1));
    }
}

/// The attack damage the stack gives in the main hand: its own modifiers when it has any, else
/// the sword's.
fn attack_damage(host: &dyn ServerHost, stack: &ItemStack) -> f64 {
    let Some(nbt) = stack.to_nbt(host) else { return ATTACK };
    let Some(Tag::Compound(components)) = nbt.get(&"components".into()) else { return ATTACK };
    let modifiers = match components.get(&"minecraft:attribute_modifiers".into()) {
        Some(Tag::List(list)) => list,
        Some(Tag::Compound(c)) => match c.get(&"modifiers".into()) {
            Some(Tag::List(list)) => list,
            _ => return ATTACK,
        },
        _ => return ATTACK,
    };
    let text = |c: &Compound, key: &str| match c.get(&key.into()) {
        Some(Tag::String(s)) => s.to_string().unwrap_or_default(),
        _ => String::new(),
    };
    let mut total = 0.0;
    for m in modifiers {
        let Tag::Compound(m) = m else { continue };
        let kind = text(m, "type");
        let slot = text(m, "slot");
        if kind.trim_start_matches("minecraft:") != "attack_damage" || !matches!(slot.as_str(), "" | "any" | "hand" | "mainhand") {
            continue;
        }
        total += match m.get(&"amount".into()) {
            Some(Tag::Double(bits)) => f64::from_bits(*bits),
            Some(Tag::Float(bits)) => f32::from_bits(*bits) as f64,
            _ => 0.0,
        };
    }
    total
}

/// `spawnGhostSwordEntity` for a player who swung at nothing with the sword in the main hand.
fn throw(host: &mut dyn ServerHost, uuid: u128) {
    let Some(player) = host.player(uuid) else { return };
    let pe = player.entity();
    let Some(l) = host.living(pe) else { return };
    let Some(held) = l.hand_item(&*host, mod_api::Hand::Main) else { return };
    if held.item().id(&*host) != SWORD || player.has_item_cooldown(&*host, SWORD).unwrap_or(false) {
        return;
    }
    let (Some(level), Some(pos), Some(eye), Some([yaw, pitch])) =
        (pe.level(&*host), pe.position(&*host), pe.eye_position(&*host), pe.rotation(&*host))
    else {
        return;
    };
    let damage = attack_damage(&*host, &held) * 0.5;
    let _ = level.play_sound(host, "minecraft:entity.zombie.infect", pos, SoundSource::Players, 1.0, 1.0);
    // `shootFromRotation(xRot, yRot, 0, 1, 0.5)`: the look, scattered, with the thrower's own
    // movement (its fall only when airborne).
    let (y, p) = ((yaw as f64).to_radians(), (pitch as f64).to_radians());
    let dir = [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()];
    let spread = 0.017_227_5 * 0.5;
    let mut v = [dir[0] + triangle(spread), dir[1] + triangle(spread), dir[2] + triangle(spread)];
    let own = pe.velocity(&*host).unwrap_or([0.0; 3]);
    v[0] += own[0];
    v[2] += own[2];
    if !pe.on_ground(&*host).unwrap_or(true) {
        v[1] += own[1];
    }
    let horizontal = (v[0] * v[0] + v[2] * v[2]).sqrt();
    let blade_yaw = v[0].atan2(v[2]).to_degrees() as f32;
    let blade_pitch = v[1].atan2(horizontal).to_degrees() as f32;
    let mut nbt = Compound::new();
    nbt.insert("Motion".into(), Tag::List(v.iter().map(|m| Tag::Double(m.to_bits())).collect()));
    nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(blade_yaw.to_bits()), Tag::Float(blade_pitch.to_bits())]));
    nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(uuid).to_vec()));
    nbt.insert("NoGravity".into(), Tag::Byte(1));
    nbt.insert("Tags".into(), Tag::List(vec![Tag::String(THROWN.into())]));
    // `AbstractArrow(type, shooter, level)`: from the shooter's eyes, a tenth lower.
    let at = [pos[0], eye[1] - 0.1, pos[2]];
    let dimension = level.dimension_id().to_string();
    if let Some(id) = host.summon(&dimension, TYPE, at, nbt)
        && let Some(blade) = host.entity(id)
    {
        if let Some(proj) = host.projectile(blade) {
            let _ = proj.set_owner(host, Some(pe));
        }
        // The snowball slows by a hundredth before it moves: it is handed its move over 0.99.
        let _ = blade.set_velocity(host, [v[0] / 0.99, v[1] / 0.99, v[2] / 0.99]);
        let born = level.game_time(&*host).unwrap_or(0);
        let mut blades = BLADES.lock().unwrap_or_else(|p| p.into_inner());
        blades.retain(|b| b.id != id);
        blades.push(Blade { id, v, damage, age: 0, last: born, owner: pe.id(), by_player: true, hits: Vec::new() });
    }
    // `hurtAndBreak(1)` (none in creative), then ten ticks' rest.
    let _ = l.hurt_and_break(host, EquipmentSlot::MainHand, 1);
    let _ = player.set_item_cooldown(host, SWORD, 10);
}

/// A blade joined its level: one the mod threw is flown; any other (thrown by hand, summoned, or
/// saved in flight) is gone.
pub fn adopt(host: &mut dyn ServerHost, id: u32, loaded_from_disk: bool) {
    if BLADES.lock().unwrap_or_else(|p| p.into_inner()).iter().any(|b| b.id == id) {
        return;
    }
    let Some(entity) = host.entity(id) else { return };
    if !loaded_from_disk && entity.tags(&*host).unwrap_or_default().iter().any(|t| t == THROWN) {
        return;
    }
    let _ = entity.discard(host);
}

/// The end of a server tick: the swings heard, then each blade's tick.
pub fn tick_end(host: &mut dyn ServerHost) {
    let swings = std::mem::take(&mut *SWINGS.lock().unwrap_or_else(|p| p.into_inner()));
    for uuid in swings {
        throw(host, uuid);
    }
    let blades = std::mem::take(&mut *BLADES.lock().unwrap_or_else(|p| p.into_inner()));
    if blades.is_empty() {
        return;
    }
    let mut flying = Vec::with_capacity(blades.len());
    for mut b in blades {
        let Some(entity) = host.entity(b.id) else { continue };
        let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host)) else { continue };
        let now = level.game_time(&*host).unwrap_or(b.last + 1);
        if now <= b.last {
            flying.push(b);
            continue;
        }
        b.last = now;
        b.age += 1;
        // `AbstractArrow.tick`: it moved, and slows by a hundredth.
        for k in 0..3 {
            b.v[k] *= 0.99;
        }
        if (b.v[0] * b.v[0] + b.v[2] * b.v[2]).sqrt() < 0.1 && b.age > 200 {
            let _ = entity.discard(host);
            continue;
        }
        // A sneeze mote somewhere about it, drifting south.
        if let Some(&key) = SNEEZE.get() {
            let at = [pos[0] + unit() - 0.5, pos[1] + unit() * 0.5, pos[2] + unit() - 0.5];
            let _ = level.send_particles(host, &ParticleOptions::simple(key), None, at, [0.0, 0.0, 0.01], 1.0, 0);
        }
        if let Some(victim) = std::mem::take(&mut b.hits).into_iter().next()
            && strike(host, &mut b, entity, victim)
        {
            continue;
        }
        sync(host, entity, &b);
        flying.push(b);
    }
    BLADES.lock().unwrap_or_else(|p| p.into_inner()).extend(flying);
}

/// The blade's next move, told to its watchers each tick (see [`super::fly_projectile`]).
fn sync(host: &mut dyn ServerHost, entity: EntityRef, b: &Blade) {
    let owner = host.entity(b.owner);
    super::fly_projectile(host, entity, owner, b.v);
}

/// `onHitEntity`: hurt by its speed times its damage, rounded up, as indirect magic from its
/// thrower (plain magic without one); then gone, unless it was an enderman. A blow that doesn't
/// land turns it back at a tenth of its speed (a player its thrower may not harm it passes by).
/// True when the blade is gone.
fn strike(host: &mut dyn ServerHost, b: &mut Blade, blade: EntityRef, victim: u32) -> bool {
    let Some(target) = host.entity(victim) else { return false };
    let speed = (b.v[0] * b.v[0] + b.v[1] * b.v[1] + b.v[2] * b.v[2]).sqrt();
    let amount = (speed * b.damage).max(0.0).ceil() as f32;
    let owner = host.entity(b.owner);
    let landed = match owner {
        Some(owner) => target.hurt(host, "minecraft:indirect_magic", amount, Some(blade), Some(owner)),
        None => target.hurt(host, "minecraft:magic", amount, None, None),
    }
    .unwrap_or(false);
    let kind = target.kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
    if landed {
        if kind == "minecraft:enderman" {
            return false;
        }
        let _ = blade.discard(host);
        return true;
    }
    if b.by_player && kind == "minecraft:player" {
        return false;
    }
    for k in 0..3 {
        b.v[k] *= -0.1;
    }
    if b.v.iter().map(|m| m * m).sum::<f64>() < 1.0e-7 {
        let _ = blade.discard(host);
        return true;
    }
    false
}

/// A blade meets something: blocks it goes through; anything but its thrower in its first ticks
/// is struck at the end of the tick. True to cancel the impact (the blade flies on).
pub fn impact(event: &ProjectileImpactEvent<'_>) -> bool {
    let mut blades = BLADES.lock().unwrap_or_else(|p| p.into_inner());
    let Some(b) = blades.iter_mut().find(|b| b.id == event.projectile) else { return true };
    if let Some(victim) = event.entity
        && !(victim == b.owner && b.age < 3)
        && !b.hits.contains(&victim)
    {
        b.hits.push(victim);
    }
    true
}

pub fn forget_all() {
    BLADES.lock().unwrap_or_else(|p| p.into_inner()).clear();
    SWINGS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// `RenderGhostSword`: the sword, twice its size and lit by a full block light, along the blade's
/// flight as an arrow is drawn, half a block up, turning a twelfth of a turn a tick.
pub struct BladeRenderer;

impl EntityRenderer for BladeRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(stack) = DRAWN.lock().unwrap_or_else(|p| p.into_inner()).clone() else { return Ok(()) };
        draw.push();
        // `240`: block light 15, no sky light (the draw's light is sky in bits 0..8, block 8..16).
        draw.set_light(0xF000);
        draw.rotate_about([0.0, 1.0, 0.0], entity.yaw - 90.0, [0.0; 3]);
        draw.rotate_about([0.0, 0.0, 1.0], entity.pitch, [0.0; 3]);
        draw.translate([0.0, 0.5, 0.0]);
        draw.scale([2.0, 2.0, 2.0]);
        draw.rotate_about([0.0, 0.0, 1.0], -entity.age * 30.0, [0.0; 3]);
        draw.translate([0.0, -0.15, 0.0]);
        draw.item(&stack, ItemDisplayContext::Ground, None, entity.id as i32);
        draw.pop();
        Ok(())
    }
}
