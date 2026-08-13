//! Grunt capture window (feature `ui`).
//!
//! Spawned by the daemon as `grunt-bone-rs ui --grunt` while the grunt
//! hotkey is held. Driven by line commands on stdin: `level` / `partial`
//! / `proc` / `final` / `quit`. Shows the live transcription while
//! recording; once the final text arrives it becomes editable with
//! Cancel/Save, and Save appends the note to the grunts store.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::Result;
use gpui::{
    AppContext, Application, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement,
    IntoElement, KeyDownEvent, ParentElement, Render, SharedString, Styled, Window,
    WindowBackgroundAppearance, WindowBounds, WindowKind, WindowOptions, div, px, size,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::input::{Input, InputState};
use gpui_component::{Root, h_flex, v_flex};

use crate::grunts;
use crate::ts;

/// Waveform bars while listening.
const BAR_COUNT: usize = 14;

enum Cmd {
    Level(f32),
    Partial(String),
    Proc,
    Final(String),
    Quit,
    /// Daemon dropped our stdin. Quit unless the note is under review —
    /// a review window outlives the pipe (a new capture may replace it).
    Eof,
}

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

fn parse_cmd(line: &str) -> Option<Cmd> {
    let line = line.trim_end_matches(['\r', '\n']);
    let (cmd, rest) = line.split_once(' ').unwrap_or((line, ""));
    match cmd {
        "level" => rest.parse().ok().map(Cmd::Level),
        "partial" => Some(Cmd::Partial(unescape_line(rest))),
        "proc" => Some(Cmd::Proc),
        "final" => Some(Cmd::Final(unescape_line(rest))),
        "quit" => Some(Cmd::Quit),
        _ => None,
    }
}

pub fn run() -> Result<()> {
    crate::ui::force_x11_under_wsl();

    // Blocking stdin reader; commands are drained by a polling task in
    // the GPUI app.
    let (tx, rx) = mpsc::channel::<Cmd>();
    std::thread::spawn(move || {
        let mut line = String::new();
        loop {
            line.clear();
            if std::io::stdin().read_line(&mut line).unwrap_or(0) == 0 {
                let _ = tx.send(Cmd::Eof);
                return;
            }
            if let Some(cmd) = parse_cmd(&line)
                && tx.send(cmd).is_err()
            {
                return;
            }
        }
    });

    let app = Application::new().with_assets(crate::ui::Assets);
    app.run(move |cx| {
        gpui_component::init(cx);
        let bounds = Bounds::centered(None, size(px(420.0), px(340.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            kind: WindowKind::PopUp,
            focus: true,
            is_resizable: false,
            is_minimizable: false,
            window_background: WindowBackgroundAppearance::Transparent,
            ..Default::default()
        };
        // Smuggle the inner view out of the open_window closure so the
        // polling task below can drive it.
        let view_slot: Rc<RefCell<Option<Entity<CaptureView>>>> = Rc::default();
        let slot = Rc::clone(&view_slot);
        let window = cx
            .open_window(options, |window, cx| {
                let view = cx.new(|cx| CaptureView::new(window, cx));
                *slot.borrow_mut() = Some(view.clone());
                cx.new(|cx| Root::new(view, window, cx))
            })
            .expect("failed to open grunt capture window");
        let view = view_slot.borrow().clone().expect("view created above");
        cx.activate(true);

        cx.spawn(async move |cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(33))
                    .await;
                let mut cmds = Vec::new();
                while let Ok(cmd) = rx.try_recv() {
                    cmds.push(cmd);
                }
                let quit = window.update(cx, |_, win, cx| {
                    view.update(cx, |view, cx| {
                        let mut quit = false;
                        for cmd in cmds {
                            quit |= view.apply(cmd, win, cx);
                        }
                        view.tick(cx);
                        quit || view.closed
                    })
                });
                match quit {
                    Ok(true) => {
                        cx.update(|cx| cx.quit()).ok();
                        return;
                    }
                    Ok(false) => {}
                    Err(_) => return, // window gone
                }
            }
        })
        .detach();
    });
    Ok(())
}

enum Stage {
    /// Recording: live text + waveform.
    Listening,
    /// Hotkey released, final transcription in flight.
    Processing,
    /// Final text shown in an editable input with Cancel/Save.
    Review,
}

struct CaptureView {
    stage: Stage,
    live_text: SharedString,
    levels: VecDeque<f32>,
    started: Instant,
    elapsed: SharedString,
    input: Option<Entity<InputState>>,
    status: SharedString,
    focus_handle: FocusHandle,
    /// Set by Cancel/Save; the polling task quits the app.
    closed: bool,
    /// First Esc in review only arms the discard; the second one closes.
    esc_armed: bool,
    /// Configured dictation hotkey, shown in the review hint.
    dictate_hotkey: String,
}

impl CaptureView {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle);
        Self {
            stage: Stage::Listening,
            live_text: SharedString::default(),
            levels: VecDeque::from(vec![0.0; BAR_COUNT]),
            started: Instant::now(),
            elapsed: "00:00".into(),
            input: None,
            status: SharedString::default(),
            focus_handle,
            closed: false,
            esc_armed: false,
            dictate_hotkey: crate::config::load().unwrap_or_default().hotkey,
        }
    }

    /// Handle one daemon command; true means "quit the app".
    fn apply(&mut self, cmd: Cmd, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match cmd {
            Cmd::Level(level) => {
                self.levels.pop_front();
                self.levels.push_back(level);
            }
            Cmd::Partial(text) => self.live_text = text.into(),
            Cmd::Proc => self.stage = Stage::Processing,
            Cmd::Final(text) => {
                self.stage = Stage::Review;
                let input = cx.new(|cx| {
                    InputState::new(window, cx)
                        .auto_grow(3, 8)
                        .default_value(text)
                });
                window.focus(&input.focus_handle(cx));
                self.input = Some(input);
            }
            Cmd::Quit => return true,
            Cmd::Eof => return !matches!(self.stage, Stage::Review),
        }
        cx.notify();
        false
    }

    /// Keep the timer ticking while recording.
    fn tick(&mut self, cx: &mut Context<Self>) {
        if matches!(self.stage, Stage::Listening) {
            let secs = self.started.elapsed().as_secs();
            let elapsed = format!("{:02}:{:02}", secs / 60, secs % 60);
            if self.elapsed.as_ref() != elapsed {
                self.elapsed = elapsed.into();
                cx.notify();
            }
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(input) = &self.input else {
            return;
        };
        let text = input.read(cx).value().trim().to_string();
        if text.is_empty() {
            self.closed = true;
            return;
        }
        match grunts::add(&text) {
            Ok(()) => self.closed = true,
            Err(e) => {
                self.status = ts!("grunt.save_failed", error = format!("{e:#}"));
                cx.notify();
            }
        }
    }
}

impl Render for CaptureView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Same status colors as the tray badge: red = recording,
        // amber = transcribing (green = done, review).
        let accent = gpui::rgb(0xe53935);
        let (dot, title) = match self.stage {
            Stage::Listening => (accent, ts!("grunt.stage.listening")),
            Stage::Processing => (gpui::rgb(0xffb300), ts!("grunt.stage.processing")),
            Stage::Review => (gpui::rgb(0x66bb6a), ts!("grunt.stage.review")),
        };

        let header = h_flex()
            .items_center()
            .gap_2()
            .child(div().size(px(8.0)).rounded_full().bg(dot))
            .child(
                div()
                    .text_xs()
                    .text_color(gpui::rgba(0xffffffaa))
                    .child(title),
            )
            .child(div().flex_1())
            .child(
                div()
                    .px_2()
                    .py_0p5()
                    .rounded(px(6.0))
                    .bg(gpui::rgba(0xffffff14))
                    .text_xs()
                    .text_color(gpui::rgba(0xffffffcc))
                    .child(self.elapsed.clone()),
            );

        let body: gpui::AnyElement = match self.stage {
            Stage::Review => {
                let input = self.input.as_ref().expect("review stage has an input");
                Input::new(input).into_any_element()
            }
            _ => {
                let text = if self.live_text.is_empty() {
                    ts!("grunt.speak_placeholder")
                } else {
                    self.live_text.clone()
                };
                div()
                    .flex_1()
                    .text_lg()
                    .text_center()
                    .text_color(if self.live_text.is_empty() {
                        gpui::rgba(0xffffff55)
                    } else {
                        gpui::rgba(0xffffffee)
                    })
                    .child(text)
                    .into_any_element()
            }
        };

        let footer: gpui::AnyElement = match self.stage {
            Stage::Review => h_flex()
                .gap_2()
                .justify_end()
                .child(
                    Button::new("cancel")
                        .label(ts!("grunt.cancel"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.closed = true;
                            cx.notify();
                        })),
                )
                .child(
                    Button::new("save")
                        .primary()
                        .label(ts!("grunt.save"))
                        .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                )
                .into_any_element(),
            _ => {
                // Live waveform: recent mic levels as bars.
                let mut bars = h_flex().h(px(36.0)).gap_1().items_center().justify_center();
                for level in &self.levels {
                    let h = 4.0 + (level * 9.0).min(1.0) * 32.0;
                    bars = bars.child(div().w(px(4.0)).h(px(h)).rounded_full().bg(accent));
                }
                bars.into_any_element()
            }
        };

        let hint: SharedString = match self.stage {
            Stage::Listening => {
                ts!("grunt.hint.listening")
            }
            Stage::Processing => ts!("grunt.hint.processing"),
            Stage::Review => ts!("grunt.hint.review", hotkey = self.dictate_hotkey),
        };

        v_flex()
            .size_full()
            .p_4()
            .gap_3()
            .rounded(px(18.0))
            .bg(gpui::rgba(0x1c1c1ef2))
            .border_1()
            .border_color(gpui::rgba(0xffffff22))
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key != "escape" {
                    return;
                }
                // In review a first Esc could throw away a long note by
                // accident: arm the discard and ask for a second press.
                let has_text = matches!(this.stage, Stage::Review)
                    && this
                        .input
                        .as_ref()
                        .is_some_and(|i| !i.read(cx).value().trim().is_empty());
                if has_text && !this.esc_armed {
                    this.esc_armed = true;
                    this.status = ts!("grunt.discard_confirm");
                } else {
                    this.closed = true;
                }
                cx.notify();
            }))
            .child(header)
            .child(body)
            .child(footer)
            .child(
                div()
                    .text_xs()
                    .text_center()
                    .text_color(gpui::rgba(0xffffff55))
                    .child(hint),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(gpui::rgb(0xef5350))
                    .child(self.status.clone()),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unescape_roundtrips_newlines_and_backslashes() {
        assert_eq!(unescape_line("a\\nb"), "a\nb");
        assert_eq!(unescape_line("a\\\\nb"), "a\\nb");
        assert_eq!(unescape_line("plain"), "plain");
    }

    #[test]
    fn parse_recognizes_all_commands() {
        assert!(matches!(parse_cmd("level 0.42"), Some(Cmd::Level(_))));
        assert!(matches!(parse_cmd("partial hello"), Some(Cmd::Partial(_))));
        assert!(matches!(parse_cmd("proc"), Some(Cmd::Proc)));
        assert!(matches!(parse_cmd("final hi there"), Some(Cmd::Final(_))));
        assert!(matches!(parse_cmd("quit"), Some(Cmd::Quit)));
        assert!(parse_cmd("bogus 1").is_none());
    }
}
