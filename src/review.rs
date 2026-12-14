use super::*;

fn percent(p: f64) -> String {
    if p > 0. && p < 0.01 {
        "<1%".into()
    } else {
        format!("{:.0}%", p * 100.)
    }
}

fn explain(turn: &Turn, other: &Pick) -> String {
    let play = &turn.play;
    let g = name(play.word);
    let alt = name(other.word);
    let diff = play.turns - other.turns;
    let lead = if play.word == other.word {
        format!("{g} was my first choice too.")
    } else if diff.abs() < 0.01 || diff.abs() < 2. * other.paired_error {
        format!("{g} and {alt} were virtually tied.")
    } else if diff < 0. {
        format!("{g} beat {alt} by {:.2} expected guesses.", -diff)
    } else {
        format!("{alt} would save about {diff:.2} guesses on average.")
    };
    let solved = turn
        .before
        .iter()
        .enumerate()
        .find(|(_, pool)| pool.len() == 1 && pool[0] == other.word);
    let reason = if play.stats.hit == 0. && play.stats.bits == 0. {
        format!("{g} couldn’t solve a board or rule out a single word.")
    } else if let Some((i, _)) = solved {
        format!(
            "Board {} could only be {alt}. Playing it locks in a solve and tests its letters on every other open board.",
            i + 1
        )
    } else if other.stats.hit - play.stats.hit > 0.1 {
        format!(
            "{alt} had a {} chance of solving a board immediately, compared with {} for {g}.",
            percent(other.stats.hit),
            percent(play.stats.hit)
        )
    } else if let Some((i, x, y)) = turn
        .before
        .iter()
        .enumerate()
        .filter_map(|(i, pool)| {
            let mut buckets = [None; 243];
            for &a in pool {
                let slot = &mut buckets[feedback(play.word, a) as usize];
                if let Some(x) = *slot {
                    if feedback(other.word, a) != feedback(other.word, x) {
                        return Some((i, x, a));
                    }
                } else {
                    *slot = Some(a);
                }
            }
            None
        })
        .next()
        .filter(|_| diff >= 0.01)
    {
        format!(
            "On board {}, {alt} separates {} from {}. Both give the same colors for {g}.",
            i + 1,
            name(x),
            name(y)
        )
    } else {
        let total: usize = play.left.iter().sum();
        format!(
            "{g} left {} candidates across the open boards, against an average of {:.1}.",
            count(total),
            play.stats.expected_left
        )
    };
    format!("{lead} {reason}")
}

fn comparison(a: &Pick, b: &Pick) -> Div {
    let mut table = col().child(
        row()
            .justify_between()
            .h(px(34.))
            .child(bold(name(a.word), 14., TEXT))
            .child(small("MOVE COMPARISON"))
            .child(bold(name(b.word), 14., TEXT)),
    );
    let metrics = [
        ("Expected guesses to finish", a.turns, b.turns, false, 2),
        (
            "Expected words left",
            a.stats.expected_left,
            b.stats.expected_left,
            false,
            1,
        ),
        (
            "Actual words left",
            a.left.iter().sum::<usize>() as f64,
            b.left.iter().sum::<usize>() as f64,
            false,
            0,
        ),
        ("Chance to solve a board", a.stats.hit, b.stats.hit, true, 3),
        (
            "Expected information (bits)",
            a.stats.bits,
            b.stats.bits,
            true,
            2,
        ),
        (
            "Feedback groups",
            a.stats.groups as f64,
            b.stats.groups as f64,
            true,
            0,
        ),
        (
            "Largest group",
            a.stats.largest as f64,
            b.stats.largest as f64,
            false,
            0,
        ),
    ];
    for (title, x, y, higher, digits) in metrics {
        let value = |v: f64| match digits {
            0 => count(v as usize),
            3 => percent(v),
            _ => format!("{v:.digits$}"),
        };
        let tied = value(x) == value(y);
        let cell = |num: f64, win: bool| {
            row()
                .h(px(31.))
                .w(px(72.))
                .justify_center()
                .bg(rgb(if win && !tied { 0x254232 } else { PANEL }))
                .child(bold(
                    value(num),
                    14.,
                    if win && !tied { GREEN } else { TEXT },
                ))
        };
        table = table.child(line()).child(
            row()
                .justify_between()
                .child(cell(x, (x > y) == higher))
                .child(label(title, 14., TEXT))
                .child(cell(y, (y > x) == higher)),
        );
    }
    table.child(line())
}

impl QuordleBot {
    fn partitions(&self, t: &Turn, other: &Pick, r: &Report, cx: &mut Context<Self>) -> Div {
        let pool = &t.before[self.board];
        let answer = r.puzzle.answers[self.board];
        let columns = [t.play.word, other.word].map(|g| groups(pool, g, answer));
        let pages = columns.iter().map(Vec::len).max().unwrap().div_ceil(5);
        let page = self.groups_page.min(pages - 1);
        let mut section=col().gap(px(12.)).child(bold("Feedback groups",20.,TEXT))
            .child(label("Select a board to see how each guess separates its candidates. The green outline marks the actual pattern. Click a group to see all its words.",14.,SUB))
            .child(row().justify_between().children((0..4).map(|b|{
                let selected=self.board==b;
                let active=!t.before[b].is_empty();
                action(("board",b)).w(relative(0.237)).h(px(36.)).border_1()
                    .border_color(rgb(if selected {GREEN}else{EDGE}))
                    .when(selected,|d|d.bg(rgb(0x254232)))
                    .child(bold(format!("Board {}",b+1),14.,if selected{GREEN}else{TEXT}))
                    .when(!active,|d|d.opacity(0.38).cursor_default())
                    .on_click(cx.listener(move|s,_,_,cx|if active{s.board=b;s.groups_page=0;s.expanded=None;cx.notify();}))
            })));
        if pages > 1 {
            section = section.child(
                row()
                    .justify_between()
                    .child(label(
                        format!("Group page {} of {pages}", page + 1),
                        14.,
                        SUB,
                    ))
                    .child(row().gap(px(6.)).children([false, true].map(|next| {
                        let enabled = if next { page + 1 < pages } else { page > 0 };
                        action(("groups", next as usize))
                            .size(px(32.))
                            .bg(rgb(PANEL))
                            .when(!enabled, |d| d.opacity(0.4).cursor_default())
                            .child(icon(if next { "right" } else { "left" }, 16., TEXT))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                if enabled {
                                    s.groups_page = if next { page + 1 } else { page - 1 };
                                    s.expanded = None;
                                    cx.notify();
                                }
                            }))
                    }))),
            );
        }
        section.child(row().items_start().justify_between().children(
            columns.into_iter().enumerate().map(|(j, items)| {
                let guess = if j == 0 { t.play.word } else { other.word };
                let header = format!(
                    "{}   ·   {} {}",
                    name(guess),
                    items.len(),
                    if items.len() == 1 { "group" } else { "groups" }
                );
                col()
                    .w(relative(0.487))
                    .gap(px(8.))
                    .child(bold(header, 14., TEXT))
                    .when(items.len() <= page * 5, |d| {
                        d.child(label("No more groups", 14., SUB))
                    })
                    .children(
                        items
                            .into_iter()
                            .skip(page * 5)
                            .take(5)
                            .map(|(code, words)| {
                                let actual = feedback(guess, answer) == code;
                                let expanded = self.expanded == Some((j, code));
                                let limit = if expanded { words.len() } else { 6 };
                                let mut list = words
                                    .iter()
                                    .take(limit)
                                    .copied()
                                    .map(name)
                                    .collect::<Vec<_>>()
                                    .join("  ");
                                if words.len() > limit {
                                    list.push_str(&format!("  +{}", words.len() - limit));
                                }
                                col()
                                    .id(("group", j * 243 + code as usize))
                                    .gap(px(7.))
                                    .p(px(11.))
                                    .rounded(px(8.))
                                    .cursor_pointer()
                                    .bg(rgb(PANEL))
                                    .hover(|s| s.bg(rgb(HOVER)))
                                    .border_1()
                                    .border_color(rgb(if actual { GREEN } else { PANEL }))
                                    .child(row().justify_between().child(pattern(code, 12.)).child(
                                        bold(
                                            format!(
                                                "{}   ·   {}",
                                                count(words.len()),
                                                percent(words.len() as f64 / pool.len() as f64)
                                            ),
                                            13.,
                                            TEXT,
                                        ),
                                    ))
                                    .child(label(list, 13., SUB).line_height(px(20.)))
                                    .on_click(cx.listener(move |s, _, _, cx| {
                                        s.expanded = (!expanded).then_some((j, code));
                                        cx.notify();
                                    }))
                            }),
                    )
            }),
        ))
    }

    pub fn details(&self, t: &Turn, i: usize, r: &Report, cx: &mut Context<Self>) -> Div {
        let other = &t.picks[self.pick];
        let last = i + 1 == r.turns.len();
        let nav = row()
            .justify_between()
            .child(
                action("overview")
                    .h(px(34.))
                    .px(px(6.))
                    .child(icon("back", 16., GREEN))
                    .child(bold("Overview", 14., GREEN))
                    .on_click(cx.listener(|s, _, _, cx| {
                        s.review(None);
                        cx.notify();
                    })),
            )
            .child(
                action("jump")
                    .px(px(8.))
                    .h(px(34.))
                    .child(bold("Feedback groups", 13., SUB))
                    .child(icon("down", 14., SUB))
                    .on_click(cx.listener(|s, _, _, cx| {
                        let available = s.scroll.bounds().size.height;
                        let distance = s.scroll.max_offset().height.min(available - px(45.));
                        s.scroll.set_offset(point(px(0.), -distance));
                        cx.notify();
                    })),
            )
            .child(
                row()
                    .gap(px(12.))
                    .child(
                        action("prev")
                            .size(px(34.))
                            .bg(rgb(PANEL))
                            .child(icon("left", 16., TEXT))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.review(i.checked_sub(1));
                                cx.notify();
                            })),
                    )
                    .child(bold(
                        format!("Turn {} of {}", i + 1, r.turns.len()),
                        15.,
                        TEXT,
                    ))
                    .child(
                        action("next")
                            .size(px(34.))
                            .bg(rgb(PANEL))
                            .child(icon(
                                if last { "check" } else { "right" },
                                16.,
                                if last { GREEN } else { TEXT },
                            ))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.review((!last).then_some(i + 1));
                                cx.notify();
                            })),
                    ),
            );
        let choice = |title: String, p: &Pick| {
            col().gap(px(3.)).child(small(title)).child(
                row()
                    .gap(px(9.))
                    .child(bold(name(p.word), 24., TEXT))
                    .child(bold(format!("{} skill", p.skill), 14., GREEN)),
            )
        };
        let picks = row()
            .justify_between()
            .child(choice("YOUR GUESS".into(), &t.play))
            .child(
                row()
                    .gap(px(14.))
                    .child(choice(
                        format!("BOT PICK  {} / {}", self.pick + 1, t.picks.len()),
                        other,
                    ))
                    .child(
                        action("cycle")
                            .size(px(32.))
                            .bg(rgb(PANEL))
                            .child(icon("down", 16., TEXT))
                            .on_click(cx.listener(|s, _, _, cx| {
                                s.pick = (s.pick + 1) % 5;
                                s.groups_page = 0;
                                s.expanded = None;
                                cx.notify();
                            })),
                    ),
            );
        let mut boards = col().child(
            row().h(px(32.)).children(
                [
                    "BOARD",
                    "BEFORE",
                    &name(t.play.word),
                    "LEFT",
                    &name(other.word),
                    "LEFT",
                ]
                .into_iter()
                .enumerate()
                .map(|(j, title)| {
                    small(title.to_owned()).w(relative(if j == 2 || j == 4 { 0.20 } else { 0.15 }))
                }),
            ),
        );
        for b in 0..4 {
            let pool = &t.before[b];
            if pool.is_empty() {
                continue;
            }
            let a = r.puzzle.answers[b];
            let result = |n: usize| {
                bold(
                    if n == 0 { "Solved".into() } else { count(n) },
                    14.,
                    if n == 0 { GREEN } else { TEXT },
                )
                .w(relative(0.15))
            };
            boards = boards.child(line()).child(
                row()
                    .h(px(34.))
                    .child(label(format!("#{}", b + 1), 14., SUB).w(relative(0.15)))
                    .child(label(count(pool.len()), 14., TEXT).w(relative(0.15)))
                    .child(pattern(feedback(t.play.word, a), 13.).w(relative(0.20)))
                    .child(result(t.play.left[b]))
                    .child(pattern(feedback(other.word, a), 13.).w(relative(0.20)))
                    .child(result(other.left[b])),
            );
        }
        let trials = if t.exhaustive {
            if t.trials == 1 {
                "Only one answer set remained.".into()
            } else {
                format!("All {} possible answer sets tested.", count(t.trials))
            }
        } else {
            let mut line = format!(
                "{} possible answer sets sampled per guess.",
                count(t.trials)
            );
            if other.paired_error > 0. {
                line.push_str(&format!(" Sampling uncertainty in the difference is roughly ±{:.2} guesses (two standard errors).",2.*other.paired_error));
            }
            line
        };
        let context = if i == 0 {
            " The opening guess is excluded from overall skill."
        } else {
            ""
        };
        col().gap(px(16.)).child(nav).child(line()).child(picks)
            .child(prose(explain(t,other)))
            .child(row().justify_between().p(px(12.)).bg(rgb(PANEL)).rounded(px(7.))
                .children([("Luck",score(t.luck)),("Words left",count(t.play.left.iter().sum())),("Info gained",percent(t.info))].map(|(k,v)|row().gap(px(8.)).child(label(k,14.,SUB)).child(bold(v,15.,TEXT)))))
            .child(boards)
            .child(comparison(&t.play,other))
            .child(label(format!("{trials} Expected guesses include this turn. Green highlights the better value for each metric.{context}"),14.,SUB))
            .child(line()).child(self.partitions(t,other,r,cx))
            .child(row().justify_end().child(button("continue",if last{"check"}else{"arrow"},if last{"Finish review"}else{"Next guess"},true)
                .on_click(cx.listener(move|s,_,_,cx|{s.review((!last).then_some(i+1));cx.notify();}))))
    }
}
