//! "My Grunts" / "History" list window (feature `ui`): saved voice
//! notes or recent dictation transcripts, newest first, each with its
//! date, a Copy button and a two-click delete. Opened from the tray
//! menu as `grunt-bone-rs ui --grunts` / `ui --history`.

use anyhow::Result;
use gpui::{
    AppContext, Application, Bounds, Context, IntoElement, ParentElement, Render, SharedString,
    Styled, TitlebarOptions, Window, WindowBounds, WindowOptions, div, px, size,
};
use gpui_component::button::{Button, ButtonVariants};
use gpui_component::scroll::ScrollableElement;
use gpui_component::{ActiveTheme, IconName, Root, Theme, h_flex, v_flex};

use std::time::Duration;

use crate::config;
use crate::grunts;
use crate::history;
use crate::ts;

/// Which store this window lists.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Grunts,
    History,
}

impl Kind {
    fn title(self) -> SharedString {
        match self {
            Kind::Grunts => ts!("list.grunts.title"),
            Kind::History => ts!("list.history.title"),
        }
    }

    /// Rows as (text, created) pairs, newest first.
    fn load(self) -> Result<Vec<(String, String)>> {
        Ok(match self {
            Kind::Grunts => grunts::load()?
                .grunts
                .into_iter()
                .map(|g| (g.text, g.created))
                .collect(),
            Kind::History => history::load()?
                .entries
                .into_iter()
                .map(|e| (e.text, e.created))
                .collect(),
        })
    }

    fn remove(self, index: usize) -> Result<()> {
        match self {
            Kind::Grunts => grunts::remove(index),
            Kind::History => history::remove(index),
        }
    }

    fn empty_hint(self, config: &config::Config) -> SharedString {
        match self {
            Kind::Grunts => ts!("list.grunts.empty", hotkey = config.hotkey_grunt),
            Kind::History => ts!("list.history.empty", hotkey = config.hotkey),
        }
    }
}

pub fn run(kind: Kind) -> Result<()> {
    crate::ui::force_x11_under_wsl();
    let app = Application::new().with_assets(crate::ui::Assets);
    app.run(move |cx| {
        gpui_component::init(cx);
        let bounds = Bounds::centered(None, size(px(440.0), px(560.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(kind.title()),
                ..Default::default()
            }),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            // Match gpui-component colors to the OS theme (light/dark) at startup.
            Theme::sync_system_appearance(Some(&mut *window), cx);
            let view = cx.new(|cx| ListView::new(kind, &mut *window, cx));
            cx.new(|cx| Root::new(view, window, cx))
        })
        .expect("failed to open list window");
        cx.activate(true);
    });
    Ok(())
}

struct ListView {
    kind: Kind,
    /// (text, created) rows, newest first.
    rows: Vec<(String, String)>,
    status: SharedString,
    /// Index whose ✕ was clicked once; the next click really deletes.
    confirm_delete: Option<usize>,
    /// For the empty-state hint (actual configured hotkeys).
    config: config::Config,
}

impl ListView {
    fn new(kind: Kind, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (rows, status) = match kind.load() {
            Ok(rows) => (rows, SharedString::default()),
            Err(e) => (
                Vec::new(),
                ts!("list.load_failed", error = format!("{e:#}")),
            ),
        };
        let config = config::load().unwrap_or_default();
        // The daemon (and the capture window) are separate processes that
        // append to the store. Re-read from disk when the window regains
        // focus, and poll every second so it also updates live while it
        // stays open in the background — no need to close and reopen it.
        cx.observe_window_activation(window, |this, window, cx| {
            if window.is_window_active() {
                this.refresh(cx);
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                // Stop the timer once the window/view is gone.
                if this.update(cx, |this, cx| this.refresh(cx)).is_err() {
                    return;
                }
            }
        })
        .detach();
        Self {
            kind,
            rows,
            status,
            confirm_delete: None,
            config,
        }
    }

    /// Re-read the store from disk and update the list only if it changed.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        match self.kind.load() {
            Ok(rows) => {
                if rows != self.rows {
                    self.rows = rows;
                    self.confirm_delete = None;
                    cx.notify();
                }
            }
            Err(e) => self.status = ts!("list.refresh_failed", error = format!("{e:#}")),
        }
    }

    fn delete(&mut self, index: usize, cx: &mut Context<Self>) {
        match self.kind.remove(index) {
            Ok(()) => {
                if index < self.rows.len() {
                    self.rows.remove(index);
                }
            }
            Err(e) => self.status = ts!("list.delete_failed", error = format!("{e:#}")),
        }
        self.confirm_delete = None;
        cx.notify();
    }

    fn copy(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some((text, _)) = self.rows.get(index) else {
            return;
        };
        self.status = match arboard::Clipboard::new().and_then(|mut c| c.set_text(text)) {
            Ok(()) => ts!("list.copied"),
            Err(e) => ts!("list.copy_failed", error = format!("{e}")),
        };
        self.confirm_delete = None;
        cx.notify();
    }
}

impl Render for ListView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = v_flex().gap_3();
        if self.rows.is_empty() {
            list = list.child(
                div()
                    .text_sm()
                    .opacity(0.6)
                    .child(self.kind.empty_hint(&self.config)),
            );
        }
        for (i, (text, created)) in self.rows.iter().enumerate() {
            let confirming = self.confirm_delete == Some(i);
            let delete_btn = if confirming {
                Button::new(("delete", i))
                    .danger()
                    .label(ts!("list.delete_confirm"))
                    .on_click(cx.listener(move |this, _, _, cx| this.delete(i, cx)))
            } else {
                Button::new(("delete", i))
                    .ghost()
                    .icon(IconName::Close)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.confirm_delete = Some(i);
                        this.status = SharedString::default();
                        cx.notify();
                    }))
            };
            let card = h_flex()
                .items_start()
                .gap_2()
                .p_3()
                .rounded(px(10.0))
                .bg(cx.theme().secondary)
                // Left: actions stacked (✕ on top, copy icon below),
                // fixed width — independent of the text length, so a long
                // note never shifts the buttons.
                .child(
                    v_flex().gap_1().items_start().child(delete_btn).child(
                        Button::new(("copy", i))
                            .ghost()
                            .icon(IconName::Copy)
                            .on_click(cx.listener(move |this, _, _, cx| this.copy(i, cx))),
                    ),
                )
                // Right: text + date. min_w(0) lets the flex item shrink
                // below its content width, so the text wraps automatically.
                .child(
                    v_flex()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_1()
                        .child(div().text_sm().child(SharedString::from(text.clone())))
                        .child(
                            div()
                                .text_xs()
                                .opacity(0.55)
                                .child(SharedString::from(grunts::display_date(created))),
                        ),
                );
            list = list.child(card);
        }

        v_flex()
            .size_full()
            .p_4()
            .gap_3()
            .bg(cx.theme().background)
            .child(div().text_xl().child(self.kind.title()))
            .child(div().text_sm().child(self.status.clone()))
            .child(div().flex_1().child(list).overflow_y_scrollbar())
    }
}
