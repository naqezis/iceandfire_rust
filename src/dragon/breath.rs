//! A dragon's breath (`EntityFireDragon.stimulateFire` and its kin, `IafDragonDestructionManager.
//! destroyAreaBreath`): a stream from its mouth along where it aims, with the kind's particles.
//! Where the stream meets a block, or, the way clear, about where it aims, it does its harm each
//! tick: creatures around (3.5 blocks, more from stage 4) that the dragon sees and that aren't
//! its owner's take its stage times 2 (fire), 2.5 (ice) or 3.5 (lightning) in Ice and Fire's own
//! damage, and burn for 5 + 5 x stage seconds, freeze for 50 x stage ticks, or are thrown back;
//! the ground around turns charred, frozen or crackled (for a while: it goes back,
//! `world::returning`), wood to ash or splinters, leaves and flowers to nothing, with fire or
//! ice spikes on top now and then. The ground waits on the `mob_griefing` rule.
use super::{grief, DragonKind};
use mod_api::{BlockShapeKind, BlockUpdateFlags, EntityRef, LevelRef, ParticleKey, ServerHost};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::OnceLock;

/// The breath particles (flame, snowflake, electric spark), asked for at registration.
pub static PARTICLES: OnceLock<[ParticleKey; 3]> = OnceLock::new();

/// A random stream of the breath's own.
static RNG: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);

fn rand() -> f64 {
    let mut x = RNG.load(Ordering::Relaxed);
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    RNG.store(x, Ordering::Relaxed);
    (x >> 11) as f64 / (1u64 << 53) as f64
}

/// `IDragonProof`: what no dragon's breath changes.
const DRAGON_PROOF: [&str; 10] = [
    "iceandfire:dragon_bone_block",
    "iceandfire:dragon_bone_block_wall",
    "iceandfire:dreadwood_log",
    "iceandfire:dreadwood_planks_lock",
    "iceandfire:dread_stone_face",
    "iceandfire:dragonforge_fire_brick",
    "iceandfire:dragonforge_ice_brick",
    "iceandfire:dragonforge_lightning_brick",
    "iceandfire:dragonforge_fire_input",
    "iceandfire:dragonforge_ice_input",
];

fn dragon_proof(name: &str) -> bool {
    DRAGON_PROOF.contains(&name)
        || name.starts_with("iceandfire:dragonforge_")
        || name.starts_with("iceandfire:dragonscale_")
        || name.starts_with("iceandfire:dread_stone")
        || name.starts_with("iceandfire:dreadwood")
        || name == "iceandfire:dragon_lightning_input"
}

fn state_at(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> Option<(mod_api::BlockState, String)> {
    let state = level.block_state(host, pos)?;
    let text = host.block_state_string(state)?;
    Some((state, text))
}

fn name_of(text: &str) -> &str {
    text.split('[').next().unwrap_or("")
}

fn in_tag(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3], tag: &str) -> bool {
    level.block(host, pos).is_some_and(|b| host.block_in_tag(b, tag) == Some(true))
}

/// `transformBlockFire`, `transformBlockIce`, `transformBlockLightning`, as Ice and Fire writes
/// them: its gravel and cobblestone tests can never pass (gravel is no sand, cobblestone no base
/// stone), so those stay as they are; snow turns to frozen dirt under ice.
fn transform(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3], kind: DragonKind, name: &str) -> Option<&'static str> {
    let grass = matches!(name, "minecraft:grass_block" | "minecraft:mycelium");
    let to: &'static str = if grass {
        match kind {
            DragonKind::Fire => "iceandfire:chared_grass",
            DragonKind::Ice => "iceandfire:frozen_grass",
            DragonKind::Lightning => "iceandfire:crackled_grass",
        }
    } else if name == "minecraft:dirt" || (kind == DragonKind::Ice && in_tag(host, level, pos, "minecraft:snow")) {
        match kind {
            DragonKind::Fire => "iceandfire:chared_dirt",
            DragonKind::Ice => "iceandfire:frozen_dirt",
            DragonKind::Lightning => "iceandfire:crackled_dirt",
        }
    } else if kind == DragonKind::Ice && in_tag(host, level, pos, "minecraft:sand") {
        return None;
    } else if in_tag(host, level, pos, "minecraft:base_stone_overworld") {
        match kind {
            DragonKind::Fire => "iceandfire:chared_stone",
            DragonKind::Ice => "iceandfire:frozen_stone",
            DragonKind::Lightning => "iceandfire:crackled_stone",
        }
    } else if name == "minecraft:dirt_path" {
        match kind {
            DragonKind::Fire => "iceandfire:chared_dirt_path",
            DragonKind::Ice => "iceandfire:frozen_dirt_path",
            DragonKind::Lightning => "iceandfire:crackled_dirt_path",
        }
    } else if in_tag(host, level, pos, "minecraft:logs") || in_tag(host, level, pos, "minecraft:planks") {
        if kind == DragonKind::Ice { "iceandfire:frozen_splinters" } else { "iceandfire:ash" }
    } else if kind == DragonKind::Ice && name == "minecraft:water" {
        "minecraft:ice"
    } else if in_tag(host, level, pos, "minecraft:leaves")
        || in_tag(host, level, pos, "minecraft:flowers")
        || in_tag(host, level, pos, "minecraft:crops")
        || name == "minecraft:snow"
    {
        "minecraft:air"
    } else {
        return None;
    };
    Some(to)
}

fn full_cube(host: &dyn ServerHost, level: LevelRef, state: mod_api::BlockState, pos: [i32; 3]) -> bool {
    level.block_shape(host, state, pos, BlockShapeKind::Collision).is_some_and(|b| b.len() == 1 && b[0] == [0.0, 0.0, 0.0, 1.0, 1.0, 1.0])
}

/// `DragonUtils.canDragonBreak`: explosion resistance below 1200 and not blacklisted.
fn can_break(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3], state: mod_api::BlockState) -> bool {
    use mod_api::HostBlockStates;
    host.block_states().explosion_resistance(state).unwrap_or(f32::MAX) < 1200.0
        && !in_tag(host, level, pos, "iceandfire:dragon_block_break_blacklist")
}

/// `attackBlock`: the block changes (returning ground marked to go back), then fire on top half
/// the time, or ice spikes one time in nine.
fn attack_block(host: &mut dyn ServerHost, level: LevelRef, kind: DragonKind, pos: [i32; 3]) {
    let Some((state, text)) = state_at(&*host, level, pos) else { return };
    attack_block_from(host, level, kind, pos, state, &text);
}

/// [`attack_block`] for the block that was at `pos` as `state` (`text` its state string), read before
/// something else changed it (`destroyAreaCharge` hands it the state it read before it broke the block).
fn attack_block_from(host: &mut dyn ServerHost, level: LevelRef, kind: DragonKind, pos: [i32; 3], state: mod_api::BlockState, text: &str) {
    let name = name_of(text).to_string();
    if name.is_empty() || name.ends_with("air") || dragon_proof(&name) || !can_break(&*host, level, pos, state) {
        return;
    }
    let to = transform(&*host, level, pos, kind, &name);
    // `state.canOcclude()`: a full block that hides what is behind it (not glass, ice, spikes).
    let path = name.rsplit(':').next().unwrap_or("");
    let was_full = full_cube(&*host, level, state, pos)
        && !path.contains("glass")
        && !path.contains("leaves")
        && !matches!(path, "ice" | "frosted_ice" | "dragon_ice" | "dragon_ice_spikes" | "barrier");
    if let Some(to) = to
        && to != name
    {
        let full = if crate::world::returning::RETURNING.iter().any(|(b, _)| *b == to) {
            format!("{to}[revert=true]")
        } else {
            to.to_string()
        };
        if let Some(id) = host.block_state_id(&full) {
            let _ = level.set_block(host, pos, id, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
        }
    }
    let (place, element) = match kind {
        DragonKind::Fire => (rand() < 0.5, "minecraft:fire"),
        DragonKind::Ice => (rand() < 1.0 / 9.0, "iceandfire:dragon_ice_spikes"),
        DragonKind::Lightning => (false, ""),
    };
    if !place {
        return;
    }
    let solid_now = state_at(&*host, level, pos).is_some_and(|(s, t)| !name_of(&t).ends_with("air") && level.block_shape(&*host, s, pos, BlockShapeKind::Collision).is_some_and(|b| !b.is_empty()));
    let above = [pos[0], pos[1] + 1, pos[2]];
    let Some((above_state, above_text)) = state_at(&*host, level, above) else { return };
    let above_name = name_of(&above_text);
    let open = above_name.ends_with("air")
        || (level.block_shape(&*host, above_state, above, BlockShapeKind::Collision).is_some_and(|b| b.is_empty())
            && !above_name.contains("water")
            && !above_name.contains("lava"));
    if solid_now && was_full && open && can_break(&*host, level, above, above_state)
        && let Some(id) = host.block_state_id(element)
    {
        let _ = level.set_block(host, above, id, BlockUpdateFlags::NEIGHBORS | BlockUpdateFlags::CLIENTS);
    }
}

/// `applyDragonEffect`'s knockback (`LivingEntity.knockback`): `strength` away from `from`.
pub(crate) fn knockback(host: &mut dyn ServerHost, target: EntityRef, strength: f64, dx: f64, dz: f64) {
    let resist = host.living(target).and_then(|l| l.attribute_value(&*host, "minecraft:knockback_resistance")).unwrap_or(0.0);
    let strength = strength * (1.0 - resist);
    let len = (dx * dx + dz * dz).sqrt();
    if strength <= 0.0 || len < 1e-7 {
        return;
    }
    let Some(v) = target.velocity(&*host) else { return };
    let (nx, nz) = (dx / len * strength, dz / len * strength);
    let y = if target.on_ground(&*host).unwrap_or(false) { (v[1] / 2.0 + strength).min(0.4) } else { v[1] };
    let _ = target.set_velocity(host, [v[0] / 2.0 - nx, y, v[2] / 2.0 - nz]);
}

/// `destroyAreaBreath` around `center`.
fn destroy_area(host: &mut dyn ServerHost, level: LevelRef, dragon: EntityRef, kind: DragonKind, center: [i32; 3], stage: i32, rider: Option<EntityRef>) {
    let (status, scale, damage_type) = match kind {
        DragonKind::Fire => (5 + stage * 5, 2.0f32, "iceandfire:dragon_fire"),
        DragonKind::Ice => (50 * stage, 2.5, "iceandfire:dragon_ice"),
        DragonKind::Lightning => (3, 3.5, "iceandfire:dragon_lightning"),
    };
    let griefing = grief::mob_griefing(host);
    let mut damage_radius = 3.5;
    if stage <= 3 {
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    if griefing && rand() < 0.5 {
                        attack_block(host, level, kind, [center[0] + dx, center[1] + dy, center[2] + dz]);
                    }
                }
            }
        }
    } else {
        let radius = if stage == 4 { 2 } else { 3 };
        let f = (radius * 3) as f32 * 0.333 + 0.5;
        let ff = f * f;
        damage_radius = 2.5 + f as f64 * 1.2;
        for dx in -radius..=radius {
            for dy in -radius..=radius {
                for dz in -radius..=radius {
                    let d2 = (dx * dx + dy * dy + dz * dz) as f32;
                    if griefing && d2 <= ff && (rand() as f32) > d2 / ff {
                        attack_block(host, level, kind, [center[0] + dx, center[1] + dy, center[2] + dz]);
                    }
                }
            }
        }
    }
    // Creatures in the cube around it that the dragon sees, not its owner's (`onSameTeam`).
    let c = [center[0] as f64, center[1] as f64, center[2] as f64];
    let lo = [c[0] - damage_radius, c[1] - damage_radius, c[2] - damage_radius];
    let hi = [c[0] + damage_radius, c[1] + damage_radius, c[2] + damage_radius];
    let Some(dragon_living) = host.living(dragon) else { return };
    let owner = dragon_living.owner(&*host);
    let dragon_pos = dragon.position(&*host).unwrap_or(c);
    let damage = stage as f32 * scale;
    for target in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if target.id() == dragon.id() || host.living(target).is_none() {
            continue;
        }
        if let Some(owner) = owner
            && (target.uuid(host) == Some(owner) || host.living(target).and_then(|l| l.owner(&*host)) == Some(owner))
        {
            continue;
        }
        if dragon_living.has_line_of_sight(&*host, target) != Some(true) {
            continue;
        }
        let _ = target.hurt(host, damage_type, damage, Some(dragon), Some(rider.unwrap_or(dragon)));
        match kind {
            DragonKind::Fire => {
                // `setSecondsOnFire`: never shortens a fire already burning longer.
                let ticks = status * 20;
                if target.fire_ticks(&*host).unwrap_or(0) < ticks {
                    let _ = target.set_remaining_fire_ticks(host, ticks);
                }
            }
            DragonKind::Ice => crate::frozen::freeze(host, target, status as u32),
            DragonKind::Lightning => {
                let at = target.position(&*host).unwrap_or(c);
                knockback(host, target, status as f64 / 10.0, dragon_pos[0] - at[0], dragon_pos[2] - at[2]);
            }
        }
    }
}

/// One tick of `dragon`'s breath, from `mouth` along `direction` (a unit vector), as far as
/// `reach` blocks, aimed at `target` (where the stream ends when nothing is in the way), with
/// `rider` steering it (the damage is the rider's). `stage` sets its harm and how far round
/// where it lands it fires a dragonforge's aperture.
#[allow(clippy::too_many_arguments)]
/// `IafDragonDestructionManager.destroyAreaCharge`: a charge's blast where it hit `center`.
/// - Blocks, while mob griefing allows: up to stage 3, in the cube ±2 a block goes without its drops
///   when a roll × 3 beats its distance squared, and half of them turn as the breath turns them (from
///   the state read before it broke: a broken block can come back charred); from stage 4, in an
///   ellipsoid of radius 2 (stage 4) or 3, plus 0 or 1 per axis, blocks go when a roll × 3 beats their
///   distance squared over its radius squared, and those in it a block wider turn.
/// - Living things in the box about it that the dragon sees, but its own and its owner's: hurt
///   max(1, stage − 1) × 2 by the element, then burnt 15 seconds, frozen 400 ticks or thrown 0.9 away
///   from the dragon. (Ice and Fire's secondary explosion, `explosiveDragonBreath`, is off by default.)
#[allow(clippy::too_many_arguments)]
pub fn destroy_area_charge(host: &mut dyn ServerHost, level: LevelRef, dragon: EntityRef, kind: DragonKind, center: [i32; 3], stage: i32, rider: Option<EntityRef>) {
    let (status, damage_type) = match kind {
        DragonKind::Fire => (15, "iceandfire:dragon_fire"),
        DragonKind::Ice => (400, "iceandfire:dragon_ice"),
        DragonKind::Lightning => (9, "iceandfire:dragon_lightning"),
    };
    let griefing = grief::mob_griefing(host);
    let (mut x, mut y, mut z) = (2i32, 2i32, 2i32);
    if griefing {
        if stage <= 3 {
            for dx in -2..=2 {
                for dy in -2..=2 {
                    for dz in -2..=2 {
                        let pos = [center[0] + dx, center[1] + dy, center[2] + dz];
                        let Some((state, text)) = state_at(&*host, level, pos) else { continue };
                        let name = name_of(&text).to_string();
                        if dragon_proof(&name) {
                            continue;
                        }
                        let d2 = (dx * dx + dy * dy + dz * dz) as f64;
                        if !name.ends_with("air") && rand() * 3.0 > d2 && can_break(&*host, level, pos, state) {
                            let _ = level.destroy_block(host, pos, false, None, false);
                        }
                        if rand() < 0.5 {
                            attack_block_from(host, level, kind, pos, state, &text);
                        }
                    }
                }
            }
        } else {
            let radius = if stage == 4 { 2 } else { 3 };
            x = radius + (rand() * 2.0) as i32;
            y = radius + (rand() * 2.0) as i32;
            z = radius + (rand() * 2.0) as i32;
            let f = (x + y + z) as f32 * 0.333 + 0.5;
            let ff = (f * f) as f64;
            for dx in -x..=x {
                for dy in -y..=y {
                    for dz in -z..=z {
                        let d2 = (dx * dx + dy * dy + dz * dz) as f64;
                        if d2 > ff {
                            continue;
                        }
                        let pos = [center[0] + dx, center[1] + dy, center[2] + dz];
                        let Some((state, text)) = state_at(&*host, level, pos) else { continue };
                        let name = name_of(&text).to_string();
                        if !name.ends_with("air") && !dragon_proof(&name) && rand() * 3.0 > d2 / ff && can_break(&*host, level, pos, state) {
                            let _ = level.destroy_block(host, pos, false, None, false);
                        }
                    }
                }
            }
            x += 1;
            y += 1;
            z += 1;
            for dx in -x..=x {
                for dy in -y..=y {
                    for dz in -z..=z {
                        if ((dx * dx + dy * dy + dz * dz) as f64) <= ff {
                            attack_block(host, level, kind, [center[0] + dx, center[1] + dy, center[2] + dz]);
                        }
                    }
                }
            }
        }
    }
    let lo = [(center[0] - x) as f64, (center[1] - y) as f64, (center[2] - z) as f64];
    let hi = [(center[0] + x) as f64, (center[1] + y) as f64, (center[2] + z) as f64];
    let Some(dragon_living) = host.living(dragon) else { return };
    let owner = dragon_living.owner(&*host);
    let dragon_pos = dragon.position(&*host).unwrap_or(lo);
    let damage = (stage - 1).max(1) as f32 * 2.0;
    for target in level.entities_in(&*host, lo, hi).unwrap_or_default() {
        if target.id() == dragon.id() || host.living(target).is_none() {
            continue;
        }
        if let Some(owner) = owner
            && (target.uuid(host) == Some(owner) || host.living(target).and_then(|l| l.owner(&*host)) == Some(owner))
        {
            continue;
        }
        if dragon_living.has_line_of_sight(&*host, target) != Some(true) {
            continue;
        }
        let _ = target.hurt(host, damage_type, damage, Some(dragon), Some(rider.unwrap_or(dragon)));
        match kind {
            DragonKind::Fire => {
                let ticks = status * 20;
                if target.fire_ticks(&*host).unwrap_or(0) < ticks {
                    let _ = target.set_remaining_fire_ticks(host, ticks);
                }
            }
            DragonKind::Ice => crate::frozen::freeze(host, target, status as u32),
            DragonKind::Lightning => {
                let at = target.position(&*host).unwrap_or(dragon_pos);
                knockback(host, target, status as f64 / 10.0, dragon_pos[0] - at[0], dragon_pos[2] - at[2]);
            }
        }
    }
}

pub fn breathe(
    host: &mut dyn ServerHost,
    dragon: EntityRef,
    kind: DragonKind,
    mouth: [f64; 3],
    direction: [f64; 3],
    reach: f64,
    target: Option<[f64; 3]>,
    rider: Option<EntityRef>,
    stage: i32,
) {
    let Some(level) = dragon.level(host) else { return };
    // Where the stream meets the world: the first block that isn't air along the ray.
    let mut end = reach;
    let mut hit_block = None;
    let mut t = 1.0;
    while t < reach {
        let p = [mouth[0] + direction[0] * t, mouth[1] + direction[1] * t, mouth[2] + direction[2] * t];
        let bp = [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32];
        let name = state_at(&*host, level, bp).map(|(_, t)| name_of(&t).to_string()).unwrap_or_default();
        if !name.is_empty() && !matches!(name.as_str(), "minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" | "minecraft:fire" | "minecraft:short_grass" | "minecraft:tall_grass") {
            end = t;
            hit_block = Some(bp);
            break;
        }
        t += 0.5;
    }
    // The stream's particles.
    let particle = match kind {
        DragonKind::Fire => 0,
        DragonKind::Ice => 1,
        DragonKind::Lightning => 2,
    };
    if let Some(keys) = PARTICLES.get() {
        let key = keys[particle];
        let options = mod_api::ParticleOptions::simple(key);
        let mut s = 0.5;
        while s < end {
            let p = [mouth[0] + direction[0] * s, mouth[1] + direction[1] * s, mouth[2] + direction[2] * s];
            let spread = 0.15 + s * 0.04;
            let _ = level.send_particles(host, &options, None, p, [spread, spread, spread], 0.02, 2);
            s += 0.8;
        }
    }
    // A dragonforge's aperture where it lands fires its core, whatever the world lets mobs do.
    if let Some(bp) = hit_block {
        crate::world::dragonforge::breath_hits(&*host, level, bp, stage);
    }
    // Where it does its harm: the block it meets, or, the way clear, within a block and a half
    // of where it aims (`burnProgress >= 40 && canPositionBeSeen`).
    let center = match hit_block {
        Some(bp) => bp,
        None => {
            let aim = target.unwrap_or([mouth[0] + direction[0] * end, mouth[1] + direction[1] * end, mouth[2] + direction[2] * end]);
            let j = |v: f64| (v + rand() * 3.0 - 1.5).floor() as i32;
            [j(aim[0]), j(aim[1]), j(aim[2])]
        }
    };
    destroy_area(host, level, dragon, kind, center, stage, rider);
}
