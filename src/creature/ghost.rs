//! Ghosts (`EntityGhost` with its `MoveHelper`, `GhostAICharge`, `GhostPathNavigator`,
//! `ModelGhost`, `RenderGhost`): the restless dead of the graveyards. A ghost floats through
//! walls; it hunts players and villagers by first drifting to a place in their sight, where it
//! shrieks, and then rushing them to strike. In the light of day under the open sky it stands
//! still and fades away.
//!
//! It copies the zombie (a monster, undead), with a stone button on its head against the sun as
//! the port's zombie-born creatures have; it has no gravity and no physics, and steers itself
//! towards the place it wants as Ice and Fire's move control does.
use super::{flag, set_goals, stack, CreatureData, CREATURE};
use crate::anim::Anim;
use crate::models::{ghost as model, ghost_anim};
use crate::tabula;
use mod_api::{
    BlockEntityDrawContext, Compound, EntityRef, EntityRenderState, EntityRenderer, EquipmentSlot, GoalSpec, Hand, Holder,
    InteractionResult, ItemStack, LevelRef, LightLayer, LivingRef, MobFilter, MobRef, ModelPart, ServerHost, SoundSource,
    Tag,
};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

pub const TYPE: &str = "iceandfire:ghost";
/// `sized(0.8F, 1.9F)`, its eyes at 0.85 of its height.
pub const SIZE: [f32; 3] = [0.8, 1.9, 1.9 * 0.85];
/// The zombie's box (0.6 x 1.95) to the client, times this.
pub const PICK_SCALE: f64 = 1.9 / 1.95;
const MANUSCRIPT: &str = "iceandfire:manuscript";
/// Its kind for `isHauntedShoppingList` (Ice and Fire's colour -1).
const SHOPPING_LIST: u8 = 3;

/// Its animations (`getAnimations`), in [`CreatureData::anim`]'s low bits.
mod anim_id {
    pub const SCARE: u8 = 1;
    pub const HIT: u8 = 2;
}

fn anim_length(id: u8) -> u32 {
    match id {
        anim_id::SCARE => 30,
        anim_id::HIT => 10,
        _ => 0,
    }
}

/// Its own fields (`EntityGhost`'s, `GhostAICharge`'s and its move control's).
struct Brain {
    rng: u64,
    anim: u8,
    anim_tick: u32,
    /// `MoveControl`'s wanted place and speed while it has one.
    wanted: Option<([f64; 3], f64)>,
    /// `GhostAICharge`: running, in its first phase (to a place in the target's sight), and
    /// that place.
    charging: bool,
    first_phase: bool,
    move_to: Option<[f64; 3]>,
    /// `restrictTo` of a ghost a chest or the soil let out.
    home: Option<([i32; 3], f64)>,
    paused: Option<bool>,
}

impl Brain {
    fn new(id: u32) -> Self {
        Brain {
            rng: mix(id as u64 ^ 0x6405_7000) | 1,
            anim: 0,
            anim_tick: 0,
            wanted: None,
            charging: false,
            first_phase: true,
            move_to: None,
            home: None,
            paused: None,
        }
    }
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn next(rng: &mut u64) -> u64 {
    *rng = mix(*rng);
    *rng
}

fn int(rng: &mut u64, bound: i64) -> i64 {
    if bound <= 0 { 0 } else { (next(rng) % bound as u64) as i64 }
}

fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

fn sound(host: &mut dyn ServerHost, entity: EntityRef, id: &str) {
    if let (Some(level), Some(at)) = (entity.level(&*host), entity.position(&*host)) {
        let _ = level.play_sound(host, id, at, SoundSource::Hostile, 1.0, 1.0);
    }
}

fn start_anim(data: &mut CreatureData, brain: &mut Brain, id: u8, now: i64) {
    let counter = (data.anim >> 4).wrapping_add(1) & 15;
    data.anim = (counter << 4) | id;
    data.anim_at = now;
    brain.anim = id;
    brain.anim_tick = 0;
}

/// A ghost joined its level. The first time: its colour (`finalizeSpawn`: one of three, one time
/// in 200 the haunted shopping list), the zombie's setup undone; what a chest, the soil or a
/// dying player made of it (tags `iaf_ghost_chest`, `iaf_ghost_soil`, `iaf_ghost_day`). Each
/// time: no gravity, no physics, Ice and Fire's goals, its home.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    let mut brain = Brain::new(id);
    let tags = entity.tags(&*host).unwrap_or_default();
    let now = entity.level(&*host).and_then(|l| l.game_time(&*host)).unwrap_or(0);
    if data.ready == 0 {
        data.ready = 1;
        data.variant = tags
            .iter()
            .find_map(|t| t.strip_prefix("iaf_variant_").and_then(|n| n.parse::<u8>().ok()))
            .unwrap_or_else(|| if int(&mut brain.rng, 200) == 0 { SHOPPING_LIST } else { int(&mut brain.rng, 3) as u8 })
            .min(SHOPPING_LIST);
        super::undo_zombie_setup(host, living);
        let mut nbt = Compound::new();
        let mut chances = Compound::new();
        chances.insert("head".into(), Tag::Float(0f32.to_bits()));
        nbt.insert("drop_chances".into(), Tag::Compound(chances));
        if tags.iter().any(|t| t == "iaf_ghost_chest") {
            // `wasFromChest`: no loot, never daytime, kept for good, at its chest.
            data.set(flag::FROM_CHEST, true);
            nbt.insert("DeathLootTable".into(), Tag::String("minecraft:empty".into()));
            let _ = mob.set_persistence_required(host);
        }
        if tags.iter().any(|t| t == "iaf_ghost_day") {
            data.set(flag::DAYTIME, true);
        }
        let _ = entity.merge_nbt(host, nbt);
        if tags.iter().any(|t| t == "iaf_ghost_chest" || t == "iaf_ghost_soil") {
            start_anim(&mut data, &mut brain, anim_id::SCARE, now);
        }
    }
    for (tag, radius) in [("iaf_ghost_chest", 4.0), ("iaf_ghost_soil", 16.0)] {
        if tags.iter().any(|t| t == tag)
            && let Some(p) = entity.block_position(&*host)
        {
            brain.home = Some((p, radius));
            let _ = mob.restrict_to(host, p, radius as i32);
        }
    }
    let _ = mob.set_baby(host, false);
    let _ = mob.set_can_pick_up_loot(host, false);
    let _ = entity.set_no_gravity(host, true);
    let _ = entity.set_no_physics(host, true);
    let _ = living.set_attribute_base(host, "minecraft:scale", PICK_SCALE);
    if living.equipment(&*host, EquipmentSlot::Head).is_none()
        && let Some(button) = stack(&*host, "minecraft:stone_button", 1)
    {
        let _ = living.set_equipment(host, EquipmentSlot::Head, Some(button));
    }
    let villagers = MobFilter::Species(crate::creature::amphithere::VILLAGERS.iter().map(|s| s.to_string()).collect());
    set_goals(
        host,
        mob,
        &[
            (1, GoalSpec::Float),
            (6, GoalSpec::LookAtPlayer { range: 8.0, probability: 1.0, only_horizontal: false, mobs: false, only: None }),
            (6, GoalSpec::RandomLookAround),
        ],
        &[
            (1, GoalSpec::HurtByTarget { alert: false }),
            (3, GoalSpec::NearestTarget { prey: MobFilter::Player, must_see: false, must_reach: false, interval: 10 }),
            (3, GoalSpec::NearestTarget { prey: villagers, must_see: false, must_reach: false, interval: 10 }),
        ],
    );
    let _ = CREATURE.set(host, Holder::Entity(id), data);
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
}

pub fn forget(id: u32) {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// `isInvulnerableTo`: fire, a wall, a cactus, water, falling blocks and anvils, berry bushes.
pub fn immune(damage_type: &str) -> bool {
    let t = damage_type.strip_prefix("minecraft:").unwrap_or(damage_type);
    matches!(
        t,
        "in_fire" | "campfire" | "on_fire" | "lava" | "hot_floor" | "fireball" | "unattributed_fireball" | "in_wall" | "cactus"
            | "drown" | "falling_block" | "falling_anvil" | "falling_stalactite" | "sweet_berry_bush"
    )
}

/// `canBeAffected`: no poison, no wither.
pub fn refuses_effect(effect: &str) -> bool {
    matches!(effect, "minecraft:poison" | "minecraft:wither")
}

/// `isSunBurnTick`, Ice and Fire's: by day, where the block light is more than 0 (its own test
/// reads the block light) and the sky shows four blocks above.
fn in_daylight(host: &dyn ServerHost, level: LevelRef, pos: [i32; 3]) -> bool {
    level.get_sky_darken(host).is_some_and(|d| d < 4)
        && level.brightness(host, LightLayer::Block, pos).is_some_and(|b| b > 0)
        && level.can_see_sky(host, [pos[0], pos[1] + 4, pos[2]]).unwrap_or(false)
}

/// One tick of a ghost, before its template's (`aiStep`, `GhostAICharge`, its stroll and its
/// move control).
pub fn tick(host: &mut dyn ServerHost, id: u32) {
    let taken = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    let mut brain = taken.unwrap_or_else(|| Brain::new(id));
    tick_with(host, id, &mut brain);
    if host.entity(id).is_some() {
        BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
    }
}

fn tick_with(host: &mut dyn ServerHost, id: u32, brain: &mut Brain) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let (Some(level), Some(pos), Some(block)) = (entity.level(&*host), entity.position(&*host), entity.block_position(&*host)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 || living.health(&*host).is_none_or(|h| h <= 0.0) {
        return;
    }
    let before = data.clone();
    let now = level.game_time(&*host).unwrap_or(0);
    // `noPhysics` each tick, as `aiStep` sets it.
    let _ = entity.set_no_physics(host, true);
    // Its animation's tick.
    if brain.anim != 0 {
        brain.anim_tick += 1;
        if brain.anim_tick >= anim_length(brain.anim) {
            brain.anim = 0;
            brain.anim_tick = 0;
        }
    }
    // The light of day (`aiStep`): it shrieks once, stands still, falls silent, and after 100
    // ticks fades out.
    let day = in_daylight(&*host, level, block) && !data.has(flag::FROM_CHEST);
    if day {
        if !data.has(flag::DAYTIME) {
            start_anim(&mut data, brain, anim_id::SCARE, now);
        }
        data.set(flag::DAYTIME, true);
        data.count = data.count.saturating_add(1);
        let _ = entity.set_velocity(host, [0.0; 3]);
        brain.wanted = None;
        if data.count >= 100 {
            data.set(flag::HIDDEN, true);
            let _ = entity.set_invisible(host, true);
        }
    } else {
        if data.has(flag::DAYTIME) || data.count != 0 {
            data.set(flag::DAYTIME, false);
            data.count = 0;
        }
        let invisible = host.effect_key("minecraft:invisibility").is_some_and(|k| living.potion_affected(&*host, k));
        if data.has(flag::HIDDEN) != invisible {
            data.set(flag::HIDDEN, invisible);
            let _ = entity.set_invisible(host, invisible);
        }
    }
    // `isNoAi` and `isSilent` by day.
    if brain.paused != Some(day) {
        let _ = mob.set_ai_paused(host, day);
        let _ = entity.set_silent(host, day);
        brain.paused = Some(day);
    }
    // The shriek at the third tick of its scare, one time in three (not the shopping list).
    if brain.anim == anim_id::SCARE && brain.anim_tick == 3 && data.variant != SHOPPING_LIST && int(&mut brain.rng, 3) == 0 {
        let _ = level.play_sound(host, "iceandfire:ghost_jumpscare", pos, SoundSource::Hostile, 1.0, 1.0);
    }
    if !day {
        let target = mob.target(&*host).map(|t| t.entity()).filter(|t| t.position(&*host).is_some());
        charge(host, entity, living, &mut data, brain, pos, target, now);
        if target.is_none() {
            stroll(host, level, brain, pos);
        }
        steer(host, entity, mob, brain, pos);
    }
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
}

/// `GhostAICharge` and the strike of `aiStep`.
#[allow(clippy::too_many_arguments)]
fn charge(
    host: &mut dyn ServerHost,
    entity: EntityRef,
    living: LivingRef,
    data: &mut CreatureData,
    brain: &mut Brain,
    pos: [f64; 3],
    target: Option<EntityRef>,
    now: i64,
) {
    let Some(t) = target else {
        brain.charging = false;
        brain.first_phase = true;
        brain.move_to = None;
        return;
    };
    let Some(tp) = t.position(&*host) else { return };
    let close = dist2(pos, tp).sqrt() < 1.4;
    // The strike (`ANIMATION_HIT`, ticks 4 and 5).
    if brain.anim == anim_id::HIT && close && (4..6).contains(&brain.anim_tick) {
        sound(host, entity, "iceandfire:ghost_attack");
        let damage = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(3.0) as f32;
        let _ = t.hurt(host, "minecraft:mob_attack", damage, Some(entity), Some(entity));
    }
    brain.charging = true;
    if brain.anim == 0 && close {
        start_anim(data, brain, anim_id::HIT, now);
    }
    if brain.first_phase {
        match brain.move_to {
            None => brain.move_to = Some(spot_in_view(host, t, brain, pos)),
            Some(m) => {
                brain.wanted = Some(([m[0] + 0.5, m[1] + 0.5, m[2] + 0.5], 1.0));
                if dist2(pos, [m[0] + 0.5, m[1] + 0.5, m[2] + 0.5]) < 9.0 {
                    if brain.anim == 0 {
                        start_anim(data, brain, anim_id::SCARE, now);
                    }
                    brain.first_phase = false;
                    brain.move_to = None;
                }
            }
        }
    } else {
        let eye = t.eye_height(&*host).unwrap_or(1.62);
        let aim = [tp[0], tp[1] + eye / 2.0, tp[2]];
        brain.wanted = Some((tp, 1.2));
        if dist2(pos, [aim[0] + 0.5, aim[1] + 0.5, aim[2] + 0.5]) < 3.0 {
            brain.charging = false;
            brain.first_phase = true;
            brain.move_to = None;
        }
    }
}

/// `DragonUtils.getBlockInTargetsViewGhost`: 4 to 8 blocks out in a half circle about where the
/// target looks; if the ghost is already within √30 of it, where the ghost is (centred).
fn spot_in_view(host: &dyn ServerHost, t: EntityRef, brain: &mut Brain, pos: [f64; 3]) -> [f64; 3] {
    let Some(tp) = t.position(host) else { return pos };
    let head = t.head_yaw(host).unwrap_or(0.0) as f64;
    let radius = 4.0 + int(&mut brain.rng, 5) as f64;
    let angle = (head + 90.0 + int(&mut brain.rng, 180) as f64).to_radians();
    let x = (tp[0] + radius * (std::f64::consts::PI + angle).sin()).floor();
    let z = (tp[2] + radius * angle.cos()).floor();
    let y = tp[1].floor();
    // `Vec3.atCenterOf`, as the goal keeps it (and moves to it half a block further on).
    let spot = [x + 0.5, y + 0.5, z + 0.5];
    if dist2(pos, spot) > 30.0 {
        spot
    } else {
        [pos[0].floor() + 0.5, pos[1].floor() + 0.5, pos[2].floor() + 0.5]
    }
}

/// `WaterAvoidingRandomStrollGoal(0.6)` with `interval = 60`: now and then a place on the ground
/// up to 10 blocks off and 7 up or down (within its home, if it has one).
fn stroll(host: &dyn ServerHost, level: LevelRef, brain: &mut Brain, pos: [f64; 3]) {
    if brain.wanted.is_some() || int(&mut brain.rng, 60) != 0 {
        return;
    }
    for _ in 0..10 {
        let x = pos[0].floor() as i32 + int(&mut brain.rng, 21) as i32 - 10;
        let z = pos[2].floor() as i32 + int(&mut brain.rng, 21) as i32 - 10;
        let y0 = pos[1].floor() as i32 + int(&mut brain.rng, 15) as i32 - 7;
        if let Some((home, r)) = brain.home
            && ((x - home[0]).pow(2) + (y0 - home[1]).pow(2) + (z - home[2]).pow(2)) as f64 > r * r
        {
            continue;
        }
        let air = |y: i32| {
            level
                .block_state(host, [x, y, z])
                .and_then(|s| host.block_state_string(s))
                .is_some_and(|s| s == "minecraft:air" || s == "minecraft:cave_air")
        };
        // A walkable spot: air with something under it.
        if air(y0) && !air(y0 - 1) {
            brain.wanted = Some(([x as f64 + 0.5, y0 as f64, z as f64 + 0.5], 0.6));
            return;
        }
    }
}

/// `MoveHelper.tick`: towards the place it wants, half its speed times 0.05 each tick; there
/// (within its box's mean size) it stops and its speed halves. It faces its target, or where it
/// goes.
fn steer(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, brain: &mut Brain, pos: [f64; 3]) {
    let Some((to, speed)) = brain.wanted else { return };
    let v = entity.velocity(&*host).unwrap_or([0.0; 3]);
    let d = [to[0] - pos[0], to[1] - pos[1], to[2] - pos[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let size = (SIZE[0] * 2.0 + SIZE[1]) as f64 / 3.0;
    if len < size {
        brain.wanted = None;
        let _ = entity.set_velocity(host, [v[0] * 0.5, v[1] * 0.5, v[2] * 0.5]);
        return;
    }
    let k = speed * 0.5 * 0.05 / len;
    let nv = [v[0] + d[0] * k, v[1] + d[1] * k, v[2] + d[2] * k];
    let _ = entity.set_velocity(host, nv);
    let rotation = entity.rotation(&*host).unwrap_or([0.0; 2]);
    let yaw = match mob.target(&*host).and_then(|t| t.entity().position(&*host)) {
        Some(tp) => -((tp[0] - pos[0]).atan2(tp[2] - pos[2])).to_degrees() as f32,
        None => -(nv[0].atan2(nv[2])).to_degrees() as f32,
    };
    let _ = entity.set_rotation(host, yaw, rotation[1]);
}

/// A click on a ghost (`mobInteract`): a manuscript makes it the haunted shopping list.
pub fn interact(host: &mut dyn ServerHost, id: u32, stack: Option<&ItemStack>, hand: Hand) -> Option<InteractionResult> {
    let item = stack.map(|s| s.item().id(&*host)).unwrap_or_default();
    if item != MANUSCRIPT {
        return None;
    }
    let entity = host.entity(id)?;
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return None };
    if data.variant == SHOPPING_LIST {
        return None;
    }
    data.variant = SHOPPING_LIST;
    let _ = CREATURE.set(host, Holder::Entity(id), data);
    sound(host, entity, "iceandfire:bestiary_page");
    if let Some(player) = host.players().acting_player()
        && !player.is_creative(&*host).unwrap_or(false)
        && let Some(l) = host.living(player.entity())
    {
        let _ = l.set_hand_item(host, hand, stack.and_then(|s| s.clone().shrink(1)));
    }
    Some(InteractionResult::Success)
}

/// Summons a ghost at `at` in `dimension`, as a chest, the soil or a dying player makes one
/// (`tag`): its id.
pub fn summon(host: &mut dyn ServerHost, dimension: &str, at: [f64; 3], tag: &str, yaw: f32) -> Option<u32> {
    let mut nbt = Compound::new();
    nbt.insert("Tags".into(), Tag::List(vec![Tag::String(tag.into())]));
    nbt.insert("Rotation".into(), Tag::List(vec![Tag::Float(yaw.to_bits()), Tag::Float(0f32.to_bits())]));
    host.summon(dimension, TYPE, at, nbt)
}

/// A player died (`ServerEvents.onLivingDeath`): killed by another player, by a fall, drowning or
/// lava (Ice and Fire's most significant fall, here the killing blow) or poisoned, one time in
/// three a ghost rises where they fell, by day still and fading.
pub fn player_died(host: &mut dyn ServerHost, id: u32, damage_type: &str) {
    let Some(entity) = host.entity(id) else { return };
    let Some(living) = host.living(entity) else { return };
    let by_player = living
        .last_attacker(&*host)
        .and_then(|a| a.kind(&*host))
        .is_some_and(|k| k.id(&*host) == "minecraft:player");
    if !by_player {
        return;
    }
    let t = damage_type.strip_prefix("minecraft:").unwrap_or(damage_type);
    let poisoned = host.effect_key("minecraft:poison").is_some_and(|k| living.potion_affected(&*host, k));
    if !(matches!(t, "fall" | "drown" | "lava") || poisoned) {
        return;
    }
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0);
    let mut rng = mix(seed ^ id as u64);
    if int(&mut rng, 3) != 0 {
        return;
    }
    let (Some(level), Some(at), Some([yaw, _])) = (entity.level(&*host), entity.position(&*host), entity.rotation(&*host)) else { return };
    let dimension = level.dimension_id().to_string();
    let _ = summon(host, &dimension, at, "iaf_ghost_day", yaw);
}

// ---- the client --------------------------------------------------------------------------------

/// What the client keeps of each ghost: when its current animation began.
#[derive(Default)]
struct Look {
    anim: u8,
}

static LOOKS: LazyLock<Mutex<HashMap<u32, Look>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// `ModelGhost.setupAnim`.
fn pose(walk: f32, amount: f32, age: f32, yaw: f32, pitch: f32, anim: Option<(u8, f32)>) -> Vec<tabula::Pose> {
    use model::*;
    let mut a = Anim::new(&POSE);
    if let Some((id, t)) = anim {
        match id {
            anim_id::SCARE => a.keyframes(&ghost_anim::SCARE, t),
            anim_id::HIT => a.keyframes(&ghost_anim::HIT, t),
            _ => {}
        }
    }
    a.face_target(yaw, pitch, 1.0, &[HEAD]);
    let (speed_walk, speed_idle, degree_walk, degree_idle) = (0.6, 0.05, 1.0, 0.25);
    let f12 = ((-1.29f32).to_radians() + amount).clamp(0.0, 20f32.to_radians());
    a.pose[BODY][3] = f12;
    a.pose[HEAD][3] -= f12;
    a.pose[ARMRIGHT][3] -= f12;
    a.pose[ARMLEFT][3] -= f12;
    a.walk(JAW, speed_idle * 2.0, degree_idle * 0.5, false, 0.0, 0.1, age, 1.0);
    a.walk(ARMRIGHT, speed_idle * 1.5, degree_idle * 0.4, false, 2.0, 0.0, age, 1.0);
    a.walk(ARMLEFT, speed_idle * 1.5, degree_idle * 0.4, true, 2.0, 0.0, age, 1.0);
    a.flap(ARMRIGHT, speed_idle * 1.5, degree_idle * 0.2, false, 2.0, 0.2, age, 1.0);
    a.flap(ARMRIGHT, speed_idle * 1.5, degree_idle * 0.2, true, 2.0, 0.2, age, 1.0);
    a.walk(LEGLEFT, speed_idle * 1.5, degree_idle * 0.4, false, 2.0, 0.2, age, 1.0);
    a.walk(LEGRIGHT, speed_idle * 1.5, degree_idle * 0.4, false, 2.0, 0.2, age, 1.0);
    a.flap(BODY, speed_idle, degree_idle * 0.1, true, 3.0, 0.0, age, 1.0);
    a.bob(BODY, speed_idle * 0.5, degree_idle * 4.1, false, age, 1.0);
    a.bob(BODY, speed_walk * 0.75, degree_walk * 2.1, false, walk, amount);
    a.pose
}

/// `RenderGhost`: its colour's skin in full light; the haunted shopping list is a sheet of paper
/// bobbing in the air. Ice and Fire draws it half see-through and pulsing; the port's drawing
/// has no see-through models, so it is drawn whole. It doesn't tip over when it dies.
pub struct GhostRenderer {
    model: Mutex<ModelPart>,
}

impl GhostRenderer {
    pub fn new() -> Self {
        GhostRenderer { model: Mutex::new(tabula::build(&model::PARTS, &model::POSE, model::TEX[0], model::TEX[1])) }
    }
}

impl EntityRenderer for GhostRenderer {
    fn submit(&self, entity: &EntityRenderState, draw: &mut dyn BlockEntityDrawContext) -> Result<(), String> {
        let Some(living) = entity.living else { return Ok(()) };
        let data = super::seen(entity.id).unwrap_or_default();
        if data.has(flag::HIDDEN) {
            return Ok(());
        }
        let game_time = draw.game_time();
        let anim = {
            let mut looks = LOOKS.lock().unwrap_or_else(|p| p.into_inner());
            let look = looks.entry(entity.id).or_default();
            if data.anim != look.anim {
                look.anim = data.anim;
            }
            let id = data.anim & 15;
            let t = crate::creature::elapsed(game_time, data.anim_at, entity.partial);
            (id != 0 && t >= 0.0 && t < anim_length(id) as f32).then_some((id, t))
        };
        let light = draw.light();
        draw.push();
        draw.rotate_about([0.0, 1.0, 0.0], 180.0 - living.body_rot, [0.0; 3]);
        draw.scale([-1.0, -1.0, 1.0]);
        draw.translate([0.0, -1.501, 0.0]);
        draw.set_light(0xF0F0);
        // `getAlphaForRender`: by night a pulse from 0.1 to 1, by day a fade over 100 ticks; drawn
        // as the skin at the nearest tenth of its opacity (see tools/gen_ghost_fade.py).
        let alpha = if data.has(flag::DAYTIME) {
            ((101.0 - (data.count as f32).min(100.0)) / 100.0).clamp(0.0, 1.0)
        } else {
            (((entity.age * 0.1).sin() + 1.0) * 0.5 + 0.1).clamp(0.0, 1.0)
        };
        let tenth = (alpha * 10.0).round().clamp(1.0, 10.0) as u32;
        let faded = |skin: &str| if tenth >= 10 { skin.to_string() } else { format!("{skin}_fade{tenth}") };
        let drawn = if data.variant == SHOPPING_LIST {
            // Two faces of a sheet, 2 wide and 4 high, its two halves of the texture.
            draw.push();
            let bob = 0.8 + (entity.age * 0.15).sin() * 0.1;
            draw.translate([0.0, bob, 0.0]);
            draw.scale([0.6, 0.6, 0.6]);
            let sprite = &faded("iceandfire:entity/ghost/haunted_shopping_list");
            let front = [[-1.0, -2.0, 0.0], [-1.0, 2.0, 0.0], [1.0, 2.0, 0.0], [1.0, -2.0, 0.0]];
            let ok = draw.quad(sprite, front, [8.0, 0.0, 16.0, 16.0], 0xFFFFFF);
            let back = [[1.0, -2.0, 0.0], [1.0, 2.0, 0.0], [-1.0, 2.0, 0.0], [-1.0, -2.0, 0.0]];
            draw.quad(sprite, back, [8.0, 0.0, 0.0, 16.0], 0xFFFFFF);
            draw.pop();
            ok
        } else {
            let skin = match data.variant {
                1 => "iceandfire:entity/ghost/ghost_blue",
                2 => "iceandfire:entity/ghost/ghost_green",
                _ => "iceandfire:entity/ghost/ghost_white",
            };
            let pose = pose(living.walk_animation_pos, living.walk_animation_speed, entity.age, living.y_rot, living.x_rot, anim);
            let mut model = self.model.lock().map_err(|_| "ghost model lock poisoned".to_string())?;
            tabula::apply(&mut model, &pose);
            let tint = if living.has_red_overlay { 0xFF9090 } else { 0xFFFFFF };
            draw.model_part(&model, &faded(skin), tint)
        };
        draw.set_light(light);
        draw.pop();
        if !drawn {
            return Err("ghost texture is missing".into());
        }
        Ok(())
    }
}
