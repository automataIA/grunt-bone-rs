//! Streaming inline dictation through the Wayland input-method API.
//!
//! Draft text is sent as preedit in the text field that was active when the
//! draft began. During recording, the input method handles Tab and Escape.

use std::io::ErrorKind;
use std::os::fd::AsFd;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::backend::WaylandError;
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, WEnum};
use wayland_protocols_misc::zwp_input_method_v2::client::{
    zwp_input_method_keyboard_grab_v2::ZwpInputMethodKeyboardGrabV2,
    zwp_input_method_manager_v2::ZwpInputMethodManagerV2,
    zwp_input_method_v2::{self, ZwpInputMethodV2},
};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

const MAX_PREEDIT_BYTES: usize = 3_900;
const HEARTBEAT: Duration = Duration::from_millis(50);
const KEY_TAB: u32 = 15;
const KEY_ESC: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CaptureKey {
    Confirm,
    Cancel,
}

#[derive(Default)]
struct State {
    seat: Option<wl_seat::WlSeat>,
    input_method_manager: Option<ZwpInputMethodManagerV2>,
    virtual_keyboard_manager: Option<ZwpVirtualKeyboardManagerV1>,
    input_method: Option<ZwpInputMethodV2>,
    keyboard_grab: Option<ZwpInputMethodKeyboardGrabV2>,
    virtual_keyboard: Option<ZwpVirtualKeyboardV1>,
    active: bool,
    done_serial: u32,
    hint: u32,
    purpose: u32,
    activation_pending: bool,
    unavailable: bool,
    activation_count: u32,
    draft_activation: Option<u32>,
    draft_invalid: bool,
    preedit_visible: bool,
    last_preview: Option<String>,
    capture_key: Option<CaptureKey>,
    consumed_key: Option<u32>,
    shortcut_modifiers: u32,
}

impl State {
    fn sensitive(&self) -> bool {
        self.hint & 0x40 != 0 || self.hint & 0x80 != 0 || matches!(self.purpose, 8 | 9)
    }

    fn draft_field_active(&self) -> bool {
        self.draft_activation == Some(self.activation_count)
            && self.active
            && !self.activation_pending
            && !self.sensitive()
    }

    fn clear_preedit(&mut self) {
        if self.preedit_visible
            && self.draft_field_active()
            && let Some(method) = &self.input_method
        {
            method.set_preedit_string(String::new(), 0, 0);
            method.commit(self.done_serial);
        }
        self.preedit_visible = false;
        self.last_preview = None;
    }

    fn release_keyboard(&mut self) {
        if let Some(grab) = self.keyboard_grab.take() {
            grab.release();
        }
        self.consumed_key = None;
        self.capture_key = None;
        self.shortcut_modifiers = 0;
    }
}

pub struct Session {
    connection: Connection,
    queue: EventQueue<State>,
    state: State,
}

impl Session {
    pub fn connect() -> Result<Self> {
        let connection = Connection::connect_to_env().context("cannot connect to Wayland")?;
        let mut queue = connection.new_event_queue();
        let qh = queue.handle();
        let mut state = State::default();
        connection.display().get_registry(&qh, ());
        queue
            .roundtrip(&mut state)
            .context("cannot enumerate Wayland globals")?;
        let seat = state.seat.as_ref().context("Wayland seat is unavailable")?;
        let manager = state
            .input_method_manager
            .as_ref()
            .context("Wayland input method is unavailable")?;

        // COSMIC needs an input method registered when the application enables its
        // text field. Idle registration does not create a keyboard grab.
        state.input_method = Some(manager.get_input_method(seat, &qh, ()));
        queue
            .roundtrip(&mut state)
            .context("cannot register Wayland input method")?;
        anyhow::ensure!(!state.unavailable, "Wayland input method is already in use");
        tracing::info!("inline input method registered");
        Ok(Self {
            connection,
            queue,
            state,
        })
    }

    pub fn dispatch_idle(&mut self) -> Result<()> {
        self.poll(Instant::now() + Duration::from_millis(2))?;
        anyhow::ensure!(
            !self.state.unavailable,
            "Wayland input method is unavailable"
        );
        Ok(())
    }

    /// Capture the currently active, non-sensitive text field for this draft.
    pub fn begin(&mut self) -> Result<bool> {
        self.dispatch_idle()?;
        let state = &mut self.state;
        if state.unavailable || !state.active || state.activation_pending || state.sensitive() {
            return Ok(false);
        }
        state.draft_activation = Some(state.activation_count);
        state.draft_invalid = false;
        state.preedit_visible = false;
        state.last_preview = None;
        state.capture_key = None;
        if let (Some(method), Some(seat), Some(manager)) = (
            state.input_method.as_ref(),
            state.seat.as_ref(),
            state.virtual_keyboard_manager.as_ref(),
        ) {
            if state.virtual_keyboard.is_none() {
                state.virtual_keyboard =
                    Some(manager.create_virtual_keyboard(seat, &self.queue.handle(), ()));
            }
            state.keyboard_grab = Some(method.grab_keyboard(&self.queue.handle(), ()));
            self.connection
                .flush()
                .context("cannot start capture keyboard grab")?;
        }
        Ok(true)
    }

    /// Return a plain Tab/Esc captured during the active take, if any.
    pub fn take_capture_key(&mut self) -> Option<CaptureKey> {
        self.state.capture_key.take()
    }

    /// Stop intercepting keys while preserving the active text composition.
    pub fn end_capture(&mut self) -> Result<()> {
        self.state.release_keyboard();
        self.connection
            .flush()
            .context("cannot release capture keyboard grab")?;
        Ok(())
    }

    /// Update the preedit at the captured field, placing the caret after the text.
    pub fn preview(&mut self, text: &str) -> Result<bool> {
        if text.len() > MAX_PREEDIT_BYTES || text.contains('\0') {
            return Ok(false);
        }
        self.dispatch_idle()?;
        if !self.state.draft_field_active() || self.state.draft_invalid {
            return Ok(false);
        }
        if self.state.last_preview.as_deref().unwrap_or_default() == text {
            return Ok(true);
        }
        let method = self.state.input_method.as_ref().unwrap();
        let caret: i32 = text.len().try_into().unwrap();
        method.set_preedit_string(text.to_owned(), caret, caret);
        method.commit(self.state.done_serial);
        let first = !self.state.preedit_visible && !text.is_empty();
        self.state.preedit_visible = !text.is_empty();
        self.state.last_preview = self.state.preedit_visible.then(|| text.to_owned());
        self.connection
            .flush()
            .context("cannot update inline preedit")?;
        if first {
            tracing::info!("first inline preview sent");
        } else {
            tracing::debug!("inline preview updated");
        }
        Ok(true)
    }

    /// Commit the final transcript and clear the preedit in one input-method batch.
    pub fn finish(&mut self, text: &str) -> Result<bool> {
        self.dispatch_idle()?;
        if !self.state.draft_field_active()
            || self.state.draft_invalid
            || text.is_empty()
            || text.len() > MAX_PREEDIT_BYTES
            || text.contains('\0')
        {
            self.clear_draft()?;
            return Ok(false);
        }
        let method = self.state.input_method.as_ref().unwrap();
        method.set_preedit_string(String::new(), 0, 0);
        method.commit_string(text.to_owned());
        method.commit(self.state.done_serial);
        self.state.release_keyboard();
        self.state.abandon_draft();
        self.connection
            .flush()
            .context("cannot commit inline transcript")?;
        Ok(true)
    }

    /// Clear a visible composition only while its original activation is active.
    pub fn cancel(&mut self) -> Result<()> {
        self.dispatch_idle()?;
        self.clear_draft()
    }

    fn clear_draft(&mut self) -> Result<()> {
        self.state.release_keyboard();
        self.state.clear_preedit();
        self.state.abandon_draft();
        self.connection
            .flush()
            .context("cannot cancel inline draft")?;
        Ok(())
    }

    fn poll(&mut self, deadline: Instant) -> Result<bool> {
        poll_once(&self.connection, &mut self.queue, &mut self.state, deadline)
    }
}

impl State {
    fn abandon_draft(&mut self) {
        self.draft_activation = None;
        self.draft_invalid = false;
        self.preedit_visible = false;
        self.last_preview = None;
    }
}

fn poll_once(
    connection: &Connection,
    queue: &mut EventQueue<State>,
    state: &mut State,
    deadline: Instant,
) -> Result<bool> {
    queue
        .dispatch_pending(state)
        .context("cannot dispatch Wayland events")?;
    let Some(guard) = queue.prepare_read() else {
        return Ok(true);
    };
    connection
        .flush()
        .context("cannot flush Wayland requests")?;
    let remaining = deadline.saturating_duration_since(Instant::now());
    if remaining.is_zero() {
        return Ok(false);
    }
    let timeout = remaining.min(HEARTBEAT);
    let timeout = Timespec {
        tv_sec: timeout.as_secs().try_into().unwrap_or(i64::MAX),
        tv_nsec: timeout.subsec_nanos().into(),
    };
    let mut fds = [PollFd::new(connection, PollFlags::IN)];
    let ready = poll(&mut fds, Some(&timeout)).context("cannot wait for Wayland events")?;
    if ready == 0 {
        return Ok(Instant::now() < deadline);
    }
    match guard.read() {
        Ok(_) => {}
        // A readable socket can contain only backend housekeeping (delete_id).
        Err(WaylandError::Io(e)) if e.kind() == ErrorKind::WouldBlock => {}
        Err(e) => return Err(e).context("cannot read Wayland events"),
    }
    queue
        .dispatch_pending(state)
        .context("cannot dispatch Wayland events")?;
    Ok(true)
}

impl Dispatch<wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_seat" if state.seat.is_none() => {
                    state.seat = Some(registry.bind(name, version.min(7), qh, ()))
                }
                "zwp_input_method_manager_v2" => {
                    state.input_method_manager = Some(registry.bind(name, 1, qh, ()))
                }
                "zwp_virtual_keyboard_manager_v1" => {
                    state.virtual_keyboard_manager = Some(registry.bind(name, 1, qh, ()))
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for State {
    fn event(
        _: &mut Self,
        _: &wl_seat::WlSeat,
        _: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpInputMethodManagerV2, ()> for State {
    fn event(
        _: &mut Self,
        _: &ZwpInputMethodManagerV2,
        _: <ZwpInputMethodManagerV2 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpVirtualKeyboardManagerV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ZwpVirtualKeyboardManagerV1,
        _: <ZwpVirtualKeyboardManagerV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpVirtualKeyboardV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ZwpVirtualKeyboardV1,
        _: <ZwpVirtualKeyboardV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ZwpInputMethodKeyboardGrabV2, ()> for State {
    fn event(
        state: &mut Self,
        grab: &ZwpInputMethodKeyboardGrabV2,
        event: <ZwpInputMethodKeyboardGrabV2 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let Some(keyboard) = state.virtual_keyboard.as_ref() else {
            return;
        };
        if state.keyboard_grab.as_ref() != Some(grab) {
            return;
        }
        match event {
            wayland_protocols_misc::zwp_input_method_v2::client::zwp_input_method_keyboard_grab_v2::Event::Keymap { format, fd, size } => {
                keyboard.keymap(format.into(), fd.as_fd(), size);
            }
            wayland_protocols_misc::zwp_input_method_v2::client::zwp_input_method_keyboard_grab_v2::Event::Key { time, key, state: key_state, .. } => {
                let pressed = match key_state {
                    WEnum::Value(wayland_client::protocol::wl_keyboard::KeyState::Pressed) => true,
                    WEnum::Value(wayland_client::protocol::wl_keyboard::KeyState::Released) => false,
                    WEnum::Value(_) | WEnum::Unknown(_) => return,
                };
                if pressed && state.consumed_key.is_none() && state.capture_key.is_none() && state.shortcut_modifiers == 0 {
                    state.capture_key = match key {
                        KEY_TAB => Some(CaptureKey::Confirm),
                        KEY_ESC => Some(CaptureKey::Cancel),
                        _ => None,
                    };
                    if state.capture_key.is_some() {
                        state.consumed_key = Some(key);
                        return;
                    }
                }
                if state.consumed_key == Some(key) {
                    if !pressed {
                        state.consumed_key = None;
                    }
                    return;
                }
                keyboard.key(time, key, if pressed { 1 } else { 0 });
            }
            wayland_protocols_misc::zwp_input_method_v2::client::zwp_input_method_keyboard_grab_v2::Event::Modifiers { mods_depressed, mods_latched, mods_locked, group, .. } => {
                state.shortcut_modifiers = mods_depressed | mods_latched;
                keyboard.modifiers(mods_depressed, mods_latched, mods_locked, group);
            }
            wayland_protocols_misc::zwp_input_method_v2::client::zwp_input_method_keyboard_grab_v2::Event::RepeatInfo { .. } => {}
            _ => {}
        }
    }
}

impl Dispatch<ZwpInputMethodV2, ()> for State {
    fn event(
        state: &mut Self,
        _: &ZwpInputMethodV2,
        event: zwp_input_method_v2::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_input_method_v2::Event::Activate => {
                state.release_keyboard();
                if state.draft_activation.is_some() {
                    state.draft_invalid = true;
                }
                state.activation_pending = true;
                state.activation_count = state.activation_count.wrapping_add(1);
                state.hint = 0;
                state.purpose = 0;
                state.active = true;
            }
            zwp_input_method_v2::Event::Deactivate => {
                state.release_keyboard();
                state.active = false;
                if state.draft_activation.is_some() {
                    state.draft_invalid = true;
                }
            }
            zwp_input_method_v2::Event::ContentType { hint, purpose } => {
                state.hint = hint.into();
                state.purpose = purpose.into();
                if state.sensitive() && state.draft_activation.is_some() {
                    state.release_keyboard();
                    state.draft_invalid = true;
                }
            }
            zwp_input_method_v2::Event::TextChangeCause { cause } => {
                if state.draft_activation.is_some()
                    && !matches!(
                        cause,
                        WEnum::Value(
                            wayland_protocols::wp::text_input::zv3::client::zwp_text_input_v3::ChangeCause::InputMethod
                        )
                    )
                {
                    state.draft_invalid = true;
                }
            }
            zwp_input_method_v2::Event::Done => {
                state.done_serial = state.done_serial.wrapping_add(1);
                state.activation_pending = false;
            }
            zwp_input_method_v2::Event::Unavailable => {
                state.active = false;
                state.unavailable = true;
                if state.draft_activation.is_some() {
                    state.draft_invalid = true;
                }
            }
            // SurroundingText is intentionally discarded, including while idle.
            _ => {}
        }
    }
}
