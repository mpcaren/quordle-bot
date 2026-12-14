use super::*;

impl QuordleBot {
    fn grid(&self, r: &Report, b: usize, size: f32, cx: &mut Context<Self>) -> Div {
        let answer = r.puzzle.answers[b];
        let guesses = if self.bot { &r.bot } else { &r.puzzle.guesses };
        let shown = self.turn.map_or(guesses.len(), |i| i + 1);
        let done = guesses[..shown].iter().position(|w| *w == answer);
        let end = done.map_or(shown, |i| i + 1);
        let t = self.grid_start.elapsed().as_secs_f32();
        let age = self.page_start.elapsed().as_secs_f32();
        let mut grid = col().gap(px(3.)).child(
            row()
                .justify_between()
                .h(px(21.))
                .mb(px(4.))
                .child(bold(format!("Board {}", b + 1), 13.5, SUB))
                .when_some(done, |d, i| {
                    d.child(
                        row()
                            .gap(px(4.))
                            .child(icon("check", 14., GREEN))
                            .child(bold(format!("{}/9", i + 1), 13., GREEN)),
                    )
                })
                .when(done.is_none() && (shown == 9 || self.turn.is_none()), |d| {
                    let text = if self.hide {
                        "Open".into()
                    } else {
                        name(answer)
                    };
                    d.child(bold(text, 13., if shown == 9 { RED } else { GOLD }))
                }),
        );
        let rows = guesses[..end]
            .iter()
            .copied()
            .map(Some)
            .chain(std::iter::repeat(None));
        for (i, guess) in rows.take(9).enumerate() {
            let filled = guess.is_some();
            let current = self.turn == Some(i);
            let code = guess.map_or(0, |g| feedback(g, answer));
            let cells = tiles(code);
            let strip = row().gap(px(3.)).children((0..5).map(|j| {
                let reveal = if current {
                    ease((age - j as f32 * 0.036) / 0.22)
                } else {
                    ease((t - i as f32 * 0.046 - j as f32 * 0.024 - b as f32 * 0.025) / 0.24)
                };
                let bg = if filled {
                    COLORS[cells[j] as usize]
                } else {
                    0x25272a
                };
                let opacity = if !filled {
                    1.
                } else if self.turn.is_some() && !current && i + 1 != end {
                    0.54
                } else {
                    1.
                };
                row()
                    .size(px(size))
                    .justify_center()
                    .rounded(px(3.))
                    .bg(rgb(0x25272a))
                    .child(
                        row()
                            .w_full()
                            .h(px(size * reveal))
                            .overflow_hidden()
                            .rounded(px(3.))
                            .bg(rgb(bg))
                            .opacity(opacity)
                            .justify_center()
                            .when_some(guess.filter(|_| !self.hide), |d, g| {
                                d.child(bold((g[j] as char).to_string(), size * 0.57, 0xffffff))
                            }),
                    )
            }));
            grid = if filled && !self.bot {
                grid.child(
                    strip
                        .id(("row", 9 * b + i))
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.77))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.review(Some(i));
                            cx.notify();
                        })),
                )
            } else {
                grid.child(strip)
            };
        }
        grid
    }

    pub fn boards(&self, r: &Report, size: f32, w: f32, cx: &mut Context<Self>) -> Stateful<Div> {
        let tabs = row().bg(rgb(PANEL)).rounded(px(8.)).p(px(3.)).children(
            ["Your game", "Bot’s game"]
                .into_iter()
                .enumerate()
                .map(|(i, text)| {
                    let selected = self.bot == (i == 1);
                    action(("tab", i))
                        .h(px(31.))
                        .px(px(12.))
                        .rounded(px(6.))
                        .when(selected, |d| d.bg(rgb(0x3b3e42)).shadow_sm())
                        .child(bold(text, 13.5, if selected { TEXT } else { SUB }))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if s.bot != (i == 1) || s.turn.is_some() {
                                s.bot = i == 1;
                                s.review(None);
                                s.grid_start = Instant::now();
                                cx.notify();
                            }
                        }))
                }),
        );
        col()
            .id("grids")
            .h_full()
            .w(px(w))
            .overflow_y_scroll()
            .child(
                col()
                    .pt(px(30.))
                    .gap(px(17.))
                    .pb(px(16.))
                    .child(
                        row().justify_between().child(tabs).child(
                            action("eye")
                                .h(px(33.))
                                .px(px(5.))
                                .gap(px(5.))
                                .child(icon(if self.hide { "hidden" } else { "eye" }, 16., SUB))
                                .child(label(if self.hide { "Show" } else { "Hide" }, 13., SUB))
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.hide = !s.hide;
                                    cx.notify();
                                })),
                        ),
                    )
                    .children([0, 2].map(|n| {
                        row()
                            .justify_between()
                            .child(self.grid(r, n, size, cx))
                            .child(self.grid(r, n + 1, size, cx))
                    })),
            )
    }

    pub fn overview(&self, r: &Report, h: f32, cx: &mut Context<Self>) -> Div {
        let t = self.page_start.elapsed().as_secs_f32();
        let progress = ease(t / 0.62);
        let turns = r.turns.len();
        let solved = r.solved();
        let compact = h < 730.;
        let total = r.bot.len();
        let bot_won = r.puzzle.answers.iter().all(|a| r.bot.contains(a));
        let a = match (solved == 4, bot_won) {
            (true, true) if turns == total => {
                format!("We both solved all four boards in {total} guesses.")
            }
            (true, true) if turns < total => format!(
                "You beat me by {} {}!",
                total - turns,
                if total - turns == 1 {
                    "guess"
                } else {
                    "guesses"
                }
            ),
            (true, true) => format!("You solved all four in {turns} guesses. I took {total}."),
            (true, false) => "You solved all four boards. I ran out of guesses.".into(),
            (false, true) => {
                format!("You solved {solved} of 4 boards. I finished in {total} guesses.")
            }
            (false, false) => {
                format!("You solved {solved} of 4 boards. I couldn’t finish in nine either.")
            }
        };
        let (i, miss) = r
            .turns
            .iter()
            .enumerate()
            .max_by_key(|(_, t)| 99 - t.play.skill)
            .unwrap();
        let delta = miss.play.turns - miss.picks[0].turns;
        let advice = if delta > 0.08 && delta > 2. * miss.picks[0].paired_error {
            format!(
                "On turn {}, I’d play {} over {} to save about {delta:.2} guesses on average.",
                i + 1,
                name(miss.picks[0].word),
                name(miss.play.word)
            )
        } else if delta > 0.08 {
            "The estimated advantage of my alternative is within sampling noise. Try a higher precision to compare again.".into()
        } else if turns == 1 {
            "That opener was close to my best pick.".into()
        } else {
            "Every guess was close to the best move I tested.".into()
        };
        let mut body = col()
            .child(
                row()
                    .justify_between()
                    .h(px(42.))
                    .child(bold("Game analysis", 31., TEXT))
                    .child(
                        action("copy")
                            .px(px(10.))
                            .h(px(34.))
                            .child(icon(
                                if self.copied { "check" } else { "copy" },
                                16.,
                                if self.copied { GREEN } else { SUB },
                            ))
                            .child(bold(
                                if self.copied {
                                    "Copied!"
                                } else {
                                    "Copy results"
                                },
                                13.5,
                                if self.copied { GREEN } else { SUB },
                            ))
                            .on_click(cx.listener(|s, _, _, cx| {
                                cx.write_to_clipboard(ClipboardItem::new_string(
                                    s.report.as_ref().unwrap().summary(),
                                ));
                                s.copied = true;
                                cx.notify();
                                cx.spawn(async move |this, cx| {
                                    Timer::after(Duration::from_secs(2)).await;
                                    let _ = this.update(cx, |s, cx| {
                                        s.copied = false;
                                        cx.notify();
                                    });
                                })
                                .detach();
                            })),
                    ),
            )
            .child(
                row()
                    .w_full()
                    .my(px(if compact { 16. } else { 23. }))
                    .children(
                        [
                            ("skill", "Skill", r.skill(), "99", GREEN),
                            ("luck", "Luck", r.luck(), "99", GOLD),
                            ("steps", "Guesses", Some(turns as u8), "9", TEXT),
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, (glyph, title, value, max, color))| {
                            col()
                                .w(relative(1. / 3.))
                                .when(i > 0, |d| {
                                    d.border_l_1().border_color(rgb(EDGE)).pl(px(27.))
                                })
                                .child(
                                    row()
                                        .gap(px(7.))
                                        .child(icon(glyph, 17., color))
                                        .child(bold(title, 15., TEXT)),
                                )
                                .child(
                                    row()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(bold(
                                            score(
                                                value.map(|v| (v as f32 * progress).round() as u8),
                                            ),
                                            if compact { 39. } else { 46. },
                                            color,
                                        ))
                                        .child(label(format!("/ {max}"), 16., SUB)),
                                )
                        }),
                    ),
            )
            .child(
                row()
                    .rounded(px(10.))
                    .bg(rgb(PANEL))
                    .p(px(if compact { 13. } else { 17. }))
                    .gap(px(14.))
                    .items_start()
                    .child(robot(28.))
                    .child(prose(format!("{a} {advice}")).min_w_0().flex_1()),
            )
            .child(
                row()
                    .justify_between()
                    .mt(px(if compact { 14. } else { 23. }))
                    .mb(px(6.))
                    .child(bold("Guess breakdown", 21., TEXT))
                    .child(
                        action("review")
                            .px(px(9.))
                            .h(px(34.))
                            .child(bold("Review turns", 14., GREEN))
                            .child(icon("arrow", 16., GREEN))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.review(Some(0));
                                cx.notify();
                            })),
                    ),
            )
            .child(
                row().h(px(32.)).px(px(6.)).children(
                    ["GUESS", "SKILL", "LUCK", "LEFT", "INFO"]
                        .into_iter()
                        .zip([0.25, 0.27, 0.15, 0.14, 0.12])
                        .map(|(title, width)| small(title).w(relative(width))),
                ),
            )
            .child(line());
        let row_h = ((h - if compact { 400. } else { 460. }) / turns as f32).clamp(36., 49.);
        for (i, tur) in r.turns.iter().enumerate() {
            let skill = tur.play.skill;
            let color = if skill >= 80 {
                GREEN
            } else if skill >= 50 {
                GOLD
            } else {
                RED
            };
            let enter = ease((t - 0.08 - i as f32 * 0.034) / 0.3);
            body = body
                .child(
                    action(("turn", i))
                        .gap(px(0.))
                        .justify_start()
                        .px(px(6.))
                        .h(px(row_h))
                        .opacity(enter)
                        .child(
                            row()
                                .w(relative(0.25))
                                .child(label((i + 1).to_string(), 14., SUB).w(px(25.)))
                                .child(bold(name(tur.play.word), 15., TEXT)),
                        )
                        .child(
                            row()
                                .w(relative(0.27))
                                .child(bold(skill.to_string(), 15., TEXT).w(px(30.)))
                                .child(
                                    div()
                                        .rounded_full()
                                        .bg(rgb(EDGE))
                                        .h(px(6.))
                                        .w(relative(0.57))
                                        .child(
                                            div()
                                                .bg(rgb(color))
                                                .rounded_full()
                                                .h_full()
                                                .w(relative(enter * skill as f32 / 99.)),
                                        ),
                                ),
                        )
                        .child(label(score(tur.luck), 15., TEXT).w(relative(0.15)))
                        .child(
                            label(count(tur.play.left.iter().sum()), 15., TEXT).w(relative(0.14)),
                        )
                        .child(
                            label(format!("{:.0}%", tur.info * 100.), 15., TEXT).w(relative(0.12)),
                        )
                        .child(icon("right", 15., SUB))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.review(Some(i));
                            cx.notify();
                        })),
                )
                .child(line());
        }
        body.child(
            row()
                .mt(px(14.))
                .justify_between()
                .child(label(format!("{solved} of 4 boards solved"), 13., SUB))
                .child(label(
                    format!(
                        "{} simulations max   ·   {}",
                        count(r.limit),
                        duration(self.timing.last)
                    ),
                    13.,
                    SUB,
                )),
        )
        .when(self.save_failed, |d| {
            d.child(label(
                "Couldn’t save precision to disk. This setting applies for this session.",
                14.,
                RED,
            ))
        })
    }
}
