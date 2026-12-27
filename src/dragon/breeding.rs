//! DragonAIMate. The parents' deadlines live on the dragons. Only a running path
//! to a partner is transient, and inactive dragons never run a mate search.
use super::{DRAGON, DragonData, DragonKind, egg, flag, grief};
use crate::ride::next;
use mod_api::{BlockUpdateFlags, EntityRef, GameRuleValue, Holder, LevelRef, MobRef, ParticleOptions, ServerHost};

pub(super) fn stew(item: &str) -> Option<DragonKind> {
    match item {
        "iceandfire:fire_stew" => Some(DragonKind::Fire),
        "iceandfire:frost_stew" => Some(DragonKind::Ice),
        "iceandfire:lightning_stew" => Some(DragonKind::Lightning),
        _ => None,
    }
}

pub(super) fn feed(data: &mut DragonData, now: i64) -> bool {
    if data.dead != 0 || data.stage() < 4 || data.love_until > now || data.breed_again_at > now {
        return false;
    }
    data.love_until = now.saturating_add(600);
    data.breed_again_at = 0;
    true
}

fn rest(data: &mut DragonData, now: i64) {
    data.love_until = 0;
    data.breed_again_at = now.saturating_add(6000);
}

fn compatible(data: &DragonData, mate: &DragonData, now: i64) -> bool {
    data.male != mate.male
        && [data, mate].iter().all(|d| {
            d.dead == 0 && d.stage() >= 4 && d.love_until > now && d.breed_again_at <= now && !d.has(flag::SLEEPING | flag::SITTING)
        })
}

pub(super) fn hearts(host: &mut dyn ServerHost, entity: EntityRef, count: i32) {
    // The port already registers the vanilla heart particle for hippogryphs.
    let Some(keys) = crate::creature::hippogryph::PARTICLES.get() else {
        return;
    };
    let (Some(level), Some([x, y, z])) = (entity.level(host), entity.position(host)) else {
        return;
    };
    let options = ParticleOptions::simple(keys[0]);
    let _ = level.send_particles(host, &options, None, [x, y + 2.0, z], [1.5, 1.0, 1.5], 0.02, count);
}

#[derive(Default)]
pub(super) struct Courtship {
    mate: Option<u32>,
    ticks: u8,
    search_delay: u8,
}

impl Courtship {
    pub(super) fn interrupt(&mut self) {
        self.mate = None;
        self.ticks = 0;
    }

    /// Returns true while the mating goal owns navigation. Both dragons tick
    /// independently, so clear the partner's love before creating the one egg.
    pub(super) fn tick(
        &mut self,
        host: &mut dyn ServerHost,
        entity: EntityRef,
        mob: MobRef,
        kind: DragonKind,
        data: &mut DragonData,
        rng: &mut u64,
    ) -> bool {
        let Some(level) = entity.level(host) else { return false };
        let Some(now) = level.game_time(host) else { return false };
        if data.love_until <= now {
            data.love_until = 0;
            return false;
        }
        let Some(pos) = entity.position(host) else { return false };
        let mut search = Vec::new();
        let target = if let Some(id) = self.mate {
            let Some(mate) = host.entity(id) else { return false };
            Some(mate)
        } else {
            if self.search_delay > 0 {
                self.search_delay -= 1;
                return false;
            }
            // Do not repeat the 180-block search every tick when a partner is absent.
            self.search_delay = 19;
            search = level
                .entities_in(host, pos.map(|v| v - 180.0), pos.map(|v| v + 180.0))
                .unwrap_or_default();
            None
        };
        let mut best = None;
        let mut distance = f64::INFINITY;
        for other in target.into_iter().chain(search) {
            if other.id() == entity.id()
                || other.kind(host).map(|k| k.id(host)).as_deref() != Some(kind.entity_type())
                || other.level(host).map(|l| l.dimension_id()) != Some(level.dimension_id())
                || other.is_alive(host) != Some(true)
            {
                continue;
            }
            let Some(at) = other.position(host) else { continue };
            let d2 = (at[0] - pos[0]).powi(2) + (at[1] - pos[1]).powi(2) + (at[2] - pos[2]).powi(2);
            if d2 >= distance {
                continue;
            }
            let Ok(mate) = DRAGON.get(host, Holder::Entity(other.id())) else {
                continue;
            };
            if compatible(data, &mate, now) {
                best = Some((other, at, mate));
                distance = d2;
            }
        }
        let Some((other, at, mut mate)) = best else { return false };
        self.search_delay = 0;
        self.mate = Some(other.id());
        let _ = mob.look_at(host, at);
        if self.ticks % 10 == 0 {
            let _ = mob.move_to(host, at, 1.0);
        }
        self.ticks += 1;
        if self.ticks < 60 {
            return true;
        }
        self.interrupt();
        if distance >= 35.0 * 35.0 {
            return true;
        }
        let [x, y, z] = if data.male { at } else { pos };
        let center = [x as i32 - 1, y as i32 - 1, z as i32 - 1];
        let egg_pos = [center[0] as f64 + 0.5, center[1] as f64 + 1.0, center[2] as f64 + 0.5];
        let colour = kind.index() as u8 * 4 + (next(rng) % 4) as u8;
        let previous = mate.clone();
        rest(&mut mate, now);
        let holder = Holder::Entity(other.id());
        if DRAGON.set(host, holder, mate).is_err() {
            return true;
        }
        if egg::summon_egg(host, level.dimension_id(), egg_pos, colour, 0).is_none() {
            let _ = DRAGON.set(host, holder, previous);
            return true;
        }
        rest(data, now);
        nest(host, level, center);
        hearts(host, entity, 17);
        if !matches!(level.game_rule(host, "minecraft:mob_drops"), Ok(Some(GameRuleValue::Bool(false)))) {
            let xp = 10 + (next(rng) % 15) as u32;
            let _ = level.award_experience(host, pos[0], pos[1], pos[2], xp);
        }
        true
    }
}

/// The original lays a 3×3 nest with a dirt path in the middle. Limit changes
/// to bare ground so a hatchery's floor, containers and machinery survive.
fn nest(host: &mut dyn ServerHost, level: LevelRef, [x, y, z]: [i32; 3]) {
    if !grief::mob_griefing(host) {
        return;
    }
    let Some(nest) = host.block_state_id("iceandfire:nest") else {
        return;
    };
    let Some(path) = host.block_state_id("minecraft:dirt_path") else {
        return;
    };
    for dx in -1..=1 {
        for dz in -1..=1 {
            let pos = [x + dx, y, z + dz];
            let Some(state) = level.block_state(host, pos).and_then(|s| host.block_state_string(s)) else {
                continue;
            };
            if !matches!(
                state.split('[').next(),
                Some("minecraft:dirt" | "minecraft:grass_block" | "minecraft:coarse_dirt" | "minecraft:podzol" | "minecraft:mycelium")
            ) {
                continue;
            }
            let block = if dx == 0 && dz == 0 { path } else { nest };
            let _ = level.set_block(host, pos, block, BlockUpdateFlags::CLIENTS | BlockUpdateFlags::NEIGHBORS);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dragon::{TICKS_PER_DAY, decode, encode, new_data};

    #[test]
    fn stew_needs_a_grown_dragon_and_does_not_renew_an_active_timer() {
        let mut dragon = new_data();
        dragon.age_ticks = 75 * TICKS_PER_DAY - 1;
        dragon.set(flag::AGELESS, true);
        dragon.grow_day();
        assert!(!feed(&mut dragon, 10));
        dragon.set(flag::AGELESS, false);
        dragon.grow_day();
        assert_eq!(dragon.age_ticks, 75 * TICKS_PER_DAY);
        assert!(feed(&mut dragon, 10));
        assert!(!feed(&mut dragon, 609));
        assert!(feed(&mut dragon, 610));
    }

    #[test]
    fn one_partner_resting_ends_courtship_for_both_and_survives_reload() {
        let mut first = new_data();
        first.age_ticks = 100 * TICKS_PER_DAY;
        // A pre-update attachment has neither deadline.
        let mut second = decode(&encode(&first).unwrap()).unwrap();
        assert!(feed(&mut first, 100));
        assert!(feed(&mut second, 100));
        assert!(!compatible(&first, &second, 101));
        second.male = true;
        assert!(compatible(&first, &second, 699));
        assert!(!compatible(&first, &second, 700));
        second.set(flag::SITTING, true);
        assert!(!compatible(&first, &second, 101));
        second.set(flag::SITTING, false);
        rest(&mut first, 160);
        let mut loaded = decode(&encode(&first).unwrap()).unwrap();
        assert!(!compatible(&second, &loaded, 161));
        assert!(!feed(&mut loaded, 6159));
        assert!(feed(&mut loaded, 6160));
    }
}
