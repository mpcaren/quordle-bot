#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod bridge;
mod editor;
mod engine;
mod imports;
mod pages;
mod precision;
mod report;
mod review;
mod screenshot;
mod style;
#[cfg(test)]
mod tests;

use editor::Editor;
use engine::*;
use gpui::{prelude::*, *};
use precision::{Timing, duration, trials};
use std::{
    cell::Cell,
    rc::Rc,
    time::{Duration, Instant},
};
use style::*;

#[cfg(target_os = "macos")]
actions!(quordle_bot, [Quit]);

#[derive(PartialEq, Clone, Copy)]
enum Page {
    Game,
    Entry,
    Help,
    Settings,
}

struct QuordleBot {
    focus: FocusHandle,
    page: Page,
    previous: Page,
    report: Option<Report>,
    sample: bool,
    editor: Editor,
    turn: Option<usize>,
    pick: usize,
    board: usize,
    groups_page: usize,
    expanded: Option<(usize, u8)>,
    bot: bool,
    hide: bool,
    copied: bool,
    scroll: ScrollHandle,
    page_start: Instant,
    grid_start: Instant,
    key_time: Instant,
    timing: Timing,
    precision: f32,
    slider: f32,
    track: Rc<Cell<Bounds<Pixels>>>,
    dragging: bool,
    busy: bool,
    scanning: bool,
    connection: Option<Result<(), String>>,
    save_failed: bool,
}

impl QuordleBot {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus);
        let now = Instant::now();
        let precision = precision::load();
        let mut this = Self {
            focus,
            page: Page::Game,
            previous: Page::Game,
            report: None,
            sample: true,
            editor: Editor::default(),
            turn: None,
            pick: 0,
            board: 0,
            groups_page: 0,
            expanded: None,
            bot: false,
            hide: false,
            copied: false,
            scroll: ScrollHandle::new(),
            page_start: now,
            grid_start: now,
            key_time: now,
            timing: Timing::default(),
            precision,
            slider: precision,
            track: Default::default(),
            dragging: false,
            busy: false,
            scanning: false,
            connection: None,
            save_failed: false,
        };
        if let Some(Ok(game)) = bridge::take_inbox() {
            this.import_game(game, cx);
        } else {
            this.start(Puzzle::sample(), cx);
        }
        Self::watch_imports(window, cx);
        this
    }

    fn start(&mut self, puzzle: Puzzle, cx: &mut Context<Self>) {
        self.busy = true;
        self.page_start = Instant::now();
        let timing = self.timing;
        let setting = self.precision;
        let job = cx
            .background_executor()
            .spawn(async move { timing.run(puzzle, setting) });
        cx.spawn(async move |this, cx| {
            let (timing, r) = job.await;
            let _ = this.update(cx, |s, cx| {
                s.report = Some(r);
                s.timing = timing;
                s.busy = false;
                s.copied = false;
                s.bot = false;
                s.hide = false;
                s.review(None);
                s.grid_start = Instant::now();
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn go(&mut self, page: Page) {
        self.dragging = false;
        self.page = page;
        self.page_start = Instant::now();
        self.scroll.set_offset(point(px(0.), px(0.)));
    }

    fn review(&mut self, turn: Option<usize>) {
        self.go(Page::Game);
        self.turn = turn;
        self.pick = 0;
        self.groups_page = 0;
        self.expanded = None;
        self.board = turn
            .and_then(|i| {
                self.report.as_ref().unwrap().turns[i]
                    .before
                    .iter()
                    .enumerate()
                    .max_by_key(|(b, p)| (p.len(), std::cmp::Reverse(*b)))
                    .map(|(b, _)| b)
            })
            .unwrap_or(0);
        if turn.is_some() {
            self.bot = false;
        }
    }

    fn settings(&mut self, page: Page) {
        self.previous = self.page;
        self.slider = self.precision;
        self.go(page);
    }

    fn edit(&mut self, new: bool) {
        self.editor = if new {
            Editor::default()
        } else {
            Editor::from_puzzle(&self.report.as_ref().unwrap().puzzle)
        };
        self.go(Page::Entry);
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = self.editor.puzzle() {
            self.sample = false;
            self.start(p, cx);
        }
    }

    fn apply_setting(&mut self, cx: &mut Context<Self>) {
        self.precision = self.slider;
        self.save_failed = precision::save(self.slider).is_err();
        self.go(self.previous);
        if self.page == Page::Game {
            self.start(self.report.as_ref().unwrap().puzzle.clone(), cx);
        }
    }

    fn drag(&mut self, x: Pixels) {
        let b = self.track.get();
        self.slider = (f32::from(x - b.origin.x) / f32::from(b.size.width).max(1.)).clamp(0., 1.);
    }

    fn on_key(&mut self, e: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let k = &e.keystroke;
        let ctrl = k.modifiers.control || (cfg!(target_os = "macos") && k.modifiers.platform);
        let key = k.key.as_str();
        if ctrl && key == "v" && matches!(self.page, Page::Game | Page::Entry) {
            self.paste(cx);
            return;
        }
        match self.page {
            Page::Entry => {
                let i = self.editor.active;
                match key {
                    "escape" => self.go(Page::Game),
                    "enter" if ctrl || i == 12 => self.submit(cx),
                    "a" if ctrl => self.editor.select(i),
                    "backspace" => self.editor.backspace(),
                    "delete" => {
                        self.editor.fields[i].clear();
                        self.editor.flags[i] = false;
                        self.editor.select(i);
                    }
                    "up" | "left" => self.editor.select(i.saturating_sub(1)),
                    "tab" if k.modifiers.shift => self.editor.select((i + 12) % 13),
                    "tab" | "enter" | "down" | "right" | "space" => {
                        self.editor.select((i + 1) % 13)
                    }
                    _ if !ctrl && !k.modifiers.alt && key.len() == 1 => {
                        self.editor.letter(key.chars().next().unwrap());
                        self.key_time = Instant::now();
                    }
                    _ => return,
                }
            }
            Page::Game => {
                let n = self.report.as_ref().unwrap().turns.len();
                match key {
                    "n" if ctrl => self.edit(true),
                    "escape" => self.review(None),
                    "left" => self.review(self.turn.and_then(|i| i.checked_sub(1))),
                    "right" => self.review(Some(self.turn.map_or(0, |i| (i + 1).min(n - 1)))),
                    _ => {
                        if let Ok(i) = key.parse::<usize>()
                            && (1..=n).contains(&i)
                        {
                            self.review(Some(i - 1));
                        }
                    }
                }
            }
            Page::Help => {
                if key == "escape" {
                    self.go(self.previous);
                }
            }
            Page::Settings => match key {
                "escape" => self.go(self.previous),
                "left" => self.slider = (self.slider - 0.005).max(0.),
                "right" => self.slider = (self.slider + 0.005).min(1.),
                "enter" => self.apply_setting(cx),
                _ => return,
            },
        }
        cx.notify();
    }

    fn header(&self, w: f32, cx: &mut Context<Self>) -> Div {
        let mut bar = row().w(px(w)).justify_between().child(
            row()
                .gap(px(11.))
                .child(robot(36.))
                .child(
                    row()
                        .font_family(if cfg!(windows) {
                            "Segoe UI"
                        } else {
                            ".SystemUIFont"
                        })
                        .child(bold("Quordle", 25., TEXT))
                        .child(bold("Bot", 25., GREEN)),
                )
                .when(self.sample && self.page == Page::Game && !self.busy, |d| {
                    d.child(
                        label(if w < 960. { "Sample" } else { "Sample game" }, 12.5, SUB)
                            .bg(rgb(PANEL))
                            .rounded(px(5.))
                            .px(px(9.))
                            .py(px(4.))
                            .ml(px(5.)),
                    )
                }),
        );
        if !self.busy && matches!(self.page, Page::Entry | Page::Game) {
            bar =
                bar.child(
                    row()
                        .gap(px(if w < 960. { 6. } else { 12. }))
                        .child(
                            action("precision")
                                .px(px(10.))
                                .h(px(36.))
                                .child(icon("tune", 17., SUB))
                                .child(bold("Precision", 14., TEXT))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.settings(Page::Settings);
                                    cx.notify();
                                })),
                        )
                        .child(
                            action("help")
                                .px(px(10.))
                                .h(px(36.))
                                .child(icon("help", 17., SUB))
                                .child(bold(
                                    if w < 990. { "Help" } else { "How it works" },
                                    14.,
                                    TEXT,
                                ))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.settings(Page::Help);
                                    cx.notify();
                                })),
                        )
                        .when(self.page == Page::Game, |d| {
                            d.child(div().h(px(24.)).w(px(1.)).bg(rgb(EDGE)).mx(px(4.)))
                                .child(
                                    button("paste-game", "copy", "Paste", false)
                                        .on_click(cx.listener(|s, _, _, cx| s.paste(cx))),
                                )
                                .child(
                                    button(
                                        "edit",
                                        "edit",
                                        if w < 960. { "Edit" } else { "Edit game" },
                                        false,
                                    )
                                    .on_click(cx.listener(
                                        |s, _, _, cx| {
                                            s.edit(false);
                                            cx.notify();
                                        },
                                    )),
                                )
                                .child(button("new", "plus", "New game", true).on_click(
                                    cx.listener(|s, _, _, cx| {
                                        s.edit(true);
                                        cx.notify();
                                    }),
                                ))
                        }),
                );
        } else if !self.busy {
            bar = bar.child(
                button("return", "back", "Back", false).on_click(cx.listener(|s, _, _, cx| {
                    s.go(s.previous);
                    cx.notify();
                })),
            );
        }
        row()
            .h(px(76.))
            .w_full()
            .justify_center()
            .border_b_1()
            .border_color(rgb(EDGE))
            .child(bar)
    }
}

impl Render for QuordleBot {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let w = (f32::from(viewport.width) - 84.).clamp(820., 1072.);
        let h = f32::from(viewport.height) - 76.;
        let age = self.page_start.elapsed().as_secs_f32();
        if self.busy
            || age < 0.75
            || self.grid_start.elapsed().as_secs_f32() < 0.85
            || self.key_time.elapsed().as_secs_f32() < 0.18
        {
            window.request_animation_frame();
        }
        let mut root = col()
            .size_full()
            .bg(rgb(BG))
            .text_color(rgb(TEXT))
            .font_family(if cfg!(windows) {
                "Segoe UI"
            } else {
                ".SystemUIFont"
            })
            .track_focus(&self.focus)
            .on_drop(cx.listener(|s, paths: &ExternalPaths, _, cx| {
                if !s.busy {
                    s.open_images(paths.paths(), cx);
                }
            }))
            .on_key_down(cx.listener(Self::on_key))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if s.dragging && e.pressed_button == Some(MouseButton::Left) {
                    s.drag(e.position.x);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, _| s.dragging = false),
            )
            .child(self.header(w, cx));
        if self.busy {
            return root.child(
                col()
                    .w_full()
                    .h(px(h))
                    .items_center()
                    .justify_center()
                    .gap(px(16.))
                    .child(robot(54.))
                    .child(bold(
                        if self.scanning {
                            "Reading your screenshot…"
                        } else if self.report.is_none() {
                            "Calibrating analysis…"
                        } else {
                            "Analyzing your game…"
                        },
                        24.,
                        TEXT,
                    ))
                    .child(row().gap(px(6.)).children((0..5).map(|i| {
                        div()
                            .size(px(12.))
                            .rounded(px(2.))
                            .bg(rgb(GREEN))
                            .opacity(0.55 + 0.45 * (age * 7. - i as f32 * 0.85).sin())
                    })))
                    .when(!self.scanning && self.timing.last > 0., |d| {
                        d.child(label(
                            format!(
                                "Estimated time  ·  {}",
                                duration(self.timing.estimate(self.precision))
                            ),
                            14.,
                            SUB,
                        ))
                    }),
            );
        }
        let reveal = ease(age / 0.28);
        if self.page == Page::Game {
            let report = self.report.as_ref().unwrap();
            let tile = ((h - 239.) / 18.)
                .floor()
                .clamp(21., 35.)
                .min(((w - 600.) / 10.).max(22.));
            let left = tile * 10. + 50.;
            let gap = (w * 0.056).round();
            let pane = if let Some(i) = self.turn {
                self.details(&report.turns[i], i, report, cx)
            } else {
                self.overview(report, h, cx)
            };
            root = root.child(
                row()
                    .items_start()
                    .justify_center()
                    .gap(px(gap))
                    .w_full()
                    .h(px(h))
                    .child(self.boards(report, tile, left, cx))
                    .child(
                        col()
                            .id("report")
                            .track_scroll(&self.scroll)
                            .overflow_y_scroll()
                            .w(px(w - left - gap))
                            .h_full()
                            .child(
                                pane.w_full()
                                    .opacity(reveal)
                                    .pt(px(27. + 10. * (1. - reveal)))
                                    .pb(px(32.)),
                            ),
                    ),
            );
        } else {
            let content = match self.page {
                Page::Entry => self.entry(cx),
                Page::Settings => self.precision_page(cx),
                Page::Help => self.help(),
                _ => unreachable!(),
            };
            root = root.child(
                col()
                    .id("page")
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    .items_center()
                    .w_full()
                    .h(px(h))
                    .child(
                        content
                            .opacity(reveal)
                            .pt(px(28. + 12. * (1. - reveal)))
                            .pb(px(36.)),
                    ),
            );
        }
        root
    }
}

fn main() {
    if bridge::is_host_launch() {
        bridge::run_host();
        return;
    }
    bridge::hold_instance_lock();
    Application::new().with_assets(Icons).run(|cx: &mut App| {
        #[cfg(target_os = "macos")]
        {
            cx.on_action(|_: &Quit, cx| cx.quit());
            cx.bind_keys([KeyBinding::new("cmd-q", Quit, None)]);
            cx.set_menus(vec![Menu {
                name: "QuordleBot".into(),
                items: vec![MenuItem::action("Quit QuordleBot", Quit)],
            }]);
        }
        let available = cx
            .primary_display()
            .map(|d| d.bounds().size)
            .unwrap_or(size(px(1280.), px(960.)));
        let bounds = Bounds::centered(
            None,
            size(
                (available.width - px(44.)).min(px(1170.)),
                (available.height - px(104.)).min(px(880.)),
            ),
            cx,
        );
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(910.), px(650.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("QuordleBot".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| QuordleBot::new(window, cx)),
        )
        .unwrap();
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
}
