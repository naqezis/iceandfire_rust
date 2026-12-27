//! A dragon's life on the server: setting it up, growing it, flying, being ridden, breathing
//! and what it leaves when it dies.
//!
//! The dragon's template (the wolf) walks, follows its owner, sits and fights on the ground.
//! When the dragon flies or is ridden, its template's AI is paused (`MobRef::set_ai_paused`)
//! while its physics runs on, and this module steers it: gravity off in the air, a velocity
//! towards where it wants to be each tick, as Ice and Fire's `DragonFlightManager`, its flight
//! move helper and its rider controls do.
use super::{anim, breath, breeding, flag, grief, inventory, melee, DragonData, DragonKind, DRAGON};
use crate::ride::{chance, input, keys, look_target, next, unit};
use mod_api::{
    AttributeModifier, AttributeOperation, Compound, EntityRef, EquipmentSlot, Hand, Holder, Identifier, ItemStack,
    LivingRef, MobRef, ModifierLifetime, ServerHost, Tag, Text,
};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// What the server keeps about a dragon between ticks, not saved.
#[derive(Default)]
struct Brain {
    /// The size its attributes were last set for.
    applied_size: f32,
    /// Ticks of age not yet written to its data (age is written every [`SAVE_EVERY`] ticks).
    unsaved: i32,
    /// Where it is flying to.
    target: Option<[f64; 3]>,
    /// Ticks left before a wild dragon lands again.
    flight_left: i32,
    /// Ticks spent on the current flight target.
    on_target: i32,
    velocity: [f64; 3],
    /// Ticks until a ridden dragon may bite again.
    bite_cooldown: i32,
    /// Its health last tick, to know a sleeping dragon was hurt.
    last_health: f32,
    /// Whether it has ticked since the world loaded.
    started: bool,
    /// The scale its box was last sized for, and whether it is a baby for that tick.
    sized_scale: f64,
    grow_back: bool,
    ticks: u64,
    ai_paused: bool,
    rng: u64,
    /// Whether it had a target last tick, and the tick it lost its last one (`ticksAfterClearingTarget`).
    had_target: bool,
    target_cleared: u64,
    /// The food on the ground it is going for (`DragonAITargetItems`).
    item: Option<u32>,
    /// Whether it sat on a shoulder last tick (its box shrunk there).
    carried: bool,
    /// The target `hunt` or `updateCheckPlayer` gave it, which no goal of its template holds.
    hunted: Option<u32>,
    /// Its animation and fight.
    combat: melee::Combat,
    courtship: breeding::Courtship,
}

static BRAINS: LazyLock<Mutex<HashMap<u32, Brain>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Age is written to the attachment (and synced) this often.
const SAVE_EVERY: i32 = 100;
/// `IafConfig.dragonHungerTickRate`.
const HUNGER_EVERY: u64 = 3000;
/// The armour modifier's id (`ARMOR_MODIFIER_UUID`, "Dragon armor bonus").
const ARMOR_BONUS: &str = "dragon_armor_bonus";

/// Reads the dragon's banner (off hand) and armour (head, chest, legs, feet) into its data,
/// and sets its armour bonus when they changed (`updateAttributes`). True when they did.
fn read_gear(host: &mut dyn ServerHost, living: LivingRef, data: &mut DragonData, force: bool) -> bool {
    let mut armor = [0u8; 4];
    for (i, slot) in [EquipmentSlot::Head, EquipmentSlot::Chest, EquipmentSlot::Legs, EquipmentSlot::Feet].into_iter().enumerate() {
        if let Some(stack) = living.equipment(&*host, slot) {
            let id = stack.item().id(&*host);
            armor[i] = inventory::armor_of(&id).filter(|(piece, _)| *piece == i).map_or(0, |(_, o)| o);
        }
    }
    let banner = living
        .equipment(&*host, EquipmentSlot::OffHand)
        .filter(|s| inventory::is_banner(&s.item().id(&*host)))
        .and_then(|s| s.to_nbt(&*host));
    let changed = armor != data.armor || banner != data.banner;
    if changed || force {
        data.armor = armor;
        data.banner = banner;
        if let Ok(id) = Identifier::from_parts("iceandfire", ARMOR_BONUS) {
            let modifier = AttributeModifier::new(id, inventory::armor_bonus(&armor), AttributeOperation::AddValue);
            let _ = living.replace_attribute_modifier(host, "minecraft:armor", modifier, ModifierLifetime::Permanent);
        }
    }
    changed
}

/// Forget every dragon: a world closed.
pub fn forget_all() {
    BRAINS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// A tag `prefix` + number on the entity (`/summon ... {Tags:["iaf_age_100"]}`).
fn tag_number(tags: &[String], prefix: &str) -> Option<i32> {
    tags.iter().find_map(|t| t.strip_prefix(prefix).and_then(|n| n.parse().ok()))
}

/// `finalizeSpawn` picks a day from 1 to 80. Hatchlings and generated dragons carry an exact age.
fn spawn_age(tags: &[String], rng: &mut u64) -> i32 {
    tag_number(tags, "iaf_age_").unwrap_or_else(|| (next(rng) % 80) as i32 + 1).clamp(0, 1000)
}

/// First tick of a dragon nobody set up yet: a summoned one, or one an egg just hatched. Its
/// colour and sex are random unless tags name them.
fn set_up(host: &mut dyn ServerHost, entity: EntityRef, data: &mut DragonData, rng: &mut u64) {
    let tags = entity.tags(host).unwrap_or_default();
    data.variant = tag_number(&tags, "iaf_variant_").map(|v| v.clamp(0, 3) as u8).unwrap_or((next(rng) % 4) as u8);
    data.male = match tag_number(&tags, "iaf_male_") {
        Some(m) => m != 0,
        None => chance(rng, 2),
    };
    data.age_ticks = spawn_age(&tags, rng) * super::TICKS_PER_DAY;
    data.home = entity.block_position(host).unwrap_or([0, 64, 0]);
    // A roost's dragon has its home there and doesn't age (`spawnDragon`). A cave's dragon gets a
    // `homePos` but not `hasHomePosition` (`createDragon`): one generated before the port knew it
    // carries both tags, and has none.
    let sleeps = tags.iter().any(|t| t == "iaf_sleep");
    data.set(flag::HOME, tags.iter().any(|t| t == "iaf_home") && !sleeps);
    data.set(flag::AGELESS, tags.iter().any(|t| t == "iaf_ageless"));
    // A cave's dragon lies asleep (`createDragon`'s `setInSittingPose`).
    data.set(flag::SLEEPING, tags.iter().any(|t| t == "iaf_sleep"));
    // A skeleton the world was made with (`SpawnDragonSkeleton`): dead, half harvested.
    if let Some(stage) = tag_number(&tags, "iaf_dead_") {
        data.dead = 1;
        data.death_stage = stage.clamp(0, 127) as u8;
        data.set(flag::SLEEPING, false);
    }
    data.ready = 1;
    for t in tags.iter().filter(|t| t.starts_with("iaf_")) {
        let _ = entity.remove_tag(host, t);
    }
}

/// Its attributes for its age (`EntityDragonBase.updateAttributes`), and its hitbox.
fn apply_growth(host: &mut dyn ServerHost, living: LivingRef, data: &DragonData, first: bool) -> f64 {
    let age = data.age_days().min(125) as f64;
    let (min_damage, max_damage) = (1.0, 18.0);
    let (min_speed, max_speed) = (0.15, 0.4);
    let health = data.max_health() as f64;
    let damage = (min_damage + (max_damage - min_damage) / 125.0 * age).round();
    let speed = min_speed + (max_speed - min_speed) / 125.0 * age;
    let _ = living.set_attribute_base(host, "minecraft:max_health", health);
    let _ = living.set_attribute_base(host, "minecraft:attack_damage", damage);
    let _ = living.set_attribute_base(host, "minecraft:movement_speed", speed);
    // `updateAttributes`: its targets are sought this far (`dragonTargetSearchLength`).
    let _ = living.set_attribute_base(host, "minecraft:follow_range", 128.0);
    // Its armour grows with its age, without the 125 days' cap (`updateAttributes`: 1 to 20).
    let armor = 1.0 + (20.0 - 1.0) / 125.0 * data.age_days() as f64;
    let _ = living.set_attribute_base(host, "minecraft:armor", armor);
    // The wolf's box is 0.6 x 0.85, the dragon's 0.78 x 1.2 times its scale.
    let scale = (data.hitbox_scale() as f64 * 0.78 / 0.6).clamp(0.0625, 16.0);
    let _ = living.set_attribute_base(host, "minecraft:scale", scale);
    if first {
        let _ = living.set_health(host, health as f32);
    }
    scale
}

/// Sets the template's `Age` (a baby below 0) through its saved data. Reloading a wolf without an
/// owner sets its max health to 8 (`readAdditionalSaveData`'s `setTame(false, true)`), so the
/// dragon's attributes and health go back on at once.
fn set_age(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, data: &DragonData, age: i32) {
    let health = living.health(host);
    let mut nbt = Compound::new();
    nbt.insert("Age".into(), Tag::Int(age));
    let _ = entity.merge_nbt(host, nbt);
    apply_growth(host, living, data, false);
    if let Some(h) = health {
        let _ = living.set_health(host, h);
    }
}

fn pause_ai(host: &mut dyn ServerHost, mob: MobRef, brain: &mut Brain, paused: bool) {
    if brain.ai_paused != paused {
        let _ = mob.set_ai_paused(host, paused);
        brain.ai_paused = paused;
    }
}

/// One server tick of a dragon of `kind`, before its template's tick.
pub fn tick(host: &mut dyn ServerHost, id: u32, kind: DragonKind) {
    let Some(entity) = host.entity(id) else { return };
    let Some(living) = host.living(entity) else { return };
    let Some(mob) = host.mob(entity) else { return };
    // Dying (its death took its brain): nothing more, least of all its health back; its prey goes.
    if living.health(host).is_some_and(|h| h <= 0.0) {
        let mut brains = BRAINS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(brain) = brains.get_mut(&id)
            && melee::holding(&brain.combat)
        {
            melee::drop_prey(host, entity, &mut brain.combat);
        }
        return;
    }
    // It never takes a fall, nor lands one on its rider (a vehicle's fall is its passengers').
    let _ = entity.reset_fall_distance(host);
    let Ok(mut data) = DRAGON.get(host, Holder::Entity(id)) else { return };
    let mut brains = BRAINS.lock().unwrap_or_else(|p| p.into_inner());
    let brain = brains.entry(id).or_insert_with(|| Brain {
        rng: 0x9E37_79B9_7F4A_7C15 ^ (id as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9),
        ..Brain::default()
    });
    brain.ticks += 1;
    if brain.ticks == 1 {
        melee::known(id);
    }
    let mut dirty = false;
    let first = data.ready == 0;
    if first {
        set_up(host, entity, &mut data, &mut brain.rng);
        brain.unsaved = 0;
        dirty = true;
    }

    // Growing: one tick of age a tick, kept here and written every SAVE_EVERY ticks. A body
    // doesn't age (`updateDragonServer` isn't run for one).
    if !data.has(flag::AGELESS) && data.dead == 0 {
        brain.unsaved += 1;
        data.age_ticks = data.age_ticks.saturating_add(brain.unsaved);
    }
    let fresh = !brain.started;
    brain.started = true;
    // An animation saved with it is over; one under way goes on a tick.
    if fresh && data.anim != anim::NONE {
        data.anim = anim::NONE;
        dirty = true;
    }
    dirty |= melee::advance(kind, &mut data, &mut brain.combat);
    let carried = super::shoulder::carried(id);
    // Down from a shoulder, its box grows back to its size.
    let got_down = brain.carried && !carried;
    let size = data.render_size();
    let mut regrew = false;
    if first || got_down || (size - brain.applied_size).abs() > 0.01 {
        regrew = true;
        let scale = apply_growth(host, living, &data, first);
        brain.applied_size = size;
        // The game asks a mob's size (`entity_size`, answered by `lib.rs` from this scale) only
        // when its pose or template size changes: a tick as a baby (`Age` -1, which the
        // template grows out of, or the next tick ends) asks it again whenever it has grown.
        if (scale - brain.sized_scale).abs() > brain.sized_scale * 0.02 {
            brain.sized_scale = scale;
            set_age(host, entity, living, &data, -1);
            brain.grow_back = true;
        }
    } else if brain.grow_back {
        brain.grow_back = false;
        set_age(host, entity, living, &data, 0);
    }
    // A rider and its vehicle never push each other (`isPassengerOfSameVehicle`). The port's
    // dragon on a shoulder is no rider: the server's copy has `noPhysics`, but the client's (whose
    // box is its template's, scaled, and which knows nothing of `noPhysics`) pushes its carrier
    // along. Its box shrinks to the least scale there (its renderer draws it at its own size).
    if carried && (!brain.carried || regrew) {
        let _ = living.set_attribute_base(host, "minecraft:scale", 0.0625);
    }
    brain.carried = carried;

    // A dead dragon's body: nothing but lying there (see `corpse`). One just fallen (2) has its
    // first 40 ticks to lie down in its client's eyes.
    if data.dead != 0 {
        if data.dead == 2 && brain.ticks >= 40 {
            data.dead = 1;
            dirty = true;
        }
        dirty |= super::corpse::tick(host, entity, &mut data, fresh);
        if dirty {
            let _ = DRAGON.set(host, Holder::Entity(id), data);
        }
        return;
    }

    // Loaded from disk, a wild one's template cut its health to 8: it gets its own back. One
    // saved while dying (health 0) stays dead.
    if fresh && !first && data.health > 0.0 && living.health(host).is_some_and(|h| h > 0.0 && h <= 8.0 && h < data.health) {
        let _ = living.set_health(host, data.health);
    }

    let was = data.flags;
    // Its rider: the player on it (`EntityDragonBase.getControllingPassenger`; the wolf it
    // copies lets no passenger steer it).
    let rider = entity
        .passengers(host)
        .unwrap_or_default()
        .into_iter()
        .next()
        .filter(|e| e.id() != id && e.uuid(host).and_then(|u| host.player(u)).is_some());
    // Its template's sitting (`isOrderedToSit`, set by the dragon staff), read now and then; a
    // ridden dragon doesn't sit.
    if rider.is_some() {
        data.set(flag::SITTING, false);
    } else if first || brain.ticks % 20 == 1 {
        let mut sitting = matches!(entity.nbt(host).and_then(|n| n.get(&"Sitting".into()).cloned()), Some(Tag::Byte(b)) if b != 0);
        // Hurt, its wolf stood up (`Wolf.hurtServer`); Ice and Fire's dragon stays seated.
        if !sitting && data.command == 1 {
            let mut nbt = Compound::new();
            nbt.insert("Sitting".into(), Tag::Byte(1));
            let _ = entity.merge_nbt(host, nbt);
            sitting = true;
        }
        data.set(flag::SITTING, sitting);
    }
    let health = living.health(host).unwrap_or(0.0);
    let hurt = brain.last_health > 0.0 && health < brain.last_health;
    // It roars when something hurts it (one time in four, `hurt`) and now and then while awake
    // (`IafDragonLogic`: one tick in 500).
    if (hurt && living.last_attacker(host).is_some() && chance(&mut brain.rng, 4))
        || (!data.has(flag::SLEEPING) && chance(&mut brain.rng, 500))
    {
        let a = roar(host, entity, kind, &data, &mut brain.rng);
        if data.anim != a {
            melee::set_anim(&mut data, &mut brain.combat, a);
            dirty = true;
        }
    }
    // `IafDragonLogic`: at its time to sleep (night for fire and ice, day for lightning; not while
    // it escorts its owner or carries a rider) a wild dragon far from its roost looks for it
    // (`lookingForRoostAIFlag`); any other falls asleep on the ground, out of water, with no target
    // for 20 ticks. It wakes when it flies, swims, has a target or a rider, is hurt, and at its time
    // to be awake: a wild one only under open sky, so a cave's dragon sleeps on. A dragon on a
    // shoulder rides, and a rider is never on the ground.
    drop_lost_target(host, entity, living, mob, brain);
    let target = mob.target(host);
    if brain.had_target && target.is_none() {
        brain.target_cleared = brain.ticks;
    }
    brain.had_target = target.is_some();
    let flying = data.has(flag::FLYING) || data.has(flag::HOVERING);
    let in_water = entity.is_in_water(host).unwrap_or(false);
    let awake_time = super::life::time_to_wake(host, entity, kind, data.command);
    let tame = living.owner(host).is_some();
    let sleep_time = !data.has(flag::SLEEPING) && !awake_time && rider.is_none() && data.command != 2;
    let roosting = sleep_time && !tame && looking_for_roost(host, entity, &data);
    if sleep_time && !roosting && !carried {
        let on_ground = entity.on_ground(host).unwrap_or(false);
        if brain.ticks.saturating_sub(brain.target_cleared) >= 20 && !in_water && on_ground && !flying && target.is_none() {
            data.set(flag::SLEEPING, true);
        }
    }
    if data.has(flag::SLEEPING)
        && (flying
            || in_water
            || (awake_time && (tame || super::life::sees_sky(host, entity)))
            || target.is_some()
            || rider.is_some()
            || hurt)
    {
        data.set(flag::SLEEPING, false);
    }
    // `updateCheckPlayer`: asleep, a wild dragon wakes for the nearest player within three times its
    // size who isn't in creative, and goes for them.
    if data.has(flag::SLEEPING)
        && !tame
        && let Some(player) = super::life::player_to_wake(host, entity)
    {
        data.set(flag::SLEEPING, false);
        brain.hunted = Some(player.id());
        let _ = mob.set_target(host, Some(player));
    }
    brain.last_health = health;
    // Its prey goes when it sleeps, is ridden or sits on a shoulder.
    if melee::holding(&brain.combat) && (data.has(flag::SLEEPING) || rider.is_some() || carried) {
        melee::drop_prey(host, entity, &mut brain.combat);
    }
    {
        let mut rng = brain.rng;
        melee::breath_tick(&mut brain.combat, data.stage(), data.has(flag::SLEEPING), &mut rng);
        brain.rng = rng;
    }
    let was_in_love = data.love_until != 0;
    let courting = was_in_love
        && !data.has(flag::SLEEPING | flag::SITTING)
        && rider.is_none() && !carried && !melee::holding(&brain.combat)
        && mob.no_ai(&*host) != Some(true)
        && brain.courtship.tick(host, entity, mob, kind, &mut data, &mut brain.rng);
    if !courting {
        brain.courtship.interrupt();
    }
    dirty |= was_in_love && data.love_until == 0;
    if courting {
        // The mating goal takes priority over returning to the roost, hunting and flight.
        if data.has(flag::FLYING | flag::HOVERING) || brain.ai_paused {
            land(host, entity, mob, &mut data, brain, false);
        }
    } else if data.has(flag::SLEEPING) {
        pause_ai(host, mob, brain, true);
    } else {
        match rider {
            Some(r) => dirty |= ridden(host, entity, mob, kind, &mut data, brain, r),
            None if carried => {}
            // Without AI (`NoAI`) it neither hunts nor fights (see `drop_lost_target`).
            None if mob.no_ai(&*host) == Some(true) => {}
            None => {
                dirty |= hunt(host, entity, living, mob, kind, &mut data, brain, roosting);
                // `setTarget`'s flight notes, and the tackle's end (`IafDragonLogic`).
                {
                    let me = entity.position(host).unwrap_or([0.0; 3]);
                    let target = mob.target(host).and_then(|t| t.entity().position(&*host).map(|p| (t.id(), p)));
                    let on_ground = entity.on_ground(host).unwrap_or(false);
                    let mut rng = brain.rng;
                    melee::note_target(&mut brain.combat, me, target);
                    melee::tackle_tick(&mut data, &mut brain.combat, &mut rng, target.is_some(), on_ground);
                    brain.rng = rng;
                }
                if !data.has(flag::SITTING) {
                    let mut rng = brain.rng;
                    dirty |= melee::fight(host, entity, living, mob, kind, &mut data, &mut brain.combat, &mut rng);
                    brain.rng = rng;
                }
                if melee::holding(&brain.combat) {
                    // `canMove` is false while it shakes its prey: it stands still.
                    pause_ai(host, mob, brain, true);
                } else {
                    // `DragonAIReturnToRoost` only without a living target.
                    let roost = (roosting && mob.target(host).is_none()).then(|| [data.home[0] as f64, data.home[1] as f64, data.home[2] as f64]);
                    dirty |= fly(host, entity, living, mob, kind, &mut data, brain, roost);
                    attack(host, entity, living, kind, &mut data, brain);
                }
            }
        }
    }
    // From stage 3 it breaks through what is in its way, unless it sits or sleeps.
    if !courting && brain.ticks % grief::BREAK_EVERY == 0 && !data.has(flag::SITTING) && !data.has(flag::SLEEPING) {
        grief::break_blocks(host, entity, &data, || unit(&mut brain.rng));
    }
    if data.flags != was {
        dirty = true;
    }
    // It grows hungry: one less every 3000 ticks (`dragonHungerTickRate`).
    if brain.ticks % HUNGER_EVERY == 0 && data.hunger > 0 {
        data.hunger -= 1;
        dirty = true;
    }
    // Its banner and armour, as its renderer draws them and as they armour it.
    if first || fresh || brain.ticks % 5 == 0 {
        dirty |= read_gear(host, living, &mut data, first || fresh);
    }
    // Its health as its owner's menu shows it, kept close.
    if living.health(host).is_some_and(|h| (h - data.health).abs() >= 0.5) {
        dirty = true;
    }
    if dirty || brain.unsaved >= SAVE_EVERY || brain.ticks % SAVE_EVERY as u64 == 0 {
        // The data now holds every tick of age counted so far, and its health.
        brain.unsaved = 0;
        data.health = living.health(host).unwrap_or(data.health);
        let _ = DRAGON.set(host, Holder::Entity(id), data);
    }
}


fn horizontal_distance(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn take_off(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, data: &mut DragonData, brain: &mut Brain) {
    data.set(flag::FLYING, true);
    brain.combat.lift = 40;
    brain.flight_left = 600 + (next(&mut brain.rng) % 900) as i32;
    brain.target = None;
    brain.velocity = [0.0, 0.3, 0.0];
    pause_ai(host, mob, brain, true);
    let _ = entity.set_no_gravity(host, true);
}

fn land(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, data: &mut DragonData, brain: &mut Brain, keep_paused: bool) {
    data.set(flag::FLYING, false);
    data.set(flag::HOVERING, false);
    brain.target = None;
    let _ = entity.set_no_gravity(host, false);
    pause_ai(host, mob, brain, keep_paused);
}

/// Steers towards `want` (a velocity), as smoothly as `blend`, and faces where it flies.
fn steer(host: &mut dyn ServerHost, entity: EntityRef, brain: &mut Brain, want: [f64; 3], blend: f64, face: Option<f32>) {
    let v = brain.velocity;
    let nv = [v[0] + (want[0] - v[0]) * blend, v[1] + (want[1] - v[1]) * blend, v[2] + (want[2] - v[2]) * blend];
    brain.velocity = nv;
    let _ = entity.set_velocity(host, nv);
    let horizontal = (nv[0] * nv[0] + nv[2] * nv[2]).sqrt();
    let yaw = face.or_else(|| (horizontal > 0.02).then(|| (-nv[0]).atan2(nv[2]).to_degrees() as f32));
    if let Some(yaw) = yaw {
        let pitch = (-(nv[1].atan2(horizontal.max(0.01)))).to_degrees() as f32;
        let _ = entity.set_rotation(host, yaw, pitch.clamp(-40.0, 40.0));
        let _ = entity.set_head_yaw(host, yaw);
    }
}

/// A wild dragon now and then takes off and circles its home; a tamed one flies to its owner
/// when it falls behind.
///
/// `roost`: a wild dragon looking for its roost at night (`DragonAIReturnToRoost`). On the ground
/// within 40 blocks across it walks there; farther it takes off and flies there 15–17 blocks up,
/// and within 40 blocks it comes down to it.
///
/// With a live target (`IafDragonLogic`, `IafDragonFlightManager`): on the ground it takes off when
/// the target is more than 5 blocks above or below it, or it is in water; in the air it flies where
/// its air attack takes it ([`melee::air_fight`]), and a tackle that ends brings it down. True when
/// its data changed beyond its flags.
#[allow(clippy::too_many_arguments)]
fn fly(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, kind: DragonKind, data: &mut DragonData, brain: &mut Brain, roost: Option<[f64; 3]>) -> bool {
    let Some(pos) = entity.position(host) else { return false };
    let stage = data.stage();
    let on_ground = entity.on_ground(host).unwrap_or(true);
    let in_water = entity.is_in_water(host).unwrap_or(false);
    let owner = living.owner(host).and_then(|uuid| host.player(uuid)).and_then(|p| p.entity().position(host));
    let target = mob.target(host).filter(|t| t.alive(&*host) == Some(true));
    // A tackle that struck or hit something ends the flight (`setFlying(false)`).
    if std::mem::take(&mut brain.combat.land) && data.has(flag::FLYING) {
        brain.combat.last_air = None;
        land(host, entity, mob, data, brain, false);
        return false;
    }
    if !data.has(flag::FLYING) {
        brain.combat.last_air = None;
        pause_ai(host, mob, brain, false);
        if let Some(home) = roost
            && !data.has(flag::SITTING)
        {
            if stage >= 2 && horizontal_distance(home, pos) > 40.0 {
                take_off(host, entity, mob, data, brain);
            } else if brain.ticks % 20 == 0 {
                let _ = mob.move_to(host, home, 1.0);
            }
            return false;
        }
        if stage < 2 || data.has(flag::SITTING) {
            return false;
        }
        // `isAllowedToTriggerFlight` with a target far above or below, or in water.
        let to_fight = (on_ground || in_water)
            && (in_water || target.and_then(|t| t.entity().position(&*host)).is_some_and(|t| (t[1] - pos[1]).abs() > 5.0));
        let take = to_fight
            || match owner {
                Some(o) => horizontal_distance(o, pos) > 30.0 || (o[1] - pos[1]) > 12.0,
                None => (on_ground || in_water) && chance(&mut brain.rng, 1500),
            };
        if take {
            take_off(host, entity, mob, data, brain);
            brain.combat.lift_water = in_water;
        }
        return false;
    }
    let speed = (0.25 + 0.08 * stage as f64).min(0.9);
    // Fighting in the air. Ice and Fire's dragon first hovers up for 40 ticks (`setHovering(true)`,
    // `hoverTicks > 40` → flying), and only flying is it steered at its target.
    if (target.is_some() || brain.combat.lift_water) && brain.combat.lift > 0 {
        brain.combat.lift -= 1;
        brain.combat.last_air = None;
        steer(host, entity, brain, [0.0, speed * 0.6, 0.0], 0.2, None);
        data.set(flag::HOVERING, true);
        return false;
    }
    brain.combat.lift = 0;
    brain.combat.lift_water = false;
    if let Some(t) = target {
        // `horizontalCollision`: the last move across came to little of what it was asked.
        let asked = (brain.velocity[0].powi(2) + brain.velocity[2].powi(2)).sqrt();
        let collided = brain.combat.last_air.is_some_and(|l| asked > 0.1 && ((pos[0] - l[0]).powi(2) + (pos[2] - l[2]).powi(2)).sqrt() < asked * 0.25);
        brain.combat.last_air = Some(pos);
        let mut rng = brain.rng;
        let (changed, point) = melee::air_fight(host, entity, kind, data, &mut brain.combat, &mut rng, t, collided);
        brain.rng = rng;
        if std::mem::take(&mut brain.combat.land) {
            brain.combat.last_air = None;
            land(host, entity, mob, data, brain, false);
            return changed;
        }
        if let Some(point) = point {
            let d = [point[0] - pos[0], point[1] - pos[1], point[2] - pos[2]];
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
            let tackle = brain.combat.air == melee::TACKLE;
            let s = if tackle { speed } else { speed.min(len * 0.25 + 0.05) };
            steer(host, entity, brain, [d[0] / len * s, d[1] / len * s, d[2] / len * s], if tackle { 0.25 } else { 0.12 }, None);
        }
        let v = brain.velocity;
        data.set(flag::HOVERING, (v[0] * v[0] + v[2] * v[2]).sqrt() < speed * 0.3);
        return changed;
    }
    brain.combat.last_air = None;
    brain.flight_left -= 1;
    let landing = match (owner, roost) {
        (Some(o), _) => horizontal_distance(o, pos) < 12.0,
        (None, Some(home)) => horizontal_distance(home, pos) < 40.0,
        (None, None) => brain.flight_left <= 0,
    };
    // It never lands in water (`!isInWater()`): it rises out of it and keeps on.
    if landing && on_ground && !in_water {
        land(host, entity, mob, data, brain, false);
        return false;
    }
    let target = if landing && in_water {
        [pos[0], pos[1] + 4.0, pos[2]]
    } else if let (None, Some(home)) = (owner, roost) {
        let up = if landing { 0.0 } else { 15.0 + (next(&mut brain.rng) % 3) as f64 };
        [home[0] + 0.5, home[1] + up, home[2] + 0.5]
    } else if landing {
        [pos[0], pos[1] - 8.0, pos[2]]
    } else if let Some(o) = owner {
        [o[0], o[1] + 6.0 + 2.0 * stage as f64, o[2]]
    } else {
        let reached = brain
            .target
            .map(|t| ((t[0] - pos[0]).powi(2) + (t[1] - pos[1]).powi(2) + (t[2] - pos[2]).powi(2)).sqrt() < 4.0)
            .unwrap_or(true);
        brain.on_target += 1;
        if reached || brain.on_target > 400 {
            brain.on_target = 0;
            let home = data.home;
            let angle = unit(&mut brain.rng) * std::f64::consts::TAU;
            let radius = 12.0 + unit(&mut brain.rng) * 36.0;
            let height = 12.0 + unit(&mut brain.rng) * 18.0;
            brain.target = Some([
                home[0] as f64 + 0.5 + angle.cos() * radius,
                home[1] as f64 + height,
                home[2] as f64 + 0.5 + angle.sin() * radius,
            ]);
        }
        brain.target.unwrap_or(pos)
    };
    let d = [target[0] - pos[0], target[1] - pos[1], target[2] - pos[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
    let s = if landing { speed * 0.6 } else { speed.min(len * 0.25 + 0.05) };
    steer(host, entity, brain, [d[0] / len * s, d[1] / len * s, d[2] / len * s], 0.12, None);
    let v = brain.velocity;
    data.set(flag::HOVERING, (v[0] * v[0] + v[2] * v[2]).sqrt() < speed * 0.3);
    false
}

/// Its owner rides it: it walks or flies where they look, takes off and climbs on jump, flies
/// down on X, breathes on R and bites on V (Ice and Fire's rider keys).
/// True when its data changed beyond its flags (an animation began).
fn ridden(host: &mut dyn ServerHost, entity: EntityRef, mob: MobRef, kind: DragonKind, data: &mut DragonData, brain: &mut Brain, rider: EntityRef) -> bool {
    let Some(pos) = entity.position(host) else { return false };
    let mut changed = false;
    let uuid = rider.uuid(host).unwrap_or(0);
    let k = keys(uuid);
    let _ = rider.reset_fall_distance(host);
    let [yaw, pitch] = rider.rotation(host).unwrap_or([0.0, 0.0]);
    let (yr, pr) = ((yaw as f64).to_radians(), (pitch as f64).to_radians());
    let look = [-yr.sin() * pr.cos(), -pr.sin(), yr.cos() * pr.cos()];
    let flat = [-yr.sin(), 0.0, yr.cos()];
    let stage = data.stage();
    let on_ground = entity.on_ground(host).unwrap_or(true);
    pause_ai(host, mob, brain, true);
    if !data.has(flag::FLYING) {
        if k & input::JUMP != 0 && stage >= 2 {
            take_off(host, entity, mob, data, brain);
            return false;
        }
        // Walking where the rider faces.
        let speed = if k & input::FORWARD != 0 { 0.12 + 0.02 * stage as f64 } else if k & input::BACKWARD != 0 { -0.06 } else { 0.0 };
        let v = entity.velocity(host).unwrap_or([0.0; 3]);
        let _ = entity.set_velocity(host, [flat[0] * speed, v[1], flat[2] * speed]);
        let _ = entity.set_rotation(host, yaw, 0.0);
        let _ = entity.set_head_yaw(host, yaw);
    } else {
        let speed = (0.35 + 0.1 * stage as f64).min(1.2);
        let mut want = [0.0, 0.0, 0.0];
        if k & input::FORWARD != 0 {
            want = [look[0] * speed, look[1] * speed, look[2] * speed];
        } else if k & input::BACKWARD != 0 {
            want = [-flat[0] * speed * 0.3, 0.0, -flat[2] * speed * 0.3];
        }
        if k & input::JUMP != 0 {
            want[1] = speed * 0.6;
        } else if k & input::DOWN != 0 {
            want[1] = -speed * 0.6;
        }
        steer(host, entity, brain, want, 0.15, Some(yaw));
        let v = brain.velocity;
        data.set(flag::HOVERING, (v[0] * v[0] + v[2] * v[2]).sqrt() < 0.1);
        // Rider controlled tackling: the bite held while it flies at full speed, not climbing (Ice and
        // Fire: faster than 1 block a tick, which its riders reach; the port's rider flies slower, so
        // nine tenths of its top speed). What it rams takes its stage × 3 each tick.
        let fast = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt() > speed * 0.9;
        let tackling = k & input::BITE != 0 && pitch > -5.0 && fast;
        data.set(flag::TACKLING, tackling);
        if tackling {
            ram(host, entity, rider, stage);
        }
        // Down on the ground with no climb asked: it lands, the rider still on.
        if on_ground && k & input::JUMP == 0 && v[1] <= 0.0 {
            land(host, entity, mob, data, brain, true);
        }
    }
    if !data.has(flag::FLYING) {
        data.set(flag::TACKLING, false);
    }
    // Breath where the rider looks (`riderShootFire`): one tick in five its charge (`FIRECHARGE`, and a
    // charge where the rider looks if the roll falls on the animation's tick 20), else its stream.
    let breathing = k & input::BREATH != 0 && stage >= 2;
    data.set(flag::BREATHING, breathing);
    let charging = breathing && chance(&mut brain.rng, 5);
    if charging {
        if data.anim != anim::FIRE_CHARGE {
            melee::set_anim(data, &mut brain.combat, anim::FIRE_CHARGE);
            changed = true;
        } else if brain.combat.anim_tick == 20
            && let Some(head) = super::life::head_position(&*host, entity, data.render_size())
        {
            let aim = [head[0] + look[0], head[1] + look[1], head[2] + look[2]];
            let mut rng = brain.rng;
            let _ = super::charge::shoot(host, entity, kind, head, aim, Some(rider), super::charge::Shot::Rider, &mut rng);
            brain.rng = rng;
        }
    }
    if breathing && !charging {
        super::charge::stream_sound(host, entity, kind, brain.ticks as u32);
        let size = data.render_size() as f64 / 3.0;
        let mouth = [pos[0] + look[0] * 2.2 * size, pos[1] + 1.4 * size, pos[2] + look[2] * 2.2 * size];
        // Aimed at what the rider looks at (`burnTarget`), from the dragon's mouth.
        let reach = 12.0 + 4.0 * stage as f64;
        let aim = look_target(host, entity, seat_eye(pos, look, data), look, reach + 2.2 * size);
        let d = [aim[0] - mouth[0], aim[1] - mouth[1], aim[2] - mouth[2]];
        let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
        let dir = [d[0] / len, d[1] / len, d[2] / len];
        breath::breathe(host, entity, kind, mouth, dir, reach, Some(aim), Some(rider), data.stage());
    }
    // The bite held: its bite animation (`isAttacking`), and the bite itself as the port times it.
    if k & input::BITE != 0 && data.anim != anim::BITE {
        melee::set_anim(data, &mut brain.combat, anim::BITE);
        changed = true;
    }
    if brain.bite_cooldown > 0 {
        brain.bite_cooldown -= 1;
    } else if k & input::BITE != 0 {
        bite(host, entity, rider, data, look);
        brain.bite_cooldown = 10;
    }
    changed
}

/// The ridden dragon's tackle: every living thing but its rider in its box grown by 2 towards +x, +y
/// and +z (`expandTowards`) takes its stage × 3 (`indirectMagic` from the dragon and its rider).
fn ram(host: &mut dyn ServerHost, dragon: EntityRef, rider: EntityRef, stage: i32) {
    let (Some(bb), Some(level)) = (dragon.bounding_box(&*host), dragon.level(&*host)) else { return };
    let hi = [bb[1][0] + 2.0, bb[1][1] + 2.0, bb[1][2] + 2.0];
    for victim in level.entities_in(&*host, bb[0], hi).unwrap_or_default() {
        if victim.id() == dragon.id() || victim.id() == rider.id() || host.living(victim).is_none() {
            continue;
        }
        let _ = victim.hurt(host, "minecraft:indirect_magic", (stage * 3) as f32, Some(dragon), Some(rider));
    }
}

/// Where a rider's eyes are on `data`'s dragon standing at `at` and facing along `look` (its
/// `passenger_attachments`, 0.49 ahead and 0.72 up times its scale, less the player's own 0.6).
fn seat_eye(at: [f64; 3], look: [f64; 3], data: &DragonData) -> [f64; 3] {
    let scale = (data.hitbox_scale() as f64 * 0.78 / 0.6).clamp(0.0625, 16.0);
    let flat = (look[0] * look[0] + look[2] * look[2]).sqrt().max(1e-6);
    let ahead = 0.49 * scale;
    [at[0] + look[0] / flat * ahead, at[1] + 0.72 * scale - 0.6 + 1.62, at[2] + look[2] / flat * ahead]
}

/// The ridden dragon bites the living thing its rider looks at, within its stage plus its width
/// (`DragonUtils.riderLookingAtEntity`), for its attack damage; never one of its owner's.
fn bite(host: &mut dyn ServerHost, dragon: EntityRef, rider: EntityRef, data: &DragonData, look: [f64; 3]) {
    let (Some(level), Some(at)) = (dragon.level(host), dragon.position(host)) else { return };
    // The rider's eyes on its seat: the server places a passenger by the unscaled template's
    // attachment, so its own idea of the rider's position is down at the dragon's feet.
    let eye = seat_eye(at, look, data);
    let reach = data.stage() as f64 + data.hitbox_scale() as f64 * 0.78;
    let end = [eye[0] + look[0] * reach, eye[1] + look[1] * reach, eye[2] + look[2] * reach];
    let lo = [eye[0].min(end[0]) - 2.0, eye[1].min(end[1]) - 2.0, eye[2].min(end[2]) - 2.0];
    let hi = [eye[0].max(end[0]) + 2.0, eye[1].max(end[1]) + 2.0, eye[2].max(end[2]) + 2.0];
    let owner = host.living(dragon).and_then(|l| l.owner(host));
    let mut best: Option<(f64, EntityRef)> = None;
    for target in level.entities_in(host, lo, hi).unwrap_or_default() {
        if target.id() == dragon.id() || target.id() == rider.id() {
            continue;
        }
        let Some(living) = host.living(target) else { continue };
        if owner.is_some() && (living.owner(host) == owner || target.uuid(host) == owner) {
            continue;
        }
        let Some(tp) = target.position(host) else { continue };
        let v = [tp[0] - eye[0], tp[1] + 0.6 - eye[1], tp[2] - eye[2]];
        let along = v[0] * look[0] + v[1] * look[1] + v[2] * look[2];
        if along < 0.0 || along > reach + 1.0 {
            continue;
        }
        let off = [v[0] - look[0] * along, v[1] - look[1] * along, v[2] - look[2] * along];
        if (off[0] * off[0] + off[1] * off[1] + off[2] * off[2]).sqrt() > 1.5 {
            continue;
        }
        if best.as_ref().is_none_or(|(d, _)| along < *d) {
            best = Some((along, target));
        }
    }
    if let Some((_, target)) = best {
        let damage = (1.0 + 17.0 / 125.0 * data.age_days().min(125) as f32).round();
        let _ = target.hurt(host, "minecraft:mob_attack", damage, Some(dragon), Some(rider));
    }
}

/// A tame dragon breathes into a dragonforge it faces (`forge`); otherwise its breath is its fight's
/// (`melee::fight`, `shootFireAtMob`), which its renderer shows.
fn attack(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, kind: DragonKind, data: &mut DragonData, brain: &mut Brain) {
    if living.owner(host).is_some() && forge(host, entity, kind, data, brain.ticks as u32) {
        return;
    }
    data.set(flag::BREATHING, brain.combat.breathing);
}

/// A dragon joins a level (made, or loaded with its chunk): its wolf's own prey (sheep, rabbits,
/// foxes, baby turtles and skeletons: `NonTameRandomTargetGoal`, `nearest_target`) and the player
/// its wolf is angry at are none of a dragon's targets, which are Ice and Fire's (`registerGoals`:
/// its owner's, its attacker, and `hunt`'s). Goals aren't saved, and a mob's goals change only
/// outside its own tick, so this is done each time it joins.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    // Nor does it leap at its target as a wolf does. After its first tick (`creature::goals`).
    let _ = host;
    let plan = crate::creature::goals::Plan::removing(&["leap_at_target"], &["NonTameRandomTargetGoal", "nearest_target"]);
    crate::creature::goals::on_first_tick(id, plan);
}

/// A target the dragon can't keep. Any player in peaceful (`EntityDragonBase.aiStep`). And the target
/// `hunt` or `updateCheckPlayer` gave it, which no goal of its template holds, as its target goal
/// would let it go (`TargetGoal.canContinueToUse`, the dragon's `canAttack`, `IafDragonLogic`'s
/// `isAlive`): dead or a dead mob, beyond its follow range, or a player in creative or spectator.
fn drop_lost_target(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, brain: &mut Brain) {
    // `Mob.isNoAi`: no goal runs, and in Ice and Fire a dragon's targets, hunt and attacks are
    // all goals, so a dragon without AI finds no target and keeps none.
    if mob.no_ai(&*host) == Some(true) {
        if mob.target(host).is_some() {
            let _ = mob.set_target(host, None);
        }
        brain.hunted = None;
        return;
    }
    let Some(target) = mob.target(host) else {
        brain.hunted = None;
        return;
    };
    let id = target.id();
    let e = target.entity();
    let player = e.uuid(host).and_then(|u| host.player(u));
    let peaceful = entity.level(&*host).and_then(|l| l.difficulty(&*host)) == Some("peaceful");
    let mut lose = player.is_some() && peaceful;
    if brain.hunted == Some(id) && !lose {
        let alive = target.alive(&*host) == Some(true) && !crate::creature::is_dead_mob(id);
        let range = living.attribute_value(&*host, "minecraft:follow_range").unwrap_or(128.0);
        let near = match (entity.position(&*host), e.position(&*host)) {
            (Some(a), Some(b)) => (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2) <= range * range,
            _ => false,
        };
        let open = player.is_none_or(|p| !p.is_creative(&*host).unwrap_or(false) && !e.spectator(&*host).unwrap_or(false));
        lose = !(alive && near && open);
    } else if brain.hunted != Some(id) {
        // Another goal's (its attacker's, its owner's): theirs to keep or let go.
        brain.hunted = None;
    }
    if lose {
        let _ = mob.set_target(host, None);
        brain.hunted = None;
    }
}

/// A charge hit something: the dragon that shot it picks new attacks (`randomizeAttacks`).
pub fn reroll(id: u32) {
    let mut brains = BRAINS.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(b) = brains.get_mut(&id) {
        let mut rng = b.rng;
        melee::randomize(&mut b.combat, &mut rng);
        b.rng = rng;
    }
}

/// `lookingForRoostAIFlag`, asked at its time to sleep: a dragon with a home (a roost's), standing
/// (not sitting or escorting) more than its width × 10 (squared) from it, looks for home instead of
/// sleeping or hunting.
fn looking_for_roost(host: &mut dyn ServerHost, entity: EntityRef, data: &DragonData) -> bool {
    if !data.has(flag::HOME) || data.command == 1 || data.command == 2 {
        return false;
    }
    // `isInHomeDimension`: a roost is in the overworld, and the port keeps no home dimension.
    if entity.level(host).is_none_or(|l| l.dimension_id().to_string() != "minecraft:overworld") {
        return false;
    }
    let (Some(at), Some(bb)) = (entity.position(host), entity.bounding_box(host)) else { return false };
    let width = bb[1][0] - bb[0][0];
    let home = [data.home[0] as f64 + 0.5, data.home[1] as f64 + 0.5, data.home[2] as f64 + 0.5];
    let d2 = (at[0] - home[0]).powi(2) + (at[1] - home[1]).powi(2) + (at[2] - home[2]).powi(2);
    d2 > width * 10.0
}

/// The dragon's own targets (`registerGoals`), each fifth tick it has none:
/// - a wild one (`DragonAITargetNonTamed`, not while looking for home): the nearest player outside
///   creative, or, one time in (100 − hunger) of a hundred, another kind it may hunt (asleep it
///   wakes for a player instead, see `life::player_to_wake`);
/// - the food on the ground (`DragonAITargetItems`, one try in ten every fourth tick, while it isn't
///   full): it walks there and eats it when close.
/// (`DragonAITarget`, the tame dragon's hunt, never starts in 2.1.13 and isn't here.)
/// True when it ate (its data changed).
#[allow(clippy::too_many_arguments)]
fn hunt(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, kind: DragonKind, data: &mut DragonData, brain: &mut Brain, roosting: bool) -> bool {
    let tame = living.owner(host).is_some();
    if !tame && !roosting && brain.ticks % 5 == 0 && mob.target(host).is_none() {
        let hunger = data.hunger as u64;
        let mut rng = brain.rng;
        let pick = super::life::nearest_prey(host, entity, kind, |is_player| is_player || next(&mut rng) % 100 > hunger);
        brain.rng = rng;
        if let Some(prey) = pick
            && let Some(l) = host.living(prey)
        {
            brain.hunted = Some(prey.id());
            let _ = mob.set_target(host, Some(l));
        }
    }
    eat_from_ground(host, entity, living, mob, kind, data, brain)
}

/// `DragonAITargetItems`: the goals at priority 4 (below hunger 60) and 7, each trying one time in
/// ten; they find items only on a tick their list is read (every fourth). The nearest meat (fish too
/// for an ice dragon) within its follow range and 4 up or down. Close enough (`distanceToSqr <
/// width · 2 + height / 2`, or its head nearer than the square root of its height) it eats: the
/// eating sound, hunger and health up by the food's points, one of the stack gone.
fn eat_from_ground(host: &mut dyn ServerHost, entity: EntityRef, living: LivingRef, mob: MobRef, kind: DragonKind, data: &mut DragonData, brain: &mut Brain) -> bool {
    let piscivore = kind == DragonKind::Ice;
    if brain.item.is_none() {
        if data.hunger >= 100 || data.has(flag::SITTING) || data.command == 1 || data.has(flag::SLEEPING) || brain.ticks % 4 != 0 {
            return false;
        }
        let tries = if data.hunger < 60 { 2 } else { 1 };
        let mut go = false;
        for _ in 0..tries {
            go |= chance(&mut brain.rng, 10);
        }
        if !go {
            return false;
        }
        let (Some(level), Some(at), Some(bb)) = (entity.level(host), entity.position(host), entity.bounding_box(host)) else { return false };
        let range = living.attribute_value(&*host, "minecraft:follow_range").unwrap_or(64.0);
        let min = [bb[0][0] - range, bb[0][1] - 4.0, bb[0][2] - range];
        let max = [bb[1][0] + range, bb[1][1] + 4.0, bb[1][2] + range];
        let mut best: Option<(f64, u32, [f64; 3])> = None;
        for e in level.entities_in(&*host, min, max).unwrap_or_default() {
            let Some(item) = host.item_entity(e) else { continue };
            let Some(stack) = item.stack(&*host) else { continue };
            if food_points(&stack.item().id(&*host), piscivore).is_none_or(|p| p <= 0) {
                continue;
            }
            let Some(p) = e.position(&*host) else { continue };
            let d = (p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2);
            if best.is_none_or(|(b, _, _)| d < b) {
                best = Some((d, e.id(), p));
            }
        }
        let Some((_, id, p)) = best else { return false };
        brain.item = Some(id);
        let _ = mob.move_to(host, p, 1.0);
        return false;
    }
    let id = brain.item.unwrap_or(0);
    let Some(e) = host.entity(id) else {
        brain.item = None;
        return false;
    };
    let (Some(item), Some(p), Some(at), Some(bb)) = (host.item_entity(e), e.position(&*host), entity.position(&*host), entity.bounding_box(&*host)) else {
        brain.item = None;
        return false;
    };
    let Some(stack) = item.stack(&*host) else {
        brain.item = None;
        return false;
    };
    let width = bb[1][0] - bb[0][0];
    let height = bb[1][1] - bb[0][1];
    let d = (p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2) + (p[2] - at[2]).powi(2);
    let head = super::life::head_position(host, entity, data.render_size()).unwrap_or(at);
    let near_head = (p[0] - head[0]).powi(2) + (p[1] - head[1]).powi(2) + (p[2] - head[2]).powi(2) < height;
    if d < width * 2.0 + height / 2.0 || near_head {
        let item_id = stack.item().id(&*host);
        let points = food_points(&item_id, piscivore).unwrap_or(0);
        eat_sound(host, entity, "minecraft:entity.generic.eat");
        // `ANIMATION_EAT`, and four rounds of crumbs.
        melee::set_anim(data, &mut brain.combat, anim::EAT);
        for _ in 0..4 {
            melee::crumbs(host, entity, &item_id, data.render_size(), &mut brain.rng);
        }
        data.hunger = (data.hunger as i32 + points).clamp(0, 100) as u8;
        let max = living.max_health(&*host).unwrap_or(20.0);
        let health = living.health(&*host).unwrap_or(max);
        let _ = living.set_health(host, max.min((health + points as f32).floor()));
        match stack.shrink(1) {
            Some(rest) => {
                let _ = item.set_stack(host, rest);
            }
            None => {
                let _ = e.discard(host);
            }
        }
        brain.item = None;
        return true;
    } else if brain.ticks % 4 == 0 {
        let _ = mob.move_to(host, p, 1.0);
    }
    false
}

/// A player opened a chest or broke a hoard near this wild dragon (`ServerEvents.onPlayerRightClick`,
/// `onBreakBlock`): it wakes (`setInSittingPose(false)` is its waking) and goes for them.
pub fn provoke(host: &mut dyn ServerHost, dragon: EntityRef, player: EntityRef) {
    let id = dragon.id();
    if let Ok(mut data) = DRAGON.get(host, Holder::Entity(id))
        && data.has(flag::SLEEPING)
    {
        data.set(flag::SLEEPING, false);
        let _ = DRAGON.set(host, Holder::Entity(id), data);
    }
    if let (Some(mob), Some(target)) = (host.mob(dragon), host.living(player)) {
        let _ = mob.set_target(host, Some(target));
    }
}

/// A tame dragon breathes on a dragonforge's aperture that calls it
/// (`EntityDragonBase.updateBurnTarget`): awake, not ridden, from stage 2. True while it does.
fn forge(host: &mut dyn ServerHost, entity: EntityRef, kind: DragonKind, data: &mut DragonData, brain_ticks: u32) -> bool {
    let stage = data.stage();
    if stage < 2 || data.has(flag::SLEEPING) || entity.passengers(host).is_some_and(|p| !p.is_empty()) {
        return false;
    }
    let (Some(pos), Some(level)) = (entity.position(host), entity.level(host)) else { return false };
    let size = data.render_size() as f64 / 3.0;
    let head = [pos[0], pos[1] + 1.4 * size, pos[2]];
    let width = entity.dimensions(host).map(|d| d[0] as f64).unwrap_or(1.0);
    let now = level.game_time(host).unwrap_or(0);
    let Some(at) = crate::world::dragonforge::burn_target(&*host, level, entity.id(), kind, pos, head, width, stage, now) else { return false };
    let d = [at[0] - head[0], at[1] - head[1], at[2] - head[2]];
    let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-6);
    let dir = [d[0] / len, d[1] / len, d[2] / len];
    let yaw = (-dir[0]).atan2(dir[2]).to_degrees() as f32;
    let pitch = (-dir[1]).asin().to_degrees() as f32;
    let _ = entity.set_rotation(host, yaw, pitch);
    let _ = entity.set_head_yaw(host, yaw);
    let mouth = [head[0] + dir[0] * 2.0 * size, head[1] + dir[1] * 2.0 * size, head[2] + dir[2] * 2.0 * size];
    data.set(flag::BREATHING, true);
    super::charge::stream_sound(host, entity, kind, brain_ticks);
    breath::breathe(host, entity, kind, mouth, dir, len + 2.0, Some(at), None, stage);
    true
}

/// What food gives a dragon (`FoodUtils.getFoodPoints(stack, true, piscivore)`): ten times
/// the nutrition of a meat, or of a fish for an ice dragon; None for anything else.
fn food_points(item: &str, piscivore: bool) -> Option<i32> {
    let nutrition = match item {
        "iceandfire:fire_dragon_flesh" | "iceandfire:ice_dragon_flesh" | "iceandfire:lightning_dragon_flesh" => 8,
        _ => match item.strip_prefix("minecraft:")? {
            "beef" | "porkchop" | "rabbit" => 3,
            "cooked_beef" | "cooked_porkchop" => 8,
            "mutton" | "chicken" => 2,
            "cooked_mutton" | "cooked_chicken" => 6,
            "cooked_rabbit" => 5,
            "rotten_flesh" => 4,
            "cod" | "salmon" if piscivore => 2,
            "cooked_salmon" if piscivore => 6,
            "cooked_cod" if piscivore => 5,
            "tropical_fish" | "pufferfish" if piscivore => 1,
            _ => return None,
        },
    };
    Some(nutrition * 10)
}

/// Which dragon `entity` is.
fn kind_of(host: &dyn ServerHost, entity: EntityRef) -> Option<DragonKind> {
    let id = entity.kind(host)?.id(host);
    DragonKind::ALL.into_iter().find(|k| k.entity_type() == id)
}

/// `roar`: half the time the epic roar, louder and deeper. From stage 4 everything living in its
/// box stretched `(stage - 3) * 30` blocks towards +x, +y and +z (`expandTowards`), but dragons of
/// its stage or above, hears it: its owner and the owner's tamed creatures grow strong
/// (Strength), the rest weak (Weakness), both for `50 * size` ticks, unless they wear earplugs.
/// Returns its animation: an epic roar or a roar, half of the time each.
fn roar(host: &mut dyn ServerHost, entity: EntityRef, kind: DragonKind, data: &DragonData, rng: &mut u64) -> u8 {
    let (Some(level), Some(at), Some(bounds)) = (entity.level(host), entity.position(host), entity.bounding_box(host)) else { return data.anim };
    let stage = data.stage();
    let age = match stage {
        3 => "teen",
        s if s >= 4 => "adult",
        _ => "child",
    };
    let name = match kind {
        DragonKind::Fire => "firedragon",
        DragonKind::Ice => "icedragon",
        DragonKind::Lightning => "lightningdragon",
    };
    // `getVoicePitch`: a baby's (stage 1) is higher.
    let base = if stage < 2 { 1.5 } else { 1.0 };
    let voice = ((unit(rng) - unit(rng)) * 0.2 + base) as f32;
    let epic = chance(rng, 2);
    let (volume, pitch, roared) = if epic {
        (4.0 + (stage - 2).max(0) as f32, voice * 0.7, anim::EPIC_ROAR)
    } else {
        (3.0 + (stage - 3).max(0) as f32, voice, anim::ROAR)
    };
    // `if (getAnimation() != ANIMATION_EPIC_ROAR)`: no new roar while it roars so already.
    if data.anim != roared {
        let _ = level.play_sound(host, &format!("iceandfire:{name}_{age}_roar"), at, mod_api::SoundSource::Neutral, volume, pitch);
    }
    if stage <= 3 {
        return roared;
    }
    let size = ((stage - 3) * 30) as f64;
    let ticks = 50 * size as i32;
    let owner = host.living(entity).and_then(|l| l.owner(host));
    let owner_on = owner.is_some_and(|o| host.player(o).is_some());
    let hi = [bounds[1][0] + size, bounds[1][1] + size, bounds[1][2] + size];
    for e in level.entities_in(host, bounds[0], hi).unwrap_or_default() {
        if e.id() == entity.id() {
            continue;
        }
        let Some(living) = host.living(e) else { continue };
        if kind_of(host, e).is_some() && DRAGON.get(host, Holder::Entity(e.id())).is_ok_and(|d| d.stage() >= stage) {
            continue;
        }
        let theirs = owner.is_some() && (e.uuid(host) == owner || (owner_on && living.owner(host) == owner));
        let effect = if theirs {
            "minecraft:strength"
        } else if living.equipment(host, EquipmentSlot::Head).is_some_and(|s| s.item().id(host) == "iceandfire:earplugs") {
            continue;
        } else {
            "minecraft:weakness"
        };
        if let Some(key) = host.effect_key(effect) {
            let _ = living.add_effect(host, &mod_api::ActiveEffect::new(key, ticks, 0, false, true, true));
        }
    }
    roared
}

/// `onHearFlute`: its owner's flute brings it down from the air.
pub fn hear_flute(host: &mut dyn ServerHost, dragon: EntityRef, player: u128) {
    let id = dragon.id();
    let (Some(living), Some(mob)) = (host.living(dragon), host.mob(dragon)) else { return };
    if living.owner(host) != Some(player) {
        return;
    }
    let Ok(mut data) = DRAGON.get(host, Holder::Entity(id)) else { return };
    if !data.has(flag::FLYING) && !data.has(flag::HOVERING) {
        return;
    }
    let mut brains = BRAINS.lock().unwrap_or_else(|p| p.into_inner());
    let Some(brain) = brains.get_mut(&id) else { return };
    land(host, dragon, mob, &mut data, brain, false);
    drop(brains);
    let _ = DRAGON.set(host, Holder::Entity(id), data);
}

/// The dragon eats (`playSound(..., getSoundVolume(), getVoicePitch())`).
fn eat_sound(host: &mut dyn ServerHost, entity: EntityRef, sound: &str) {
    if let (Some(level), Some(at)) = (entity.level(host), entity.position(host)) {
        let _ = level.play_sound(host, sound, at, mod_api::SoundSource::Neutral, 1.0, 1.0);
    }
}

/// A player right-clicks a dragon (`EntityDragonBase.mobInteract`). Its owner mounts it from
/// stage 3 with an empty hand, orders it with the dragon staff (stand, sit, escort; sneaking sets
/// or clears its home), grows it a day with a dragon meal and feeds it meat; a creative dragon
/// meal tames it for anyone. Its kind's stew starts courtship from stage 4. Nobody tames it with a bone, and
/// no item makes it sit as the wolf it copies would. True when the click is spent.
pub fn interact(host: &mut dyn ServerHost, id: u32, stack: Option<&ItemStack>, hand: Hand) -> bool {
    let Some(entity) = host.entity(id) else { return false };
    let Some(living) = host.living(entity) else { return false };
    let Some(player) = host.players().acting_player() else { return false };
    let Ok(mut data) = DRAGON.get(host, Holder::Entity(id)) else { return false };
    // A body is harvested (`interactAt`).
    if data.dead != 0 {
        let kind = entity.kind(&*host).and_then(|k| DragonKind::of_type(&k.id(&*host))).unwrap_or(DragonKind::Fire);
        return super::corpse::harvest(host, id, kind, stack, hand);
    }
    let pe = player.entity();
    let item = stack.map(|s| s.item().id(host)).unwrap_or_default();
    let sneaking = pe.is_shift_key_down(host).unwrap_or(false);
    let creative = player.is_creative(host).unwrap_or(false);
    let use_one = |host: &mut dyn ServerHost| {
        if !creative
            && let (Some(s), Some(l)) = (stack, host.living(pe))
        {
            let _ = l.set_hand_item(host, hand, s.clone().shrink(1));
        }
    };
    let max = living.max_health(host).unwrap_or(20.0);
    let hurt = living.health(host).unwrap_or(max) < max;
    let health = living.health(host).unwrap_or(max);
    let rs = data.render_size();
    if item == "iceandfire:creative_dragon_meal" {
        let mut nbt = Compound::new();
        nbt.insert("Owner".into(), Tag::IntArray(super::egg::uuid_ints(player.uuid()).to_vec()));
        let _ = entity.merge_nbt(host, nbt);
        // `heal(Math.min(getHealth(), max / 2))`, as Ice and Fire writes it.
        let _ = living.heal(host, health.min((max / 2.0).floor()));
        data.hunger = (data.hunger + 20).min(100);
        let _ = DRAGON.set(host, Holder::Entity(id), data);
        eat_sound(host, entity, "minecraft:entity.generic.eat");
        fed_crumbs(host, entity, rs, &[item.as_str(), "minecraft:bone", "minecraft:bone_meal"]);
        use_one(host);
        return true;
    }
    // As in mobInteract, breeding food is checked before ownership.
    if let Some(kind) = breeding::stew(&item)
        && kind_of(host, entity) == Some(kind)
        && let Some(now) = entity.level(host).and_then(|level| level.game_time(host))
        && breeding::feed(&mut data, now)
    {
        if DRAGON.set(host, Holder::Entity(id), data).is_ok() {
            use_one(host);
            breeding::hearts(host, entity, 7);
        }
        return true;
    }
    if living.owner(host) != Some(player.uuid()) {
        return true;
    }
    match item.as_str() {
        // Stage 1 onto its owner's shoulder (at most three), from stage 3 its owner onto it.
        "" if !sneaking => {
            if data.stage() < 2 {
                let _ = super::shoulder::mount(host, player, entity);
            } else if data.stage() > 2 && pe.vehicle(host).is_none() {
                let _ = pe.start_riding(host, entity, true);
            }
        }
        // Sneaking with an empty hand, its banner and armour (`openInventory`).
        "" => {
            if let Some(kind) = kind_of(host, entity) {
                inventory::open(host, player, entity, kind);
            }
        }
        // Its owner takes it into the dragon horn (`ItemDragonHorn.interactLivingEntity`, after
        // `mobInteract` let the horn through).
        "iceandfire:dragon_horn" => {
            if let Some(s) = stack {
                super::tools::capture(host, player, entity, s, hand);
            }
        }
        // An unbound summoning crystal of its kind binds it.
        crystal if super::tools::crystal_kind(crystal).is_some_and(|k| Some(k) == kind_of(host, entity))
            && stack.is_some_and(|s| !super::tools::bound(s)) =>
        {
            if let Some(s) = stack {
                super::tools::bind(host, player, entity, s, hand);
            }
        }
        "iceandfire:dragon_stick" if sneaking => {
            let line = if data.has(flag::HOME) {
                data.set(flag::HOME, false);
                Text::translate("dragon.command.remove_home", vec![])
            } else {
                let pos = entity.block_position(host).unwrap_or(data.home);
                data.home = pos;
                data.set(flag::HOME, true);
                let dimension = entity.level(host).map(|l| l.dimension_id().to_string()).unwrap_or_default();
                let args = vec![
                    Text::literal(pos[0].to_string()),
                    Text::literal(pos[1].to_string()),
                    Text::literal(pos[2].to_string()),
                    Text::literal(dimension),
                ];
                Text::translate("dragon.command.new_home", args)
            };
            let _ = player.action_bar(host, line);
            let _ = DRAGON.set(host, Holder::Entity(id), data);
        }
        "iceandfire:dragon_stick" => {
            data.command = (data.command + 1) % 3;
            let mut nbt = Compound::new();
            nbt.insert("Sitting".into(), Tag::Byte((data.command == 1) as i8));
            let _ = entity.merge_nbt(host, nbt);
            data.set(flag::SITTING, data.command == 1);
            let word = ["stand", "sit", "escort"][data.command as usize];
            let _ = player.action_bar(host, Text::translate(format!("dragon.command.{word}"), vec![]));
            let at = entity.position(host).unwrap_or([0.0; 3]);
            if let Some(level) = entity.level(host) {
                let _ = level.play_sound(host, "minecraft:entity.zombie.infect", at, mod_api::SoundSource::Neutral, 1.0, 1.0);
            }
            let _ = DRAGON.set(host, Holder::Entity(id), data);
        }
        // Meat (fish too for an ice dragon): its nutrition times ten in hunger, and its
        // nutrition in health, while it is hungry or hurt (`FoodUtils.getFoodPoints`).
        other if food_points(other, kind_of(host, entity) == Some(DragonKind::Ice)).is_some_and(|p| p > 0)
            && (data.hunger < 100 || hurt) =>
        {
            let points = food_points(other, kind_of(host, entity) == Some(DragonKind::Ice)).unwrap_or(0);
            data.hunger = (data.hunger as i32 + points).clamp(0, 100) as u8;
            let _ = DRAGON.set(host, Holder::Entity(id), data);
            // `setHealth(Math.min(max, (int) (health + points / 10)))`.
            let _ = living.set_health(host, max.min((health + (points / 10) as f32).floor()));
            eat_sound(host, entity, "minecraft:entity.generic.eat");
            fed_crumbs(host, entity, rs, &[other]);
            use_one(host);
        }
        "iceandfire:dragon_meal" => {
            data.grow_day();
            data.hunger = (data.hunger + 20).min(100);
            let _ = DRAGON.set(host, Holder::Entity(id), data);
            let _ = living.heal(host, health.min((max / 2.0).floor()));
            eat_sound(host, entity, "minecraft:entity.generic.eat");
            fed_crumbs(host, entity, rs, &["iceandfire:dragon_meal", "minecraft:bone", "minecraft:bone_meal"]);
            use_one(host);
        }
        "iceandfire:sickly_dragon_meal" if !data.has(flag::AGELESS) => {
            // It heals and never ages again (`setAgingDisabled`).
            data.set(flag::AGELESS, true);
            data.hunger = (data.hunger + 20).min(100);
            let _ = DRAGON.set(host, Holder::Entity(id), data);
            let _ = living.heal(host, max);
            eat_sound(host, entity, "minecraft:entity.zombie_villager.cure");
            let poison = "minecraft:poisonous_potato";
            fed_crumbs(host, entity, rs, &["iceandfire:sickly_dragon_meal", "minecraft:bone", "minecraft:bone_meal", poison, poison]);
            use_one(host);
        }
        _ => {}
    }
    true
}

/// Fed by hand: the crumbs of each item (`spawnItemCrackParticles`, 15 a time).
fn fed_crumbs(host: &mut dyn ServerHost, entity: EntityRef, render_size: f32, items: &[&str]) {
    let time = entity.level(&*host).and_then(|l| l.game_time(&*host)).unwrap_or(0) as u64;
    let mut rng = 0x9E37_79B9_7F4A_7C15 ^ time.wrapping_mul(0xBF58_476D_1CE4_E5B9) ^ entity.id() as u64;
    for item in items {
        melee::crumbs(host, entity, item, render_size, &mut rng);
    }
}

/// The dragon died: its prey goes, and its body lies down where it fell ([`super::corpse::lie_down`]).
/// Ice and Fire's dragon drops nothing at its death (`dropFromLootTable` is empty): its body is
/// harvested. A body that dies (the void, `/kill`) leaves nothing.
pub fn on_death(host: &mut dyn ServerHost, id: u32, kind: DragonKind) {
    let Some(entity) = host.entity(id) else { return };
    if let Some(mut brain) = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id)
        && melee::holding(&brain.combat)
    {
        melee::drop_prey(host, entity, &mut brain.combat);
    }
    super::corpse::lie_down(host, id, kind);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_ages_vary_but_eggs_and_generated_dragons_keep_their_tags() {
        let mut rng = 17;
        for days in [0, 60, 125] {
            assert_eq!(spawn_age(&[format!("iaf_age_{days}")], &mut rng), days);
        }
        let ages: Vec<_> = (0..512).map(|_| spawn_age(&[], &mut rng)).collect();
        assert!(ages.iter().all(|d| (1..=80).contains(d)));
        assert!(ages.iter().any(|&d| d < 25));
        assert!(ages.iter().any(|&d| d >= 75));
    }
}

