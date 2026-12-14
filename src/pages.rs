use super::*;

impl QuordleBot {
    pub fn precision_page(&self, cx: &mut Context<Self>) -> Div {
        let track = self.track.clone();
        let p = self.slider;
        let estimate = |v| duration(self.timing.estimate(v));
        let slider = div()
            .w_full()
            .h(px(40.))
            .flex()
            .items_center()
            .cursor_pointer()
            .child(
                div()
                    .relative()
                    .w_full()
                    .h(px(7.))
                    .rounded_full()
                    .bg(rgb(EDGE))
                    .child(
                        canvas(move |b, _, _| track.set(b), |_, _, _, _| {})
                            .absolute()
                            .size_full(),
                    )
                    .child(div().h_full().rounded_full().w(relative(p)).bg(rgb(GREEN)))
                    .child(
                        div()
                            .absolute()
                            .left(relative(p))
                            .ml(px(-11.))
                            .top(px(-7.5))
                            .size(px(22.))
                            .rounded_full()
                            .bg(rgb(TEXT))
                            .border_2()
                            .border_color(rgb(GREEN))
                            .shadow_md(),
                    ),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &MouseDownEvent, _, cx| {
                    s.dragging = true;
                    s.drag(e.position.x);
                    cx.notify();
                }),
            );
        col().w(px(680.)).gap(px(17.))
            .child(bold("Analysis precision",32.,TEXT))
            .child(prose("Each simulation tries a possible set of answers and plays all four boards to the finish. More simulations help distinguish close calls."))
            .child(col().bg(rgb(PANEL)).rounded(px(14.)).p(px(28.)).gap(px(12.))
                .child(row().justify_between()
                    .child(col().child(small("SIMULATIONS PER GUESS")).child(bold(count(trials(p)),34.,TEXT)))
                    .child(col().items_end().child(small("ESTIMATED GAME TIME")).child(bold(format!("≈ {}",estimate(p)),34.,GREEN))))
                .child(slider)
                .child(row().justify_between().children([(0.,"Faster"),(0.5,"Balanced"),(1.,"More precise")].map(|(value,title)|{
                    col().when(value==0.5,|d|d.items_center()).when(value==1.,|d|d.items_end())
                        .child(bold(title,14.,TEXT)).child(label(estimate(value),14.,SUB))
                })))
                .child(line())
                .child(label("Drag anywhere along the slider or use the arrow keys. Small endgames stop early when every possible combination has been tested.",14.,SUB)))
            .child(label(format!("Calibrated on this computer using {} CPU threads. The last report took {}. Actual time varies with your guesses and other apps.",rayon::current_num_threads(),duration(self.timing.last)),15.,SUB))
            .child(row().justify_between()
                .child(action("reset").px(px(12.)).h(px(38.)).child(bold("Restore default",14.,SUB))
                    .on_click(cx.listener(|s,_,_,cx|{s.slider=0.5;cx.notify();})))
                .child(button("apply","check",if self.previous==Page::Game {"Apply & reanalyze"}else{"Save precision"},true)
                    .on_click(cx.listener(|s,_,_,cx|s.apply_setting(cx)))))
    }

    pub fn help(&self) -> Div {
        let r = self.report.as_ref().unwrap();
        let added = if r.extra_words.is_empty() {
            String::new()
        } else {
            format!(
                " The list for this report includes {} entered answer(s) outside the dictionary. This can influence the rankings.",
                r.extra_words.len()
            )
        };
        let sections=[
            ("Import a finished game","On the finished Classic page, click the QuordleBot extension to analyze it. To set it up, choose New game, click Connect browser and load the unpacked extension in Chrome or Edge. Reconnect if you move the app.".into()),
            ("Use a screenshot","Capture all four boards with letters visible, then paste or drop the image here. For missed answers, add a screenshot of the four underlined results. You can also open both images together from New game. Check the highlighted words and enter any missing answers before analyzing. Color-only share cards omit the letters.".into()),
            ("Enter a game","Choose New game and enter up to nine guesses in order. Type or paste each section separately. Supply all four answers, even for a partial or lost game. The top row is boards 1 and 2. Green marks an exact match, yellow a misplaced letter and gray an unused letter.".into()),
            ("Read your report","Choose any guess or press 1–9 to review it. Use the arrow keys to move through turns and Esc to go back. Switch to the bot’s game to see a separate run on your answers. Copy results puts a spoiler-free summary on the clipboard.".into()),
            ("Skill","Each turn starts at 99. A move loses 60 points per extra expected guess compared with the bot’s best tested move, down to zero. The overall score averages turns after the opener. Tied moves can earn full credit.".into()),
            ("Luck","I compare the total words you left across active boards with the same guess on other possible puzzles. A score of 75 means you did better than roughly three quarters of outcomes, counting ties as half. A dash marks a fixed outcome. I average only turns that can vary.".into()),
            ("Words left and information","Words left adds up matching candidates across boards. Each solved board contributes zero. Info is the percentage of initial uncertainty removed, measured by adding up log₂ of the remaining counts. A single known answer has no uncertainty, but still needs to be played.".into()),
            ("How I choose a move",format!("I screen {} five-letter words by how well they split each board and how likely they are to solve one. I simulate the best 16, up to three candidates per live board and your move on the same possible puzzles. I play known answers first in simulations, then compare up to eight candidates per board. Turns include the move itself and can extend beyond nine. These are estimates, not a proof of optimal play.",count(r.size))),
            ("What the numbers cover",format!("I use the Stanford GraphBase word list with most S endings filtered out. Every remaining candidate is equally likely, and the four answers must be different.{} All analysis runs locally. This independent model has no official answer list or player statistics.",added)),
        ];
        col()
            .w(px(706.))
            .gap(px(18.))
            .child(bold("How it works", 32., TEXT))
            .children(sections.into_iter().map(|(title, body): (&str, String)| {
                col()
                    .gap(px(7.))
                    .child(bold(title, 19., GREEN))
                    .child(prose(body))
            }))
    }

    fn field(&self, i: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let active = i == self.editor.active;
        let flagged = self.editor.flags[i];
        let field = &self.editor.fields[i];
        let elapsed = self.key_time.elapsed().as_secs_f32();
        let pop = (std::f32::consts::PI * (elapsed / 0.16).min(1.)).sin();
        row()
            .id(("field", i))
            .cursor_pointer()
            .h(px(42.))
            .gap(px(5.))
            .children((0..5).map(|j| {
                let filled = field.len() > j;
                let cursor = active && (self.editor.replace || field.len().min(4) == j);
                let bump = if active && j + 1 == field.len() {
                    pop * 3.
                } else {
                    0.
                };
                row()
                    .size(px(39.))
                    .justify_center()
                    .rounded(px(5.))
                    .border_1()
                    .border_color(rgb(if flagged {
                        GOLD
                    } else if active {
                        GREEN
                    } else if filled {
                        0x61666a
                    } else {
                        EDGE
                    }))
                    .bg(rgb(if cursor {
                        0x284b37
                    } else if flagged {
                        0x403622
                    } else {
                        PANEL
                    }))
                    .child(bold(
                        field
                            .chars()
                            .nth(j)
                            .map_or(String::new(), |c| c.to_string()),
                        20. + bump,
                        TEXT,
                    ))
            }))
            .on_click(cx.listener(move |s, _, _, cx| {
                s.editor.select(i);
                cx.notify();
            }))
    }

    pub fn entry(&self, cx: &mut Context<Self>) -> Div {
        let form = &self.editor;
        col().w(px(795.)).gap(px(14.))
            .child(row().justify_between().child(bold("Enter your game",31.,TEXT))
                .child(row().gap(px(10.))
                    .child(button("paste","copy","Paste game",false).on_click(cx.listener(|s,_,_,cx|s.paste(cx))))
                    .child(button("open","photo","Open image",false).on_click(cx.listener(|s,_,_,cx|s.choose_image(cx))))
                    .child(action("clear").h(px(34.)).px(px(10.)).child(bold("Clear all",14.,SUB))
                        .on_click(cx.listener(|s,_,_,cx|{s.editor=Editor::default();cx.notify();})))))
            .child(if form.screenshot.is_none() {
                label("Drop a screenshot of all four boards, paste a game, or type the words below.",15.,SUB)
            } else if form.screenshot.as_ref().is_some_and(|s|s.guesses.is_empty()) {
                label("Answers imported. Scroll back to the four boards and add a screenshot showing the guess letters.",15.,GOLD)
            } else if form.flags[9..].contains(&true) {
                label("Check gold words. Add a screenshot of the four underlined results to verify or fill missing answers.",15.,GOLD)
            } else if form.flags.contains(&true) {
                label("Check the gold words and fill any blanks. Gold marks uncertain readings or inferred answers.",15.,GOLD)
            } else {
                label("Screenshot imported. Check the words, then choose Analyze game.",15.,GREEN)
            })
            .child(line())
            .child(row().items_start().justify_between()
                .child(col().gap(px(4.)).child(bold("Your guesses",20.,TEXT)).child(label("In order, up to nine",14.,SUB).mb(px(8.)))
                    .children((0..9).map(|i|row().gap(px(8.)).child(bold((i+1).to_string(),14.,if form.active==i{GREEN}else{SUB}).w(px(18.))).child(self.field(i,cx)))))
                .child(col().w(px(470.)).gap(px(4.))
                    .child(bold("Solutions",20.,TEXT)).child(label("Include all four, even if you didn’t finish.",14.,SUB).mb(px(14.)))
                    .children([9,11].map(|k|row().justify_between().mb(px(18.)).children([k,k+1].map(|i|col().gap(px(6.))
                        .child(bold(format!("Board {}",i-8),14.,if form.active==i{GREEN}else{SUB})).child(self.field(i,cx))))))
                    .child(line())
                    .child(label(if cfg!(target_os="macos") {"Use Tab to move between words. Press ⌘ + Return to analyze."} else {"Use Tab to move between words. Press Ctrl + Enter to analyze."},14.,SUB).mt(px(14.)))
                    .child(row().h(px(60.)).child(label(form.error.clone(),14.,RED)))
                    .child(row().justify_between().child(button("cancel","back","Cancel",false)
                        .on_click(cx.listener(|s,_,_,cx|{s.go(Page::Game);cx.notify();})))
                        .child(button("submit","arrow","Analyze game",true).on_click(cx.listener(|s,_,_,cx|s.submit(cx)))))
                    .child(label(format!("{} simulations per guess    ·    About {}", count(trials(self.precision)),duration(self.timing.estimate(self.precision))),13.,SUB).text_right().mt(px(9.)))
                    .child(row().gap(px(14.)).mt(px(20.))
                        .child(button("connect","steps","Connect browser",false)
                            .on_click(cx.listener(|s,_,_,cx|{
                                s.connection=Some(bridge::register().map_err(|e|e.to_string()));
                                cx.notify();
                            })))
                        .child(match &self.connection {
                            Some(Ok(()))=>label("Ready. Load the unpacked QuordleBot extension in Chrome or Edge.",13.,GREEN),
                            Some(Err(e))=>label(format!("Connection failed ({e}). Use Paste game."),13.,RED),
                            None=>label("Enable one-click imports from the Chrome or Edge extension.",13.,SUB),
                        }.w(px(280.))))))
    }
}
