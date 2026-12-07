//! Myrmex colonies (`MyrmexHive`) and their register per dimension (`MyrmexWorldData`).
//!
//! A hive is where its myrmex live: its middle, its rooms and entrances, what each player's
//! standing with it is, who attacked it lately, and every myrmex ever bound to it. Hives live on
//! the server only. The register of a dimension is read from the world's mod data the first time
//! it is wanted and written back when that level saves (`iceandfire_myrmex` in the original's
//! saved data); the aggressors are kept in memory only, as the original saves none.
use mod_api::{ConfigPath, LevelRef, ServerHost, Text};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// `RoomType` as the hive keeps its rooms: food rooms, nurseries and the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Room {
    Food,
    Nursery,
    Misc,
}

/// `HiveAggressor`: who, when (the hive's tick count) and how badly (the hurt myrmex's
/// importance).
#[derive(Clone, Debug)]
pub struct Aggressor {
    pub entity: u32,
    pub time: i32,
    pub level: i32,
}

#[derive(Clone, Debug)]
pub struct Hive {
    pub uuid: u128,
    pub center: [i32; 3],
    pub radius: i32,
    pub food: Vec<[i32; 3]>,
    pub nursery: Vec<[i32; 3]>,
    pub misc: Vec<[i32; 3]>,
    /// Surface entrances and their bottoms, with their facing (`Direction.get2DDataValue`).
    pub entrances: Vec<([i32; 3], u8)>,
    pub bottoms: Vec<([i32; 3], u8)>,
    /// Each player's standing, 0 to 100, by UUID; 0 for one not listed.
    pub reputation: Vec<(u128, i32)>,
    pub aggressors: Vec<Aggressor>,
    /// Every myrmex ever bound to it (`myrmexList`: none is ever taken off).
    pub members: Vec<u128>,
    pub colony_name: String,
    pub reproduces: bool,
    pub owner: Option<u128>,
    pub wander_radius: i32,
    pub tick_counter: i32,
    pub num_myrmex: i32,
}

impl Hive {
    /// `new MyrmexHive(world, center, radius)` with a random UUID.
    pub fn new(uuid: u128, center: [i32; 3], radius: i32) -> Self {
        Hive {
            uuid,
            center,
            radius,
            food: Vec::new(),
            nursery: Vec::new(),
            misc: Vec::new(),
            entrances: Vec::new(),
            bottoms: Vec::new(),
            reputation: Vec::new(),
            aggressors: Vec::new(),
            members: Vec::new(),
            colony_name: String::new(),
            reproduces: true,
            owner: None,
            wander_radius: 16,
            tick_counter: 0,
            num_myrmex: 0,
        }
    }

    /// `getPlayerReputation`.
    pub fn reputation_of(&self, player: u128) -> i32 {
        self.reputation.iter().find(|(p, _)| *p == player).map(|(_, r)| *r).unwrap_or(0)
    }

    fn set_reputation(&mut self, player: u128, value: i32) {
        match self.reputation.iter_mut().find(|(p, _)| *p == player) {
            Some(e) => e.1 = value,
            None => self.reputation.push((player, value)),
        }
    }

    /// `getAllRooms`: the middle first, then the food rooms, the nurseries and the rest.
    pub fn all_rooms(&self) -> Vec<[i32; 3]> {
        let mut rooms = vec![self.center];
        rooms.extend(self.food.iter().copied());
        rooms.extend(self.nursery.iter().copied());
        rooms.extend(self.misc.iter().copied());
        rooms
    }

    /// `repopulate`: room for more (fewer than the colony size, 80, and nine a room) and breeding.
    pub fn repopulate(&self) -> bool {
        self.num_myrmex < (80i32).min(self.all_rooms().len() as i32 * 9) && self.reproduces
    }

    /// `addMyrmex`.
    pub fn add_member(&mut self, uuid: u128) {
        if !self.members.contains(&uuid) {
            self.members.push(uuid);
        }
    }

    /// `addRoom`.
    pub fn add_room(&mut self, pos: [i32; 3], room: Room) {
        let list = match room {
            Room::Food => &mut self.food,
            Room::Nursery => &mut self.nursery,
            Room::Misc => &mut self.misc,
        };
        if !list.contains(&pos) {
            list.push(pos);
        }
    }

    /// `addOrRenewAgressor`: the same one again only gets a new time.
    pub fn add_aggressor(&mut self, entity: u32, level: i32) {
        if let Some(a) = self.aggressors.iter_mut().find(|a| a.entity == entity) {
            a.time = self.tick_counter;
            return;
        }
        self.aggressors.push(Aggressor { entity, time: self.tick_counter, level });
    }
}

/// One dimension's register: its hives and whether it changed since it was written.
#[derive(Default)]
struct Register {
    hives: Vec<Hive>,
    loaded: bool,
    dirty: bool,
}

static REGISTERS: LazyLock<Mutex<HashMap<String, Register>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Hives the world generator built (on its own threads), waiting for the next look at their
/// dimension's register.
static PENDING: LazyLock<Mutex<Vec<(String, Hive)>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// `MyrmexWorldData.addHive` from the world generator: the hive joins its register at the next
/// look at it.
pub fn add_later(dimension: &str, hive: Hive) {
    PENDING.lock().unwrap_or_else(|p| p.into_inner()).push((dimension.to_string(), hive));
}

/// `getNearestHive(pos, radius) != null` for the world generator, without a host: the hives of
/// `dimension`'s register if it has been read, and those waiting to join it, but not `except`.
pub fn near_any(dimension: &str, pos: [i32; 3], radius: i32, except: u128) -> bool {
    let near = |h: &Hive| {
        let d = (0..3).map(|k| ((h.center[k] - pos[k]) as i64).pow(2)).sum::<i64>();
        let reach = (radius + h.radius) as i64;
        h.uuid != except && d <= reach * reach
    };
    {
        let regs = REGISTERS.lock().unwrap_or_else(|p| p.into_inner());
        if regs.get(dimension).is_some_and(|reg| reg.loaded && reg.hives.iter().any(near)) {
            return true;
        }
    }
    PENDING.lock().unwrap_or_else(|p| p.into_inner()).iter().any(|(d, h)| d == dimension && near(h))
}

/// Reads `dimension`'s register now if it hasn't been (so the world generator sees its hives).
pub fn ensure_loaded(host: &mut dyn ServerHost, dimension: &str) {
    with(host, dimension, |_| ());
}

fn name_of(dimension: &str) -> String {
    dimension.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

fn file_of(dimension: &str) -> Option<ConfigPath> {
    ConfigPath::new(&format!("myrmex/{}.txt", name_of(dimension))).ok()
}

/// The register a build from before the mod's id became `iceandfire_rust` kept, in the save's
/// `horizon-mod-data/iceandfire/`: read once when the new one is missing, and left where it is.
fn old_register(host: &dyn ServerHost, dimension: &str) -> Option<Vec<u8>> {
    let path = host.world_dir()?.join("horizon-mod-data").join("iceandfire").join("myrmex").join(format!("{}.txt", name_of(dimension)));
    std::fs::read(path).ok()
}

fn hex(u: u128) -> String {
    format!("{u:032x}")
}

fn parse_hex(s: &str) -> Option<u128> {
    u128::from_str_radix(s, 16).ok()
}

/// The register written as lines: a `hive` line, then its name, rooms, entrances, standings and
/// members, and `end`.
fn write_text(hives: &[Hive]) -> String {
    let mut out = String::from("iceandfire myrmex 1\n");
    for h in hives {
        out.push_str(&format!(
            "hive {} {} {} {} {} {} {} {} {}\n",
            hex(h.uuid),
            h.center[0],
            h.center[1],
            h.center[2],
            h.radius,
            h.reproduces as u8,
            h.owner.map(hex).unwrap_or_else(|| "-".into()),
            h.wander_radius,
            h.tick_counter
        ));
        out.push_str(&format!("name {}\n", h.colony_name.replace('\n', " ")));
        for (kind, list) in [("food", &h.food), ("nursery", &h.nursery), ("misc", &h.misc)] {
            for p in list {
                out.push_str(&format!("room {kind} {} {} {}\n", p[0], p[1], p[2]));
            }
        }
        for (p, f) in &h.entrances {
            out.push_str(&format!("entrance {} {} {} {f}\n", p[0], p[1], p[2]));
        }
        for (p, f) in &h.bottoms {
            out.push_str(&format!("bottom {} {} {} {f}\n", p[0], p[1], p[2]));
        }
        for (p, r) in &h.reputation {
            out.push_str(&format!("rep {} {r}\n", hex(*p)));
        }
        for m in &h.members {
            out.push_str(&format!("member {}\n", hex(*m)));
        }
        out.push_str("end\n");
    }
    out
}

fn read_text(text: &str) -> Vec<Hive> {
    let mut hives = Vec::new();
    let mut cur: Option<Hive> = None;
    let int = |s: Option<&str>| s.and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
    for line in text.lines() {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        let mut f = rest.split(' ');
        match word {
            "hive" => {
                let Some(uuid) = f.next().and_then(parse_hex) else { continue };
                let center = [int(f.next()), int(f.next()), int(f.next())];
                let radius = int(f.next());
                let mut h = Hive::new(uuid, center, radius);
                h.reproduces = f.next() != Some("0");
                h.owner = f.next().and_then(parse_hex);
                h.wander_radius = int(f.next()).max(1);
                h.tick_counter = int(f.next());
                if let Some(done) = cur.replace(h) {
                    hives.push(done);
                }
            }
            "name" => {
                if let Some(h) = cur.as_mut() {
                    h.colony_name = rest.to_string();
                }
            }
            "room" => {
                if let Some(h) = cur.as_mut() {
                    let kind = f.next().unwrap_or("");
                    let p = [int(f.next()), int(f.next()), int(f.next())];
                    h.add_room(
                        p,
                        match kind {
                            "food" => Room::Food,
                            "nursery" => Room::Nursery,
                            _ => Room::Misc,
                        },
                    );
                }
            }
            "entrance" | "bottom" => {
                if let Some(h) = cur.as_mut() {
                    let p = [int(f.next()), int(f.next()), int(f.next())];
                    let facing = int(f.next()).clamp(0, 3) as u8;
                    if word == "entrance" {
                        h.entrances.push((p, facing));
                    } else {
                        h.bottoms.push((p, facing));
                    }
                }
            }
            "rep" => {
                if let Some(h) = cur.as_mut()
                    && let Some(p) = f.next().and_then(parse_hex)
                {
                    let r = int(f.next()).clamp(0, 100);
                    h.set_reputation(p, r);
                }
            }
            "member" => {
                if let Some(h) = cur.as_mut()
                    && let Some(m) = f.next().and_then(parse_hex)
                {
                    h.add_member(m);
                }
            }
            "end" => {
                if let Some(done) = cur.take() {
                    hives.push(done);
                }
            }
            _ => {}
        }
    }
    if let Some(done) = cur.take() {
        hives.push(done);
    }
    hives
}

/// The register of `dimension`, read from the world's mod data the first time.
fn with<R>(host: &mut dyn ServerHost, dimension: &str, f: impl FnOnce(&mut Register) -> R) -> R {
    let mut regs = REGISTERS.lock().unwrap_or_else(|p| p.into_inner());
    let reg = regs.entry(dimension.to_string()).or_default();
    if !reg.loaded {
        reg.loaded = true;
        if let Some(path) = file_of(dimension)
            && let Ok(bytes) = host.world_data_files().read(&path)
        {
            reg.hives = read_text(&String::from_utf8_lossy(&bytes));
        } else if let Some(bytes) = old_register(&*host, dimension) {
            reg.hives = read_text(&String::from_utf8_lossy(&bytes));
            reg.dirty = true;
        }
    }
    {
        let mut pending = PENDING.lock().unwrap_or_else(|p| p.into_inner());
        let mut i = 0;
        while i < pending.len() {
            if pending[i].0 == dimension {
                let (_, h) = pending.remove(i);
                if !reg.hives.iter().any(|x| x.uuid == h.uuid) {
                    reg.hives.push(h);
                    reg.dirty = true;
                }
            } else {
                i += 1;
            }
        }
    }
    f(reg)
}

/// A level saved: its register goes to the world's mod data if it changed.
pub fn save(host: &mut dyn ServerHost, dimension: &str) {
    let text = {
        let mut regs = REGISTERS.lock().unwrap_or_else(|p| p.into_inner());
        let Some(reg) = regs.get_mut(dimension) else { return };
        if !reg.loaded || !reg.dirty {
            return;
        }
        reg.dirty = false;
        write_text(&reg.hives)
    };
    if let Some(path) = file_of(dimension) {
        let _ = host.world_data_files().write(&path, text.as_bytes());
    }
}

/// Every register, written now (the server stops).
pub fn save_all(host: &mut dyn ServerHost) {
    let dims: Vec<String> = REGISTERS.lock().unwrap_or_else(|p| p.into_inner()).keys().cloned().collect();
    for d in dims {
        save(host, &d);
    }
}

/// The world closed: forget the registers (the next world reads its own).
pub fn forget_all() {
    REGISTERS.lock().unwrap_or_else(|p| p.into_inner()).clear();
    PENDING.lock().unwrap_or_else(|p| p.into_inner()).clear();
    crate::world::myrmex_hive::forget_claims();
}

/// `MyrmexWorldData.addHive`.
pub fn add(host: &mut dyn ServerHost, dimension: &str, hive: Hive) {
    with(host, dimension, |reg| {
        reg.hives.push(hive);
        reg.dirty = true;
    });
}

/// Reads hive `uuid` (`getHiveFromUUID`).
pub fn get(host: &mut dyn ServerHost, dimension: &str, uuid: u128) -> Option<Hive> {
    with(host, dimension, |reg| reg.hives.iter().find(|h| h.uuid == uuid).cloned())
}

/// Changes hive `uuid`; the answer is `f`'s, None for no such hive.
pub fn update<R>(host: &mut dyn ServerHost, dimension: &str, uuid: u128, f: impl FnOnce(&mut Hive) -> R) -> Option<R> {
    with(host, dimension, |reg| {
        let h = reg.hives.iter_mut().find(|h| h.uuid == uuid)?;
        reg.dirty = true;
        Some(f(h))
    })
}

/// `getNearestHive(pos, radius)`: the hive whose middle is nearest `pos` (block distance
/// squared), within `radius` plus the hive's own radius.
pub fn nearest(host: &mut dyn ServerHost, dimension: &str, pos: [i32; 3], radius: i32) -> Option<u128> {
    with(host, dimension, |reg| {
        let mut best: Option<(i64, u128)> = None;
        for h in &reg.hives {
            let d = (0..3).map(|k| ((h.center[k] - pos[k]) as i64).pow(2)).sum::<i64>();
            let reach = (radius + h.radius) as i64;
            if d <= reach * reach && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, h.uuid));
            }
        }
        best.map(|(_, u)| u)
    })
}

/// The online player `uuid` in `level`, if any (`world.getPlayerByUUID`).
fn player_in(host: &dyn ServerHost, level: LevelRef, uuid: u128) -> Option<mod_api::PlayerRef> {
    level.online_players(host).unwrap_or_default().into_iter().find(|p| p.uuid() == uuid)
}

/// `modifyPlayerReputation`: the standing moves by `delta` within 0 to 100 (the owner's is always
/// 100); a player online in the hive's level is told in the action bar, and in the chat when it
/// crosses 25 (fight), 50 (trade) or 75 (staff).
pub fn modify_reputation(host: &mut dyn ServerHost, level: LevelRef, hive: u128, player: u128, delta: i32) -> Option<i32> {
    let dimension = level.dimension_id().to_string();
    let (old, new) = update(host, &dimension, hive, |h| {
        let old = h.reputation_of(player);
        let mut new = (old + delta).clamp(0, 100);
        if h.owner == Some(player) {
            new = 100;
        }
        h.set_reputation(player, new);
        (old, new)
    })?;
    if let Some(p) = player_in(&*host, level, player) {
        if new != old {
            let key = if new - old >= 0 { "myrmex.message.raised_reputation" } else { "myrmex.message.lowered_reputation" };
            let _ = p.action_bar(host, Text::translate(key, vec![Text::literal((new - old).abs().to_string()), Text::literal(new.to_string())]));
        }
        for (line, up, down) in [(25, "peaceful", "hostile"), (50, "trade", "no_trade"), (75, "can_use_staff", "cant_use_staff")] {
            if old < line && new >= line {
                let _ = p.tell(host, Text::translate(format!("myrmex.message.{up}"), vec![]));
            }
            if old >= line && new < line {
                let _ = p.tell(host, Text::translate(format!("myrmex.message.{down}"), vec![]));
            }
        }
    }
    Some(new)
}

/// `MyrmexHive.tick`, once for each of its queens' ticks: aggressors that died or are older than
/// 300 ticks are let go, and every 20 ticks it counts its members (none: every standing is
/// forgotten).
pub fn tick(host: &mut dyn ServerHost, dimension: &str, hive: u128) {
    let aggressors: Vec<u32> = get(host, dimension, hive).map(|h| h.aggressors.iter().map(|a| a.entity).collect()).unwrap_or_default();
    let dead: Vec<u32> = aggressors
        .into_iter()
        .filter(|id| {
            host.entity(*id)
                .and_then(|e| host.living(e))
                .and_then(|l| l.health(&*host))
                .is_none_or(|h| h <= 0.0)
        })
        .collect();
    update(host, dimension, hive, |h| {
        h.tick_counter += 1;
        let now = h.tick_counter;
        h.aggressors.retain(|a| !dead.contains(&a.entity) && (now - a.time).abs() <= 300);
        if now % 20 == 0 {
            h.num_myrmex = h.members.len() as i32;
            if h.num_myrmex == 0 {
                h.reputation.clear();
            }
        }
    });
}

fn dist2(a: [f64; 3], b: [f64; 3]) -> f64 {
    (a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)
}

/// `findNearestVillageAggressor`: in the list's order, one is chosen if it is as near as the
/// chosen one so far or angrier than the one before it in the list.
pub fn nearest_aggressor(host: &mut dyn ServerHost, dimension: &str, hive: u128, defender: [f64; 3]) -> Option<u32> {
    let list = get(host, dimension, hive)?.aggressors;
    let mut best = f64::MAX;
    let mut previous = 0;
    let mut chosen = None;
    for a in list {
        let Some(at) = host.entity(a.entity).and_then(|e| e.position(&*host)) else {
            previous = a.level;
            continue;
        };
        let d = dist2(at, defender);
        if d <= best || a.level > previous {
            chosen = Some(a.entity);
            best = d;
        }
        previous = a.level;
    }
    chosen
}

/// `getNearestTargetPlayer`: the nearest online player of the defender's level whose standing is
/// below 25 (no limit on the distance).
pub fn nearest_target_player(host: &mut dyn ServerHost, level: LevelRef, hive: u128, defender: [f64; 3]) -> Option<mod_api::PlayerRef> {
    let dimension = level.dimension_id().to_string();
    let h = get(host, &dimension, hive)?;
    let mut best: Option<(f64, mod_api::PlayerRef)> = None;
    for (uuid, rep) in &h.reputation {
        if *rep >= 25 {
            continue;
        }
        let Some(p) = player_in(&*host, level, *uuid) else { continue };
        let Some(at) = p.entity().position(&*host) else { continue };
        let d = dist2(at, defender);
        if best.as_ref().is_none_or(|(b, _)| d <= *b) {
            best = Some((d, p));
        }
    }
    best.map(|(_, p)| p)
}
