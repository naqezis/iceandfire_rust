//! A rider's controls (`IafKeybindRegistry`, `ClientEvents.onPlayerTick` and
//! `MessageDragonControl`): the client reads its movement keys and Ice and Fire's dragon keys
//! (breath on R, bite on V, descend on X) while its player rides, and sends them to the server
//! whenever they change, where the ridden dragon steers by them.
//!
//! They go as a payload of their own because the game tells the server a player's movement
//! keys (`player_input`) only for a LAN guest, and never Ice and Fire's own keys.
use crate::ride::{self, input};
use mod_api::{ClientHost, KeyRegistration, PayloadId, Registrar, ToServer, VarInt};
use std::sync::{Mutex, OnceLock};

/// The mod's id, which owns its key mappings.
const MOD: &str = crate::MOD_ID;
/// Ice and Fire's dragon keys: (id, default key, label translation key, flag).
const KEYS: [(&str, &str, &str, i32); 3] = [
    ("dragon_fire_attack", "key.keyboard.r", "key.dragon_fireAttack", input::BREATH),
    // Ice and Fire's G is 26.3's Quick Actions, whose screen would drop every key: V instead.
    ("dragon_strike", "key.keyboard.v", "key.dragon_strike", input::BITE),
    ("dragon_down", "key.keyboard.x", "key.dragon_down", input::DOWN),
];
/// Vanilla's movement mappings and the flag each sets.
const MOVEMENT: [(&str, i32); 7] = [
    ("key.forward", input::FORWARD),
    ("key.back", input::BACKWARD),
    ("key.left", input::LEFT),
    ("key.right", input::RIGHT),
    ("key.jump", input::JUMP),
    ("key.sneak", input::SNEAK),
    ("key.sprint", input::SPRINT),
];

static TOKEN: OnceLock<ToServer<VarInt>> = OnceLock::new();
/// The keys the server was last told.
static SENT: Mutex<Option<i32>> = Mutex::new(None);

pub fn disconnect() {
    *SENT.lock().unwrap_or_else(|p| p.into_inner()) = None;
}

/// At load: the dragon keys on Options > Controls, and the payload that carries a rider's keys.
pub fn register(r: &mut dyn Registrar) {
    for (id, key, label, _) in KEYS {
        r.register_key_mapping(KeyRegistration::new(id, key).label(label));
    }
    let token = r.payload_handlers().registrar("1").play_to_server_typed::<VarInt>(
        PayloadId("iceandfire:rider_keys".into()),
        |keys, cx| {
            let player = cx.player().map_err(|e| format!("{e:?}"))?;
            ride::player_input(player.uuid(), keys.0);
            Ok(())
        },
    );
    let _ = TOKEN.set(token);
}

/// Each client tick: the keys the local player holds, sent when they change.
pub fn client_tick(host: &mut dyn ClientHost) {
    if host.local_player().is_none() {
        return;
    }
    let mut keys = 0;
    // Sent whether or not it rides (the client can't read its vehicle): the server only
    // steers by a rider's keys, and a change is a few bytes, as vanilla's own `PlayerInput`.
    if host.playing() {
        for (name, flag) in MOVEMENT {
            if host.mapping(name).ok().flatten().is_some_and(|m| m.down) {
                keys |= flag;
            }
        }
        for (id, _, _, flag) in KEYS {
            if host.is_down(MOD, id) {
                keys |= flag;
            }
        }
    }
    let mut sent = SENT.lock().unwrap_or_else(|p| p.into_inner());
    if Some(keys) != *sent
        && let Some(token) = TOKEN.get()
        && token.send(host, &VarInt(keys)).is_ok()
    {
        *sent = Some(keys);
    }
}
