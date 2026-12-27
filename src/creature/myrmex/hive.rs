//! Myrmex colonies (`MyrmexHive`) and their register per dimension (`MyrmexWorldData`).
//!
//! A hive is where its myrmex live: its middle, its rooms and entrances, what each player's
//! standing with it is, who attacked it lately, and every myrmex ever bound to it. Hives live on
//! the server only. The register of a dimension is read from the world's mod data the first time
//! it is wanted and written back when that level saves (`iceandfire_myrmex` in the original's
//! saved data); the aggressors are kept in memory only, as the original saves none.
use mod_api::{ConfigFileError, ConfigPath, LevelRef, ServerHost, Text};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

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
    retry_after: Option<Instant>,
}

static REGISTERS: LazyLock<Mutex<HashMap<String, Register>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Hives the world generator built (on its own threads), waiting for the next look at their
/// dimension's register.
static PENDING: LazyLock<Mutex<HashMap<String, Vec<Hive>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// `MyrmexWorldData.addHive` from the world generator: the hive joins its register at the next
/// look at it.
pub fn add_later(dimension: &str, hive: Hive) {
    PENDING.lock().unwrap_or_else(|p| p.into_inner()).entry(dimension.to_string()).or_default().push(hive);
}

/// `getNearestHive(pos, radius) != null` for the world generator, without a host: the hives of
/// `dimension`'s register if it has been read, and those waiting to join it, but not `except`.
pub fn near_any(dimension: &str, pos: [i32; 3], radius: i32, except: u128) -> bool {
    let near = |h: &Hive| {
        let d = (0..3).map(|k| ((h.center[k] - pos[k]) as i64).pow(2)).sum::<i64>();
        let reach = (radius + h.radius) as i64;
        h.uuid != except && d <= reach * reach
    };
    // Keep the same lock order as `with` so a hive cannot move between the two checks.
    let regs = REGISTERS.lock().unwrap_or_else(|p| p.into_inner());
    if regs.get(dimension).is_some_and(|reg| reg.loaded && reg.hives.iter().any(near)) {
        return true;
    }
    PENDING.lock().unwrap_or_else(|p| p.into_inner()).get(dimension).is_some_and(|hives| hives.iter().any(near))
}

/// Reads `dimension`'s register now if it hasn't been (so the world generator sees its hives).
pub fn ensure_loaded(host: &mut dyn ServerHost, dimension: &str) {
    with(host, dimension, |_| ());
}

fn name_of(dimension: &str) -> String {
    dimension.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '_' }).collect()
}

fn file_of(dimension: &str) -> Result<ConfigPath, ConfigFileError> {
    ConfigPath::new(&format!("myrmex/{}.txt", name_of(dimension)))
}

/// The register a build from before the mod's id became `iceandfire_rust` kept, in the save's
/// `horizon-mod-data/iceandfire/`: read once when the new one is missing, and left where it is.
fn old_register(host: &dyn ServerHost, dimension: &str) -> Result<Vec<u8>, ConfigFileError> {
    let path = host.world_dir().ok_or(ConfigFileError::NoWorld)?
        .join("horizon-mod-data").join("iceandfire").join("myrmex").join(format!("{}.txt", name_of(dimension)));
    std::fs::read(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => ConfigFileError::NotFound,
        _ => ConfigFileError::Io(e.to_string()),
    })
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

impl Register {
    fn load(
        &mut self,
        current: Result<Vec<u8>, ConfigFileError>,
        legacy: impl FnOnce() -> Result<Vec<u8>, ConfigFileError>,
    ) -> Result<(), ConfigFileError> {
        let (bytes, migrated) = match current {
            Ok(bytes) => (Some(bytes), false),
            Err(ConfigFileError::NotFound) => match legacy() {
                Ok(bytes) => (Some(bytes), true),
                Err(ConfigFileError::NotFound) => (None, false),
                Err(e) => return Err(e),
            },
            Err(e) => return Err(e),
        };
        if let Some(bytes) = bytes {
            let text = std::str::from_utf8(&bytes).map_err(|e| ConfigFileError::Io(e.to_string()))?;
            if text.lines().next() != Some("iceandfire myrmex 1") {
                return Err(ConfigFileError::Io("unrecognized colony register".into()));
            }
            self.hives = read_text(text);
        }
        self.loaded = true;
        self.dirty = migrated;
        self.retry_after = None;
        Ok(())
    }

    fn merge(&mut self, pending: Vec<Hive>) {
        for h in pending {
            if !self.hives.iter().any(|x| x.uuid == h.uuid) {
                self.hives.push(h);
                self.dirty = true;
            }
        }
    }

    fn flush(&mut self, write: impl FnOnce(&[u8]) -> Result<(), ConfigFileError>) -> Result<(), ConfigFileError> {
        if self.loaded && self.dirty {
            write(write_text(&self.hives).as_bytes())?;
            self.dirty = false;
        }
        Ok(())
    }
}

/// Keep queued hives intact if storage is temporarily unavailable. A read failure
/// must never turn a populated save into an empty register on the next write.
fn with<R: Default>(host: &dyn ServerHost, dimension: &str, f: impl FnOnce(&mut Register) -> R) -> R {
    let mut regs = REGISTERS.lock().unwrap_or_else(|p| p.into_inner());
    let reg = match regs.get_mut(dimension) {
        Some(reg) => reg,
        None => regs.entry(dimension.to_string()).or_default(),
    };
    if !reg.loaded {
        if reg.retry_after.is_some_and(|t| Instant::now() < t) {
            return R::default();
        }
        let current = file_of(dimension).and_then(|path| host.world_data_files().read(&path));
        if let Err(e) = reg.load(current, || old_register(host, dimension)) {
            eprintln!("Ice and Fire could not load Myrmex colonies in {dimension}: {e}");
            reg.retry_after = Some(Instant::now() + Duration::from_secs(5));
            return R::default();
        }
    }
    let pending = PENDING.lock().unwrap_or_else(|p| p.into_inner()).remove(dimension);
    if let Some(hives) = pending {
        reg.merge(hives);
    }
    f(reg)
}

/// Merge hives generated since the last tick, even on the first save.
pub fn save(host: &mut dyn ServerHost, dimension: &str) {
    {
        let mut regs = REGISTERS.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(reg) = regs.get_mut(dimension) {
            reg.retry_after = None;
        } else if !PENDING.lock().unwrap_or_else(|p| p.into_inner()).contains_key(dimension) {
            return;
        }
    }
    with(host, dimension, |reg| {
        if let Err(e) = reg.flush(|bytes| host.world_data_files().write(&file_of(dimension)?, bytes)) {
            eprintln!("Ice and Fire could not save Myrmex colonies in {dimension}: {e}");
        }
    });
}

/// A freshly generated dimension may only have pending hives when the server stops.
pub fn save_all(host: &mut dyn ServerHost) {
    let mut dims: std::collections::HashSet<String> = REGISTERS.lock().unwrap_or_else(|p| p.into_inner()).keys().cloned().collect();
    dims.extend(PENDING.lock().unwrap_or_else(|p| p.into_inner()).keys().cloned());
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
    add_later(dimension, hive);
    ensure_loaded(host, dimension);
}

/// Reads hive `uuid` (`getHiveFromUUID`).
pub fn get(host: &mut dyn ServerHost, dimension: &str, uuid: u128) -> Option<Hive> {
    with(host, dimension, |reg| reg.hives.iter().find(|h| h.uuid == uuid).cloned())
}

/// Read a player's current standing without copying membership or room lists.
pub fn reputation(host: &dyn ServerHost, dimension: &str, uuid: u128, player: u128) -> Option<i32> {
    with(host, dimension, |reg| reg.hives.iter().find(|h| h.uuid == uuid).map(|h| h.reputation_of(player)))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_and_legacy_hives_survive_a_failed_save() {
        let mut old = Hive::new(1, [7, 8, 9], 12);
        old.add_member(45);
        let mut reg = Register::default();
        reg.load(Err(ConfigFileError::NotFound), || Ok(write_text(&[old]).into_bytes())).unwrap();
        assert!(reg.dirty);
        reg.merge(vec![Hive::new(1, [0; 3], 0), Hive::new(2, [3; 3], 4)]);
        assert!(reg.flush(|_| Err(ConfigFileError::TooLarge)).is_err());
        let mut saved = Vec::new();
        reg.flush(|bytes| { saved.extend_from_slice(bytes); Ok(()) }).unwrap();
        reg.flush(|_| panic!("unchanged register was rewritten")).unwrap();

        let mut reopened = Register::default();
        reopened.load(Ok(saved), || panic!("legacy data replaced a current save")).unwrap();
        assert_eq!(reopened.hives.len(), 2);
        assert_eq!(reopened.hives[0].members, [45]);
        assert_eq!(reopened.hives[0].center, [7, 8, 9]);
        assert_eq!(reopened.hives[1].uuid, 2);
    }

    #[test]
    fn unreadable_register_is_neither_migrated_nor_overwritten() {
        let mut reg = Register::default();
        for current in [Err(ConfigFileError::TooLarge), Ok(b"iceandfire myrmex 2\n".to_vec())] {
            assert!(reg.load(current, || panic!("unexpected legacy fallback")).is_err());
            assert!(!reg.loaded);
            reg.flush(|_| panic!("unreadable register was overwritten")).unwrap();
        }
    }
}
