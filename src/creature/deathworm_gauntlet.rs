//! The death worm gauntlets (`ItemDeathwormGauntlet`, with `ServerEvents.onEntityStopUsingItem`
//! holding its use at 20 ticks left): held in use, a worm's tongue shoots out of the gauntlet and
//! back, and at its full reach, going and coming, it strikes and pulls in what the holder looks
//! at within 5 blocks.
//!
//! The tongue's state is the item's in Ice and Fire (fields of the gauntlet item, one for each
//! colour, shared by everyone holding one); its reach is the holder's (`lungeTicks`).
use mod_api::{
    ClientHost, EquipmentSlot, Hand, Host, HostSide, InteractionResult, InventoryTickEvent, ItemPart, OnUseTickEvent,
    Registrar, ReleaseUsingEvent, ServerHost, SoundSource, UseAnimation, UseAnimationEvent, UseDurationEvent, UseItemEvent,
};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

pub const GAUNTLETS: [&str; 3] = [
    "iceandfire:deathworm_gauntlet_yellow",
    "iceandfire:deathworm_gauntlet_white",
    "iceandfire:deathworm_gauntlet_red",
];

/// A gauntlet's fields: `deathwormReceded` (true at first), `deathwormLaunched`, `specialDamage`.
struct Tongue {
    receded: bool,
    launched: bool,
    hits: u32,
}

impl Default for Tongue {
    fn default() -> Self {
        Tongue { receded: true, launched: false, hits: 0 }
    }
}

static TONGUES: LazyLock<Mutex<HashMap<&'static str, Tongue>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Each player's `lungeTicks` (`MiscData`).
static LUNGE: LazyLock<Mutex<HashMap<u128, i32>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn register(r: &mut dyn Registrar) {
    for id in GAUNTLETS {
        let key = r.item_key(id);
        r.attach_item_part(key, "deathworm_gauntlet", Arc::new(GauntletPart(id)));
    }
}

pub fn forget_all() {
    TONGUES.lock().unwrap_or_else(|p| p.into_inner()).clear();
    LUNGE.lock().unwrap_or_else(|p| p.into_inner()).clear();
}

pub struct GauntletPart(&'static str);

#[mod_api::horizon_part]
impl ItemPart for GauntletPart {
    /// `getUseDuration`, kept at 20 left each tick: in use as long as it is held.
    fn use_duration(&self, _: &dyn Host, event: &mut UseDurationEvent<'_>) {
        event.duration = 72_000;
    }

    fn use_animation(&self, _: &dyn ClientHost, event: &mut UseAnimationEvent<'_>) {
        *event.animation = UseAnimation::Bow;
    }

    /// `use`: `startUsingItem`.
    fn use_item(&self, _host: HostSide, _event: &mut UseItemEvent<'_>) -> Option<InteractionResult> {
        None
    }

    /// `onUseTick`: a ready tongue (neither out nor coming back) shoots out unless the gauntlet
    /// rests, with the worm's bite; 10 ticks' rest.
    fn on_use_tick(&self, host: HostSide, event: &mut OnUseTickEvent<'_>) {
        let HostSide::Server(host) = host else { return };
        if event.entity.is_some() {
            return;
        }
        let Some(player) = host.players().acting_player() else { return };
        let mut tongues = TONGUES.lock().unwrap_or_else(|p| p.into_inner());
        let tongue = tongues.entry(self.0).or_default();
        if tongue.receded || tongue.launched || player.has_item_cooldown(&*host, self.0).unwrap_or(false) {
            return;
        }
        let _ = player.set_item_cooldown(host, self.0, 10);
        let pe = player.entity();
        if let (Some(level), Some(at)) = (pe.level(&*host), pe.position(&*host)) {
            let _ = level.play_sound(host, "iceandfire:deathworm_attack", at, SoundSource::Players, 1.0, 1.0);
        }
        tongue.receded = false;
        tongue.launched = true;
    }

    /// `releaseUsing`: the gauntlet wears one for each blow its tongue struck.
    fn release_using(&self, host: HostSide, event: &mut ReleaseUsingEvent<'_>) {
        let HostSide::Server(host) = host else { return };
        if event.entity.is_some() {
            return;
        }
        let hits = std::mem::take(&mut TONGUES.lock().unwrap_or_else(|p| p.into_inner()).entry(self.0).or_default().hits);
        if hits == 0 {
            return;
        }
        let Some(player) = host.players().acting_player() else { return };
        let Some(l) = host.living(player.entity()) else { return };
        let main = l.hand_item(&*host, Hand::Main).is_some_and(|s| s.item().id(&*host) == self.0);
        let slot = if main { EquipmentSlot::MainHand } else { EquipmentSlot::OffHand };
        let _ = l.hurt_and_break(host, slot, hits as i32);
    }

    /// `inventoryTick`: the tongue goes out 4 a tick until past 20, then back 4 a tick; at 20
    /// (going and coming) it strikes.
    fn inventory_tick(&self, host: &mut dyn ServerHost, _event: &mut InventoryTickEvent<'_>) {
        let Some(player) = host.players().acting_player() else { return };
        let uuid = player.uuid();
        let lunge = LUNGE.lock().unwrap_or_else(|p| p.into_inner()).get(&uuid).copied().unwrap_or(0);
        let mut next = lunge;
        {
            let mut tongues = TONGUES.lock().unwrap_or_else(|p| p.into_inner());
            let tongue = tongues.entry(self.0).or_default();
            if tongue.receded {
                if next > 0 {
                    next -= 4;
                }
                if next <= 0 {
                    next = 0;
                    tongue.receded = false;
                    tongue.launched = false;
                }
            } else if tongue.launched {
                next += 4;
                if next > 20 {
                    tongue.receded = true;
                }
            }
        }
        if lunge == 20 {
            let hits = strike(host, player);
            TONGUES.lock().unwrap_or_else(|p| p.into_inner()).entry(self.0).or_default().hits += hits;
        }
        LUNGE.lock().unwrap_or_else(|p| p.into_inner()).insert(uuid, next);
    }
}

/// The tongue at its reach: every living thing within 5 (a box) that the player sees in the cone
/// of their look (`d1 > 1 - 0.5 / d0`) takes 3 as the player's blow and is pulled 0.5 towards
/// them. How many it struck.
fn strike(host: &mut dyn ServerHost, player: mod_api::PlayerRef) -> u32 {
    let pe = player.entity();
    let (Some(level), Some(pos), Some([yaw, pitch])) = (pe.level(&*host), pe.position(&*host), pe.rotation(&*host)) else { return 0 };
    let Some(pl) = host.living(pe) else { return 0 };
    let (look, _) = crate::ride::look(yaw, pitch);
    let r = 5.0;
    let mut hits = 0;
    for e in level.entities_in(&*host, [pos[0] - r, pos[1] - r, pos[2] - r], [pos[0] + r, pos[1] + r, pos[2] + r]).unwrap_or_default() {
        if e.id() == pe.id() {
            continue;
        }
        let Some(t) = host.living(e) else { continue };
        let Some(tp) = e.position(&*host) else { continue };
        let d = [tp[0] - pos[0], tp[1] - pos[1], tp[2] - pos[2]];
        let d0 = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
        if d0 < 1.0e-9 {
            continue;
        }
        let d1 = (look[0] * d[0] + look[1] * d[1] + look[2] * d[2]) / d0;
        if d1 > 1.0 - 0.5 / d0 && pl.has_line_of_sight(&*host, e).unwrap_or(false) {
            hits += 1;
            let _ = e.hurt(host, "minecraft:player_attack", 3.0, Some(pe), Some(pe));
            super::knockback(host, t, 0.5, tp[0] - pos[0], tp[2] - pos[2]);
        }
    }
    hits
}
