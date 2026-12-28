//! Keystroke injection on native Wayland via `zwp_virtual_keyboard_v1`.
//!
//! enigo cannot do this on a Wayland session: its `text()` goes through
//! input-method-v2, which apps that are not `text-input-v3` clients silently
//! drop, and its `key()` never emits `modifiers()`, so the compositor sees a
//! bare `v` instead of Ctrl+V. Both failures are silent — enigo also holds an
//! XWayland connection, so it reports success while nothing is pasted.
//!
//! We only ever need Ctrl+V, Ctrl+Shift+V and Return, so the keymap is a
//! hand-written four-key one: no libxkbcommon dependency, and no keycode
//! remapping races with the user's real layout.

use std::io::Write as _;
use std::os::fd::AsFd;
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle};
use wayland_protocols_misc::zwp_virtual_keyboard_v1::client::{
    zwp_virtual_keyboard_manager_v1::ZwpVirtualKeyboardManagerV1,
    zwp_virtual_keyboard_v1::ZwpVirtualKeyboardV1,
};

const KEYMAP: &str = r#"xkb_keymap {
xkb_keycodes "grunt" {
    minimum = 8;
    maximum = 255;
    <RTRN> = 36;
    <LCTL> = 37;
    <LFSH> = 50;
    <AV>   = 55;
};
xkb_types "grunt" {
    type "ONE_LEVEL" {
        modifiers = none;
        level_name[1] = "Any";
    };
};
xkb_compatibility "grunt" {
    interpret Control_L {
        action = SetMods(modifiers=Control);
    };
    interpret Shift_L {
        action = SetMods(modifiers=Shift);
    };
};
xkb_symbols "grunt" {
    key <RTRN> { type = "ONE_LEVEL", [ Return ] };
    key <LCTL> { type = "ONE_LEVEL", [ Control_L ] };
    key <LFSH> { type = "ONE_LEVEL", [ Shift_L ] };
    key <AV>   { type = "ONE_LEVEL", [ v ] };
    modifier_map Control { <LCTL> };
    modifier_map Shift { <LFSH> };
};
};
"#;

/// Keycodes as sent over the wire: xkb keycode minus 8.
const KEY_RETURN: u32 = 28;
const KEY_LEFTCTRL: u32 = 29;
const KEY_LEFTSHIFT: u32 = 42;
const KEY_V: u32 = 47;
/// Bits 0 and 2 of the modifier mask are Shift and Control in the standard
/// xkb real-modifier ordering.
const MOD_SHIFT: u32 = 1 << 0;
const MOD_CONTROL: u32 = 1 << 2;

const PRESSED: u32 = 1;
const RELEASED: u32 = 0;

/// True when this process talks to a Wayland compositor that exposes the
/// virtual keyboard protocol. Answered once; the connection is then reused.
pub fn is_available() -> bool {
    keyboard().is_ok()
}

/// Send the paste shortcut to the focused window, optionally with Shift held.
///
/// Terminals (and readline inside them) read a bare Ctrl+V as `quoted-insert`
/// and swallow the dictation; there the paste shortcut is Ctrl+Shift+V.
pub fn paste_with(shift: bool) -> Result<()> {
    let mods = if shift {
        MOD_CONTROL | MOD_SHIFT
    } else {
        MOD_CONTROL
    };
    // Press the modifier keys as well as announcing the mask: newer
    // cosmic-comp derives the modifier state from key events and drops a
    // bare `modifiers()` request, so the app would see a plain `v`.
    let held: &[u32] = if shift {
        &[KEY_LEFTCTRL, KEY_LEFTSHIFT]
    } else {
        &[KEY_LEFTCTRL]
    };
    with_keyboard(|kb| {
        for &key in held {
            kb.key(key, PRESSED);
        }
        kb.modifiers(mods);
        kb.flush()?;
        thread::sleep(Duration::from_millis(20));
        kb.key(KEY_V, PRESSED);
        kb.flush()?;
        thread::sleep(Duration::from_millis(20));
        kb.key(KEY_V, RELEASED);
        for &key in held.iter().rev() {
            kb.key(key, RELEASED);
        }
        kb.modifiers(0);
        kb.flush()
    })
}

/// Send Return to the focused window.
pub fn press_enter() -> Result<()> {
    with_keyboard(|kb| {
        kb.key(KEY_RETURN, PRESSED);
        kb.flush()?;
        thread::sleep(Duration::from_millis(20));
        kb.key(KEY_RETURN, RELEASED);
        kb.flush()
    })
}

fn with_keyboard(f: impl FnOnce(&mut VirtualKeyboard) -> Result<()>) -> Result<()> {
    let mut guard = keyboard()?.lock().unwrap();
    f(&mut guard)
}

/// The virtual keyboard is created once and kept alive: the compositor only
/// accepts key events after it has compiled the uploaded keymap, so paying
/// that cost per keystroke would race with the first paste.
fn keyboard() -> Result<&'static Mutex<VirtualKeyboard>> {
    static KEYBOARD: OnceLock<Option<Mutex<VirtualKeyboard>>> = OnceLock::new();
    KEYBOARD
        .get_or_init(|| VirtualKeyboard::new().ok().map(Mutex::new))
        .as_ref()
        .context("no Wayland virtual keyboard available")
}

struct VirtualKeyboard {
    queue: EventQueue<State>,
    state: State,
    keyboard: ZwpVirtualKeyboardV1,
    /// Monotonic millisecond stamps; the compositor only needs them ordered.
    time: u32,
}

impl VirtualKeyboard {
    fn new() -> Result<Self> {
        let conn = Connection::connect_to_env().context("no Wayland connection")?;
        let mut queue = conn.new_event_queue::<State>();
        let qh = queue.handle();
        conn.display().get_registry(&qh, ());

        let mut state = State::default();
        queue.roundtrip(&mut state).context("Wayland roundtrip")?;

        let (Some(seat), Some(manager)) = (state.seat.clone(), state.manager.clone()) else {
            bail!("compositor does not expose zwp_virtual_keyboard_manager_v1");
        };
        let keyboard = manager.create_virtual_keyboard(&seat, &qh, ());

        let mut file = memfd::MemfdOptions::default()
            .create("grunt-keymap")
            .context("cannot create keymap memfd")?
            .into_file();
        file.write_all(KEYMAP.as_bytes())
            .and_then(|()| file.write_all(&[0]))
            .and_then(|()| file.flush())
            .context("cannot write keymap")?;
        // Format 1 is xkb_v1; the size must count the trailing NUL.
        keyboard.keymap(1, file.as_fd(), KEYMAP.len() as u32 + 1);
        queue.roundtrip(&mut state).context("keymap rejected")?;

        Ok(Self {
            queue,
            state,
            keyboard,
            time: 0,
        })
    }

    fn key(&mut self, key: u32, pressed: u32) {
        self.time = self.time.wrapping_add(1);
        self.keyboard.key(self.time, key, pressed);
    }

    fn modifiers(&mut self, depressed: u32) {
        self.keyboard.modifiers(depressed, 0, 0, 0);
    }

    fn flush(&mut self) -> Result<()> {
        self.queue
            .roundtrip(&mut self.state)
            .context("Wayland roundtrip")?;
        Ok(())
    }
}

#[derive(Default)]
struct State {
    seat: Option<wl_seat::WlSeat>,
    manager: Option<ZwpVirtualKeyboardManagerV1>,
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
                "wl_seat" => state.seat = Some(registry.bind(name, version.min(7), qh, ())),
                "zwp_virtual_keyboard_manager_v1" => {
                    state.manager = Some(registry.bind(name, 1, qh, ()));
                }
                _ => {}
            }
        }
    }
}

/// The protocols we bind are write-only for our purposes.
macro_rules! ignore_events {
    ($t:ty) => {
        impl Dispatch<$t, ()> for State {
            fn event(
                _: &mut Self,
                _: &$t,
                _: <$t as wayland_client::Proxy>::Event,
                _: &(),
                _: &Connection,
                _: &QueueHandle<Self>,
            ) {
            }
        }
    };
}
ignore_events!(wl_seat::WlSeat);
ignore_events!(ZwpVirtualKeyboardManagerV1);
ignore_events!(ZwpVirtualKeyboardV1);

#[cfg(test)]
mod tests {
    use super::*;

    /// The compositor rejects the whole keymap if a modifier is mapped to a
    /// keycode that was never declared, which would break paste entirely.
    #[test]
    fn keymap_declares_every_mapped_key() {
        for key in ["<RTRN>", "<LCTL>", "<LFSH>", "<AV>"] {
            assert!(
                KEYMAP.contains(&format!("    {key}")),
                "{key} missing from xkb_keycodes"
            );
            assert!(
                KEYMAP.contains(&format!("key {key}")),
                "{key} missing from xkb_symbols"
            );
        }
        assert!(KEYMAP.contains("modifier_map Shift { <LFSH> };"));
        assert!(KEYMAP.contains("modifier_map Control { <LCTL> };"));
        assert!(KEYMAP.contains("interpret Shift_L"));
    }

    #[test]
    fn shift_and_control_are_distinct_bits() {
        assert_eq!(MOD_SHIFT | MOD_CONTROL, 0b101);
    }

    /// Wire keycodes are xkb keycodes minus 8; the pressed modifier keys must
    /// land on the `<LCTL>`/`<LFSH>` entries of the uploaded keymap.
    #[test]
    fn modifier_keycodes_match_keymap() {
        assert!(KEYMAP.contains(&format!("<LCTL> = {};", KEY_LEFTCTRL + 8)));
        assert!(KEYMAP.contains(&format!("<LFSH> = {};", KEY_LEFTSHIFT + 8)));
        assert!(KEYMAP.contains(&format!("<AV>   = {};", KEY_V + 8)));
    }
}
