//! Myrmex swarmers (`EntityMyrmexSwarmer`, `ItemMyrmexSwarm`): five small royals a swarm item
//! calls up at its user. They fly always, follow whoever summoned them (`MyrmexAIFollowSummoner`),
//! take on what hurt them, what hurt their summoner and what their summoner hurt
//! (`MyrmexAISummonerHurtByTarget`, `MyrmexAISummonerHurtTarget`), bite and sting, and die after
//! 1800 ticks. They copy the wandering trader as the castes do, with no trade, no loot and no
//! experience; their brain and animations are the myrmex's, their flight the royal's.
use super::*;
use std::sync::atomic::AtomicU64;

pub const TYPE: &str = "iceandfire:myrmex_swarmer";
/// `TICKS_ALIVE > 1800` -> `kill()`.
const LIFETIME: i32 = 1800;
/// `EntityType.Builder.sized(0.5F, 0.5F)`.
pub const SIZE: [f32; 2] = [0.5, 0.5];

/// The last blow each entity took and dealt, by entity id, numbered so a new one shows
/// (`getLastHurtByMob` and `getLastHurtMob` with their timestamps).
static HURT_BY: LazyLock<Mutex<HashMap<u32, (u32, u64)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static HURT: LazyLock<Mutex<HashMap<u32, (u32, u64)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static STAMP: AtomicU64 = AtomicU64::new(1);
/// What each swarmer last took from its summoner's records.
static SEEN: LazyLock<Mutex<HashMap<u32, (u64, u64)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Swarmers hurt since the last tick, by whom.
static HITS: LazyLock<Mutex<HashMap<u32, u32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// A blow landed: `victim` was hurt by `attacker`.
pub fn struck(victim: u32, attacker: u32) {
    let n = STAMP.fetch_add(1, Ordering::SeqCst);
    HURT_BY.lock().unwrap_or_else(|p| p.into_inner()).insert(victim, (attacker, n));
    HURT.lock().unwrap_or_else(|p| p.into_inner()).insert(attacker, (victim, n));
}

pub fn forget(id: u32) {
    HURT_BY.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    HURT.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    SEEN.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    HITS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
}

pub fn forget_all() {
    HURT_BY.lock().unwrap_or_else(|p| p.into_inner()).clear();
    HURT.lock().unwrap_or_else(|p| p.into_inner()).clear();
    SEEN.lock().unwrap_or_else(|p| p.into_inner()).clear();
    HITS.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

/// The records of entities that are gone.
pub fn sweep(host: &dyn ServerHost) {
    for map in [&HURT_BY, &HURT] {
        map.lock().unwrap_or_else(|p| p.into_inner()).retain(|id, _| host.entity(*id).is_some());
    }
    SEEN.lock().unwrap_or_else(|p| p.into_inner()).retain(|id, _| host.entity(*id).is_some());
}

fn summoner_of(host: &dyn ServerHost, save: &Save) -> Option<EntityRef> {
    if save.summoner == 0 {
        return None;
    }
    host.player(save.summoner).map(|p| p.entity())
}

/// `isAlliedTo`: its summoner, a swarmer of the same summoner, or an animal its summoner tamed.
fn allied(host: &mut dyn ServerHost, save: &Save, e: EntityRef) -> bool {
    if save.summoner == 0 {
        return false;
    }
    if e.uuid(host) == Some(save.summoner) {
        return true;
    }
    if kind_of(&*host, e) == TYPE {
        return SAVE.get(host, Holder::Entity(e.id())).is_ok_and(|s| s.summoner == save.summoner);
    }
    host.living(e).and_then(|l| l.owner(&*host)).is_some_and(|o| o == save.summoner)
}

/// A swarmer joined its level: the first time its colour and summoner from its tags, always
/// flying; each time its goals, its values and its size.
pub fn join(host: &mut dyn ServerHost, id: u32) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    let mut save = SAVE.get(host, Holder::Entity(id)).unwrap_or_default();
    if data.ready == 0 {
        let tags = entity.tags(&*host).unwrap_or_default();
        let variant = tag_value(&tags, "iaf_variant_").and_then(|n| n.parse::<u8>().ok()).unwrap_or(0);
        save.summoner = tag_value(&tags, "iaf_summoner_").and_then(|h| u128::from_str_radix(h, 16).ok()).unwrap_or(0);
        for t in tags.iter().filter(|t| t.starts_with("iaf_variant_") || t.starts_with("iaf_summoner_")) {
            let _ = entity.remove_tag(host, t);
        }
        data.ready = 1;
        data.variant = variant.min(1);
        data.count = 2;
        data.set(crate::creature::flag::FLYING, true);
        let mut nbt = Compound::new();
        nbt.insert("DespawnDelay".into(), Tag::Int(0));
        nbt.insert("Offers".into(), Tag::Compound(Compound::new()));
        nbt.insert("DeathLootTable".into(), Tag::String("minecraft:empty".into()));
        let _ = entity.merge_nbt(host, nbt);
    }
    use mod_api::GoalSpec;
    crate::creature::set_goals(
        host,
        mob,
        &[
            (0, GoalSpec::Float),
            (6, GoalSpec::LookAtPlayer { range: 6.0, probability: 0.02, only_horizontal: false, mobs: false, only: None }),
            (7, GoalSpec::RandomLookAround),
        ],
        &[],
    );
    let fresh = living.health(&*host).is_some_and(|h| h <= 0.0) || data.ready == 1 && save.alive == 0;
    let _ = living.set_attribute_base(host, "minecraft:max_health", 5.0);
    let _ = living.set_attribute_base(host, "minecraft:movement_speed", 0.35);
    let _ = living.set_attribute_base(host, "minecraft:attack_damage", 2.0);
    let _ = living.set_attribute_base(host, "minecraft:follow_range", 64.0);
    let _ = living.set_attribute_base(host, "minecraft:armor", 0.0);
    let _ = living.set_attribute_base(host, "minecraft:scale", SIZE[0] as f64 / 0.6);
    if fresh {
        let _ = living.set_health(host, 5.0);
    }
    let _ = CREATURE.set(host, Holder::Entity(id), data);
    let _ = SAVE.set(host, Holder::Entity(id), save);
}

/// A blow coming in: no fall damage (`checkFallDamage` does nothing); who hit it is remembered.
/// Cancel when true.
pub fn incoming(id: u32, damage_type: &str, causing: i32) -> bool {
    if damage_type == "minecraft:fall" {
        return true;
    }
    if causing > 0 {
        HITS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, causing as u32);
    }
    false
}

/// One server tick of a swarmer, before its template's.
pub fn tick(host: &mut dyn ServerHost, id: u32) {
    let taken = BRAINS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    let mut brain = taken.unwrap_or_default();
    tick_with(host, id, &mut brain);
    if host.entity(id).is_some() {
        BRAINS.lock().unwrap_or_else(|p| p.into_inner()).insert(id, brain);
    }
}

fn tick_with(host: &mut dyn ServerHost, id: u32, brain: &mut Brain) {
    let Some(entity) = host.entity(id) else { return };
    let (Some(living), Some(mob)) = (host.living(entity), host.mob(entity)) else { return };
    let (Some(level), Some(pos)) = (entity.level(&*host), entity.position(&*host)) else { return };
    let Ok(mut data) = CREATURE.get(host, Holder::Entity(id)) else { return };
    if data.ready == 0 || living.health(&*host).is_none_or(|h| h <= 0.0) {
        return;
    }
    let mut save = SAVE.get(host, Holder::Entity(id)).unwrap_or_default();
    let before = data.clone();
    if !brain.started {
        brain.started = true;
        brain.rng = mix(id as u64 ^ 0x5A4D_0001) | 1;
        brain.anim = data.anim & 15;
        brain.anim_count = data.anim >> 4;
    }
    brain.ticks += 1;
    let now = level.game_time(&*host).unwrap_or(0);
    let on_ground = entity.on_ground(&*host).unwrap_or(true);
    let me = Me {
        id,
        entity,
        living,
        mob,
        level,
        dimension: level.dimension_id().to_string(),
        pos,
        caste: Caste::Royal,
        stage: 2,
        size: SIZE,
        hive: None,
        jungle: data.variant == 1,
        now,
        hiding: false,
        flying: !on_ground,
    };
    // `TICKS_ALIVE`, and death past 1800.
    save.alive += 1;
    if save.alive > LIFETIME {
        let _ = SAVE.set(host, Holder::Entity(id), save);
        let _ = entity.hurt(host, "minecraft:generic_kill", f32::MAX, None, None);
        return;
    }
    data.set(crate::creature::flag::FLYING, true);
    let summoner = summoner_of(&*host, &save);
    let summoner_pos = summoner.and_then(|s| s.position(&*host));

    // Its targets, every other tick: what hurt it, what hurt its summoner, what its summoner hurt.
    let mut target = mob.target(&*host).filter(|t| alive(&*host, t.entity()));
    // Without AI (`Mob.isNoAi`) no goal runs: it keeps and takes nobody.
    let no_ai = mob.no_ai(&*host) == Some(true);
    if no_ai {
        target = None;
    }
    if target.is_none() && mob.target(&*host).is_some() {
        let _ = mob.set_target(host, None);
    }
    if brain.ticks % 2 == 0 && !no_ai {
        let hit = HITS.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
        let mut pick: Option<u32> = hit.filter(|a| *a != id);
        if pick.is_none()
            && let Some(s) = summoner
        {
            let seen = SEEN.lock().unwrap_or_else(|p| p.into_inner()).get(&id).copied().unwrap_or((0, 0));
            let by = HURT_BY.lock().unwrap_or_else(|p| p.into_inner()).get(&s.id()).copied();
            let dealt = HURT.lock().unwrap_or_else(|p| p.into_inner()).get(&s.id()).copied();
            if let Some((a, n)) = by
                && n != seen.0
            {
                SEEN.lock().unwrap_or_else(|p| p.into_inner()).insert(id, (n, seen.1));
                if let Some(e) = host.entity(a)
                    && !allied(host, &save, e)
                {
                    pick = Some(a);
                }
            }
            if pick.is_none()
                && let Some((v, n)) = dealt
                && n != seen.1
            {
                let first = SEEN.lock().unwrap_or_else(|p| p.into_inner()).get(&id).map(|s| s.0).unwrap_or(0);
                SEEN.lock().unwrap_or_else(|p| p.into_inner()).insert(id, (first, n));
                if let Some(e) = host.entity(v)
                    && !allied(host, &save, e)
                {
                    pick = Some(v);
                }
            }
        }
        if let Some(t) = pick.and_then(|a| host.entity(a)).filter(|e| alive(&*host, *e) && !untouchable(host, *e)).and_then(|e| host.living(e)) {
            let _ = mob.set_target(host, Some(t));
            target = Some(t);
        }
    }

    // The royal's lift in the air, then the swarmer's own: it sinks unless it wants to go up, and
    // hops off the ground.
    let mut v = entity.velocity(&*host).unwrap_or([0.0; 3]);
    let in_water = entity.is_in_water(&*host).unwrap_or(false);
    if me.flying {
        v[1] += if in_water { 0.16 } else { 0.08 };
        v[1] -= 0.08;
        if brain.fly.wanted.is_some_and(|w| w[1] > pos[1]) {
            v[1] += 0.08;
        }
    }
    if on_ground {
        v[1] += 0.2;
    }

    if let Some(t) = target {
        // `AIFlyAtTarget`, and the swarmer's chase: at the target's feet, and touching it a bite or
        // a sting every tick.
        if flight::fly_at_target(host, entity, &mut brain.fly, &mut brain.fly_at, &mut brain.rng, t.entity()) {
            hurt_target(host, &me, brain, &mut data, t);
        }
        if let Some(tp) = t.entity().position(&*host) {
            brain.fly.want(tp, 1.0);
        }
        if let Some(tb) = t.entity().bounding_box(&*host)
            && intersects(attack_bounds(pos, SIZE, 2), tb)
        {
            let a = if next(&mut brain.rng) & 1 == 1 { anim_id::BITE } else { anim_id::STING };
            set_anim(brain, &mut data, a, now);
        }
    } else {
        brain.fly_at = false;
        // `MyrmexAIFollowSummoner`: more than 10 away it comes back, every half second to over its
        // summoner's eyes, and past √50 it is set down by them.
        let mut following = false;
        if let (Some(s), Some(sp)) = (summoner, summoner_pos) {
            let spectator = host.player(save.summoner).and_then(|p| p.is_spectator(&*host)).unwrap_or(false);
            let d2 = dist2(sp, pos);
            if !spectator && (d2 >= 100.0 || (brain.strolling && d2 > 25.0)) {
                following = true;
                brain.strolling = true;
                let eye = s.eye_position(&*host).unwrap_or([sp[0], sp[1] + 1.6, sp[2]]);
                let _ = mob.look_at(host, eye);
                if brain.ticks % 10 == 0 {
                    brain.fly.want(eye, 0.25);
                    if d2 >= 50.0 {
                        follow_teleport(host, &me, sp);
                    }
                }
            } else {
                brain.strolling = false;
            }
        }
        // `AIFlyRandom`, around its summoner.
        if !following && brain.ticks % 2 == 0 {
            flight::fly_random(host, mob, level, pos, &mut brain.fly, &mut brain.rng, summoner_pos, false);
        }
    }
    flight::fly_move(host, entity, level, pos, &mut brain.fly, &mut v, target.map(|t| t.entity()), &mut brain.rng);
    let _ = entity.set_velocity(host, v);

    // The royal's blows on tick 6 (in reach of its attack box), then the swarmer's (within 5).
    if let Some(t) = target
        && brain.anim_tick == 6
    {
        let damage = living.attribute_value(&*host, "minecraft:attack_damage").unwrap_or(2.0) as i32;
        let te = t.entity();
        let near = te.position(&*host).is_some_and(|tp| dist2(tp, pos) < 25.0);
        if brain.anim == anim_id::BITE {
            bite_sound(host, level, pos, SIZE[0]);
            if reaches(&*host, &me, te) {
                own_hit(host, entity, te, damage as f32);
            }
            bite_sound(host, level, pos, SIZE[0]);
            if near {
                own_hit(host, entity, te, damage as f32);
            }
        }
        if brain.anim == anim_id::STING {
            sting_sound(host, level, pos, SIZE[0]);
            if reaches(&*host, &me, te) {
                own_hit(host, entity, te, (damage * 2) as f32);
                add_effect(host, t, "minecraft:poison", 70, 1);
            }
            sting_sound(host, level, pos, SIZE[0]);
            if near {
                own_hit(host, entity, te, (damage * 2) as f32);
                add_effect(host, t, "minecraft:poison", 70, 1);
            }
        }
    }
    advance_anim(Caste::Royal, brain, &mut data);
    data.set(crate::creature::flag::AIRBORNE, !entity.on_ground(&*host).unwrap_or(true));
    if data != before {
        let _ = CREATURE.set(host, Holder::Entity(id), data);
    }
    let _ = SAVE.set(host, Holder::Entity(id), save);
}

/// `MyrmexAIFollowSummoner`'s teleport: onto the first open border cell of the 5 × 5 square at its
/// summoner's feet (the block there and the one above passable).
fn follow_teleport(host: &mut dyn ServerHost, me: &Me, sp: [f64; 3]) {
    let (i, k, j) = (sp[0].floor() as i32 - 2, sp[1].floor() as i32, sp[2].floor() as i32 - 2);
    let open = |host: &dyn ServerHost, p: [i32; 3]| {
        !me.level.has_collisions(host, [p[0] as f64, p[1] as f64, p[2] as f64, p[0] as f64 + 1.0, p[1] as f64 + 1.0, p[2] as f64 + 1.0]).unwrap_or(true)
    };
    for l in 0..=4 {
        for i1 in 0..=4 {
            if !(l < 1 || i1 < 1 || l > 3 || i1 > 3) {
                continue;
            }
            if open(&*host, [i + l, k, j + i1]) && open(&*host, [i + l, k + 1, j + i1]) {
                let _ = me.entity.teleport_to(host, [(i + l) as f64 + 0.5, k as f64 + 1.5, (j + i1) as f64 + 0.5], None);
                return;
            }
        }
    }
}

/// `ItemMyrmexSwarm.use`: five swarmers of the item's colour at its user, flying, and 1800 ticks
/// before it can be used again; the item is spent but in creative.
pub struct SwarmPart;

#[mod_api::horizon_part]
impl mod_api::ItemPart for SwarmPart {
    fn use_item(&self, host: mod_api::HostSide, event: &mut mod_api::UseItemEvent<'_>) -> Option<InteractionResult> {
        let mod_api::HostSide::Server(host) = host else { return Some(InteractionResult::Success) };
        let id = event.stack.item().id(&*host);
        let jungle = id.contains("jungle");
        let Some(player) = host.player(event.player) else { return Some(InteractionResult::Pass) };
        let pe = player.entity();
        let (Some(level), Some(at)) = (pe.level(&*host), pe.position(&*host)) else { return Some(InteractionResult::Pass) };
        let creative = player.is_creative(&*host).unwrap_or(false);
        if !creative
            && let Some(living) = host.living(pe)
        {
            let rest = event.stack.clone().shrink(1);
            let _ = living.set_hand_item(host, event.hand, rest);
        }
        for _ in 0..5 {
            let mut nbt = Compound::new();
            nbt.insert(
                "Tags".into(),
                Tag::List(vec![
                    Tag::String(format!("iaf_variant_{}", jungle as u8).as_str().into()),
                    Tag::String(format!("iaf_summoner_{:032x}", event.player).as_str().into()),
                ]),
            );
            let _ = host.summon(level.dimension_id(), TYPE, at, nbt);
        }
        let _ = player.set_item_cooldown(host, &id, 1800);
        Some(InteractionResult::Success)
    }
}
