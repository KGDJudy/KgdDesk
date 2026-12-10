//! Gamepad capture on the controlling side.
//!
//! A background thread drains the events reported by `gilrs` for every
//! controller attached to the local machine and forwards them to the active
//! remote session as platform-neutral [`GamepadEvent`]s (see
//! [`crate::gamepad_ids`]). The controlled side replays them 1:1 through a
//! virtual controller, so no button mapping is applied anywhere.
//!
//! Capture only runs while a session is selected; events are still drained
//! when no session is attached so that re-enabling passthrough never replays a
//! burst of stale input.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use base::message_proto::{AxisState, ButtonState, GamepadEvent};
use hbb_common::log;

use crate::gamepad_ids::{axis, btn};

#[cfg(feature = "flutter")]
use crate::flutter::sessions;

#[cfg(feature = "flutter")]
pub type SessionID = crate::flutter_ffi::SessionID;
#[cfg(not(feature = "flutter"))]
pub type SessionID = String;

/// How long to wait between two polls of the gilrs event queue. Controllers
/// report at most a few hundred events per second, 4 ms is more than enough
/// and keeps the thread close to idle.
const POLL_INTERVAL: Duration = Duration::from_millis(4);

/// Sticks drift slightly around their rest position on many pads. This is the
/// default deadzone (in normalized units) used when the settings page has not
/// stored anything yet.
const DEFAULT_STICK_DEADZONE_PERCENT: f32 = 8.0;

/// Only forward an axis update when it moved at least this many units out of
/// 65536, which cuts the traffic of a noisy stick without being noticeable.
const AXIS_EPSILON: i32 = 96;

static RUNNING: AtomicBool = AtomicBool::new(false);

/// Bumped on every start / stop. A worker only keeps running while its own
/// generation is still current, so a stop immediately followed by a start can
/// never leave two capture loops alive at the same time (both would create
/// their own `gilrs` instance and every event would be forwarded twice).
static GENERATION: AtomicU64 = AtomicU64::new(0);

lazy_static::lazy_static! {
    static ref TARGET_SESSION_ID: Mutex<Option<SessionID>> = Mutex::new(None);
    /// Controllers currently seen by `gilrs`, exposed to the UI so the user can
    /// tell "no pad detected" apart from "pad detected but the peer ignores it".
    static ref PAD_NAMES: Mutex<Vec<(u32, String)>> = Mutex::new(Vec::new());
}

/// Snapshot of one physical controller, used to suppress duplicate events and
/// to release everything when the pad is unplugged.
#[derive(Default, Clone)]
struct PadState {
    buttons: [bool; btn::COUNT],
    axes: [i32; axis::COUNT],
    /// Lowest trigger value seen so far, used to detect whether the trigger
    /// range is `0..=1` or `-1..=1` on this particular backend.
    trigger_rest: [f32; 2],
    trigger_seen: [bool; 2],
}

impl PadState {
    fn new() -> Self {
        let mut s = Self::default();
        // Sticks rest at the center.
        s.axes[axis::LEFT_X as usize] = axis::CENTER;
        s.axes[axis::LEFT_Y as usize] = axis::CENTER;
        s.axes[axis::RIGHT_X as usize] = axis::CENTER;
        s.axes[axis::RIGHT_Y as usize] = axis::CENTER;
        s.trigger_rest = [f32::MAX, f32::MAX];
        s
    }

    fn reset_triggers(&mut self) {
        self.axes[axis::LEFT_TRIGGER as usize] = 0;
        self.axes[axis::RIGHT_TRIGGER as usize] = 0;
    }
}

/// Start the capture thread. Safe to call repeatedly: only the first call
/// spawns the worker.
pub fn start_gamepad_capture() {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;

    let spawned = std::thread::Builder::new()
        .name("gamepad-capture".into())
        .spawn(move || {
            capture_loop(generation);
            // Only clear the flag when this worker is still the current one,
            // otherwise a newer generation already owns the state.
            if GENERATION.load(Ordering::SeqCst) == generation {
                RUNNING.store(false, Ordering::SeqCst);
            }
        })
        .is_ok();

    if !spawned {
        RUNNING.store(false, Ordering::SeqCst);
        log::error!("failed to spawn the gamepad capture thread");
    }
}

fn is_current(generation: u64) -> bool {
    RUNNING.load(Ordering::SeqCst) && GENERATION.load(Ordering::SeqCst) == generation
}

fn capture_loop(generation: u64) {
    let mut gilrs = match gilrs::Gilrs::new() {
        Ok(g) => g,
        Err(e) => {
            log::warn!("gamepad capture unavailable: {}", e);
            return;
        }
    };

    // `gilrs` reports a `Connected` event for pads that were already attached,
    // but those events are only visible from `next_event()`, so drain once and
    // populate the snapshot before the first poll.
    let mut pads: HashMap<usize, PadState> = HashMap::new();
    {
        let mut names = Vec::new();
        for (id, pad) in gilrs.gamepads() {
            names.push((usize::from(id) as u32, pad.name().to_string()));
        }
        names.sort_by_key(|(id, _)| *id);
        log::info!(
            "gamepad capture started, {} controller(s): {:?}",
            names.len(),
            names
        );
        *PAD_NAMES.lock().unwrap() = names;
    }

    while is_current(generation) {
        let target = TARGET_SESSION_ID.lock().ok().and_then(|t| t.clone());
        let mut pending = Vec::with_capacity(8);

        while let Some(ev) = gilrs.next_event() {
            collect(&mut pads, ev, &mut pending);
        }
        refresh_pad_names(&gilrs);

        if let Some(ref session_id) = target {
            for evt in pending {
                dispatch(session_id, evt);
            }
        }

        std::thread::sleep(POLL_INTERVAL);
    }

    // Never leave a button held down on the controlled side.
    if let Some(ref session_id) = TARGET_SESSION_ID.lock().ok().and_then(|t| t.clone()) {
        for evt in release_all(&pads) {
            dispatch(session_id, evt);
        }
    }
    log::info!("gamepad capture stopped");
}

/// Keep the UI-visible controller list in sync (hot plug, Bluetooth pairing).
fn refresh_pad_names(gilrs: &gilrs::Gilrs) {
    let mut names: Vec<(u32, String)> = gilrs
        .gamepads()
        .map(|(id, pad)| (usize::from(id) as u32, pad.name().to_string()))
        .collect();
    names.sort_by_key(|(id, _)| *id);
    if let Ok(mut current) = PAD_NAMES.lock() {
        if *current != names {
            log::info!("gamepad list changed: {:?}", names);
            *current = names;
        }
    }
}

/// Snapshot for the UI: `{"running":bool,"pads":[{"id":0,"name":"..."}]}`.
pub fn status_json() -> String {
    let names = PAD_NAMES
        .lock()
        .map(|g| g.clone())
        .unwrap_or_default();
    let pads: Vec<serde_json::Value> = names
        .iter()
        .map(|(id, name)| serde_json::json!({ "id": id, "name": name }))
        .collect();
    serde_json::json!({
        "running": RUNNING.load(Ordering::SeqCst),
        "pads": pads,
    })
    .to_string()
}

/// Translate one gilrs event into protocol events, updating the pad snapshot.
fn collect(
    pads: &mut HashMap<usize, PadState>,
    ev: gilrs::Event,
    out: &mut Vec<GamepadEvent>,
) {
    let pad_id = usize::from(ev.id) as u32;
    match ev.event {
        gilrs::EventType::Connected => {
            pads.insert(usize::from(ev.id), PadState::new());
            log::info!("gamepad #{} connected", pad_id);
        }
        gilrs::EventType::Disconnected => {
            if let Some(state) = pads.remove(&usize::from(ev.id)) {
                push_all_released(pad_id, &state, out);
            }
            log::info!("gamepad #{} disconnected", pad_id);
        }
        gilrs::EventType::ButtonPressed(code, _) => {
            if let Some(index) = map_button(code) {
                let state = pads.entry(usize::from(ev.id)).or_insert_with(PadState::new);
                set_button(state, pad_id, index, true, out);
            }
        }
        gilrs::EventType::ButtonReleased(code, _) => {
            if let Some(index) = map_button(code) {
                let state = pads.entry(usize::from(ev.id)).or_insert_with(PadState::new);
                set_button(state, pad_id, index, false, out);
            }
        }
        gilrs::EventType::AxisChanged(code, value, _) => {
            let state = pads.entry(usize::from(ev.id)).or_insert_with(PadState::new);
            match code {
                gilrs::Axis::DPadX => set_dpad(state, pad_id, Some(value), None, out),
                gilrs::Axis::DPadY => set_dpad(state, pad_id, None, Some(value), out),
                _ => {
                    if let Some(index) = map_axis(code) {
                        set_axis(state, pad_id, index, value, out);
                    }
                }
            }
        }
        _ => {}
    }
}

/// Translate a button change into at most two protocol events: the button
/// itself, plus the matching trigger axis when a trigger is reported as a
/// plain button.
fn set_button(
    state: &mut PadState,
    pad_id: u32,
    index: u32,
    pressed: bool,
    out: &mut Vec<GamepadEvent>,
) {
    if index as usize >= btn::COUNT {
        return;
    }
    if state.buttons[index as usize] == pressed {
        return;
    }
    state.buttons[index as usize] = pressed;
    out.push(button_event(pad_id, index, pressed));

    // Digital triggers also drive their analog counterpart.
    let trigger = match index {
        btn::LT => Some(axis::LEFT_TRIGGER),
        btn::RT => Some(axis::RIGHT_TRIGGER),
        _ => None,
    };
    if let Some(trigger_axis) = trigger {
        let value = if pressed { axis::TRIGGER_MAX } else { 0 };
        if state.axes[trigger_axis as usize] != value {
            state.axes[trigger_axis as usize] = value;
            out.push(axis_event(pad_id, trigger_axis, value));
        }
    }
}

/// D-pad directions arrive either as buttons (handled in `set_button`) or as a
/// pair of axes. Convert the axis form into the four canonical D-pad buttons.
fn set_dpad(
    state: &mut PadState,
    pad_id: u32,
    x: Option<f32>,
    y: Option<f32>,
    out: &mut Vec<GamepadEvent>,
) {
    const THRESHOLD: f32 = 0.5;
    let mut apply = |state: &mut PadState, index: u32, pressed: bool| {
        if state.buttons[index as usize] != pressed {
            state.buttons[index as usize] = pressed;
            out.push(button_event(pad_id, index, pressed));
        }
    };

    if let Some(v) = x {
        apply(state, btn::DPAD_LEFT, v <= -THRESHOLD);
        apply(state, btn::DPAD_RIGHT, v >= THRESHOLD);
    }
    if let Some(v) = y {
        apply(state, btn::DPAD_UP, v <= -THRESHOLD);
        apply(state, btn::DPAD_DOWN, v >= THRESHOLD);
    }
}

/// Store an axis value (after deadzone / range normalization) and report it
/// only when it actually moved.
fn set_axis(
    state: &mut PadState,
    pad_id: u32,
    index: u32,
    value: f32,
    out: &mut Vec<GamepadEvent>,
) {
    let value = match index {
        axis::LEFT_TRIGGER => normalize_trigger(state, 0, value),
        axis::RIGHT_TRIGGER => normalize_trigger(state, 1, value),
        _ => normalize_stick(value),
    };
    let previous = state.axes[index as usize];
    if (value - previous).abs() < AXIS_EPSILON {
        return;
    }
    state.axes[index as usize] = value;
    out.push(axis_event(pad_id, index, value));
}

/// Sticks are `-1..=1` with a small deadzone around the center.
///
/// The deadzone comes from the settings page (`gamepad-deadzone`, percent of
/// the travel, `0..=30`). It is read on every normalization so changing it
/// applies immediately, without restarting the capture thread.
fn normalize_stick(value: f32) -> i32 {
    let deadzone = stick_deadzone();
    let v = value.clamp(-1.0, 1.0);
    let scaled = if v.abs() < deadzone {
        0.0
    } else {
        // Re-scale the remaining range so the full travel is still reachable.
        let sign = if v < 0.0 { -1.0 } else { 1.0 };
        (v.abs() - deadzone) / (1.0 - deadzone) * sign
    };
    (scaled * i16::MAX as f32) as i32
}

/// Deadzone in normalized units, taken from the user setting.
fn stick_deadzone() -> f32 {
    let percent =
        hbb_common::config::LocalConfig::get_option(base::config::keys::OPTION_GAMEPAD_DEADZONE)
            .parse::<f32>()
            .unwrap_or(DEFAULT_STICK_DEADZONE_PERCENT);
    // Never let a bad value swallow the whole travel.
    (percent.clamp(0.0, 30.0) / 100.0).min(0.5)
}

/// Triggers are reported either as `0..=1` or `-1..=1` depending on the
/// backend. Track the lowest value seen as the released position and map the
/// rest of the travel onto `0..=32767`.
fn normalize_trigger(state: &mut PadState, slot: usize, value: f32) -> i32 {
    let value = value.clamp(-1.0, 1.0);
    if !state.trigger_seen[slot] || value < state.trigger_rest[slot] {
        state.trigger_rest[slot] = value;
        state.trigger_seen[slot] = true;
    }
    let rest = state.trigger_rest[slot];
    let span = 1.0 - rest;
    if span <= f32::EPSILON {
        return if value > rest { axis::TRIGGER_MAX } else { 0 };
    }
    let normalized = ((value - rest) / span).clamp(0.0, 1.0);
    (normalized * axis::TRIGGER_MAX as f32) as i32
}

fn button_event(id: u32, index: u32, pressed: bool) -> GamepadEvent {
    let mut evt = GamepadEvent::new();
    evt.id = id;
    let mut button = ButtonState::new();
    button.index = index;
    button.pressed = pressed;
    evt.set_button(button);
    evt
}

fn axis_event(id: u32, index: u32, value: i32) -> GamepadEvent {
    let mut evt = GamepadEvent::new();
    evt.id = id;
    let mut state = AxisState::new();
    state.index = index;
    state.value = value;
    evt.set_axis(state);
    evt
}

fn push_all_released(id: u32, state: &PadState, out: &mut Vec<GamepadEvent>) {
    for (index, &pressed) in state.buttons.iter().enumerate() {
        if pressed {
            out.push(button_event(id, index as u32, false));
        }
    }
    for index in [axis::LEFT_TRIGGER, axis::RIGHT_TRIGGER] {
        if state.axes[index as usize] != 0 {
            out.push(axis_event(id, index, 0));
        }
    }
}

fn release_all(pads: &HashMap<usize, PadState>) -> Vec<GamepadEvent> {
    let mut out = Vec::new();
    for (&pad, state) in pads {
        push_all_released(pad as u32, state, &mut out);
        for index in [axis::LEFT_X, axis::LEFT_Y, axis::RIGHT_X, axis::RIGHT_Y] {
            out.push(axis_event(pad as u32, index, axis::CENTER));
        }
    }
    out
}

fn map_button(button: gilrs::Button) -> Option<u32> {
    use gilrs::Button;
    Some(match button {
        Button::South => btn::A,
        Button::East => btn::B,
        Button::North => btn::X,
        Button::West => btn::Y,
        // gilrs names the bumper `LeftTrigger` and the analog trigger
        // `LeftTrigger2` (they map to evdev BTN_TL / BTN_TL2).
        Button::LeftTrigger => btn::LB,
        Button::RightTrigger => btn::RB,
        Button::LeftTrigger2 => btn::LT,
        Button::RightTrigger2 => btn::RT,
        Button::Select => btn::BACK,
        Button::Start => btn::START,
        Button::Mode => btn::GUIDE,
        Button::LeftThumb => btn::L3,
        Button::RightThumb => btn::R3,
        Button::DPadUp => btn::DPAD_UP,
        Button::DPadDown => btn::DPAD_DOWN,
        Button::DPadLeft => btn::DPAD_LEFT,
        Button::DPadRight => btn::DPAD_RIGHT,
        Button::C => btn::C,
        Button::Z => btn::Z,
        _ => return None,
    })
}

fn map_axis(ax: gilrs::Axis) -> Option<u32> {
    use gilrs::Axis;
    Some(match ax {
        Axis::LeftStickX => axis::LEFT_X,
        Axis::LeftStickY => axis::LEFT_Y,
        Axis::RightStickX => axis::RIGHT_X,
        Axis::RightStickY => axis::RIGHT_Y,
        Axis::LeftZ => axis::LEFT_TRIGGER,
        Axis::RightZ => axis::RIGHT_TRIGGER,
        _ => return None,
    })
}

/// Forward one event to the target session (UI builds only).
#[cfg(feature = "flutter")]
fn dispatch(session_id: &SessionID, evt: GamepadEvent) {
    if let Some(session) = sessions::get_session_by_session_id(session_id) {
        session.send_gamepad_event(evt);
    }
}

/// Without the UI there is no session to forward to.
#[cfg(not(feature = "flutter"))]
fn dispatch(_session_id: &SessionID, _evt: GamepadEvent) {}

/// Stop the gamepad capture thread.
pub fn stop_gamepad_capture() {
    RUNNING.store(false, Ordering::SeqCst);
    // Invalidate the worker that is currently looping, so an immediate restart
    // cannot end up with two capture threads running side by side.
    GENERATION.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut target) = TARGET_SESSION_ID.lock() {
        *target = None;
    }
    if let Ok(mut pads) = PAD_NAMES.lock() {
        pads.clear();
    }
}

/// Set the session that gamepad events are forwarded to, and start capture.
pub fn set_gamepad_target_session(session_id: SessionID) {
    if let Ok(mut target) = TARGET_SESSION_ID.lock() {
        *target = Some(session_id);
    }
    start_gamepad_capture();
}

/// Whether the capture thread is currently running, used by the UI to show the
/// state of the passthrough switch.
pub fn is_gamepad_capture_running() -> bool {
    RUNNING.load(Ordering::SeqCst)
}
