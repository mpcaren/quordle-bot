use crate::engine::{Puzzle, name, word};

#[derive(Default)]
pub struct Editor {
    pub fields: [String; 13],
    pub active: usize,
    pub replace: bool,
    pub error: String,
    /// Words an import wasn't sure about, shown highlighted until edited.
    pub flags: [bool; 13],
    pub screenshot: Option<crate::screenshot::Scan>,
}

impl Editor {
    pub fn from_scan(scan: crate::screenshot::Scan) -> Self {
        let mut form = Self::from_words(&scan.guesses, &scan.answers);
        for &i in &scan.doubtful {
            form.flags[i] = true;
        }
        form.screenshot = Some(scan);
        let focus = (9..13)
            .find(|&i| form.fields[i].is_empty())
            .or_else(|| form.flags.iter().position(|&v| v))
            .unwrap_or(0);
        form.select(focus);
        form
    }

    pub fn add_scan(&mut self, mut scan: crate::screenshot::Scan) -> Result<(), String> {
        if let Some(previous) = &self.screenshot
            && previous.guesses.is_empty() != scan.guesses.is_empty()
        {
            let mut previous = previous.clone();
            let n = previous.guesses.len();
            previous.guesses.clone_from_slice(&self.fields[..n]);
            previous.doubtful.retain(|&i| self.flags[i]);
            if n == 0 {
                previous.answers.clone_from_slice(&self.fields[9..]);
            }
            scan = previous.pair(scan)?;
        }
        *self = Self::from_scan(scan);
        Ok(())
    }

    pub fn from_puzzle(p: &Puzzle) -> Self {
        let mut form = Self::default();
        for (i, &g) in p.guesses.iter().enumerate() {
            form.fields[i] = name(g);
        }
        for (i, &a) in p.answers.iter().enumerate() {
            form.fields[9 + i] = name(a);
        }
        form.select(0);
        form
    }

    /// Fills the form from imported words. Extra guesses beyond nine are left out.
    pub fn from_words(guesses: &[String], answers: &[String]) -> Self {
        let mut form = Self::default();
        for (field, w) in form.fields[..9].iter_mut().zip(guesses) {
            *field = w.clone();
        }
        for (field, w) in form.fields[9..].iter_mut().zip(answers) {
            *field = w.clone();
        }
        form.select(0);
        form
    }

    pub fn select(&mut self, index: usize) {
        self.active = index;
        self.replace = !self.fields[index].is_empty();
        self.error.clear();
    }

    pub fn letter(&mut self, c: char) {
        if !c.is_ascii_alphabetic() {
            return;
        }
        if self.replace {
            self.fields[self.active].clear();
            self.replace = false;
        }
        if self.fields[self.active].len() == 5 {
            if self.active == 12 || !self.fields[self.active + 1].is_empty() {
                return;
            }
            self.active += 1;
        }
        self.fields[self.active].push(c.to_ascii_uppercase());
        self.flags[self.active] = false;
        self.error.clear();
    }

    pub fn backspace(&mut self) {
        if self.fields[self.active].is_empty() {
            self.active = self.active.saturating_sub(1);
        }
        if self.replace {
            self.fields[self.active].clear();
        } else {
            self.fields[self.active].pop();
        }
        self.replace = false;
        self.flags[self.active] = false;
        self.error.clear();
    }

    pub fn paste(&mut self, input: &str) {
        let words: Vec<_> = input
            .split(|c: char| c.is_whitespace() || ",;|".contains(c))
            .filter(|s| !s.is_empty())
            .collect();
        let limit = if self.active < 9 { 9 } else { 13 };
        if words.is_empty()
            || words
                .iter()
                .any(|s| s.len() != 5 || !s.bytes().all(|b| b.is_ascii_alphabetic()))
        {
            self.error = "Paste five-letter words separated by spaces or commas.".into();
        } else if self.active + words.len() > limit {
            self.error =
                "Too many words for this section. Paste guesses and answers separately.".into();
        } else {
            let last = self.active + words.len() - 1;
            for (field, s) in self.fields[self.active..].iter_mut().zip(words) {
                *field = s.to_ascii_uppercase();
            }
            self.flags[self.active..=last].fill(false);
            self.select(last);
            self.replace = false;
        }
    }

    pub fn puzzle(&mut self) -> Option<Puzzle> {
        let end = self.fields[..9]
            .iter()
            .rposition(|s| !s.is_empty())
            .map_or(1, |i| i + 1);
        for i in (0..end).chain(9..13) {
            if self.fields[i].len() != 5 {
                self.select(i);
                self.error = if i < 9 {
                    format!("Enter five letters for guess {}.", i + 1)
                } else {
                    format!("Enter the five-letter answer for board {}.", i - 8)
                };
                return None;
            }
            if i >= 9 && self.fields[9..i].contains(&self.fields[i]) {
                self.select(i);
                self.error = "Each board needs a different answer.".into();
                return None;
            }
        }
        let answers = std::array::from_fn(|i| word(&self.fields[9 + i]));
        let guesses: Vec<_> = self.fields[..end].iter().map(|s| word(s)).collect();
        if answers.iter().all(|w| guesses[..end - 1].contains(w)) {
            let i = answers
                .iter()
                .map(|w| guesses.iter().position(|g| g == w).unwrap())
                .max()
                .unwrap();
            self.select(i + 1);
            self.error = format!(
                "All four boards were solved on guess {}. Remove later guesses.",
                i + 1
            );
            return None;
        }
        Some(Puzzle { answers, guesses })
    }
}
