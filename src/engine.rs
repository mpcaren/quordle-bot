//! Offline four-board analysis. The solver sees only prior feedback.
use rayon::prelude::*;
use std::{collections::BTreeMap, sync::OnceLock};

pub type Word = [u8; 5];
type Id = u16;
type Pools = [Vec<Id>; 4];
pub const WIN: u8 = 242;

pub fn word(s: &str) -> Word {
    s.to_ascii_uppercase().as_bytes().try_into().unwrap()
}

pub fn name(w: Word) -> String {
    String::from_utf8(w.to_vec()).unwrap()
}

#[derive(Clone, Debug, PartialEq)]
pub struct Puzzle {
    pub answers: [Word; 4],
    pub guesses: Vec<Word>,
}

impl Puzzle {
    pub fn sample() -> Self {
        Self {
            answers: ["GRAPE", "LIGHT", "BLOOM", "CHAIR"].map(word),
            guesses: [
                "STARE", "POUND", "FLINT", "LIGHT", "GRAPE", "CHAIR", "BLOOM",
            ]
            .map(word)
            .to_vec(),
        }
    }
}

/// Base-three digits, leftmost letter first. Reserve greens before allocating yellows.
pub fn feedback(guess: Word, answer: Word) -> u8 {
    let mut counts = [0u8; 26];
    let mut code = 0;
    for i in 0..5 {
        if guess[i] != answer[i] {
            counts[(answer[i] - b'A') as usize] += 1;
        }
    }
    for i in 0..5 {
        let count = &mut counts[(guess[i] - b'A') as usize];
        code = code * 3
            + if guess[i] == answer[i] {
                2
            } else if *count > 0 {
                *count -= 1;
                1
            } else {
                0
            };
    }
    code
}

pub fn tiles(code: u8) -> [u8; 5] {
    [81, 27, 9, 3, 1].map(|p| (code / p) % 3)
}

struct Dictionary {
    words: Vec<Word>,
    rows: Vec<Vec<u8>>,
}

impl Dictionary {
    fn new(words: Vec<Word>) -> Self {
        let rows = words
            .par_iter()
            .map(|&g| words.iter().map(|&a| feedback(g, a)).collect())
            .collect();
        Self { words, rows }
    }

    fn id(&self, w: Word) -> Option<Id> {
        self.words.iter().position(|&x| x == w).map(|i| i as Id)
    }

    fn initial(&self) -> Pools {
        std::array::from_fn(|_| (0..self.words.len() as Id).collect())
    }
}

fn dictionary() -> &'static Dictionary {
    static BASE: OnceLock<Dictionary> = OnceLock::new();
    BASE.get_or_init(|| {
        // Reduce regular plurals while retaining words like GRASS and FOCUS.
        let words = include_str!("../assets/words.txt")
            .lines()
            .map(word)
            .filter(|w| w[4] != b'S' || b"SUI".contains(&w[3]))
            .collect();
        Dictionary::new(words)
    })
}

#[derive(Clone, Debug, Default)]
pub struct Stats {
    pub expected_left: f64,
    pub hit: f64,
    pub bits: f64,
    pub groups: usize,
    pub largest: usize,
}

#[derive(Clone, Debug)]
pub struct Pick {
    pub word: Word,
    pub turns: f64,
    /// Standard error of the difference from the played move on paired worlds.
    pub paired_error: f64,
    pub stats: Stats,
    pub left: [usize; 4],
    pub skill: u8,
}

#[derive(Debug)]
pub struct Turn {
    pub play: Pick,
    pub picks: Vec<Pick>,
    pub luck: Option<u8>,
    pub info: f64,
    pub before: [Vec<Word>; 4],
    pub trials: usize,
    pub exhaustive: bool,
}

pub struct Report {
    pub limit: usize,
    pub puzzle: Puzzle,
    pub turns: Vec<Turn>,
    pub bot: Vec<Word>,
    pub extra_words: Vec<Word>,
    pub size: usize,
}

pub fn average(values: impl Iterator<Item = u8>) -> Option<u8> {
    let (sum, count) = values.fold((0usize, 0usize), |(s, n), v| (s + v as usize, n + 1));
    (count != 0).then(|| (sum as f64 / count as f64).round() as u8)
}

impl Report {
    pub fn skill(&self) -> Option<u8> {
        average(self.turns.iter().skip(1).map(|t| t.play.skill))
    }
    pub fn luck(&self) -> Option<u8> {
        average(self.turns.iter().filter_map(|t| t.luck))
    }
    pub fn solved(&self) -> usize {
        self.puzzle
            .answers
            .iter()
            .filter(|w| self.puzzle.guesses.contains(w))
            .count()
    }

    pub fn summary(&self) -> String {
        let score = |n: Option<u8>| n.map_or("—".into(), |v| format!("{v}/99"));
        let mut s = format!(
            "QuordleBot  •  {}/4 solved in {} guesses\nSkill {}   Luck {}\n",
            self.solved(),
            self.turns.len(),
            score(self.skill()),
            score(self.luck())
        );
        for pair in self.puzzle.answers.chunks(2) {
            s.push('\n');
            let mut done = [false; 2];
            for &g in &self.puzzle.guesses {
                if done == [true; 2] {
                    break;
                }
                for (i, &a) in pair.iter().enumerate() {
                    if i == 1 {
                        s.push_str("   ");
                    }
                    if done[i] {
                        s.push_str("⬛⬛⬛⬛⬛");
                        continue;
                    }
                    for t in tiles(feedback(g, a)) {
                        s.push(['⬜', '🟨', '🟩'][t as usize]);
                    }
                    done[i] = g == a;
                }
                s.push('\n');
            }
        }
        s
    }
}

fn counts(pool: &[Id], row: &[u8]) -> [usize; 243] {
    let mut n = [0; 243];
    for &id in pool {
        n[row[id as usize] as usize] += 1;
    }
    n
}

// First-pass estimate of extra guesses beyond one submission per board.
// A probe works on all boards simultaneously, so favor the hardest pool.
fn cost(state: &Pools, row: &[u8], penalty: &[f64]) -> f64 {
    let mut sum = 0.0;
    let mut worst: f64 = 0.0;
    let mut hits = 0.0;
    for pool in state.iter().filter(|p| !p.is_empty()) {
        let mut ns = [0u16; 243];
        let mut value = 0.;
        for &id in pool {
            let k = &mut ns[row[id as usize] as usize];
            value += penalty[*k as usize];
            *k += 1;
        }
        hits += ns[WIN as usize] as f64 / pool.len() as f64;
        value /= pool.len() as f64;
        sum += value;
        worst = worst.max(value);
    }
    0.72 * worst + 0.28 * sum - hits
}

fn stats(state: &Pools, row: &[u8]) -> Stats {
    let mut result = Stats::default();
    for pool in state.iter().filter(|p| !p.is_empty()) {
        for (code, n) in counts(pool, row)
            .into_iter()
            .enumerate()
            .filter(|(_, n)| *n > 0)
        {
            let p = n as f64 / pool.len() as f64;
            result.groups += 1;
            result.largest = result.largest.max(n);
            result.bits -= p * p.log2();
            if code == WIN as usize {
                result.hit += p;
            } else {
                result.expected_left += p * n as f64;
            }
        }
    }
    result
}

fn apply(state: &mut Pools, row: &[u8], targets: [Id; 4]) {
    for (pool, answer) in state.iter_mut().zip(targets) {
        if pool.is_empty() {
            continue;
        }
        let code = row[answer as usize];
        if code == WIN {
            pool.clear();
        } else {
            pool.retain(|&i| row[i as usize] == code);
        }
    }
}

// Pools are equal or disjoint because all active boards receive the same guesses.
// Sample without replacement within identical pools. Enumerate small endgames.
fn worlds(state: &Pools, limit: usize) -> (Vec<[Id; 4]>, bool) {
    let mut total = 1usize;
    for (i, p) in state.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
        let reserved = state[..i]
            .iter()
            .filter(|other| other.first() == p.first())
            .count();
        total = total.saturating_mul(p.len() - reserved);
    }
    let mut worlds = vec![];
    if total <= limit {
        fn visit(state: &Pools, i: usize, mut answers: [Id; 4], worlds: &mut Vec<[Id; 4]>) {
            if i == 4 {
                worlds.push(answers);
                return;
            }
            if state[i].is_empty() {
                visit(state, i + 1, answers, worlds);
                return;
            }
            for &a in &state[i] {
                if !answers[..i].contains(&a) {
                    answers[i] = a;
                    visit(state, i + 1, answers, worlds);
                }
            }
        }
        visit(state, 0, [Id::MAX; 4], &mut worlds);
        return (worlds, true);
    }
    let mut seed = 0xb157_36af_4387_e613u64;
    for _ in 0..limit {
        let mut answers = [Id::MAX; 4];
        for (i, p) in state.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
            loop {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let a = p[seed as usize % p.len()];
                if !answers[..i].contains(&a) {
                    answers[i] = a;
                    break;
                }
            }
        }
        worlds.push(answers);
    }
    (worlds, false)
}

struct Solver<'a> {
    dict: &'a Dictionary,
    penalty: Vec<f64>,
    limit: usize,
}

impl<'a> Solver<'a> {
    fn new(dict: &'a Dictionary, limit: usize) -> Self {
        let extra = |n: usize| {
            if n <= 5 {
                n.saturating_sub(1) as f64
            } else {
                n as f64 * (0.8 + 0.37 * (n as f64 / 5.).log2())
            }
        };
        let penalty = (0..dict.words.len())
            .map(|n| extra(n + 1) - extra(n))
            .collect();
        Self {
            dict,
            penalty,
            limit,
        }
    }

    // Continuation policy for all comparisons. Only feedback enters the next decision.
    fn follow(&self, pools: &Pools) -> Option<Id> {
        if let Some(p) = pools.iter().find(|p| p.len() == 1) {
            return Some(p[0]);
        }
        let mut best = None;
        let mut low = f64::INFINITY;
        for (i, p) in pools.iter().enumerate().filter(|(_, p)| !p.is_empty()) {
            if pools[..i].iter().any(|q| q.first() == p.first()) {
                continue;
            }
            for &id in p.iter().take(8) {
                let cost = cost(pools, &self.dict.rows[id as usize], &self.penalty);
                if cost < low {
                    best = Some(id);
                    low = cost;
                }
            }
        }
        best
    }

    fn rollout(&self, pools: &Pools, first: &[u8], targets: [Id; 4]) -> (usize, usize) {
        let mut p = pools.clone();
        apply(&mut p, first, targets);
        let left = p.iter().map(Vec::len).sum();
        let mut turns = 1;
        while let Some(id) = self.follow(&p) {
            apply(&mut p, &self.dict.rows[id as usize], targets);
            turns += 1;
        }
        (turns, left)
    }

    fn shortlist(&self, state: &Pools) -> Vec<Id> {
        let mut order: Vec<_> = self
            .dict
            .rows
            .par_iter()
            .enumerate()
            .map(|(i, row)| (cost(state, row, &self.penalty), i as Id))
            .collect();
        order.sort_unstable_by(|a, b| a.partial_cmp(b).unwrap());
        let mut ids: Vec<_> = order.iter().take(16).map(|x| x.1).collect();
        for pool in state.iter().filter(|p| !p.is_empty()) {
            for &(_, id) in order
                .iter()
                .filter(|(_, id)| pool.binary_search(id).is_ok())
                .take(3)
            {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
        }
        ids
    }

    fn evaluate(&self, state: &Pools, play: Option<Word>) -> Evaluation {
        let (cases, exhaustive) = worlds(state, self.limit);
        let ids = self.shortlist(state);
        let mut guesses: Vec<_> = ids.iter().map(|&i| self.dict.words[i as usize]).collect();
        if let Some(g) = play
            && !guesses.contains(&g)
        {
            guesses.push(g);
        }
        let mut scores: Vec<_> = guesses
            .par_iter()
            .map(|&g| {
                let custom;
                let row = if let Some(id) = self.dict.id(g) {
                    &self.dict.rows[id as usize]
                } else {
                    custom = self.dict.words.iter().map(|&a| feedback(g, a)).collect();
                    &custom
                };
                let outcomes: Vec<_> = cases
                    .par_iter()
                    .with_min_len(32)
                    .map(|&a| self.rollout(state, row, a))
                    .collect();
                let turns = outcomes.iter().map(|r| r.0).sum::<usize>() as f64 / cases.len() as f64;
                let pick = Pick {
                    word: g,
                    turns,
                    paired_error: 0.,
                    stats: stats(state, row),
                    left: [0; 4],
                    skill: 0,
                };
                (pick, outcomes)
            })
            .collect();
        // The benchmark is chosen from the bot's own shortlist, independent of the player's move.
        scores[..ids.len()].sort_by(|(a, _), (b, _)| {
            a.turns
                .total_cmp(&b.turns)
                .then_with(|| b.stats.hit.total_cmp(&a.stats.hit))
                .then_with(|| b.stats.bits.total_cmp(&a.stats.bits))
        });
        let best = scores[0].0.turns;
        for (pick, _) in &mut scores {
            pick.skill = (99. - 60. * (pick.turns - best)).round().clamp(0., 99.) as u8;
        }
        let actual = play.map(|g| scores.iter().find(|(p, _)| p.word == g).unwrap().clone());
        if !exhaustive && let Some((played, baseline)) = &actual {
            let n = baseline.len() as f64;
            for (pick, outcomes) in &mut scores {
                let mean = pick.turns - played.turns;
                let ss = outcomes
                    .iter()
                    .zip(baseline)
                    .map(|(a, b)| (a.0 as f64 - b.0 as f64 - mean).powi(2))
                    .sum::<f64>();
                pick.paired_error = (ss / (n * (n - 1.))).sqrt();
            }
        }
        Evaluation {
            picks: scores.into_iter().take(5).map(|(p, _)| p).collect(),
            actual,
            exhaustive,
        }
    }
}

struct Evaluation {
    picks: Vec<Pick>,
    actual: Option<(Pick, Vec<(usize, usize)>)>,
    exhaustive: bool,
}

fn remaining(before: &[Vec<Word>; 4], answers: [Word; 4], g: Word) -> [usize; 4] {
    std::array::from_fn(|i| {
        if g == answers[i] {
            return 0;
        }
        let code = feedback(g, answers[i]);
        before[i]
            .iter()
            .filter(|&&a| feedback(g, a) == code)
            .count()
    })
}

fn luck(outcomes: &[(usize, usize)], left: usize) -> Option<u8> {
    if outcomes.iter().all(|r| r.1 == left) {
        return None;
    }
    let sum: usize = outcomes
        .iter()
        .map(|r| {
            if r.1 > left {
                2
            } else {
                usize::from(r.1 == left)
            }
        })
        .sum();
    Some((99. * sum as f64 / (2 * outcomes.len()) as f64).round() as u8)
}

pub fn analyze(puzzle: Puzzle, limit: usize) -> Report {
    let base = dictionary();
    let extra_words: Vec<_> = puzzle
        .answers
        .iter()
        .copied()
        .filter(|&w| base.id(w).is_none())
        .collect();
    let extended;
    let dict = if extra_words.is_empty() {
        base
    } else {
        let mut words = base.words.clone();
        words.extend_from_slice(&extra_words);
        extended = Dictionary::new(words);
        &extended
    };
    let size = dict.words.len();
    let targets = puzzle.answers.map(|w| dict.id(w).unwrap());
    let solver = Solver::new(dict, limit);
    let mut state = dict.initial();
    let mut turns = vec![];
    for &g in &puzzle.guesses {
        let before = state.each_ref().map(|p| {
            p.iter()
                .map(|&id| dict.words[id as usize])
                .collect::<Vec<_>>()
        });
        let Evaluation {
            mut picks,
            actual,
            exhaustive,
        } = solver.evaluate(&state, Some(g));
        let (mut play, outcomes) = actual.unwrap();
        for p in picks.iter_mut().chain([&mut play]) {
            p.left = remaining(&before, puzzle.answers, p.word);
        }
        let row: Vec<_> = dict.words.iter().map(|&a| feedback(g, a)).collect();
        apply(&mut state, &row, targets);
        let uncertainty: f64 = state.iter().map(|p| (p.len().max(1) as f64).log2()).sum();
        let info = 1. - uncertainty / (4. * (size as f64).log2());
        let luck = luck(&outcomes, play.left.iter().sum());
        turns.push(Turn {
            play,
            picks,
            luck,
            info,
            before,
            trials: outcomes.len(),
            exhaustive,
        });
    }
    let mut bot = vec![];
    state = dict.initial();
    while state.iter().any(|p| !p.is_empty()) && bot.len() < 9 {
        let pick = if puzzle.guesses.starts_with(&bot) && bot.len() < turns.len() {
            turns[bot.len()].picks[0].word
        } else {
            solver.evaluate(&state, None).picks[0].word
        };
        bot.push(pick);
        apply(
            &mut state,
            &dict.rows[dict.id(pick).unwrap() as usize],
            targets,
        );
    }
    Report {
        limit,
        puzzle,
        turns,
        bot,
        extra_words,
        size,
    }
}

pub fn groups(pool: &[Word], guess: Word, answer: Word) -> Vec<(u8, Vec<Word>)> {
    let mut map = BTreeMap::new();
    for &a in pool {
        map.entry(feedback(guess, a))
            .or_insert_with(Vec::new)
            .push(a);
    }
    let mut groups: Vec<_> = map.into_iter().collect();
    let actual = feedback(guess, answer);
    groups.sort_by_key(|(code, words)| (*code != actual, std::cmp::Reverse(words.len())));
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identical_pools_are_sampled_without_duplicate_answers() {
        let state = [vec![0, 1, 2], vec![], vec![3, 4], vec![0, 1, 2]];
        let (cases, exact) = worlds(&state, 12);
        assert!(exact);
        assert_eq!(cases.len(), 12);
        assert!(cases.iter().all(|v| v[0] != v[3]));
        let (sample, exact) = worlds(&state, 10);
        assert!(!exact);
        assert_eq!(sample.len(), 10);
        assert!(sample.iter().all(|v| v[0] != v[3]));
    }

    #[test]
    fn one_known_board_requires_one_guess() {
        let dict = Dictionary::new(["BLOOM", "CHAIR", "SPICE", "FLINT"].map(word).to_vec());
        let state = [vec![], vec![], vec![2], vec![]];
        let result = Solver::new(&dict, 64).evaluate(&state, Some(word("CHAIR")));
        assert_eq!(result.picks[0].word, word("SPICE"));
        assert_eq!(result.picks[0].turns, 1.);
        assert_eq!(result.actual.unwrap().0.turns, 2.);
    }
}
