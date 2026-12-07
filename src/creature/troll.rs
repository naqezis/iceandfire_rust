//! Trolls (`EntityTroll`, `EnumTroll`, `ModelTroll`, `RenderTroll` with `LayerTrollWeapon`):
//! a forest, frost or mountain troll by the biome it spawns in, swinging its kind's weapon at
//! players and villagers by night, regenerating while hurt, shrugging off arrows, and turned to
//! stone where the daylight sky finds it — a statue only a pickaxe breaks.
//!
//! It copies the zombie, so it spawns, despawns and counts as a monster does; its goals are
//! Ice and Fire's, it is never a baby, picks nothing up, and wears a stone button so the
//! zombie's sun never sets it alight (`burnUndead`): a troll petrifies instead.
use super::{drop, flag, set_goals, set_statue, stack, CreatureData, CREATURE};
use crate::anim::{self, Anim};
use crate::models::troll as model;
use crate::models::troll_anim as tables;
use crate::tabula;
use mod_api::{
    BlockEntityDrawContext, Compound, EntityRef, EntityRenderState, EntityRenderer, EquipmentSlot, ExplosionInteraction,
    ExplosionSettings, GoalSpec, Holder, LightLayer, MobFilter, ModelPart, ParticleOptions, ServerHost, SoundSource, Tag,
};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

pub const TYPE: &str = "iceandfire:troll";
/// `EnumTroll`: forest, frost, mountain.
pub const KINDS: [&str; 3] = ["forest", "frost", "mountain"];
/// `EnumTroll.Weapon`, in its order.
pub const WEAPONS: [&str; 7] = ["axe", "column", "column_forest", "column_frost", "hammer", "trunk", "trunk_frost"];
/// Each kind's weapons: forest trunk, forest column, axe, hammer; frost column, frost trunk,
/// axe, hammer; mountain column, axe, hammer.
const KIND_WEAPONS: [&[u8]; 3] = [&[5, 2, 0, 4], &[3, 6, 0, 4], &[1, 0, 4]];
/// Its `minecraft:scale`: the client aims at a content mob by its template's box times its
/// scale, so 1.9 makes the zombie's 0.6 x 1.95 a box of 1.1 x 3.7 around the troll's 1.2 x 3.5
/// (the server's box is the `entity_size` hook's; the renderer ignores the scale).
pub const PICK_SCALE: f64 = 1.9;

/// `BiomeConfig.snowyTrollBiomes` (overworld and snowy) and `mountainTrollBiomes` (mountains
/// and hills), with `#minecraft:is_forest` for the forest kind.
const SNOWY: &[&str] = &[
    "minecraft:snowy_plains", "minecraft:ice_spikes", "minecraft:snowy_taiga", "minecraft:snowy_beach",
    "minecraft:grove", "minecraft:snowy_slopes", "minecraft:jagged_peaks", "minecraft:frozen_peaks",
    "minecraft:frozen_river",
];
const MOUNTAIN: &[&str] = &[
    "minecraft:meadow", "minecraft:frozen_peaks", "minecraft:jagged_peaks", "minecraft:stony_peaks",
    "minecraft:snowy_slopes", "minecraft:grove", "minecraft:cherry_grove", "minecraft:windswept_hills",
    "minecraft:windswept_forest", "minecraft:windswept_gravelly_hills",
];

/// `EntityTroll`'s animations, in [`CreatureData::anim`]'s low bits.
pub mod anim_id {
    pub const STRIKE_HORIZONTAL: u8 = 1;
    pub const STRIKE_VERTICAL: u8 = 2;
    pub const SPEAK: u8 = 3;
    pub const ROAR: u8 = 4;
}

fn anim_length(id: u8) -> i32 {
    match id {
        anim_id::STRIKE_HORIZONTAL | anim_id::STRIKE_VERTICAL => 20,
        anim_id::SPEAK => 10,
        anim_id::ROAR => 25,
        _ => 0,
    }
}

/// A troll's animation on the server (`IAnimatedEntity`), and its dice.
struct Brain {
    anim: u8,
    tick: i32,
    rng: u64,
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Trolls whose template's melee goal struck this tick (`doHurtTarget`): they swing instead.
static STRUCK: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
/// Every troll the server has ticked, for [`template_strike`] (which can't read the world).
static TROLLS: LazyLock<Mutex<HashSet<u32>>> = LazyLock::new(|| Mutex::new(HashSet::new()));
/// Set while a troll's own blow lands, so that [`template_strike`] lets it through.
static OWN_HIT: AtomicBool = AtomicBool::new(false);

/// The server stopped.
pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    STRUCK.lock().unwrap_or_else(|p| p.into_inner()).clear();
    TROLLS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// A troll's template hits its target (`living_incoming_damage`): `EntityTroll.doHurtTarget`
/// hurts nothing but starts a strike, whose blow lands ten ticks later. True to stop the hit.
pub fn template_strike(damage_type: &str, causing: i32) -> bool {
    if causing <= 0 || damage_type != "minecraft:mob_attack" || OWN_HIT.load(Ordering::SeqCst) {
        return false;
    }
    let troll = causing as u32;
    if !TROLLS.lock().unwrap_or_else(|p| p.into_inner()).contains(&troll) {
        return false;
    }
    STRUCK.lock().unwrap_or_else(|p| p.into_inner()).insert(troll);
    true
}

fn own_hit(host: &mut dyn ServerHost, troll: EntityRef, target: EntityRef, damage: f32) {
    OWN_HIT.store(true, Ordering::SeqCst);
    let _ = target.hurt(host, "minecraft:mob_attack", damage, Some(troll), Some(troll));
    OWN_HIT.store(false, Ordering::SeqCst);
}

/// The troll's eye height (`sized(1.2F, 3.5F)`: 0.85 of its height).
const EYE: f64 = 3.5 * 0.85;

/// `Mob.lookAt(target, 30, 30)`: turned toward the target's eyes, at most 30 degrees each way.
fn look_at(host: &mut dyn ServerHost, troll: EntityRef, at: [f64; 3], t: mod_api::LivingRef, tp: [f64; 3]) {
    let Some([yaw, pitch]) = troll.rotation(&*host) else { return };
    let eye = t.entity().eye_height(&*host).unwrap_or(1.62);
    let (dx, dz) = (tp[0] - at[0], tp[2] - at[2]);
    let dy = tp[1] + eye - (at[1] + EYE);
    let to_yaw = (dz.atan2(dx).to_degrees() - 90.0) as f32;
    let to_pitch = (-dy.atan2((dx * dx + dz * dz).sqrt()).to_degrees()) as f32;
    let step = |from: f32, to: f32| {
        let mut d = (to - from) % 360.0;
        if d >= 180.0 {
            d -= 360.0;
        }
        if d < -180.0 {
            d += 360.0;
        }
        from + d.clamp(-30.0, 30.0)
    };
    let _ = troll.set_rotation(host, step(yaw, to_yaw), step(pitch, to_pitch));
}

fn roll(rng: &mut u64, n: u64) -> u64 {
    *rng = mix(*rng);
    *rng % n
}

fn set_anim(data: &mut CreatureData, brain: &mut Brain, id: u8, now: i64) {
    let counter = (data.anim >> 4).wrapping_add(1) & 15;
    data.anim = (counter << 4) | id;
    data.anim_at = now;
    brain.anim = id;
    brain.tick = 0;
}

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A troll joined its level. The first time it gets its kind by its biome
/// (`EnumTroll.getBiomeType`, one at random where several fit) and a weapon of its kind's, and
/// its kind's loot table. Each time its goals become Ice and Fire's (`EntityTroll.registerGoals`).
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 {
        let pos = entity.block_position(&*host).unwrap_or([0, 64, 0]);
        let r = mix(id as u64 ^ ((pos[0] as i64 as u64) << 20) ^ (pos[2] as i64 as u64));
        let mut kinds = Vec::new();
        if let Some(level) = entity.level(&*host)
            && let Some(biome) = level.biome_at(&*host, pos)
        {
            if level.biome_in_tag(&*host, &biome, "minecraft:is_forest") == Some(true) {
                kinds.push(0u8);
            }
            if SNOWY.contains(&biome.as_str()) {
                kinds.push(1);
            }
            if MOUNTAIN.contains(&biome.as_str()) {
                kinds.push(2);
            }
        }
        data.variant = if kinds.is_empty() { (r % 3) as u8 } else { kinds[(r % kinds.len() as u64) as usize] };
        let weapons = KIND_WEAPONS[data.variant as usize];
        data.gear = weapons[((r >> 16) % weapons.len() as u64) as usize];
        data.ready = 1;
        let mut nbt = Compound::new();
        let table = format!("iceandfire:entities/troll_{}", KINDS[data.variant as usize]);
        nbt.insert("DeathLootTable".into(), Tag::String(table.as_str().into()));
        // The stone button it wears against the sun never drops.
        let mut chances = Compound::new();
        chances.insert("head".into(), Tag::Float(0f32.to_bits()));
        nbt.insert("drop_chances".into(), Tag::Compound(chances));
        let _ = entity.merge_nbt(host, nbt);
        let _ = CREATURE.set(host, Holder::Entity(id), data.clone());
    }
    let _ = mob.set_baby(host, false);
    let _ = mob.set_can_pick_up_loot(host, false);
    let _ = living.set_attribute_base(host, "minecraft:scale", PICK_SCALE);
    if living.equipment(&*host, EquipmentSlot::Head).is_none()
        && let Some(button) = stack(&*host, "minecraft:stone_button", 1)
    {
        let _ = living.set_equipment(host, EquipmentSlot::Head, Some(button));
    }
    set_goals(
        host,
        mob,
        &[
            (1, GoalSpec::Float),
            (2, GoalSpec::FleeSun { speed: 1.0 }),
            (3, GoalSpec::MeleeAttack { speed: 1.0, follow_unseen: true }),
            (4, GoalSpec::Stroll { speed: 1.0, interval: 120, water_avoiding: Some(0.001), swim: false, flying: false }),
            (5, GoalSpec::LookAtPlayer { range: 8.0, probability: 1.0, only_horizontal: false, mobs: false, only: None }),
            (5, GoalSpec::RandomLookAround),
        ],
        &[
            (1, GoalSpec::HurtByTarget { alert: false }),
            (2, GoalSpec::NearestTarget {
                prey: MobFilter::Species(vec!["minecraft:villager".into(), "minecraft:wandering_trader".into()]),
                must_see: false,
                must_reach: false,
                interval: 10,
            }),
            (2, GoalSpec::NearestTarget { prey: MobFilter::Player, must_see: false, must_reach: false, interval: 10 }),
        ],
    );
    let stone = data.has(flag::STONE);
    set_statue(id, stone);
    if stone {
        // A statue stays where it stood (`EntityStoneStatue` never despawns).
        let _ = mob.set_no_ai(host, true);
        let _ = mob.set_persistence_required(host);
    }
}

/// One tick of a troll (`EntityTroll.aiStep`).
pub fn tick(host: &mut dyn ServerHost, id: u32, age: u64) {
    TROLLS.lock().unwrap_or_else(|p| p.into_inner()).insert(id);
    let struck = STRUCK.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 || data.has(flag::STONE) {
        return;
    }
    let (Some(level), Some(pos)) = (entity.level(&*host), entity.block_position(&*host)) else { return };
    let before = data.clone();
    let now = level.game_time(&*host).unwrap_or(0);
    // The brain is out of the table meanwhile: its blow may call back.
    let taken = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    let mut brain = taken.unwrap_or(Brain { anim: 0, tick: 0, rng: mix(id as u64 ^ 0x7701_7701) });
    let at = entity.position(&*host).unwrap_or([0.0; 3]);
    let target = mob.target(&*host);
    // `doHurtTarget`: a vertical or a horizontal strike, at random.
    let mut start = None;
    if struck {
        start = Some(if roll(&mut brain.rng, 2) == 0 { anim_id::STRIKE_VERTICAL } else { anim_id::STRIKE_HORIZONTAL });
    }
    // Now and then it roars at what it hunts (one tick in a hundred), its roar five ticks in.
    if start.is_none() && brain.anim == 0 && target.is_some() && roll(&mut brain.rng, 100) == 0 {
        start = Some(anim_id::ROAR);
    }
    if let Some(a) = start {
        set_anim(&mut data, &mut brain, a, now);
    }
    if brain.anim == anim_id::ROAR && brain.tick == 5 {
        let _ = level.play_sound(host, "iceandfire:troll_roar", at, SoundSource::Hostile, 1.0, 1.0);
    }
    // Ten ticks into a strike its blow lands on a target within two blocks; the horizontal one
    // throws it (`setDeltaMovement(sin yRot, cos yRot, 0.4)`, as the original writes it).
    let striking = matches!(brain.anim, anim_id::STRIKE_VERTICAL | anim_id::STRIKE_HORIZONTAL);
    if striking && brain.tick == 10 {
        let _ = level.play_sound(host, "minecraft:entity.player.attack.sweep", at, SoundSource::Hostile, 2.5, 0.5);
        if let Some(t) = target
            && living.health(&*host).unwrap_or(1.0) > 0.0
            && t.entity().position(&*host).is_some_and(|tp| (tp[0] - at[0]).powi(2) + (tp[1] - at[1]).powi(2) + (tp[2] - at[2]).powi(2) < 4.0)
        {
            let damage = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(10.0) as f32;
            own_hit(host, entity, t.entity(), damage);
            if brain.anim == anim_id::STRIKE_HORIZONTAL {
                let yaw = entity.rotation(&*host).map(|r| r[0]).unwrap_or(0.0).to_radians();
                let throw = [yaw.sin() as f64, yaw.cos() as f64, 0.4];
                let te = t.entity();
                if te.kind(&*host).map(|k| k.id(&*host)).as_deref() == Some("minecraft:player") {
                    // A player's client moves it, so Horizon sets no player's velocity: it gets
                    // the difference as a push (`addDeltaMovement`), which its client takes.
                    let v = te.velocity(&*host).unwrap_or([0.0; 3]);
                    let _ = te.push(host, [throw[0] - v[0], throw[1] - v[1], throw[2] - v[2]]);
                } else {
                    let _ = te.set_velocity(host, throw);
                }
            }
        }
        // The vertical strike's dust where the weapon meets the ground, 1.9 blocks to its side.
        if brain.anim == anim_id::STRIKE_VERTICAL
            && let Some(keys) = super::deathworm::PARTICLES.get()
        {
            let body = (entity.body_yaw(&*host).unwrap_or(0.0) + 90.0).to_radians();
            let wx = at[0] + 1.9 * body.cos() as f64;
            let wz = at[2] + 1.9 * body.sin() as f64;
            let wy = at[1] + 0.2;
            let under = [wx.floor() as i32, (wy - 1.0).floor() as i32, wz.floor() as i32];
            if let Some(state) = level.block_state(&*host, under)
                && host.block_state_string(state).is_some_and(|b| {
                    !matches!(b.split('[').next(), Some("minecraft:air" | "minecraft:cave_air" | "minecraft:void_air" | "minecraft:water" | "minecraft:lava"))
                })
            {
                let _ = level.send_particles(host, &ParticleOptions::simple(keys[0]), Some(state), [wx, wy, wz], [0.5, 0.5, 0.5], 0.07, 20);
            }
        }
    }
    // Stuck short of its target (its path done, the target 1.7 to 5.5 blocks off) where mobs may
    // change blocks, it turns to it and, one tick in 15, strikes the ground: ten ticks into the
    // vertical strike the weapon blasts where it lands, 1.9 blocks before it at half its eye
    // height, with a power of 1 to 2 (`aiStep`, `new Explosion(...).explode()`).
    if let Some(t) = target
        && mob.is_done(&*host).unwrap_or(false)
        && crate::dragon::grief::mob_griefing(&*host)
        && let Some(tp) = t.entity().position(&*host)
    {
        let d2 = (tp[0] - at[0]).powi(2) + (tp[1] - at[1]).powi(2) + (tp[2] - at[2]).powi(2);
        if d2 > 3.0 && d2 < 30.0 {
            look_at(host, entity, at, t, tp);
            if brain.anim == 0 && roll(&mut brain.rng, 15) == 0 {
                set_anim(&mut data, &mut brain, anim_id::STRIKE_VERTICAL, now);
            }
            if brain.anim == anim_id::STRIKE_VERTICAL && brain.tick == 10 {
                let body = (entity.body_yaw(&*host).unwrap_or(0.0) + 90.0).to_radians();
                let blast = [at[0] + 1.9 * body.cos() as f64, at[1] + EYE / 2.0, at[2] + 1.9 * body.sin() as f64];
                let power = 1.0 + (roll(&mut brain.rng, 1 << 24) as f32 / (1 << 24) as f32);
                let _ = level.explode(host, Some(entity), blast, power, false, ExplosionInteraction::Mob, ExplosionSettings::default());
                let _ = level.play_sound(host, "minecraft:entity.generic.explode", at, SoundSource::Hostile, 1.0, 1.0);
            }
        }
    }
    // `AnimationHandler.updateAnimations`.
    if brain.anim != 0 {
        brain.tick += 1;
        if brain.tick >= anim_length(brain.anim) {
            brain.anim = 0;
            brain.tick = 0;
        }
    }
    if host.entity(id).is_some() {
        BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
    }
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data.clone());
    }
    // In daylight under the open sky it turns to stone, where it stands, for good.
    let day = level.get_sky_darken(&*host).is_some_and(|d| d < 4);
    if day
        && level.brightness(&*host, LightLayer::Sky, pos).is_some_and(|b| b > 7)
        && level.can_see_sky(&*host, pos).unwrap_or(false)
    {
        data.set(flag::STONE, true);
        data.crack = 0;
        data.anim = 0;
        BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
        let _ = CREATURE.set(host, Holder::Entity(id), data);
        set_statue(id, true);
        let _ = mob.set_target(host, None);
        let _ = mob.set_no_ai(host, true);
        let _ = mob.set_persistence_required(host);
        let _ = entity.set_velocity(host, [0.0, 0.0, 0.0]);
        let at = entity.position(&*host).unwrap_or([0.0; 3]);
        let _ = level.play_sound(host, "iceandfire:turn_stone", at, SoundSource::Hostile, 1.0, 1.0);
        return;
    }
    // Hurt, it regenerates: Regeneration II, renewed every 30 ticks, heals a point every 25.
    if age % 25 == 0
        && let (Some(h), Some(max)) = (living.health(&*host), living.max_health(&*host))
        && h > 0.0
        && h < max
    {
        let _ = living.heal(host, 1.0);
    }
}

/// A troll died (`EntityTroll.tickDeath`): its weapon, worn, one time in three, or what is left
/// of it.
pub fn on_death(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let Ok(data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    set_statue(id, false);
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    TROLLS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let mut r = mix(id as u64 ^ 0x7701);
    let mut next = |n: u64| {
        r = mix(r);
        r % n
    };
    let weapon = WEAPONS[(data.gear as usize).min(6)];
    if next(3) == 0 {
        drop(host, level, at, &format!("iceandfire:troll_weapon_{weapon}"), 1);
        return;
    }
    let (a, b) = match weapon {
        "axe" => (("minecraft:stick", 2), ("minecraft:cobblestone", 2)),
        "column_frost" => (("minecraft:stone_bricks", 2), ("minecraft:snowball", 4)),
        "hammer" => (("minecraft:bone", 2), ("minecraft:cobblestone", 2)),
        "trunk" => (("minecraft:oak_log", 2), ("minecraft:oak_log", 2)),
        "trunk_frost" => (("minecraft:spruce_log", 4), ("minecraft:snowball", 4)),
        _ => (("minecraft:stone_bricks", 2), ("minecraft:stone_bricks", 2)),
    };
    let ca = next(a.1) as u32 + 1;
    let cb = next(b.1) as u32 + 1;
    drop(host, level, at, a.0, ca);
    drop(host, level, at, b.0, cb);
}

/// `EntityTroll.hurt`: arrows don't hurt it.
pub fn immune(damage_type: &str) -> bool {
    damage_type.contains("arrow")
}

// ---- drawing ----------------------------------------------------------------------------------

/// `RenderTroll`: the troll's skin of its kind (stone once a statue), and its weapon drawn over
/// the same model with the weapon's texture, as `LayerTrollWeapon` does.
pub struct TrollRenderer {
    model: Mutex<ModelPart>,
}

impl TrollRenderer {
    pub fn new() -> Self {
        TrollRenderer { model: Mutex::new(tabula::build(&model::PARTS, &model::POSE, model::TEX[0], model::TEX[1])) }
    }
}

/// Shows or hides the part `name` of `root`'s tree.
pub(crate) fn show(root: &mut ModelPart, name: &str, visible: bool) -> bool {
    for (n, child) in root.children_mut() {
        if n == name {
            child.visible = visible;
            return true;
        }
        if show(child, name, visible) {
            return true;
        }
    }
    false
}

/// What the client keeps of a troll it draws: the animation it plays and since when.
#[derive(Default)]
struct Look {
    anim: u8,
    red: bool,
    speak_start: Option<f32>,
}

static LOOKS: LazyLock<Mutex<HashMap<u32, Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// `ModelTroll.setupAnim`: its animation's keyframes (`animate`) under the rest.
#[allow(clippy::too_many_arguments)]
pub(crate) fn pose(walk: f32, amount: f32, age: f32, yaw: f32, pitch: f32, stone: f32, anim: Option<(u8, f32)>) -> Vec<tabula::Pose> {
    use model::*;
    let mut a = Anim::new(&POSE);
    if let Some((id, t)) = anim {
        match id {
            anim_id::STRIKE_HORIZONTAL => a.keyframes(&tables::STRIKE_HORIZONTAL, t),
            anim_id::STRIKE_VERTICAL => a.keyframes(&tables::STRIKE_VERTICAL, t),
            anim_id::SPEAK => a.keyframes(&tables::SPEAK, t),
            anim_id::ROAR => a.keyframes(&tables::ROAR, t),
            _ => {}
        }
    }
    let r = f32::to_radians;
    a.progress_rotation(HEAD, stone, r(-31.0), 0.0, 0.0);
    a.progress_rotation(JAW, stone, r(54.0), 0.0, 0.0);
    a.progress_rotation(LEFTARM, stone, r(10.0), r(-73.0), r(-60.0));
    a.progress_rotation(LEFTARM2, stone, r(-80.0), 0.0, 0.0);
    a.progress_rotation(RIGHTARM, stone, r(-101.0), r(70.0), 0.0);
    a.progress_rotation(RIGHTARM2, stone, r(-40.0), 0.0, 0.0);
    if stone > 0.0 {
        return a.pose;
    }
    let (sw, si, dw, di) = (0.2, 0.05, 0.75, 0.5);
    a.walk(RIGHTLEG, sw, dw * -0.75, true, 0.0, 0.0, walk, amount);
    a.walk(LEFTLEG, sw, dw * -0.75, false, 0.0, 0.0, walk, amount);
    a.walk(RIGHTLEG2, sw, dw * -0.5, true, 1.0, -0.3, walk, amount);
    a.walk(LEFTLEG2, sw, dw * -0.5, false, 1.0, 0.3, walk, amount);
    a.walk(LEFTARM, sw, dw * -0.75, true, 0.0, 0.0, walk, amount);
    a.walk(LEFTARM2, sw, dw * -0.5, true, 1.0, 0.3, walk, amount);
    a.swing(BODY, sw, dw * -0.5, false, 0.0, 0.0, walk, amount);
    a.swing(UPPERBODY, sw, dw * -0.25, true, 0.0, 0.0, walk, amount);
    a.walk(RIGHTARM, sw, dw * -0.25, false, 0.0, 0.0, walk, amount);
    a.walk(RIGHTARM2, sw, dw * -0.125, false, 1.0, -0.3, walk, amount);
    a.walk(BODY, si, di * -0.1, true, 0.0, -0.1, age, 1.0);
    a.walk(RIGHTLEG, si, di * 0.1, true, 0.0, 0.1, age, 1.0);
    a.walk(LEFTLEG, si, di * 0.1, true, 0.0, 0.1, age, 1.0);
    a.walk(JAW, si, di * -0.15, true, 0.0, -0.1, age, 1.0);
    a.walk(MOUTH, si, di * -0.15, false, 0.0, -0.1, age, 1.0);
    a.face_target(yaw, pitch, 1.0, &[HEAD]);
    a.pose
}

impl EntityRenderer for TrollRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let data = super::seen(entity.id).unwrap_or(CreatureData { gear: 5, ..Default::default() });
        let kind = KINDS[(data.variant as usize).min(2)];
        let stone = data.has(flag::STONE);
        let Some(living) = entity.living else { return Ok(()) };
        let skin = if stone {
            format!("iceandfire:entity/troll/troll_{kind}_stone")
        } else {
            format!("iceandfire:entity/troll/troll_{kind}")
        };
        let weapon = format!("iceandfire:entity/troll/weapon/weapon_{}", WEAPONS[(data.gear as usize).min(6)]);
        // The strike or roar the server plays; else a word when it speaks or is hurt
        // (`playAmbientSound`, `playHurtSound`).
        let anim = if stone {
            None
        } else {
            let game_time = draw.game_time();
            let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
            // First seen: the animation it has now is no new one (it played while nobody watched).
            let look = looks.entry(entity.id).or_insert_with(|| Look { anim: data.anim, ..Default::default() });
            if data.anim != look.anim {
                look.anim = data.anim;
            }
            let spoke = super::spoke(entity.id);
            if (spoke || living.has_red_overlay && !look.red && living.death_time <= 0.0) && look.speak_start.is_none() {
                look.speak_start = Some(entity.age);
            }
            look.red = living.has_red_overlay;
            let id = look.anim & 15;
            let t = super::elapsed(game_time, data.anim_at, entity.partial);
            if id != 0 && t >= 0.0 && t < anim_length(id) as f32 {
                look.speak_start = None;
                Some((id, t))
            } else if let Some(start) = look.speak_start {
                let t = entity.age - start;
                if (0.0..anim::length(&tables::SPEAK) as f32).contains(&t) {
                    Some((anim_id::SPEAK, t))
                } else {
                    look.speak_start = None;
                    None
                }
            } else {
                None
            }
        };
        let pose = pose(
            living.walk_animation_pos,
            living.walk_animation_speed,
            entity.age,
            if stone { 0.0 } else { living.y_rot },
            if stone { 0.0 } else { living.x_rot },
            if stone { 20.0 } else { 0.0 },
            anim,
        );
        let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        if living.death_time > 0.0 {
            // LivingEntityRenderer.setupRotations: it tips over as it dies.
            let f = ((living.death_time - 1.0) / 20.0 * 1.6).max(0.0).sqrt().min(1.0);
            draw.rotate_about([0.0, 0.0, 1.0], f * 90.0, [0.0; 3]);
        }
        draw.scale([-1.0, -1.0, 1.0]);
        draw.translate([0.0, -1.501, 0.0]);
        let drawn = {
            let mut model = self.model.lock().map_err(|_| "troll model lock poisoned".to_string())?;
            tabula::apply(&mut model, &pose);
            // A statue holds no weapon (`renderStatue` hides `log1` and all it carries).
            show(&mut model, "log1", !stone);
            let body = draw.model_part(&model, &skin, tint);
            if !stone {
                draw.model_part(&model, &weapon, tint);
                // `LayerTrollEyes`: its eyes glow in the dark.
                let light = draw.light();
                draw.set_light(0xF0F0);
                draw.model_part(&model, &format!("iceandfire:entity/troll/troll_{kind}_eyes"), 0xFFFFFF);
                draw.set_light(light);
            }
            body
        };
        draw.pop();
        if !drawn {
            return Err(format!("troll texture {skin} is missing"));
        }
        Ok(())
    }
}
