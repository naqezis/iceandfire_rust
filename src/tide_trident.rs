//! The tide trident (`ItemTideTrident`, `EntityTideTrident`): a trident of sea serpent scales that
//! hits for 12 and flies on through what it hits, two of them (more with Piercing) before it falls
//! back as a trident does.
//!
//! Horizon's trident is the vanilla one by its id, so the tide trident is drawn, released and
//! thrown here (an `ItemPart`). What it throws is the game's own thrown trident carrying the tide
//! trident: Loyalty, pickup and Channeling are the game's. Its 4 more damage is added where the
//! damage comes in; its hits before the last are kept from the game (`projectile_impact`), which
//! lets it fly on, and are dealt at the tick's end.
use mod_api::{
    ClientHost, Compound, EntityRef, Hand, HostSide, ItemPart, ItemStack, PlayerRef, Registrar, ReleaseUsingEvent, ServerHost,
    SoundSource, Tag, UseAnimation, UseAnimationEvent, UseDurationEvent, UseItemEvent, InteractionResult,
};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

pub const TRIDENT: &str = "iceandfire:tide_trident";
/// `EntityTideTrident`'s 12 against the thrown trident's 8.
const EXTRA_DAMAGE: f32 = 4.0;
/// `ADDITIONALPIERCING`.
const PIERCING: u32 = 2;

/// A thrown tide trident: the mobs it hit (each once), how many hits it may make, and its
/// Impaling and Channeling levels.
#[derive(Default)]
struct Thrown {
    hit: Vec<u32>,
    most: u32,
    impaling: i32,
    channeling: i32,
}

/// The tide tridents in flight, by entity id.
static THROWN: LazyLock<Mutex<HashMap<u32, Thrown>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Hits kept from the game this tick, settled at its end: (trident, mob hit, thrower, whether it
/// is a new hit to deal). Horizon leaves a trident whose hit was cancelled where the hit began, so
/// the tick's end also carries it through the mob.
static PENDING: LazyLock<Mutex<Vec<(u32, u32, Option<u32>, bool)>>> = LazyLock::new(|| Mutex::new(Vec::new()));
/// Riptide pushes of lifted players, sent a tick after their lift: (player, push, tick ends left).
/// A push sent with the lift's teleport was lost on the client (build142-143).
static PUSHES: LazyLock<Mutex<Vec<(u128, [f64; 3], u8)>>> = LazyLock::new(|| Mutex::new(Vec::new()));

fn rng() -> f64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEED: AtomicU64 = AtomicU64::new(0x7D1E_7A1D_E5EA_5EED);
    let mut z = SEED.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed).wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 11) as f64 / (1u64 << 53) as f64
}

/// `RandomSource.triangle(0, spread)`.
fn triangle(spread: f64) -> f64 {
    spread * (rng() - rng())
}

/// The level of enchantment `id` in a stack's saved form, wherever its map keeps it.
fn level_in(tag: &Tag, id: &str) -> Option<i32> {
    match tag {
        Tag::Compound(c) => {
            if let Some(v) = c.get(&id.into()) {
                return match v {
                    Tag::Int(n) => Some(*n),
                    Tag::Byte(n) => Some(*n as i32),
                    Tag::Short(n) => Some(*n as i32),
                    _ => None,
                };
            }
            c.iter().find_map(|(_, v)| level_in(v, id))
        }
        Tag::List(l) => l.iter().find_map(|v| level_in(v, id)),
        _ => None,
    }
}

fn enchantment(host: &dyn ServerHost, stack: &ItemStack, id: &str) -> i32 {
    stack.to_nbt(host).and_then(|n| n.get(&"components".into()).and_then(|c| level_in(c, id))).unwrap_or(0)
}

/// `isInWaterOrRain`: in water, or where it rains on the player.
fn wet(host: &dyn ServerHost, player: PlayerRef) -> bool {
    let pe = player.entity();
    if pe.is_in_water(host).unwrap_or(false) {
        return true;
    }
    let (Some(level), Some(at)) = (pe.level(host), pe.position(host)) else { return false };
    let b = [at[0].floor() as i32, at[1].floor() as i32, at[2].floor() as i32];
    level.is_raining_at(host, b).unwrap_or(false) || level.is_raining_at(host, [b[0], b[1] + 2, b[2]]).unwrap_or(false)
}

/// `TridentItem.releaseUsing` for the tide trident, drawn `held` ticks: true when it was used.
fn release(host: &mut dyn ServerHost, player: PlayerRef, stack: &ItemStack, held: i32) -> bool {
    if held < 10 {
        return false;
    }
    let riptide = enchantment(&*host, stack, "minecraft:riptide");
    if riptide > 0 && !wet(&*host, player) {
        return false;
    }
    let pe = player.entity();
    let creative = player.is_creative(&*host).unwrap_or(false);
    let Some(living) = host.living(pe) else { return false };
    let hand = if living.hand_item(&*host, Hand::Main).is_some_and(|s| s.item().id(&*host) == TRIDENT) { Hand::Main } else { Hand::Off };
    // `hurtAndBreak(1)`, Unbreaking keeping it whole one time in (level + 1) of the rest.
    let mut worn = stack.clone();
    let unbreaking = enchantment(&*host, stack, "minecraft:unbreaking");
    if !creative && (unbreaking <= 0 || rng() < 1.0 / (unbreaking as f64 + 1.0)) {
        worn.set_damage(stack.damage() + 1);
    }
    let max = host.max_damage(stack.item()).unwrap_or(400);
    let broken = worn.damage() >= max;
    let (Some(level), Some(at), Some([yaw, pitch])) = (pe.level(&*host), pe.position(&*host), pe.rotation(&*host)) else { return false };
    if riptide == 0 {
        if broken {
            let _ = living.set_hand_item(host, hand, None);
            let _ = level.play_sound(host, "minecraft:entity.item.break", at, SoundSource::Players, 0.8, 0.8 + rng() as f32 * 0.4);
            return true;
        }
        // `shootFromRotation(xRot, yRot, 0, 2.5, 1)` from the eyes less 0.1, with the thrower's own
        // movement (its fall only when airborne).
        let (y, p) = ((yaw as f64).to_radians(), (pitch as f64).to_radians());
        let dir = [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()];
        let speed = 2.5;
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
        let t_yaw = motion[0].atan2(motion[2]).to_degrees() as f32;
        let t_pitch = motion[1].atan2(horizontal).to_degrees() as f32;
        let mut nbt = Compound::new();
        nbt.insert("Motion".into(), Tag::List(motion.iter().map(|v| Tag::Double(v.to_bits())).collect()));
        nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(t_yaw.to_bits()), Tag::Float(t_pitch.to_bits())]));
        nbt.insert("Owner".into(), Tag::IntArray(crate::dragon::egg::uuid_ints(player.uuid()).to_vec()));
        nbt.insert("HasBeenShot".into(), Tag::Byte(1));
        nbt.insert("pickup".into(), Tag::Byte(if creative { 2 } else { 1 }));
        if let Some(mut item) = worn.to_nbt(&*host) {
            item.insert("count".into(), Tag::Int(1));
            nbt.insert("item".into(), Tag::Compound(item));
        }
        let eye = pe.eye_height(&*host).unwrap_or(1.62);
        let from = [at[0], at[1] + eye - 0.1, at[2]];
        let dimension = level.dimension_id().to_string();
        let Some(id) = host.summon(&dimension, "minecraft:trident", from, nbt) else { return false };
        let piercing = enchantment(&*host, &worn, "minecraft:piercing").max(0) as u32;
        let impaling = enchantment(&*host, &worn, "minecraft:impaling").max(0);
        let channeling = enchantment(&*host, &worn, "minecraft:channeling").max(0);
        THROWN
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .insert(id, Thrown { hit: Vec::new(), most: PIERCING + piercing, impaling, channeling });
        let _ = level.play_sound(host, "minecraft:item.trident.throw", from, SoundSource::Players, 1.0, 1.0);
        if !creative {
            let _ = living.set_hand_item(host, hand, None);
        }
        return true;
    }
    // Riptide: off along the view with 3 x (1 + level) / 4, up 1.2 from the ground; Ice and Fire's
    // spin attack is no mod's to start.
    if !creative {
        let _ = living.set_hand_item(host, hand, if broken { None } else { Some(worn) });
    }
    let (y, p) = ((yaw as f64).to_radians(), (pitch as f64).to_radians());
    let dir = [-y.sin() * p.cos(), -p.sin(), y.cos() * p.cos()];
    let strength = 3.0 * (1.0 + riptide as f64) / 4.0;
    let v = pe.velocity(&*host).unwrap_or([0.0; 3]);
    let push = [v[0] + dir[0] * strength, v[1] + dir[1] * strength, v[2] + dir[2] * strength];
    let mut lifted = false;
    if pe.on_ground(&*host).unwrap_or(false) {
        let up = [at[0], at[1] + 1.2, at[2]];
        let box_up = [up[0] - 0.3, up[1], up[2] - 0.3, up[0] + 0.3, up[1] + 1.8, up[2] + 0.3];
        if level.has_collisions(&*host, box_up) == Some(false) {
            lifted = pe.teleport_to(host, up, None);
        }
    }
    if lifted {
        PUSHES.lock().unwrap_or_else(|p| p.into_inner()).push((player.uuid(), push, 2));
    } else {
        let _ = player.set_velocity(host, push);
    }
    let sound = format!("minecraft:item.trident.riptide_{}", riptide.clamp(1, 3));
    let _ = level.play_sound(host, &sound, at, SoundSource::Players, 1.0, 1.0);
    true
}

struct TideTridentPart;

#[mod_api::horizon_part]
impl ItemPart for TideTridentPart {
    fn use_duration(&self, _: &dyn mod_api::Host, event: &mut UseDurationEvent<'_>) {
        event.duration = 72_000;
    }

    fn use_animation(&self, _: &dyn ClientHost, event: &mut UseAnimationEvent<'_>) {
        *event.animation = UseAnimation::Trident;
    }

    /// `TridentItem.use`: not when its next wear breaks it, nor with Riptide out of water and rain.
    fn use_item(&self, host: HostSide, event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        let HostSide::Server(host) = host else { return None };
        let player = host.player(event.player)?;
        let stack = host.living(player.entity()).and_then(|l| {
            [Hand::Main, Hand::Off].into_iter().filter_map(|h| l.hand_item(&*host, h)).find(|s| s.item().id(&*host) == TRIDENT)
        })?;
        let max = host.max_damage(stack.item()).unwrap_or(400);
        if stack.damage() + 1 >= max || (enchantment(&*host, &stack, "minecraft:riptide") > 0 && !wet(&*host, player)) {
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
        event.used = release(host, player, event.stack, 72_000 - event.time_left);
    }
}

pub fn register(r: &mut dyn Registrar) {
    let key = r.item_key(TRIDENT);
    r.attach_item_part(key, "tide_trident", Arc::new(TideTridentPart));
}

/// A trident came into the level from the disk: one carrying the tide trident is one of these.
pub fn adopt(host: &mut dyn ServerHost, entity: u32) {
    let Some(e) = host.entity(entity) else { return };
    let Some(nbt) = e.nbt(host) else { return };
    let tide = matches!(nbt.get(&"item".into()), Some(Tag::Compound(i)) if matches!(i.get(&"id".into()), Some(Tag::String(s)) if s.to_string().is_ok_and(|s| s == TRIDENT)));
    if !tide {
        return;
    }
    let piercing = nbt.get(&"item".into()).and_then(|i| match i {
        Tag::Compound(c) => c.get(&"components".into()).and_then(|c| level_in(c, "minecraft:piercing")),
        _ => None,
    });
    let level_of = |id: &str| {
        nbt.get(&"item".into())
            .and_then(|i| match i {
                Tag::Compound(c) => c.get(&"components".into()).and_then(|c| level_in(c, id)),
                _ => None,
            })
            .unwrap_or(0)
            .max(0)
    };
    let (impaling, channeling) = (level_of("minecraft:impaling"), level_of("minecraft:channeling"));
    let dealt = matches!(nbt.get(&"DealtDamage".into()), Some(Tag::Byte(b)) if *b != 0);
    let most = PIERCING + piercing.unwrap_or(0).max(0) as u32;
    // One that already hit what it could hits nothing more.
    let hit = if dealt { vec![0; most as usize] } else { Vec::new() };
    THROWN.lock().unwrap_or_else(|p| p.into_inner()).insert(entity, Thrown { hit, most, impaling, channeling });
}

/// Whether `projectile` is a tide trident in flight.
pub fn is_tide(projectile: i32) -> bool {
    projectile > 0 && THROWN.lock().unwrap_or_else(|p| p.into_inner()).contains_key(&(projectile as u32))
}

/// A thrown trident met mob `entity`: a tide trident's hits before its last are kept from the
/// game (it flies on, the hit is dealt at the tick's end); a mob it hit already is passed by. True
/// to cancel.
pub fn impact(projectile: u32, owner: u32, entity: Option<u32>) -> bool {
    let Some(mob) = entity.filter(|e| *e > 0) else { return false };
    let mut thrown = THROWN.lock().unwrap_or_else(|p| p.into_inner());
    let Some(t) = thrown.get_mut(&projectile) else { return false };
    let owner = (owner > 0).then_some(owner);
    if t.hit.contains(&mob) {
        PENDING.lock().unwrap_or_else(|p| p.into_inner()).push((projectile, mob, owner, false));
        return true;
    }
    t.hit.push(mob);
    if (t.hit.len() as u32) >= t.most {
        // Its last: the game's own hit, which also ends its hits.
        return false;
    }
    PENDING.lock().unwrap_or_else(|p| p.into_inner()).push((projectile, mob, owner, true));
    true
}

/// The tide trident's damage is 12, the thrown trident's 8: 4 more on its hits.
pub fn extra_damage(damage_type: &str, direct: i32) -> Option<f32> {
    (damage_type == "minecraft:trident" && is_tide(direct)).then_some(EXTRA_DAMAGE)
}

/// LivingDamagePost has no player access. Grant confirmed hits at server tick end.
static HITS: Mutex<Vec<u32>> = Mutex::new(Vec::new());

pub fn damaged(direct: i32, causing: i32) {
    if causing > 0 && is_tide(direct) {
        HITS.lock().unwrap_or_else(|p| p.into_inner()).push(causing as u32);
    }
}

/// Each server tick's end: the hits kept from the game are dealt (8, which comes in as 12), with
/// the trident's sound; tridents gone are forgotten.
pub fn tick_end(host: &mut dyn ServerHost) {
    let pushes = std::mem::take(&mut *PUSHES.lock().unwrap_or_else(|p| p.into_inner()));
    let mut waiting = Vec::new();
    for (uuid, push, left) in pushes {
        if left > 1 {
            waiting.push((uuid, push, left - 1));
        } else if let Some(p) = host.player(uuid) {
            let _ = p.set_velocity(host, push);
        }
    }
    PUSHES.lock().unwrap_or_else(|p| p.into_inner()).extend(waiting);
    let pending = std::mem::take(&mut *PENDING.lock().unwrap_or_else(|p| p.into_inner()));
    let mut carried = Vec::new();
    for (trident, mob, owner, deal) in pending {
        let (Some(t), Some(m)) = (host.entity(trident), host.entity(mob)) else { continue };
        if deal {
            let thrower: Option<EntityRef> = owner.and_then(|o| host.entity(o));
            let causing = thrower.or(Some(t));
            // `getDamageBonus` of its stack: Impaling's 2.5 a level on what the water holds
            // (`#minecraft:sensitive_to_impaling`, which the game doesn't add to a hit it is
            // handed). Ice and Fire's own sea creatures get theirs from `enchant_bonus`, which
            // knows no weapon here, so they are counted too.
            let (impaling, channeling) =
                THROWN.lock().unwrap_or_else(|p| p.into_inner()).get(&trident).map_or((0, 0), |t| (t.impaling, t.channeling));
            let kind = m.kind(&*host).map(|k| k.id(&*host)).unwrap_or_default();
            let aquatic = host.entity_type_in_tag(&kind, "minecraft:sensitive_to_impaling") || crate::enchant_bonus::is_aquatic(&kind);
            let bonus = if aquatic { 2.5 * impaling as f32 } else { 0.0 };
            let _ = m.hurt(host, "minecraft:trident", 8.0 + bonus, Some(t), causing);
            if let (Some(level), Some(at)) = (t.level(&*host), t.position(&*host)) {
                // Channeling: in a thunderstorm, what it hit under the open sky has lightning
                // called down on it, and the hit sounds as thunder, five times as loud.
                let mut struck = false;
                if channeling > 0
                    && level.is_thundering(&*host) == Some(true)
                    && let Some(mp) = m.position(&*host)
                {
                    let bp = [mp[0].floor() as i32, mp[1].floor() as i32, mp[2].floor() as i32];
                    if level.can_see_sky(&*host, bp).unwrap_or(false) {
                        let centre = [bp[0] as f64 + 0.5, bp[1] as f64 + 0.5, bp[2] as f64 + 0.5];
                        struck = host.summon(level.dimension_id(), "minecraft:lightning_bolt", centre, mod_api::Compound::new()).is_some();
                    }
                }
                let (sound, volume) = if struck { ("minecraft:item.trident.thunder", 5.0) } else { ("minecraft:item.trident.hit", 1.0) };
                let _ = level.play_sound(host, sound, at, SoundSource::Players, volume, 1.0);
            }
        }
        if !carried.contains(&trident) {
            carried.push(trident);
            carry_through(host, t, m);
        }
    }
    let hits = std::mem::take(&mut *HITS.lock().unwrap_or_else(|p| p.into_inner()));
    for id in hits {
        if let Some(uuid) = host.entity(id).and_then(|e| e.uuid(host))
            && let Some(player) = host.player(uuid)
            && let Ok(advancement) = mod_api::Identifier::parse("iceandfire:iceandfire/use_tide_trident")
        {
            player.award_advancement(host, &advancement, Some("hit_with_tide_trident"));
        }
    }
    let mut thrown = THROWN.lock().unwrap_or_else(|p| p.into_inner());
    if !thrown.is_empty() {
        thrown.retain(|id, _| host.entity(*id).is_some());
    }
}

/// Puts trident `t` just past mob `m`'s box along its flight (it keeps its speed), as Ice and
/// Fire's flies on through what it hit.
fn carry_through(host: &mut dyn ServerHost, t: EntityRef, m: EntityRef) {
    let (Some(p), Some(v), Some(b)) = (t.position(&*host), t.velocity(&*host), m.bounding_box(&*host)) else { return };
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len < 1.0e-4 {
        return;
    }
    let d = [v[0] / len, v[1] / len, v[2] / len];
    // The slab method: where the line along `d` leaves the box (grown by the trident's margin).
    let grow = 0.3;
    let mut exit = f64::INFINITY;
    for k in 0..3 {
        if d[k].abs() < 1.0e-9 {
            continue;
        }
        let far = if d[k] > 0.0 { b[1][k] + grow } else { b[0][k] - grow };
        let t_k = (far - p[k]) / d[k];
        if t_k >= 0.0 {
            exit = exit.min(t_k);
        }
    }
    if !exit.is_finite() {
        return;
    }
    let to = [p[0] + d[0] * (exit + 0.05), p[1] + d[1] * (exit + 0.05), p[2] + d[2] * (exit + 0.05)];
    let _ = t.teleport_to(host, to, None);
    let _ = t.set_velocity(host, v);
}

pub fn forget_all() {
    HITS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    THROWN.lock().unwrap_or_else(|p| p.into_inner()).clear();
    PUSHES.lock().unwrap_or_else(|p| p.into_inner()).clear();
    PENDING.lock().unwrap_or_else(|p| p.into_inner()).clear();
}
