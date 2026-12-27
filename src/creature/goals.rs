//! The goals Ice and Fire's creatures take in place of their template's (the wolf's, the zombie's
//! ...), put on at the end of the first server tick a creature ticks in rather than when it joins.
//!
//! Taking a kind of goal off a mob (`remove_goal`) costs Horizon f1bb66f a snapshot of every mob in
//! the level, so a creature that stripped its template's twenty goals as it joined took 5–30 ms of
//! the server's tick (measured 2026-12-05 at a view distance of 63): every creature a loaded chunk
//! brings joins, out to the view distance, though only those within the simulation distance ever
//! tick. Here a creature's goals change once it ticks, after its tick (its own tick holds it out of
//! the game, where its goals can't change), and each kind of goal is taken off once (`remove_goal`
//! takes every goal of its kind). Until then its template's goals stay on, which matters only for
//! its first tick.
use mod_api::{GoalSpec, MobRef, ServerHost};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

/// How long one server tick may spend putting plans on (one plan always goes on: a plan alone
/// takes 5–60 ms where many mobs are loaded). The rest wait for the next tick, so a world opening
/// with many creatures in range spreads their plans over its first ticks.
const BUDGET: Duration = Duration::from_millis(10);

/// What happens to one of a mob's two selectors.
pub enum Side {
    /// Left as it is.
    Leave,
    /// Every goal off but those of these kinds, then these on (`registerGoals`).
    Replace { keep: &'static [&'static str], add: Vec<(i32, GoalSpec)> },
    /// Only the goals of these kinds off.
    Remove(&'static [&'static str]),
}

/// A creature's goals and target goals.
pub struct Plan {
    pub goals: Side,
    pub targets: Side,
}

impl Plan {
    /// Every template goal off, the creature's own on.
    pub fn replace(goals: Vec<(i32, GoalSpec)>, targets: Vec<(i32, GoalSpec)>) -> Self {
        Plan { goals: Side::Replace { keep: &[], add: goals }, targets: Side::Replace { keep: &[], add: targets } }
    }

    /// Every template goal off but the kinds kept, the creature's own on.
    pub fn keeping(
        keep_goals: &'static [&'static str],
        goals: Vec<(i32, GoalSpec)>,
        keep_targets: &'static [&'static str],
        targets: Vec<(i32, GoalSpec)>,
    ) -> Self {
        Plan { goals: Side::Replace { keep: keep_goals, add: goals }, targets: Side::Replace { keep: keep_targets, add: targets } }
    }

    /// Only these kinds of goal off.
    pub fn removing(goals: &'static [&'static str], targets: &'static [&'static str]) -> Self {
        Plan { goals: Side::Remove(goals), targets: Side::Remove(targets) }
    }
}

struct Pending {
    plan: Plan,
    queued: bool,
}

#[derive(Default)]
struct Plans {
    waiting: HashMap<u32, Pending>,
    due: VecDeque<u32>,
}

impl Plans {
    fn register(&mut self, id: u32, plan: Plan) {
        // A replacement for a queued plan keeps its original place in the queue.
        match self.waiting.entry(id) {
            std::collections::hash_map::Entry::Occupied(mut entry) => entry.get_mut().plan = plan,
            std::collections::hash_map::Entry::Vacant(entry) => {
                entry.insert(Pending { plan, queued: false });
            }
        }
    }

    fn ticked(&mut self, id: u32) {
        if let Some(pending) = self.waiting.get_mut(&id)
            && !pending.queued
        {
            self.due.push_back(id);
            pending.queued = true;
        }
    }

    fn next(&mut self) -> Option<(u32, Plan)> {
        let id = self.due.pop_front()?;
        self.waiting.remove(&id).map(|p| (id, p.plan))
    }

    fn forget(&mut self, gone: &[u32]) {
        for id in gone {
            self.waiting.remove(id);
        }
        if !gone.is_empty() {
            self.due.retain(|id| self.waiting.contains_key(id));
        }
    }
}

static PLANS: LazyLock<Mutex<Plans>> = LazyLock::new(|| Mutex::new(Plans::default()));
static TICKS: AtomicU32 = AtomicU32::new(0);

/// A creature joined: its goals change after its first tick.
pub fn on_first_tick(id: u32, plan: Plan) {
    PLANS.lock().unwrap_or_else(|p| p.into_inner()).register(id, plan);
}

pub fn ticked(id: u32) {
    PLANS.lock().unwrap_or_else(|p| p.into_inner()).ticked(id);
}

/// Drain first ticks in order within the budget. Never hold the lock during a host call.
pub fn tick_end(host: &mut dyn ServerHost) {
    let start = Instant::now();
    loop {
        let next = PLANS.lock().unwrap_or_else(|p| p.into_inner()).next();
        let Some((id, plan)) = next else { break };
        if let Some(mob) = host.entity(id).and_then(|e| host.mob(e)) {
            apply(host, mob, &plan);
        }
        if start.elapsed() >= BUDGET {
            break;
        }
    }
    if TICKS.fetch_add(1, Ordering::Relaxed) % 1200 == 0 {
        let ids: Vec<u32> = PLANS.lock().unwrap_or_else(|p| p.into_inner()).waiting.keys().copied().collect();
        let gone: Vec<u32> = ids.into_iter().filter(|id| host.entity(*id).is_none()).collect();
        PLANS.lock().unwrap_or_else(|p| p.into_inner()).forget(&gone);
    }
}

pub fn forget_all() {
    *PLANS.lock().unwrap_or_else(|p| p.into_inner()) = Plans::default();
    TICKS.store(0, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deferred_plans_run_once_in_tick_order_even_if_replaced() {
        let mut plans = Plans::default();
        for id in [1, 2, 3] {
            plans.register(id, Plan::removing(&[], &[]));
        }
        for id in [3, 2, 3, 4] {
            plans.ticked(id);
        }
        assert_eq!(plans.next().unwrap().0, 3);
        plans.register(2, Plan::removing(&["changed"], &[]));
        plans.ticked(1);
        plans.ticked(2);
        let (id, plan) = plans.next().unwrap();
        assert_eq!(id, 2);
        assert!(matches!(plan.goals, Side::Remove(["changed"])));
        assert_eq!(plans.next().unwrap().0, 1);
        assert!(plans.next().is_none());
    }

    #[test]
    fn a_reused_id_waits_for_its_own_tick() {
        let mut plans = Plans::default();
        plans.register(7, Plan::removing(&[], &[]));
        plans.ticked(7);
        plans.forget(&[7]);
        plans.register(7, Plan::removing(&[], &[]));
        assert!(plans.next().is_none());
        plans.ticked(7);
        assert_eq!(plans.next().unwrap().0, 7);
    }
}

/// Puts `plan` on `mob` now (outside its tick): each kind of goal taken off once, then the
/// creature's own put on.
pub fn apply(host: &mut dyn ServerHost, mob: MobRef, plan: &Plan) {
    for targets in [false, true] {
        let side = if targets { &plan.targets } else { &plan.goals };
        let off: Vec<&'static str> = match side {
            Side::Leave => continue,
            Side::Remove(kinds) => kinds.to_vec(),
            Side::Replace { keep, .. } => {
                let have = if targets { mob.target_goals(&*host) } else { mob.goals(&*host) };
                let mut off = Vec::new();
                for g in have.unwrap_or_default() {
                    if !keep.contains(&g.id) && !off.contains(&g.id) {
                        off.push(g.id);
                    }
                }
                off
            }
        };
        for kind in off {
            let _ = if targets { mob.remove_target_goal(host, kind) } else { mob.remove_goal(host, kind) };
        }
        if let Side::Replace { add, .. } = side {
            for (priority, goal) in add {
                let _ = if targets { mob.add_target_goal(host, *priority, goal) } else { mob.add_goal(host, *priority, goal) };
            }
        }
    }
}
