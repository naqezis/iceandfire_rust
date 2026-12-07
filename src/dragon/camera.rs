//! The camera on a dragon's back (`ClientEvents.onEntityMount`, `onCameraSetup`,
//! `IafKeybindRegistry.dragon_change_view`): getting on one's own dragon turns the camera to
//! third person behind (getting off turns it back), and in third person on a dragon it sits
//! further back by the dragon's size, by one of three views F7 steps through (the fourth,
//! view 0, is the game's own distance). Getting on sets view 2.
//!
//! The client can't read what its player rides, so the server tells it when its player gets on
//! or off their dragon.
use super::client::seen_data;
use mod_api::{CameraType, ClientHost, KeyRegistration, PayloadId, PlayerRef, Registrar, ServerHost, ToClient};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

const MOD: &str = crate::MOD_ID;
const KEY: &str = "dragon_change_view";

static TOKEN: OnceLock<ToClient<String>> = OnceLock::new();
/// The dragon the local player rides, as the server last said.
static RIDING: Mutex<Option<u32>> = Mutex::new(None);
/// A camera change the server's word asks for: true to get on, false to get off.
static REQUEST: Mutex<Option<bool>> = Mutex::new(None);
/// The camera type before getting on, given back when getting off.
static PREVIOUS: Mutex<Option<CameraType>> = Mutex::new(None);
/// The view: 0 the game's distance, 1 to 3 further back.
static VIEW: AtomicU8 = AtomicU8::new(0);
/// How far back each view sits, times the dragon's size (its render size over 3).
const BACK: [f32; 4] = [0.0, 1.2, 3.0, 5.0];

/// At load: the server's word and the F7 key.
pub fn register(r: &mut dyn Registrar) {
    let token = r.payload_handlers().registrar("1").play_to_client_typed::<String>(
        PayloadId("iceandfire:dragon_ride".into()),
        |line, _| {
            let id = line.trim().parse::<i64>().unwrap_or(-1);
            let on = id >= 0;
            *RIDING.lock().unwrap_or_else(|p| p.into_inner()) = on.then_some(id as u32);
            *REQUEST.lock().unwrap_or_else(|p| p.into_inner()) = Some(on);
            Ok(())
        },
    );
    let _ = TOKEN.set(token);
    r.register_key_mapping(KeyRegistration::new(KEY, "key.keyboard.f7").label("key.dragon_change_view"));
}

/// On the server: `player` got on (`Some`) or off their dragon.
pub fn send(host: &mut dyn ServerHost, player: PlayerRef, dragon: Option<u32>) {
    if let Some(token) = TOKEN.get() {
        let line = dragon.map_or_else(|| "-1".to_string(), |d| d.to_string());
        let _ = token.send(host, player, &line);
    }
}

/// Each client tick: the camera turned as asked, and F7.
pub fn client_tick(host: &mut dyn ClientHost) {
    if let Some(on) = REQUEST.lock().unwrap_or_else(|p| p.into_inner()).take() {
        let mut previous = PREVIOUS.lock().unwrap_or_else(|p| p.into_inner());
        if on {
            VIEW.store(2, Ordering::Relaxed);
            *previous = Some(host.camera_type());
            host.set_camera_type(CameraType::ThirdPersonBack);
        } else if let Some(type_) = previous.take() {
            host.set_camera_type(type_);
        }
    }
    while host.consume_click(MOD, KEY) {
        let next = (VIEW.load(Ordering::Relaxed) + 1) % 4;
        VIEW.store(next, Ordering::Relaxed);
    }
}

/// The third-person distance on a dragon: the player's own (4 blocks at normal size) and the
/// view's share of the dragon's size; view 0 keeps the game's.
pub fn distance(entity: &mod_api::client::camera::CameraEntity, distance: &mut f32) {
    let view = VIEW.load(Ordering::Relaxed) as usize;
    if view == 0 {
        return;
    }
    let Some(id) = *RIDING.lock().unwrap_or_else(|p| p.into_inner()) else { return };
    let Some(data) = seen_data(id) else { return };
    let own = entity.living.map_or(4.0, |l| l.scale * l.camera_distance as f32);
    *distance = own + data.render_size() / 3.0 * BACK[view.min(3)];
}
