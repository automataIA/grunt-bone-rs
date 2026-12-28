//! Live preview "pill" for F8 dictation (`ui --live-pill`).
//!
//! Reads `level` / `partial` / `proc` / `final` / `accept` / `error` / `quit`
//! lines on stdin (like `grunt_capture.rs`). In capture mode it takes keyboard
//! focus while streaming partial text. Tab exits with [`ACCEPTED`], Esc with 0.
//! In passive mode it takes focus only after `final` requests confirmation.
//! A passive fallback accepts `final` immediately.
//! `error <message>` shows the message for 6 seconds without taking the keyboard,
//! then exits with 0; stdin EOF does not end it, `quit` does.

/// Exit code meaning "insert the text": Tab in the confirmation pill, or a pill
/// that cannot ask for confirmation at all.
#[allow(dead_code)]
pub const ACCEPTED: i32 = 10;

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq)]
enum PillCmd {
    Level(f32),
    Partial(String),
    Proc,
    Final(String),
    Accept,
    Error(String),
    Quit,
    Eof,
}

/// How long an `error` message stays on screen.
#[cfg(any(target_os = "linux", feature = "ui", test))]
const ERROR_TIME: std::time::Duration = std::time::Duration::from_secs(6);

fn unescape_line(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some(other) => out.push(other),
                None => break,
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_cmd(line: &str) -> Option<PillCmd> {
    let line = line.trim_end_matches(['\r', '\n']);
    let (cmd, rest) = line.split_once(' ').unwrap_or((line, ""));
    match cmd {
        "level" => rest.parse().ok().map(PillCmd::Level),
        "partial" => Some(PillCmd::Partial(unescape_line(rest))),
        "proc" => Some(PillCmd::Proc),
        "final" => Some(PillCmd::Final(unescape_line(rest))),
        "accept" => Some(PillCmd::Accept),
        "error" => Some(PillCmd::Error(unescape_line(rest))),
        "quit" => Some(PillCmd::Quit),
        _ => None,
    }
}

/// Keep the last `max_lines` non-empty lines so long dictation scrolls.
fn tail_lines(text: &str, max_lines: usize) -> String {
    if max_lines == 0 {
        return String::new();
    }
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim_end)
        .filter(|l| !l.trim().is_empty())
        .collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].join("\n")
}

// Linux evdev codes and xkb modifier masks: no xkbcommon needed for two keys.
#[cfg(any(target_os = "linux", test))]
const KEY_ESC: u32 = 1;
#[cfg(any(target_os = "linux", test))]
const KEY_TAB: u32 = 15;
#[cfg(any(target_os = "linux", test))]
const MOD_ALT: u32 = 0x08;
#[cfg(any(target_os = "linux", test))]
const MOD_SUPER: u32 = 0x40;

/// Decides the exit code from keys and stdin, free of Wayland types.
#[cfg(any(target_os = "linux", test))]
#[derive(Default)]
struct Confirm {
    open: bool,
    mods: u32,
    pending: Option<u32>,
    /// Set while an error is on screen: when it goes away.
    error_until: Option<std::time::Instant>,
}

#[cfg(any(target_os = "linux", test))]
impl Confirm {
    fn press(&mut self, key: u32) {
        if !self.open || (key != KEY_TAB && key != KEY_ESC) {
            return;
        }
        let chord = key == KEY_TAB && self.mods & (MOD_ALT | MOD_SUPER) != 0;
        self.pending = (!chord).then_some(key);
    }

    /// Keys act on release, and only if their press was seen while open.
    fn release(&mut self, key: u32) -> Option<i32> {
        if self.pending != Some(key) {
            return None;
        }
        self.pending = None;
        Some(if key == KEY_TAB { ACCEPTED } else { 0 })
    }

    fn leave(&mut self) {
        self.pending = None;
    }

    /// Whether the error replaces the pill: never over a suggestion.
    fn show_error(&mut self, now: std::time::Instant) -> bool {
        if self.open || self.error_until.is_some() {
            return false;
        }
        self.error_until = Some(now + ERROR_TIME);
        true
    }

    fn expired(&self, now: std::time::Instant) -> Option<i32> {
        self.error_until.filter(|&until| now >= until).map(|_| 0)
    }

    fn command(&self, cmd: &PillCmd) -> Option<i32> {
        // The daemon drops stdin right after `error`: EOF must not hide it.
        if self.error_until.is_some() {
            return (*cmd == PillCmd::Quit).then_some(0);
        }
        match cmd {
            PillCmd::Accept if self.open => Some(ACCEPTED),
            PillCmd::Quit | PillCmd::Eof => Some(0),
            _ => None,
        }
    }
}

/// For a pill that cannot ask for confirmation: accept as soon as `final` comes.
fn wait_for_final(rx: &std::sync::mpsc::Receiver<PillCmd>) {
    for cmd in rx.iter() {
        match cmd {
            PillCmd::Final(_) => std::process::exit(ACCEPTED),
            PillCmd::Quit | PillCmd::Eof | PillCmd::Error(_) => return,
            _ => {}
        }
    }
}

fn spawn_stdin_reader() -> std::sync::mpsc::Receiver<PillCmd> {
    let (tx, rx) = std::sync::mpsc::channel::<PillCmd>();
    std::thread::spawn(move || {
        let mut line = String::new();
        loop {
            line.clear();
            if std::io::stdin().read_line(&mut line).unwrap_or(0) == 0 {
                let _ = tx.send(PillCmd::Eof);
                return;
            }
            if let Some(cmd) = parse_cmd(&line)
                && tx.send(cmd).is_err()
            {
                return;
            }
        }
    });
    rx
}

#[cfg(target_os = "linux")]
pub fn run(capture_keys: bool) -> anyhow::Result<()> {
    let rx = spawn_stdin_reader();
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        match wayland_pill::run_wayland(&rx, capture_keys) {
            Ok(()) => return Ok(()),
            Err(e) => {
                tracing::warn!("live pill layer-shell non disponibile ({e:#}); provo il fallback");
            }
        }
    }
    run_without_confirmation(rx, capture_keys)
}

#[cfg(not(target_os = "linux"))]
pub fn run(capture_keys: bool) -> anyhow::Result<()> {
    run_without_confirmation(spawn_stdin_reader(), capture_keys)
}

fn run_without_confirmation(
    rx: std::sync::mpsc::Receiver<PillCmd>,
    capture_keys: bool,
) -> anyhow::Result<()> {
    #[cfg(feature = "ui")]
    {
        let rx = std::rc::Rc::new(rx);
        if let Err(e) = fallback_ui::run_fallback(rx.clone(), capture_keys) {
            tracing::warn!("live pill: finestra di riserva non disponibile ({e:#})");
            if !capture_keys {
                wait_for_final(&rx);
            }
        }
    }
    #[cfg(not(feature = "ui"))]
    {
        tracing::warn!("live pill: nessuna anteprima senza layer shell e feature ui");
        if !capture_keys {
            wait_for_final(&rx);
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
mod wayland_pill {
    use std::os::fd::AsRawFd;
    use std::sync::mpsc::Receiver;
    use std::time::{Duration, Instant};

    use cosmic_text::{Attrs, Buffer, Color, Family, FontSystem, Metrics, Shaping, SwashCache};
    use smithay_client_toolkit::{
        compositor::{CompositorHandler, CompositorState},
        delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_shm,
        output::{OutputHandler, OutputState},
        registry::{ProvidesRegistryState, RegistryState},
        registry_handlers,
        shell::{
            WaylandSurface,
            wlr_layer::{
                Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
                LayerSurfaceConfigure,
            },
        },
        shm::{Shm, ShmHandler, slot::SlotPool},
    };
    use wayland_client::{
        Connection, Dispatch, EventQueue, QueueHandle, WEnum,
        globals::registry_queue_init,
        protocol::{wl_keyboard, wl_output, wl_seat, wl_shm, wl_surface},
    };

    use super::{ACCEPTED, Confirm, PillCmd, tail_lines};

    const WIDTH: u32 = 540;
    const HEIGHT: u32 = 150;
    const MAX_HEIGHT: u32 = 480;
    const LINE_HEIGHT: u32 = 21;
    const BODY_TOP: u32 = 44;
    const BODY_BOTTOM: u32 = 22;
    const ERROR_TEXT: Color = Color::rgb(0xff, 0x8a, 0x80);

    pub(super) fn layer_keyboard_interactivity() -> KeyboardInteractivity {
        KeyboardInteractivity::None
    }

    #[repr(C)]
    struct PollFd {
        fd: i32,
        events: i16,
        revents: i16,
    }

    unsafe extern "C" {
        fn poll(fds: *mut PollFd, nfds: usize, timeout: i32) -> i32;
    }

    fn poll_readable(fd: i32, timeout_ms: i32) -> bool {
        let mut pfd = PollFd {
            fd,
            events: 0x001,
            revents: 0,
        };
        // SAFETY: pfd points to a valid PollFd for the duration of the call.
        let rc = unsafe { poll(&mut pfd, 1, timeout_ms) };
        rc > 0 && (pfd.revents & (0x001 | 0x008 | 0x010 | 0x020)) != 0
    }

    struct PillState {
        registry_state: RegistryState,
        output_state: OutputState,
        shm: Shm,
        pool: SlotPool,
        layer: Option<LayerSurface>,
        keyboard: Option<wl_keyboard::WlKeyboard>,
        confirm: Confirm,
        capture_keys: bool,
        outcome: Option<i32>,
        width: u32,
        height: u32,
        first_configure: bool,
        dirty: bool,
        exit: bool,
        processing: bool,
        live_text: String,
        level: f32,
        font_system: FontSystem,
        swash_cache: SwashCache,
    }

    pub fn run_wayland(rx: &Receiver<PillCmd>, capture_keys: bool) -> anyhow::Result<()> {
        let conn = Connection::connect_to_env()?;
        let (globals, mut event_queue) = registry_queue_init(&conn)?;
        let qh = event_queue.handle();

        let compositor = CompositorState::bind(&globals, &qh)
            .map_err(|e| anyhow::anyhow!("wl_compositor non disponibile: {e}"))?;
        let layer_shell = LayerShell::bind(&globals, &qh)
            .map_err(|e| anyhow::anyhow!("layer shell non disponibile: {e}"))?;
        let shm =
            Shm::bind(&globals, &qh).map_err(|e| anyhow::anyhow!("wl_shm non disponibile: {e}"))?;

        let surface = compositor.create_surface(&qh);
        let layer = layer_shell.create_layer_surface(
            &qh,
            surface,
            Layer::Overlay,
            Some("grunt-bone-live-preview"),
            None,
        );
        layer.set_anchor(Anchor::BOTTOM);
        layer.set_margin(0, 0, 40, 0);
        layer.set_keyboard_interactivity(if capture_keys {
            KeyboardInteractivity::Exclusive
        } else {
            layer_keyboard_interactivity()
        });
        layer.set_exclusive_zone(0);
        layer.set_size(WIDTH, HEIGHT);
        layer.commit();

        let pool = SlotPool::new((WIDTH * HEIGHT * 4) as usize, &shm)
            .map_err(|e| anyhow::anyhow!("creazione SlotPool fallita: {e}"))?;
        let mut state = PillState {
            registry_state: RegistryState::new(&globals),
            output_state: OutputState::new(&globals, &qh),
            shm,
            pool,
            layer: Some(layer),
            keyboard: None,
            confirm: Confirm {
                open: capture_keys,
                ..Default::default()
            },
            capture_keys,
            outcome: None,
            width: WIDTH,
            height: HEIGHT,
            first_configure: true,
            dirty: true,
            exit: false,
            processing: false,
            live_text: String::new(),
            level: 0.0,
            font_system: FontSystem::new(),
            swash_cache: SwashCache::new(),
        };

        // The seat announces its keyboard only after a roundtrip.
        let _seat = globals.bind::<wl_seat::WlSeat, _, _>(&qh, 1..=5, ()).ok();
        event_queue.roundtrip(&mut state)?;

        if capture_keys && state.keyboard.is_none() {
            return Err(anyhow::anyhow!("compositor non ha fornito una tastiera"));
        }

        while !state.exit && state.outcome.is_none() {
            for cmd in rx.try_iter() {
                // First decision wins: `accept` followed by EOF is an accept.
                if let Some(code) = state.confirm.command(&cmd) {
                    state.outcome = Some(code);
                    break;
                }
                if state.confirm.error_until.is_some() {
                    continue;
                }
                match cmd {
                    PillCmd::Error(message) => {
                        if capture_keys {
                            state.confirm.open = false;
                        }
                        if state.confirm.show_error(Instant::now()) {
                            state.live_text = message;
                            state.dirty = true;
                        }
                    }
                    PillCmd::Level(v) => {
                        state.level = v;
                    }
                    PillCmd::Partial(text) if capture_keys || !state.confirm.open => {
                        state.live_text = text;
                        state.dirty = true;
                    }
                    PillCmd::Proc if capture_keys || !state.confirm.open => {
                        state.processing = true;
                        state.dirty = true;
                    }
                    PillCmd::Final(text) if capture_keys => {
                        state.live_text = text;
                        state.processing = false;
                        state.dirty = true;
                    }
                    PillCmd::Final(text) if !state.confirm.open => {
                        state.enter_confirm(text);
                        if state.outcome.is_some() {
                            break;
                        }
                    }
                    _ => {}
                }
            }
            if let Some(code) = state.confirm.expired(Instant::now()) {
                state.outcome.get_or_insert(code);
            }
            if state.exit || state.outcome.is_some() {
                break;
            }

            if state.dirty && !state.first_configure {
                state.dirty = false;
                state.draw(&qh);
            }

            match pump(&conn, &mut event_queue, &mut state) {
                Ok(true) => {}
                Ok(false) => break,
                Err(_) if state.confirm.open || state.confirm.error_until.is_some() => break,
                Err(e) => return Err(e),
            }
        }

        // Losing the surface or the connection while confirming means "discard".
        let code = state.outcome.unwrap_or(0);
        if capture_keys || state.confirm.open || code != 0 {
            // Give the keyboard back before the daemon pastes.
            state.layer = None;
            let _ = event_queue.roundtrip(&mut state);
            std::process::exit(code);
        }
        Ok(())
    }

    /// One round of Wayland I/O; `false` once the connection stops being readable.
    fn pump(
        conn: &Connection,
        event_queue: &mut EventQueue<PillState>,
        state: &mut PillState,
    ) -> anyhow::Result<bool> {
        conn.flush()?;
        event_queue.dispatch_pending(state)?;
        if let Some(guard) = event_queue.prepare_read() {
            let fd = guard.connection_fd().as_raw_fd();
            if poll_readable(fd, 30) {
                if guard.read().is_err() {
                    return Ok(false);
                }
                event_queue.dispatch_pending(state)?;
            }
        } else {
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(true)
    }

    fn layout(fs: &mut FontSystem, width: u32, text: &str) -> Buffer {
        let mut buf = Buffer::new(fs, Metrics::new(15.0, LINE_HEIGHT as f32));
        buf.set_size(fs, Some((width - 56) as f32), None);
        buf.set_text(
            fs,
            text,
            &Attrs::new().family(Family::SansSerif),
            Shaping::Advanced,
        );
        buf.shape_until_scroll(fs, false);
        buf
    }

    fn line_count(fs: &mut FontSystem, width: u32, text: &str) -> usize {
        layout(fs, width, text).layout_runs().count()
    }

    /// Surface height that shows all of `text`, within the pill's limits.
    fn pill_height(fs: &mut FontSystem, width: u32, text: &str) -> u32 {
        let lines = line_count(fs, width, text.trim_end()) as u32;
        (BODY_TOP + BODY_BOTTOM)
            .saturating_add(lines.saturating_mul(LINE_HEIGHT))
            .clamp(HEIGHT, MAX_HEIGHT)
    }

    fn visible_lines(height: u32) -> usize {
        (height.saturating_sub(BODY_TOP + BODY_BOTTOM) / LINE_HEIGHT) as usize
    }

    /// The longest end of `text` that wraps into `max_lines`, marked with "…"
    /// when the beginning is dropped. Cuts between words when it can.
    fn fit_tail(fs: &mut FontSystem, width: u32, text: &str, max_lines: usize) -> String {
        let text = text.trim_end();
        if line_count(fs, width, text) <= max_lines {
            return text.to_string();
        }
        let chars: Vec<usize> = text.char_indices().skip(1).map(|(i, _)| i).collect();
        let words: Vec<usize> = chars
            .iter()
            .copied()
            .filter(|&i| text[..i].ends_with(char::is_whitespace))
            .collect();
        for starts in [words, chars] {
            let first = starts.partition_point(|&i| {
                line_count(fs, width, &format!("…{}", &text[i..])) > max_lines
            });
            if let Some(&i) = starts.get(first) {
                return format!("…{}", &text[i..]);
            }
        }
        "…".to_string()
    }

    impl PillState {
        fn enter_confirm(&mut self, text: String) {
            if self.keyboard.is_none() {
                self.outcome = Some(ACCEPTED);
                return;
            }
            let height = pill_height(&mut self.font_system, self.width, &text);
            self.live_text = text;
            self.confirm.open = true;
            // A new size is drawn at the configure that follows it.
            self.dirty = height == self.height;
            if let Some(layer) = &self.layer {
                layer.set_size(WIDTH, height);
                layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
                layer.commit();
            }
        }

        fn draw(&mut self, _qh: &QueueHandle<Self>) {
            let width = self.width;
            let height = self.height;
            let stride = width as i32 * 4;
            let Ok((buffer, canvas)) = self.pool.create_buffer(
                stride / 4,
                height as i32,
                stride,
                wl_shm::Format::Argb8888,
            ) else {
                return;
            };

            render_frame(
                canvas,
                width,
                height,
                self.processing,
                self.confirm.open,
                self.capture_keys,
                self.confirm.error_until.is_some(),
                &self.live_text,
                &mut self.font_system,
                &mut self.swash_cache,
            );

            if let Some(layer) = &self.layer {
                layer
                    .wl_surface()
                    .damage_buffer(0, 0, width as i32, height as i32);
                buffer.attach_to(layer.wl_surface()).ok();
                layer.commit();
            }
        }
    }

    fn blend_pixel(canvas: &mut [u8], x: i32, y: i32, w: u32, h: u32, color: Color) {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return;
        }
        let a = color.a() as u32;
        if a == 0 {
            return;
        }
        let idx = (y as usize * w as usize + x as usize) * 4;
        for (i, src) in [color.b(), color.g(), color.r()].into_iter().enumerate() {
            let dst = canvas[idx + i] as u32;
            canvas[idx + i] = ((src as u32 * a + dst * (255 - a)) / 255) as u8;
        }
        canvas[idx + 3] = (a + canvas[idx + 3] as u32).min(255) as u8;
    }

    #[allow(clippy::too_many_arguments)]
    fn render_frame(
        canvas: &mut [u8],
        width: u32,
        height: u32,
        processing: bool,
        confirming: bool,
        capture_keys: bool,
        error: bool,
        live_text: &str,
        fs: &mut FontSystem,
        cache: &mut SwashCache,
    ) {
        canvas.fill(0);
        // Draw the rounded card with tiny-skia into a temporary pixmap and
        // convert its premultiplied RGBA bytes to Argb8888 (BGRA in memory).
        if let Some(mut pm) = tiny_skia::Pixmap::new(width, height) {
            let margin = 6.0f32;
            if let Some(rect) = tiny_skia::Rect::from_xywh(
                margin,
                margin,
                width as f32 - margin * 2.0,
                height as f32 - margin * 2.0,
            ) {
                let (x0, y0) = (rect.x(), rect.y());
                let (x1, y1) = (rect.right(), rect.bottom());
                let r = 18.0f32;
                let mut pb = tiny_skia::PathBuilder::new();
                pb.move_to(x0 + r, y0);
                pb.line_to(x1 - r, y0);
                pb.quad_to(x1, y0, x1, y0 + r);
                pb.line_to(x1, y1 - r);
                pb.quad_to(x1, y1, x1 - r, y1);
                pb.line_to(x0 + r, y1);
                pb.quad_to(x0, y1, x0, y1 - r);
                pb.line_to(x0, y0 + r);
                pb.quad_to(x0, y0, x0 + r, y0);
                pb.close();
                if let Some(path) = pb.finish() {
                    let mut paint = tiny_skia::Paint::default();
                    paint.set_color_rgba8(0x1c, 0x1c, 0x1e, 0xf2);
                    paint.anti_alias = true;
                    pm.fill_path(
                        &path,
                        &paint,
                        tiny_skia::FillRule::Winding,
                        tiny_skia::Transform::identity(),
                        None,
                    );
                    let mut stroke_paint = tiny_skia::Paint::default();
                    stroke_paint.set_color_rgba8(0xff, 0xff, 0xff, 0x38);
                    stroke_paint.anti_alias = true;
                    pm.stroke_path(
                        &path,
                        &stroke_paint,
                        &tiny_skia::Stroke {
                            width: 1.0,
                            ..Default::default()
                        },
                        tiny_skia::Transform::identity(),
                        None,
                    );
                }
            }
            for (dst, src) in canvas
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(pm.data().as_chunks::<4>().0.iter())
            {
                // tiny-skia pixels are premultiplied RGBA
                dst[0] = src[2];
                dst[1] = src[1];
                dst[2] = src[0];
                dst[3] = src[3];
            }
        }

        // Status dot (8px) + label.
        let dot_color = if confirming {
            [0x59, 0xc7, 0x34, 0xff] // BGRA for #34c759
        } else if processing {
            [0x00, 0xb3, 0xff, 0xff] // BGRA for #ffb300
        } else {
            [0x35, 0x39, 0xe5, 0xff] // BGRA for #e53935
        };
        // An error has no dot and no label: nothing is listening.
        for y in (22..30usize).filter(|_| !error) {
            for x in 26..34usize {
                let idx = (y * width as usize + x) * 4;
                canvas[idx..idx + 4].copy_from_slice(&dot_color);
            }
        }

        let label = if error {
            "".into()
        } else if confirming {
            if capture_keys {
                rust_i18n::t!("pill.capture_hint")
            } else {
                rust_i18n::t!("pill.confirm_hint")
            }
        } else if processing {
            rust_i18n::t!("grunt.stage.processing")
        } else {
            rust_i18n::t!("grunt.stage.listening")
        };
        let mut label_buf = Buffer::new(fs, Metrics::new(13.0, 16.0));
        label_buf.set_size(fs, Some((width - 60) as f32), Some(22.0));
        label_buf.set_text(
            fs,
            label.as_ref(),
            &Attrs::new().family(Family::SansSerif),
            Shaping::Advanced,
        );
        label_buf.shape_until_scroll(fs, false);
        for run in label_buf.layout_runs() {
            for glyph in run.glyphs.iter() {
                let pg = glyph.physical((44.0, 19.0), 1.0);
                cache.with_pixels(
                    fs,
                    pg.cache_key,
                    Color::rgba(0xc8, 0xc8, 0xd0, 0xff),
                    |x, y, c| {
                        blend_pixel(
                            canvas,
                            pg.x + x,
                            run.line_y as i32 + pg.y + y,
                            width,
                            height,
                            c,
                        )
                    },
                );
            }
        }

        // Main text: the error, the final suggestion, the last lines of the
        // partial, or the placeholder.
        let is_placeholder = !confirming && !error && live_text.trim().is_empty();
        let body = if confirming || error {
            live_text.to_string()
        } else if is_placeholder {
            rust_i18n::t!("grunt.speak_placeholder").to_string()
        } else {
            tail_lines(live_text, 3)
        };
        let body = fit_tail(fs, width, &body, visible_lines(height));
        let text_color = if error {
            ERROR_TEXT
        } else if is_placeholder {
            Color::rgba(0x9e, 0x9e, 0xa8, 0xff)
        } else {
            Color::rgba(0xf2, 0xf2, 0xf5, 0xff)
        };
        let buf = layout(fs, width, &body);
        for run in buf.layout_runs() {
            for glyph in run.glyphs.iter() {
                let pg = glyph.physical((0.0, 0.0), 1.0);
                cache.with_pixels(fs, pg.cache_key, text_color, |x, y, c| {
                    blend_pixel(
                        canvas,
                        pg.x + x + 24,
                        run.line_y as i32 + pg.y + y + BODY_TOP as i32,
                        width,
                        height,
                        c,
                    )
                });
            }
        }
    }

    impl CompositorHandler for PillState {
        fn scale_factor_changed(
            &mut self,
            _: &Connection,
            _: &QueueHandle<Self>,
            _: &wl_surface::WlSurface,
            _: i32,
        ) {
        }

        fn transform_changed(
            &mut self,
            _: &Connection,
            _: &QueueHandle<Self>,
            _: &wl_surface::WlSurface,
            _: wl_output::Transform,
        ) {
        }

        fn frame(
            &mut self,
            _: &Connection,
            qh: &QueueHandle<Self>,
            _: &wl_surface::WlSurface,
            _: u32,
        ) {
            if !self.first_configure {
                self.dirty = false;
                self.draw(qh);
            }
        }

        fn surface_enter(
            &mut self,
            _: &Connection,
            _: &QueueHandle<Self>,
            _: &wl_surface::WlSurface,
            _: &wl_output::WlOutput,
        ) {
        }

        fn surface_leave(
            &mut self,
            _: &Connection,
            _: &QueueHandle<Self>,
            _: &wl_surface::WlSurface,
            _: &wl_output::WlOutput,
        ) {
        }
    }

    impl OutputHandler for PillState {
        fn output_state(&mut self) -> &mut OutputState {
            &mut self.output_state
        }

        fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}

        fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {
        }

        fn output_destroyed(
            &mut self,
            _: &Connection,
            _: &QueueHandle<Self>,
            _: wl_output::WlOutput,
        ) {
        }
    }

    impl LayerShellHandler for PillState {
        fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
            self.exit = true;
        }

        fn configure(
            &mut self,
            _: &Connection,
            qh: &QueueHandle<Self>,
            _: &LayerSurface,
            configure: LayerSurfaceConfigure,
            _: u32,
        ) {
            self.width = if configure.new_size.0 == 0 {
                WIDTH
            } else {
                configure.new_size.0
            };
            self.height = if configure.new_size.1 == 0 {
                HEIGHT
            } else {
                configure.new_size.1
            };
            if self.first_configure {
                self.first_configure = false;
                self.dirty = false;
                self.draw(qh);
            } else {
                self.dirty = true;
            }
        }
    }

    impl ShmHandler for PillState {
        fn shm_state(&mut self) -> &mut Shm {
            &mut self.shm
        }
    }

    delegate_compositor!(PillState);
    delegate_output!(PillState);
    delegate_shm!(PillState);
    delegate_layer!(PillState);
    delegate_registry!(PillState);

    impl ProvidesRegistryState for PillState {
        fn registry(&mut self) -> &mut RegistryState {
            &mut self.registry_state
        }
        registry_handlers![OutputState];
    }

    impl Dispatch<wl_seat::WlSeat, ()> for PillState {
        fn event(
            state: &mut Self,
            seat: &wl_seat::WlSeat,
            event: wl_seat::Event,
            _: &(),
            _: &Connection,
            qh: &QueueHandle<Self>,
        ) {
            let wl_seat::Event::Capabilities {
                capabilities: WEnum::Value(capabilities),
            } = event
            else {
                return;
            };
            if capabilities.contains(wl_seat::Capability::Keyboard) {
                if state.keyboard.is_none() {
                    state.keyboard = Some(seat.get_keyboard(qh, ()));
                }
            } else {
                state.keyboard = None;
                state.confirm.leave();
            }
        }
    }

    impl Dispatch<wl_keyboard::WlKeyboard, ()> for PillState {
        fn event(
            state: &mut Self,
            _: &wl_keyboard::WlKeyboard,
            event: wl_keyboard::Event,
            _: &(),
            _: &Connection,
            _: &QueueHandle<Self>,
        ) {
            match event {
                wl_keyboard::Event::Key {
                    key,
                    state: WEnum::Value(key_state),
                    ..
                } => match key_state {
                    wl_keyboard::KeyState::Pressed => state.confirm.press(key),
                    wl_keyboard::KeyState::Released => {
                        if let Some(code) = state.confirm.release(key) {
                            state.outcome.get_or_insert(code);
                        }
                    }
                    _ => {}
                },
                wl_keyboard::Event::Modifiers {
                    mods_depressed,
                    mods_latched,
                    ..
                } => state.confirm.mods = mods_depressed | mods_latched,
                wl_keyboard::Event::Leave { .. } => state.confirm.leave(),
                _ => {}
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn keyboard_interactivity_is_none() {
            assert_eq!(layer_keyboard_interactivity(), KeyboardInteractivity::None);
        }

        #[test]
        fn height_grows_with_text_up_to_the_maximum() {
            let mut fs = FontSystem::new();
            let short = pill_height(&mut fs, WIDTH, "ciao");
            let medium = pill_height(&mut fs, WIDTH, &"riga\n".repeat(10));
            let long = pill_height(&mut fs, WIDTH, &"parola ".repeat(2000));
            assert_eq!(short, HEIGHT);
            assert_eq!(medium, BODY_TOP + BODY_BOTTOM + 10 * LINE_HEIGHT);
            assert_eq!(long, MAX_HEIGHT);
            assert_eq!(visible_lines(short), 4);
            assert_eq!(visible_lines(medium), 10);
            assert_eq!(visible_lines(long), 19);
        }

        #[test]
        fn overflow_keeps_the_last_lines_behind_an_ellipsis() {
            let mut fs = FontSystem::new();
            assert_eq!(fit_tail(&mut fs, WIDTH, "ciao mondo", 4), "ciao mondo");
            for text in [
                format!("inizio {}fine", "parola ".repeat(500)),
                format!("inizio{}fine", "x".repeat(3000)),
            ] {
                let shown = fit_tail(&mut fs, WIDTH, &text, 4);
                assert!(shown.starts_with('…'), "{shown}");
                assert!(shown.ends_with("fine"), "{shown}");
                assert!(!shown.contains("inizio"));
                assert!(line_count(&mut fs, WIDTH, &shown) <= 4);
            }
        }

        #[test]
        fn render_frame_handles_every_state() {
            let mut fs = FontSystem::new();
            let mut cache = SwashCache::new();
            let long = "κόσμε Привіт 🦀 ".repeat(400);
            for text in ["", "ciao", long.as_str()] {
                for (confirming, error) in [(false, false), (true, false), (false, true)] {
                    let height = pill_height(&mut fs, WIDTH, text);
                    let mut canvas = vec![0u8; (WIDTH * height * 4) as usize];
                    render_frame(
                        &mut canvas,
                        WIDTH,
                        height,
                        false,
                        confirming,
                        false,
                        error,
                        text,
                        &mut fs,
                        &mut cache,
                    );
                    // Red pixels (BGRA): the listening dot or the error text.
                    let dot = (22 * WIDTH as usize + 26) * 4;
                    assert_eq!(
                        canvas[dot + 3] == 0xff && canvas[dot + 2] == 0xe5,
                        !confirming && !error
                    );
                    if error && !text.is_empty() {
                        assert!(canvas.chunks(4).any(|p| p == [0x80, 0x8a, 0xff, 0xff]));
                    }
                }
            }
        }
    }
}

#[cfg(feature = "ui")]
mod fallback_ui {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::mpsc;
    use std::time::Instant;

    use eframe::egui;

    use super::{ACCEPTED, ERROR_TIME, PillCmd, tail_lines};

    pub fn run_fallback(rx: Rc<mpsc::Receiver<PillCmd>>, capture_keys: bool) -> anyhow::Result<()> {
        let accepted = Rc::new(Cell::new(false));
        let app_accepted = accepted.clone();
        let viewport = egui::ViewportBuilder::default()
            .with_inner_size([540.0, 150.0])
            .with_decorations(false)
            .with_transparent(true)
            .with_resizable(false)
            .with_window_level(egui::WindowLevel::AlwaysOnTop)
            .with_active(capture_keys)
            .with_title("grunt-bone-live-preview")
            .with_app_id(crate::ui_common::APP_ID)
            .with_icon(crate::ui_common::window_icon());
        let options = eframe::NativeOptions {
            viewport,
            renderer: eframe::Renderer::Glow,
            // Return after closing, so that the exit code can be set.
            run_and_return: true,
            ..Default::default()
        };
        eframe::run_native(
            "grunt-bone-live-preview",
            options,
            Box::new(move |_cc| {
                Ok(Box::new(FallbackApp {
                    rx,
                    text: String::new(),
                    proc: false,
                    error: None,
                    quit: false,
                    accepted: app_accepted,
                    capture_keys,
                }))
            }),
        )
        .map_err(|e| anyhow::anyhow!("{e}"))?;
        if accepted.get() {
            std::process::exit(ACCEPTED);
        }
        Ok(())
    }

    struct FallbackApp {
        rx: Rc<mpsc::Receiver<PillCmd>>,
        text: String,
        proc: bool,
        /// Message on screen and when it goes away.
        error: Option<(String, Instant)>,
        quit: bool,
        accepted: Rc<Cell<bool>>,
        capture_keys: bool,
    }

    impl eframe::App for FallbackApp {
        fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            if self.capture_keys {
                let (tab, esc) = ctx.input(|input| {
                    let bare = !input.modifiers.alt
                        && !input.modifiers.ctrl
                        && !input.modifiers.shift
                        && !input.modifiers.command;
                    (
                        bare && input.key_pressed(egui::Key::Tab),
                        input.key_pressed(egui::Key::Escape),
                    )
                });
                if self.error.is_none() && tab && !self.quit {
                    self.accepted.set(true);
                    self.quit = true;
                } else if self.error.is_none() && esc {
                    self.quit = true;
                }
            }
            for cmd in self.rx.try_iter() {
                // An error stays until `quit` or its time is up, EOF or not.
                if self.error.is_some() {
                    self.quit |= cmd == PillCmd::Quit;
                    continue;
                }
                match cmd {
                    PillCmd::Error(m) => self.error = Some((m, Instant::now() + ERROR_TIME)),
                    PillCmd::Level(_) => {}
                    PillCmd::Partial(t) => self.text = t,
                    PillCmd::Proc => self.proc = true,
                    PillCmd::Final(t) if self.capture_keys => self.text = t,
                    PillCmd::Final(_) => {
                        self.accepted.set(true);
                        self.quit = true;
                        break;
                    }
                    PillCmd::Accept => {}
                    PillCmd::Quit | PillCmd::Eof => self.quit = true,
                }
            }
            if let Some((_, until)) = &self.error {
                self.quit |= Instant::now() >= *until;
            }
            if self.quit {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(40));
        }

        fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
            egui::CentralPanel::default()
                .frame(
                    egui::Frame::default()
                        .fill(egui::Color32::from_rgba_premultiplied(28, 28, 30, 242))
                        .corner_radius(18.0),
                )
                .show(ui, |ui| {
                    if let Some((message, _)) = &self.error {
                        let red = egui::Color32::from_rgb(0xff, 0x8a, 0x80);
                        ui.label(egui::RichText::new(message).color(red));
                        return;
                    }
                    let label = if self.proc {
                        rust_i18n::t!("grunt.stage.processing")
                    } else {
                        rust_i18n::t!("grunt.stage.listening")
                    };
                    ui.label(
                        egui::RichText::new(label.as_ref())
                            .small()
                            .color(egui::Color32::LIGHT_GRAY),
                    );
                    ui.label(
                        egui::RichText::new(tail_lines(&self.text, 3)).color(egui::Color32::WHITE),
                    );
                    if self.capture_keys {
                        ui.label(
                            egui::RichText::new(rust_i18n::t!("pill.capture_hint").as_ref())
                                .small()
                                .color(egui::Color32::LIGHT_GRAY),
                        );
                    }
                });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescape_handles_newlines_and_backslashes() {
        assert_eq!(unescape_line(r"ciao\nmondo\\"), "ciao\nmondo\\");
        assert_eq!(unescape_line(r"a\tb"), "atb");
        assert_eq!(unescape_line("finale\\"), "finale");
    }

    #[test]
    fn parse_line_commands() {
        assert_eq!(
            parse_cmd("partial ciao\\nmondo\n"),
            Some(PillCmd::Partial("ciao\nmondo".into()))
        );
        assert_eq!(parse_cmd("proc\r\n"), Some(PillCmd::Proc));
        assert_eq!(parse_cmd("quit\n"), Some(PillCmd::Quit));
        assert_eq!(parse_cmd("level 0.25"), Some(PillCmd::Level(0.25)));
        assert_eq!(
            parse_cmd("final ciao\\nmondo\n"),
            Some(PillCmd::Final("ciao\nmondo".into()))
        );
        assert_eq!(parse_cmd("accept\n"), Some(PillCmd::Accept));
        assert_eq!(
            parse_cmd("error riga uno\\ndue\n"),
            Some(PillCmd::Error("riga uno\ndue".into()))
        );
        assert_eq!(parse_cmd("unknown x"), None);
    }

    #[test]
    fn tail_lines_keeps_last_non_empty_lines() {
        assert_eq!(tail_lines("", 3), "");
        assert_eq!(tail_lines("una sola", 3), "una sola");
        assert_eq!(tail_lines("r1\nr2\nr3\nr4\nr5\nr6", 3), "r4\nr5\nr6");
        assert_eq!(tail_lines("r1\n\nr2\n\nr3\n", 2), "r2\nr3");
        assert_eq!(tail_lines("a\nb", 0), "");
        assert_eq!(tail_lines("κόσμε\nПривіт\n🦀 fine", 2), "Привіт\n🦀 fine");
    }

    fn open() -> Confirm {
        Confirm {
            open: true,
            ..Default::default()
        }
    }

    #[test]
    fn keys_act_on_release_of_a_seen_press() {
        for (key, code) in [(KEY_TAB, ACCEPTED), (KEY_ESC, 0)] {
            let mut c = open();
            assert_eq!(c.release(key), None);
            c.press(key);
            assert_eq!(c.release(key), Some(code));
        }
        // Press seen before confirmation opened.
        let mut c = Confirm::default();
        c.press(KEY_TAB);
        c.open = true;
        assert_eq!(c.release(KEY_TAB), None);
        // Other keys neither act nor cancel the pending one.
        c.press(KEY_TAB);
        c.press(30);
        assert_eq!(c.release(30), None);
        assert_eq!(c.release(KEY_TAB), Some(ACCEPTED));
    }

    #[test]
    fn modifiers_and_leave() {
        const SHIFT: u32 = 0x01;
        const CTRL: u32 = 0x04;
        for (mods, expected) in [
            (SHIFT, Some(ACCEPTED)),
            (CTRL, Some(ACCEPTED)),
            (MOD_ALT, None),
            (MOD_SUPER, None),
        ] {
            let mut c = open();
            c.mods = mods;
            c.press(KEY_TAB);
            assert_eq!(c.release(KEY_TAB), expected, "mods {mods:#x}");
        }
        let mut c = open();
        c.press(KEY_TAB);
        c.leave();
        assert_eq!(c.release(KEY_TAB), None);
    }

    #[test]
    fn accept_then_eof_is_accepted() {
        let exit = |c: &Confirm, cmds: &[PillCmd]| cmds.iter().find_map(|cmd| c.command(cmd));
        let cmds = [PillCmd::Accept, PillCmd::Eof];
        assert_eq!(exit(&open(), &cmds), Some(ACCEPTED));
        // Ignored outside confirmation.
        assert_eq!(exit(&Confirm::default(), &cmds), Some(0));
        assert_eq!(exit(&open(), &[PillCmd::Quit, PillCmd::Accept]), Some(0));
    }

    #[test]
    fn error_survives_eof_until_quit_or_timeout() {
        let now = std::time::Instant::now();
        let mut c = Confirm::default();
        assert_eq!(c.expired(now + ERROR_TIME), None);
        assert!(c.show_error(now));
        for cmd in [
            PillCmd::Eof,
            PillCmd::Accept,
            PillCmd::Final("testo".into()),
            PillCmd::Error("altro".into()),
        ] {
            assert_eq!(c.command(&cmd), None, "{cmd:?}");
        }
        assert!(!c.show_error(now + ERROR_TIME));
        assert_eq!(c.command(&PillCmd::Quit), Some(0));
        let almost = ERROR_TIME - std::time::Duration::from_millis(1);
        assert_eq!(c.expired(now + almost), None);
        assert_eq!(c.expired(now + ERROR_TIME), Some(0));
        // Tab cannot accept: the error never takes the keyboard.
        c.press(KEY_TAB);
        assert_eq!(c.release(KEY_TAB), None);
    }

    #[test]
    fn error_after_final_is_ignored() {
        let mut c = open();
        assert!(!c.show_error(std::time::Instant::now()));
        assert_eq!(c.command(&PillCmd::Eof), Some(0));
        assert_eq!(c.command(&PillCmd::Accept), Some(ACCEPTED));
    }
}
