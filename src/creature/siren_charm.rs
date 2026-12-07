//! A siren's song (`SirenData`), the siren flute's love (`MiscData.loveTicks`, `ItemSirenFlute`,
//! `ServerEvents.onLivingAttacked`) and the charmed player's pink sight (`ClientEvents` with the
//! post effect `shaders/post/siren.json`).
//!
//! Ice and Fire runs the charm on both sides each tick; a player's pull is its client's. Here the
//! server works it out and tells the player's client the new speed (`player_set_velocity`), and
//! tells it whether it is charmed (a payload) for the pink sight.
use super::siren;
use super::{CreatureData, CREATURE};
use mod_api::{
    AttachmentCodec, AttachmentError, AttachmentType, ClientHost, Compound, DrawContext, EntityRef, EquipmentSlot, Holder,
    HostSide, InteractionResult, ItemPart, ParticleKey, ParticleOptions, PayloadId, PlayerRef, Registrar, ServerHost,
    SoundSource, Tag, ToClient, UseItemEvent,
};
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex, OnceLock};

/// `sirenMaxSingTime`: a charm breaks after this long.
const MAX_SING_TIME: i32 = 12000;
/// The flute's `loveTicks`, wear and cooldown.
const LOVE_TICKS: u32 = 600;
const FLUTE_COOLDOWN: i32 = 900;
pub const FLUTE: &str = "iceandfire:siren_flute";

/// `particle_key`s: `minecraft:heart`.
pub static PARTICLES: OnceLock<[ParticleKey; 1]> = OnceLock::new();

/// One charmed by a siren (`SirenData`): the siren, how long, and whether it is pulled now.
struct Charm {
    siren: u32,
    time: i32,
    charmed: bool,
    /// What its client was last told (the siren's hair, or none).
    told: Option<u8>,
    /// A player's place last tick: its client moves it, so its speed is read from how far it went.
    last: Option<[f64; 3]>,
}

static CHARMS: LazyLock<Mutex<HashMap<u32, Charm>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static RNG: LazyLock<Mutex<u64>> = LazyLock::new(|| Mutex::new(0x2545_F491_4F6C_DD1D));

fn roll(bound: u64) -> u64 {
    let mut r = RNG.lock().unwrap_or_else(|p| p.into_inner());
    *r ^= *r << 13;
    *r ^= *r >> 7;
    *r ^= *r << 17;
    *r % bound.max(1)
}

fn kind_of(host: &dyn ServerHost, e: EntityRef) -> String {
    e.kind(host).map(|k| k.id(host)).unwrap_or_default()
}

fn player_of(host: &mut dyn ServerHost, e: EntityRef) -> Option<PlayerRef> {
    if kind_of(&*host, e) != "minecraft:player" {
        return None;
    }
    e.uuid(host).and_then(|u| host.player(u))
}

/// `SIREN_PREY`: players but creative ones and spectators, and villagers.
fn hears(host: &mut dyn ServerHost, e: EntityRef) -> bool {
    match player_of(host, e) {
        Some(p) => !p.is_creative(&*host).unwrap_or(false) && !p.is_spectator(&*host).unwrap_or(false),
        None => host.entity_type_in_tag(&kind_of(&*host, e), "iceandfire:villagers"),
    }
}

/// `isWearingEarplugs`: the earplugs on its head, or a helmet whose name says earmuffs.
pub fn wears_earplugs(host: &dyn ServerHost, e: EntityRef) -> bool {
    host.living(e).and_then(|l| l.equipment(host, EquipmentSlot::Head)).is_some_and(|s| {
        let id = s.item().id(host);
        id == "iceandfire:earplugs" || id.contains("earmuff")
    })
}

/// `updateLure`, every twentieth tick of a siren that sings on its rock: everything within ±50
/// (±12 up and down) that hears it and wears no earplugs is its, unless another siren holds it
/// and pulls it now.
pub fn lure(host: &mut dyn ServerHost, siren: EntityRef, _data: &CreatureData, pos: [f64; 3]) {
    let Some(level) = siren.level(&*host) else { return };
    let w = siren::SIZE[0] as f64 / 2.0 + 50.0;
    let lo = [pos[0] - w, pos[1] - 12.0, pos[2] - w];
    let hi = [pos[0] + w, pos[1] + siren::SIZE[1] as f64 + 12.0, pos[2] + w];
    let near = level.entities_in(&*host, lo, hi).unwrap_or_default();
    let mut prey = Vec::new();
    for e in near {
        if host.living(e).is_some() && hears(host, e) && !wears_earplugs(&*host, e) {
            prey.push(e);
        }
    }
    let mut charms = CHARMS.lock().unwrap_or_else(|p| p.into_inner());
    for e in prey {
        let charm = charms.entry(e.id()).or_insert(Charm { siren: 0, time: 0, charmed: false, told: None, last: None });
        if charm.charmed || charm.siren == 0 {
            charm.siren = siren.id();
            charm.charmed = true;
        }
    }
}

/// `tickCharmed`, at the end of each server tick for everything a siren holds.
pub fn tick(host: &mut dyn ServerHost) {
    let ids: Vec<u32> = CHARMS.lock().unwrap_or_else(|p| p.into_inner()).keys().copied().collect();
    for id in ids {
        let Some(holder) = host.entity(id) else {
            CHARMS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            continue;
        };
        let siren_id = CHARMS.lock().unwrap_or_else(|p| p.into_inner()).get(&id).map(|c| c.siren).unwrap_or(0);
        let siren = host.entity(siren_id).filter(|s| kind_of(&*host, *s) == siren::TYPE);
        let Some(siren) = siren else {
            clear(host, id);
            continue;
        };
        let data = CREATURE.get(host, Holder::Entity(siren_id)).unwrap_or_default();
        let siren_wet = siren.is_in_water(&*host).unwrap_or(false);
        if siren::actually_singing(&data, siren_wet) {
            pull(host, holder, siren, &data);
        }
        tell(host, holder, &data);
    }
}

/// One tick of a charm while its siren sings on its rock.
fn pull(host: &mut dyn ServerHost, holder: EntityRef, siren: EntityRef, data: &CreatureData) {
    let id = holder.id();
    let (Some(hp), Some(sp)) = (holder.position(&*host), siren.position(&*host)) else { return };
    let distance = ((hp[0] - sp[0]).powi(2) + (hp[1] - sp[1]).powi(2) + (hp[2] - sp[2]).powi(2)).sqrt();
    let time = CHARMS.lock().unwrap_or_else(|p| p.into_inner()).get(&id).map(|c| c.time).unwrap_or(0);
    // Earplugs, or its time is up: the siren rests.
    if wears_earplugs(&*host, holder) || time > MAX_SING_TIME {
        siren::rest(siren.id());
        clear(host, id);
        return;
    }
    let player = player_of(host, holder);
    let away = player.is_some_and(|p| p.is_creative(&*host).unwrap_or(false) || p.is_spectator(&*host).unwrap_or(false));
    let dead = host.living(siren).and_then(|l| l.health(&*host)).is_none_or(|h| h <= 0.0);
    if dead || distance > siren::SEARCH_RANGE * 2.0 || away {
        clear(host, id);
        return;
    }
    // Close enough: the song stops and the siren goes for it, with its sisters.
    if distance < 5.0 {
        siren::rest(siren.id());
        siren::provoke(host, siren.id(), id);
        siren::trigger_others(host, siren.id(), id);
        clear(host, id);
        return;
    }
    if let Some(c) = CHARMS.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&id) {
        c.charmed = true;
        c.time += 1;
    }
    if roll(7) == 0 {
        hearts(host, holder);
    }
    // Its speed now. A villager's is the server's; a player's is its client's, which the server
    // reads from last tick's move slowed as the client slows it (the ground's 0.546, water's 0.8,
    // the air's 0.91 across; gravity and drag up and down).
    let on_ground = holder.on_ground(&*host).unwrap_or(false);
    let v = if player.is_some() {
        let last = CHARMS.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&id).and_then(|c| c.last.replace(hp));
        let m = last.map_or([0.0; 3], |l| [hp[0] - l[0], hp[1] - l[1], hp[2] - l[2]]);
        let wet = holder.is_in_water(&*host).unwrap_or(false);
        let f = if wet { 0.8 } else if on_ground { 0.546 } else { 0.91 };
        let vy = if on_ground { -0.0784 } else if wet { m[1] * 0.8 - 0.02 } else { (m[1] - 0.08) * 0.98 };
        [m[0] * f, vy, m[2] * f]
    } else {
        holder.velocity(&*host).unwrap_or([0.0; 3])
    };
    let k = 0.100000000372529;
    let mut nv = [
        v[0] + ((sp[0] - hp[0]).signum() * 0.5 - v[0]) * k,
        v[1] + ((sp[1] - hp[1] + 1.0).signum() * 0.5 - v[1]) * k,
        v[2] + ((sp[2] - hp[2]).signum() * 0.5 - v[2]) * k,
    ];
    // `horizontalCollision`: it jumps at what stops it.
    if on_ground && blocked(&*host, holder, hp, [nv[0], nv[2]]) {
        nv[1] = nv[1].max(0.42);
    }
    if holder.vehicle(&*host).is_some() {
        let _ = holder.stop_riding(host);
    }
    match player {
        Some(p) => {
            let _ = p.set_velocity(host, nv);
        }
        None => {
            let _ = holder.set_velocity(host, nv);
            // A villager's eyes turn to the siren (30 degrees a tick at most).
            let (dx, dz, dy) = (sp[0] - hp[0], sp[2] - hp[2], sp[1] - 1.0 - hp[1]);
            let r = (dx * dx + dz * dz).sqrt();
            let pitch = (-(dy.atan2(r).to_degrees())) as f32;
            let yaw = (dz.atan2(dx).to_degrees() - 90.0) as f32;
            if let Some([y0, p0]) = holder.rotation(&*host) {
                let turn = |a: f32, b: f32| {
                    let mut d = (b - a) % 360.0;
                    if d >= 180.0 {
                        d -= 360.0;
                    }
                    if d < -180.0 {
                        d += 360.0;
                    }
                    a + d.clamp(-30.0, 30.0)
                };
                let _ = holder.set_rotation(host, turn(y0, yaw), turn(p0, pitch));
            }
        }
    }
    let _ = data;
}

/// Whether the way ahead (its speed's direction, a tenth of a block on) is blocked at its feet.
fn blocked(host: &dyn ServerHost, e: EntityRef, at: [f64; 3], dir: [f64; 2]) -> bool {
    let (Some(level), Some(dims)) = (e.level(host), e.dimensions(host)) else { return false };
    let len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
    if len < 1.0e-6 {
        return false;
    }
    let (sx, sz) = (dir[0] / len * 0.1, dir[1] / len * 0.1);
    let h = dims[0] / 2.0;
    let b = [at[0] - h + sx, at[1] + 0.1, at[2] - h + sz, at[0] + h + sx, at[1] + dims[1].min(1.0), at[2] + h + sz];
    level.has_collisions(host, b) == Some(true)
}

/// Five hearts about it (`ParticleTypes.HEART`, up to 1.5 blocks out).
fn hearts(host: &mut dyn ServerHost, e: EntityRef) {
    let (Some(level), Some(at), Some(keys)) = (e.level(&*host), e.position(&*host), PARTICLES.get()) else { return };
    let _ = level.send_particles(host, &ParticleOptions::simple(keys[0]), None, at, [0.75, 0.75, 0.75], 0.0, 5);
}

/// `clearCharm`.
fn clear(host: &mut dyn ServerHost, id: u32) {
    let told = CHARMS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id).and_then(|c| c.told);
    if told.is_some()
        && let Some(e) = host.entity(id)
        && let Some(p) = player_of(host, e)
    {
        send(host, p, None);
    }
}

/// A charmed player's client learns of it (the pink sight), and of its end.
fn tell(host: &mut dyn ServerHost, holder: EntityRef, data: &CreatureData) {
    let Some(p) = player_of(host, holder) else { return };
    let now = {
        let charms = CHARMS.lock().unwrap_or_else(|p| p.into_inner());
        charms.get(&holder.id()).filter(|c| c.charmed).map(|_| data.variant.min(2))
    };
    let told = CHARMS.lock().unwrap_or_else(|p| p.into_inner()).get(&holder.id()).and_then(|c| c.told);
    if now != told {
        if let Some(c) = CHARMS.lock().unwrap_or_else(|p| p.into_inner()).get_mut(&holder.id()) {
            c.told = now;
        }
        send(host, p, now);
    }
}

/// A player leaves or dies: its charm goes.
pub fn forget(id: u32) {
    CHARMS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

pub fn forget_all() {
    CHARMS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    LOVED.lock().unwrap_or_else(|p| p.into_inner()).clear();
    *CHARMED_VIEW.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

// ---- the client's pink sight -------------------------------------------------------------------

static TOKEN: OnceLock<ToClient<String>> = OnceLock::new();
/// The local player's charm as the server said: the siren's hair, or none.
static CHARMED_VIEW: Mutex<Option<u8>> = Mutex::new(None);
/// The HUD layer the pink is drawn in, below every other.
pub const LAYER: &str = "iceandfire:siren_sight";

/// At load: the server's word to the client.
pub fn register(r: &mut dyn Registrar) {
    let token = r.payload_handlers().registrar("1").play_to_client_typed::<String>(
        PayloadId("iceandfire:siren_charm".into()),
        |line, _| {
            let hair = line.trim().parse::<i32>().unwrap_or(-1);
            *CHARMED_VIEW.lock().unwrap_or_else(|p| p.into_inner()) = (hair >= 0).then_some(hair.min(2) as u8);
            Ok(())
        },
    );
    let _ = TOKEN.set(token);
}

fn send(host: &mut dyn ServerHost, player: PlayerRef, hair: Option<u8>) {
    if let Some(token) = TOKEN.get() {
        let line = hair.map_or_else(|| "-1".to_string(), |h| h.to_string());
        let _ = token.send(host, player, &line);
    }
}

/// The pink sight (`siren.json`: the picture in rose-tinted grey) while charmed: a rose veil over
/// the world, under the HUD.
pub fn draw_sight(layer: &str, draw: &mut dyn DrawContext) {
    if layer != LAYER || CHARMED_VIEW.lock().unwrap_or_else(|p| p.into_inner()).is_none() {
        return;
    }
    let [w, h] = draw.size();
    draw.fill([0.0, 0.0, w, h], 0x80FF527A);
}

/// On the client, when the world closes.
pub fn client_forget() {
    *CHARMED_VIEW.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

/// Each client tick: without a world, no charm.
pub fn client_tick(host: &mut dyn ClientHost) {
    if host.local_player().is_none() {
        client_forget();
    }
}

// ---- love --------------------------------------------------------------------------------------

fn encode(ticks: &u32) -> Result<Compound, AttachmentError> {
    let mut c = Compound::new();
    c.insert("loveTicks".into(), Tag::Int(*ticks as i32));
    Ok(c)
}

fn decode(c: &Compound) -> Result<u32, AttachmentError> {
    Ok(match c.get(&"loveTicks".into()) {
        Some(Tag::Int(v)) => (*v).max(0) as u32,
        _ => 0,
    })
}

fn none() -> u32 {
    0
}

/// `MiscData.loveTicks`: the ticks a creature stays in love, saved with it.
pub static LOVE: AttachmentType<u32> = AttachmentType {
    namespace: "iceandfire",
    name: "love",
    default: none,
    codec: Some(AttachmentCodec { encode, decode }),
    copy_on_death: false,
    sync: false,
};

/// The creatures in love the server ticks.
static LOVED: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));

/// Whether `id` is in love now: it can hurt nothing (`onLivingAttacked`).
pub fn in_love(id: u32) -> bool {
    LOVED.lock().unwrap_or_else(|p| p.into_inner()).contains(&id)
}

fn set_love(host: &mut dyn ServerHost, e: EntityRef, ticks: u32) {
    let _ = LOVE.set(host, Holder::Entity(e.id()), ticks);
    LOVED.lock().unwrap_or_else(|p| p.into_inner()).insert(e.id());
}

/// A creature that comes back in love (`deserialize`) is ticked again.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    if LOVE.get(host, Holder::Entity(id)).unwrap_or(0) > 0 {
        LOVED.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
    }
}

/// `tickMisc`, at the end of each server tick: love counts down; while it lasts a mob drops its
/// target and its anger, and hearts show one tick in seven.
pub fn love_tick(host: &mut dyn ServerHost) {
    let ids: Vec<u32> = LOVED.lock().unwrap_or_else(|p| p.into_inner()).iter().copied().collect();
    for id in ids {
        let Some(e) = host.entity(id) else {
            LOVED.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            continue;
        };
        let left = LOVE.get(host, Holder::Entity(id)).unwrap_or(0);
        if left == 0 {
            LOVED.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            continue;
        }
        let _ = LOVE.set(host, Holder::Entity(id), left - 1);
        if left - 1 == 0 {
            LOVED.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
            continue;
        }
        if let Some(mob) = host.mob(e) {
            let _ = mob.set_target(host, None::<mod_api::LivingRef>);
            let _ = mob.set_aggressive(host, false);
        }
        if roll(7) == 0 {
            hearts(host, e);
        }
    }
}

/// `ItemSirenFlute.use`: a cooldown of 900; the living thing pointed at within 32 (not blind, not
/// one stone can't take) falls in love for 600 ticks and the flute wears 2; the song is heard.
pub struct SirenFlutePart;

#[mod_api::horizon_part]
impl ItemPart for SirenFlutePart {
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        // Ice and Fire answers PASS and swings the arm itself; a success swings it here, on both
        // sides, as the port's other used items answer.
        let HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
        let Some(player) = host.player(event.player) else { return Some(InteractionResult::Success) };
        let pe = player.entity();
        let _ = player.set_item_cooldown(host, FLUTE, FLUTE_COOLDOWN);
        if let Some(target) = crate::scepter::pointed_by(&*host, pe, &crate::scepter::takeable) {
            set_love(host, target, LOVE_TICKS);
            if let Some(living) = host.living(pe) {
                let slot = if event.hand == mod_api::Hand::Main { EquipmentSlot::MainHand } else { EquipmentSlot::OffHand };
                let _ = living.hurt_and_break(host, slot, 2);
            }
        }
        if let (Some(level), Some(at)) = (pe.level(&*host), pe.position(&*host)) {
            let _ = level.play_sound(host, "iceandfire:siren_song", at, SoundSource::Players, 1.0, 1.0);
        }
        Some(InteractionResult::Success)
    }
}
