//! Which application currently has focus, on COSMIC.
//!
//! Wayland gives a client no way to ask "who is focused?", so this asks the
//! compositor's toplevel protocols instead: `ext_foreign_toplevel_list_v1`
//! for the list and each window's `app_id`, and COSMIC's
//! `zcosmic_toplevel_info_v1` for the state that says which one is
//! *activated*. Both are optional — on GNOME, X11 or Windows the query
//! simply answers `None` and every caller falls back to its default.
//!
//! Same shape as [`crate::inject_wayland`]: one connection, created once and
//! kept alive, drained with a roundtrip when someone asks.

use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, event_created_child};
use wayland_protocols::ext::foreign_toplevel_list::v1::client::{
    ext_foreign_toplevel_handle_v1::{self, ExtForeignToplevelHandleV1},
    ext_foreign_toplevel_list_v1::{self, ExtForeignToplevelListV1},
};

use cosmic_toplevel_info::zcosmic_toplevel_handle_v1::{self, ZcosmicToplevelHandleV1};
use cosmic_toplevel_info::zcosmic_toplevel_info_v1::{self, ZcosmicToplevelInfoV1};

/// Bindings for the vendored `protocols/cosmic-toplevel-info-unstable-v1.xml`,
/// generated the way the `wayland-protocols` crate generates its own.
#[allow(non_camel_case_types, non_upper_case_globals, non_snake_case)]
#[allow(clippy::all, missing_docs, unused_imports, dead_code)]
mod cosmic_toplevel_info {
    use wayland_client;
    use wayland_client::protocol::*;
    use wayland_protocols::ext::foreign_toplevel_list::v1::client::*;

    pub mod __interfaces {
        use wayland_client::protocol::__interfaces::*;
        use wayland_protocols::ext::foreign_toplevel_list::v1::client::__interfaces::*;
        wayland_scanner::generate_interfaces!("protocols/cosmic-toplevel-info-unstable-v1.xml");
    }
    use self::__interfaces::*;

    wayland_scanner::generate_client_code!("protocols/cosmic-toplevel-info-unstable-v1.xml");
}

/// `zcosmic_toplevel_handle_v1.state.activated`.
const STATE_ACTIVATED: u32 = 2;

/// How long to wait for the compositor's initial state events, and how often
/// to look. Observed on cosmic-comp: everything is in within ~20 ms.
const SETTLE_TIMEOUT: Duration = Duration::from_millis(200);
const SETTLE_POLL: Duration = Duration::from_millis(5);

/// `app_id` of the focused window, lowercased, or `None` when the desktop
/// does not tell us (or nothing is focused).
pub fn active_app_id() -> Option<String> {
    let mut watcher = watcher()?.lock().ok()?;
    watcher.refresh().ok()?;
    watcher.active_app_id()
}

/// Identity of the focused toplevel on the persistent watcher connection.
pub fn active_window() -> Option<wayland_backend::client::ObjectId> {
    let mut watcher = watcher()?.lock().ok()?;
    watcher.refresh().ok()?;
    watcher
        .state
        .toplevels
        .iter()
        .find(|window| window.activated)?
        .handle
        .as_ref()
        .map(Proxy::id)
}

fn watcher() -> Option<&'static Mutex<Toplevels>> {
    static WATCHER: OnceLock<Option<Mutex<Toplevels>>> = OnceLock::new();
    WATCHER
        .get_or_init(|| match Toplevels::new() {
            Ok(watcher) => Some(Mutex::new(watcher)),
            Err(e) => {
                tracing::debug!("no toplevel information: {e:#}");
                None
            }
        })
        .as_ref()
}

struct Toplevels {
    queue: EventQueue<State>,
    state: State,
}

impl Toplevels {
    fn new() -> Result<Self> {
        let conn = Connection::connect_to_env().context("no Wayland connection")?;
        let mut queue = conn.new_event_queue::<State>();
        let qh = queue.handle();
        conn.display().get_registry(&qh, ());

        let mut state = State::default();
        queue.roundtrip(&mut state).context("Wayland roundtrip")?;
        if state.list.is_none() || state.info.is_none() {
            bail!("compositor exposes no toplevel list with activation state");
        }
        // Second roundtrip: the existing toplevels, and with them the
        // `get_cosmic_toplevel` requests the list dispatcher sends.
        queue.roundtrip(&mut state)?;
        let mut watcher = Self { queue, state };
        watcher.settle()?;
        Ok(watcher)
    }

    /// Drain what the compositor sent since the last query.
    fn refresh(&mut self) -> Result<()> {
        // A window opened since the last call is only reported in full after
        // we requested its COSMIC handle, so settle again.
        self.queue.roundtrip(&mut self.state)?;
        self.settle()
    }

    /// Wait until every window has reported its state.
    ///
    /// cosmic-comp does not answer `get_cosmic_toplevel` inside the same
    /// roundtrip: the initial `state` events come out of its next refresh
    /// cycle, a few milliseconds later. Roundtripping a fixed number of
    /// times returns before they arrive and everything looks unfocused.
    fn settle(&mut self) -> Result<()> {
        let deadline = Instant::now() + SETTLE_TIMEOUT;
        while self.state.toplevels.iter().any(|t| !t.state_seen) {
            if Instant::now() >= deadline {
                // Whatever stayed silent had its chance: stop waiting for it,
                // or every later query would pay the timeout again.
                self.state
                    .toplevels
                    .iter_mut()
                    .for_each(|t| t.state_seen = true);
                break;
            }
            thread::sleep(SETTLE_POLL);
            self.queue.roundtrip(&mut self.state)?;
        }
        Ok(())
    }

    fn active_app_id(&self) -> Option<String> {
        self.state
            .toplevels
            .iter()
            .find(|t| t.activated && !t.app_id.is_empty())
            .map(|t| t.app_id.to_lowercase())
    }
}

#[derive(Default)]
struct Toplevel {
    handle: Option<ExtForeignToplevelHandleV1>,
    cosmic: Option<ZcosmicToplevelHandleV1>,
    app_id: String,
    activated: bool,
    /// The compositor has sent at least one `state` event for this window.
    state_seen: bool,
}

#[derive(Default)]
struct State {
    list: Option<ExtForeignToplevelListV1>,
    info: Option<ZcosmicToplevelInfoV1>,
    toplevels: Vec<Toplevel>,
}

impl Dispatch<wayland_client::protocol::wl_registry::WlRegistry, ()> for State {
    fn event(
        state: &mut Self,
        registry: &wayland_client::protocol::wl_registry::WlRegistry,
        event: wayland_client::protocol::wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wayland_client::protocol::wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "ext_foreign_toplevel_list_v1" => {
                    state.list = Some(registry.bind(name, version.min(1), qh, ()));
                }
                // `get_cosmic_toplevel` — the only way to reach a handle from
                // the ext list — exists since version 2.
                "zcosmic_toplevel_info_v1" if version >= 2 => {
                    state.info = Some(registry.bind(name, version.min(3), qh, ()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<ExtForeignToplevelListV1, ()> for State {
    fn event(
        state: &mut Self,
        _: &ExtForeignToplevelListV1,
        event: ext_foreign_toplevel_list_v1::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let ext_foreign_toplevel_list_v1::Event::Toplevel { toplevel } = event {
            let cosmic = state
                .info
                .as_ref()
                .map(|info| info.get_cosmic_toplevel(&toplevel, qh, ()));
            state.toplevels.push(Toplevel {
                handle: Some(toplevel),
                cosmic,
                ..Default::default()
            });
        }
    }

    event_created_child!(State, ExtForeignToplevelListV1, [
        ext_foreign_toplevel_list_v1::EVT_TOPLEVEL_OPCODE => (ExtForeignToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ExtForeignToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        handle: &ExtForeignToplevelHandleV1,
        event: ext_foreign_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_foreign_toplevel_handle_v1::Event::AppId { app_id } => {
                if let Some(t) = state
                    .toplevels
                    .iter_mut()
                    .find(|t| t.handle.as_ref() == Some(handle))
                {
                    t.app_id = app_id;
                }
            }
            ext_foreign_toplevel_handle_v1::Event::Closed => {
                state
                    .toplevels
                    .retain(|t| t.handle.as_ref() != Some(handle));
            }
            _ => {}
        }
    }
}

impl Dispatch<ZcosmicToplevelInfoV1, ()> for State {
    fn event(
        _: &mut Self,
        _: &ZcosmicToplevelInfoV1,
        _: zcosmic_toplevel_info_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }

    // Only sent by version-1 compositors, which we never bind — but the
    // dispatcher still needs to know how to build the child object.
    event_created_child!(State, ZcosmicToplevelInfoV1, [
        zcosmic_toplevel_info_v1::EVT_TOPLEVEL_OPCODE => (ZcosmicToplevelHandleV1, ()),
    ]);
}

impl Dispatch<ZcosmicToplevelHandleV1, ()> for State {
    fn event(
        state: &mut Self,
        handle: &ZcosmicToplevelHandleV1,
        event: zcosmic_toplevel_handle_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zcosmic_toplevel_handle_v1::Event::State { state: states } = event
            && let Some(t) = state
                .toplevels
                .iter_mut()
                .find(|t| t.cosmic.as_ref() == Some(handle))
        {
            t.activated = has_activated(&states);
            t.state_seen = true;
        }
    }
}

/// The `state` argument is an array of `zcosmic_toplevel_handle_v1.state`
/// values, native-endian.
fn has_activated(states: &[u8]) -> bool {
    let (chunks, _) = states.as_chunks::<4>();
    chunks
        .iter()
        .any(|c| u32::from_ne_bytes(*c) == STATE_ACTIVATED)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Manual check against the running compositor:
    /// `cargo test --no-default-features -- --ignored --nocapture focused`
    /// then compare with the window that had focus.
    #[test]
    #[ignore = "needs a live Wayland session"]
    fn focused_window_is_reported() {
        println!("active app_id: {:?}", active_app_id());
    }

    #[test]
    fn activation_is_read_from_the_state_array() {
        let states: Vec<u8> = [0u32, 2, 4].iter().flat_map(|s| s.to_ne_bytes()).collect();
        assert!(has_activated(&states));
        let without: Vec<u8> = [0u32, 3].iter().flat_map(|s| s.to_ne_bytes()).collect();
        assert!(!has_activated(&without));
        assert!(!has_activated(&[]));
        // A truncated tail is ignored instead of panicking.
        assert!(!has_activated(&[2, 0, 0]));
    }
}
