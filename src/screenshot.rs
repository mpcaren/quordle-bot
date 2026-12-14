//! Reads a finished Quordle game from a screenshot, entirely on this device.
//!
//! Tiles are found by their colors, grouped into rows of five and then into the four boards.
//! Letters are matched against Roboto, the font Quordle uses, and every copy of a guess on the
//! four boards votes. The tile colors must agree with the letters read, which lets a misread
//! letter be repaired. An unsolved board's answer is inferred from its colors when the word
//! list allows only one.
use crate::engine::{Word, feedback, name, word};
use image::RgbImage;
use std::sync::OnceLock;

mod results;

/// What a screenshot yielded. Answers that couldn't be determined are empty.
#[derive(Debug, Clone, PartialEq)]
pub struct Scan {
    pub guesses: Vec<String>,
    pub answers: [String; 4],
    pub patterns: [Vec<u8>; 4],
    /// Editor field indices worth checking: 0–8 are guesses, 9–12 are answers.
    pub doubtful: Vec<usize>,
}

impl Scan {
    fn panel(answers: [String; 4]) -> Self {
        Self {
            guesses: vec![],
            answers,
            patterns: Default::default(),
            doubtful: (9..13).collect(),
        }
    }

    pub fn pair(mut self, mut other: Self) -> Result<Self, String> {
        if self.guesses.is_empty() {
            std::mem::swap(&mut self, &mut other);
        }
        if self.guesses.is_empty() || !other.guesses.is_empty() {
            return Err("Choose one board screenshot and one results panel.".into());
        }
        // Verify even the missed words against the original tile patterns.
        // This also catches a different game's results and many OCR errors.
        for (b, answer) in other.answers.iter().enumerate() {
            if answer.len() != 5
                || !answer.bytes().all(|c| c.is_ascii_uppercase())
                || self.patterns[b].is_empty()
                || self.patterns[b].len() > self.guesses.len()
                || self.patterns[b]
                    .iter()
                    .zip(&self.guesses)
                    .any(|(&code, g)| {
                        g.len() != 5
                            || !g.bytes().all(|c| c.is_ascii_uppercase())
                            || feedback(word(g), word(answer)) != code
                    })
            {
                return Err(format!(
                    "Board {} doesn’t match the results. Check the guesses and screenshots.",
                    b + 1
                ));
            }
        }
        self.answers = other.answers;
        self.doubtful.retain(|&i| i < 9);
        Ok(self)
    }
}

pub fn scan_bytes(bytes: &[u8]) -> Result<Scan, String> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|_| "Couldn’t detect the image format.")?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let img = reader.decode().map_err(|_| {
        "That file isn't an image QuordleBot can read. Use PNG or JPEG.".to_string()
    })?;
    scan(&img.into_rgb8())
}

const NO_BOARDS: &str = "QuordleBot couldn't find four Quordle boards in that image. Capture all four boards of a finished game.";

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Gray = 0,
    Diff = 1,
    Correct = 2,
}

fn classify(p: [u8; 3]) -> Option<Kind> {
    let [r, g, b] = p.map(f32::from);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    if max > 115. && max - min > 0.45 * max {
        let d = max - min;
        let hue = if max == r {
            60. * (((g - b) / d) % 6.)
        } else if max == g {
            60. * ((b - r) / d + 2.)
        } else {
            60. * ((r - g) / d + 4.)
        };
        let hue = (hue + 360.) % 360.;
        return match hue {
            // Green, or orange in the high-contrast palette.
            h if (128.0..=188.).contains(&h) || (14.0..37.).contains(&h) => Some(Kind::Correct),
            // Yellow, or blue in the high-contrast palette.
            h if (37.0..=64.).contains(&h) || (195.0..=236.).contains(&h) => Some(Kind::Diff),
            _ => None,
        };
    }
    let mean = (r + g + b) / 3.;
    // Unplayed tiles are zinc-700 in dark mode and zinc-200 in light mode.
    (max - min <= 16. && ((mean - 65.).abs() <= 15. || (mean - 229.).abs() <= 10.))
        .then_some(Kind::Gray)
}

fn lum(p: [u8; 3]) -> f32 {
    0.299 * p[0] as f32 + 0.587 * p[1] as f32 + 0.114 * p[2] as f32
}

#[derive(Clone, Debug)]
struct Tile {
    kind: Kind,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    bg: f32,
}

impl Tile {
    fn w(&self) -> f32 {
        (self.x1 - self.x0 + 1) as f32
    }
    fn h(&self) -> f32 {
        (self.y1 - self.y0 + 1) as f32
    }
    fn cx(&self) -> f32 {
        (self.x0 + self.x1) as f32 / 2.
    }
    fn cy(&self) -> f32 {
        (self.y0 + self.y1) as f32 / 2.
    }
}

/// Flood-fills same-kind pixels into tiles.
fn components(img: &RgbImage) -> Vec<Tile> {
    let (w, h) = (img.width() as i32, img.height() as i32);
    let mut kinds: Vec<Option<Kind>> = img.pixels().map(|p| classify(p.0)).collect();
    let mut tiles = vec![];
    let mut stack = vec![];
    for start in 0..kinds.len() {
        let Some(kind) = kinds[start].take() else {
            continue;
        };
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        let (mut n, mut sum) = (0usize, 0f32);
        stack.push(start);
        while let Some(i) = stack.pop() {
            let (x, y) = ((i as i32) % w, (i as i32) / w);
            x0 = x0.min(x);
            x1 = x1.max(x);
            y0 = y0.min(y);
            y1 = y1.max(y);
            n += 1;
            sum += lum(img.get_pixel(x as u32, y as u32).0);
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    continue;
                }
                let j = (ny * w + nx) as usize;
                if kinds[j] == Some(kind) {
                    kinds[j] = None;
                    stack.push(j);
                }
            }
        }
        let t = Tile {
            kind,
            x0,
            y0,
            x1,
            y1,
            bg: sum / n as f32,
        };
        let (tw, th) = (t.w(), t.h());
        if tw < 8. || th < 8. || (n as f32) < 0.5 * tw * th || !(0.55..=2.8).contains(&(tw / th)) {
            continue;
        }
        tiles.push(t);
    }
    tiles
}

/// Five equally spaced, equally sized tiles at the same height.
#[derive(Clone, Debug)]
struct Run {
    tiles: [usize; 5],
    x0: f32,
    cy: f32,
    w: f32,
    h: f32,
}

fn runs(tiles: &[Tile]) -> Vec<Run> {
    let mut usable: Vec<usize> = (0..tiles.len()).collect();
    usable.sort_by(|&a, &b| tiles[a].cy().total_cmp(&tiles[b].cy()));
    let mut lines: Vec<Vec<usize>> = vec![];
    for i in usable {
        let t = &tiles[i];
        let line = lines.iter_mut().rev().take(6).find(|l| {
            let f = &tiles[l[0]];
            (f.cy() - t.cy()).abs() < 0.3 * f.h() && (f.h() - t.h()).abs() < 0.2 * f.h()
        });
        match line {
            Some(l) => l.push(i),
            None => lines.push(vec![i]),
        }
    }
    let mut out = vec![];
    for mut line in lines {
        line.sort_by(|&a, &b| tiles[a].cx().total_cmp(&tiles[b].cx()));
        let mut chain = vec![line[0]];
        let mut flush = |chain: &Vec<usize>| {
            if chain.len() != 5 {
                return;
            }
            let ws: Vec<f32> = chain.iter().map(|&i| tiles[i].w()).collect();
            let wmin = ws.iter().cloned().fold(f32::MAX, f32::min);
            let wmax = ws.iter().cloned().fold(0., f32::max);
            let steps: Vec<f32> = chain
                .windows(2)
                .map(|p| tiles[p[1]].cx() - tiles[p[0]].cx())
                .collect();
            let smin = steps.iter().cloned().fold(f32::MAX, f32::min);
            let smax = steps.iter().cloned().fold(0., f32::max);
            if wmax <= 1.2 * wmin && smax <= 1.15 * smin {
                let t = &tiles[chain[0]];
                out.push(Run {
                    tiles: chain.clone().try_into().unwrap(),
                    x0: t.x0 as f32,
                    cy: chain.iter().map(|&i| tiles[i].cy()).sum::<f32>() / 5.,
                    w: ws.iter().sum::<f32>() / 5.,
                    h: chain.iter().map(|&i| tiles[i].h()).sum::<f32>() / 5.,
                });
            }
        };
        for p in line.windows(2) {
            let (a, b) = (&tiles[p[0]], &tiles[p[1]]);
            let step = b.cx() - a.cx();
            if step >= 0.8 * a.w() && step <= 1.4 * a.w() && (a.w() - b.w()).abs() < 0.2 * a.w() {
                chain.push(p[1]);
            } else {
                flush(&chain);
                chain = vec![p[1]];
            }
        }
        flush(&chain);
    }
    out
}

/// Boards in reading order, each a list of rows from the top.
fn boards(runs: &[Run]) -> Option<[Vec<Run>; 4]> {
    let mut columns: Vec<Vec<Run>> = vec![];
    for r in runs {
        match columns
            .iter_mut()
            .find(|c| (c[0].x0 - r.x0).abs() < 0.4 * c[0].w && (c[0].w - r.w).abs() < 0.15 * c[0].w)
        {
            Some(c) => c.push(r.clone()),
            None => columns.push(vec![r.clone()]),
        }
    }
    columns.sort_by_key(|c| std::cmp::Reverse(c.len()));
    columns.truncate(2);
    if columns.len() < 2 || (columns[0][0].w - columns[1][0].w).abs() > 0.15 * columns[0][0].w {
        return None;
    }
    columns.sort_by(|a, b| a[0].x0.total_cmp(&b[0].x0));
    let mut halves = vec![];
    for mut c in columns {
        c.sort_by(|a, b| a.cy.total_cmp(&b.cy));
        let h = c[0].h;
        let mut steps: Vec<f32> = c
            .windows(2)
            .map(|p| p[1].cy - p[0].cy)
            .filter(|&d| d < 1.5 * h)
            .collect();
        steps.sort_by(f32::total_cmp);
        let pitch = steps.get(steps.len() / 2).copied().unwrap_or(1.1 * h);
        let mut groups: Vec<Vec<Run>> = vec![vec![c[0].clone()]];
        for p in c.windows(2) {
            if p[1].cy - p[0].cy > 1.35 * pitch {
                groups.push(vec![]);
            }
            groups.last_mut().unwrap().push(p[1].clone());
        }
        if groups.len() != 2 || groups.iter().any(|g| g.len() > 9) {
            return None;
        }
        halves.push(groups);
    }
    let [left, right]: [Vec<Vec<Run>>; 2] = halves.try_into().ok()?;
    let [l1, l3]: [Vec<Run>; 2] = left.try_into().ok()?;
    let [r2, r4]: [Vec<Run>; 2] = right.try_into().ok()?;
    let h = l1[0].h;
    if (l1[0].cy - r2[0].cy).abs() > 0.5 * h || (l3[0].cy - r4[0].cy).abs() > 0.5 * h {
        return None;
    }
    Some([l1, r2, l3, r4])
}

const GW: usize = 30;
const GH: usize = 24;
type Glyph = Vec<f32>;

/// Scales a glyph so its height spans 20 cells, centered, then normalizes for correlation.
fn normalize(ink: impl Fn(i32, i32) -> f32, x0: i32, y0: i32, x1: i32, y1: i32) -> Option<Glyph> {
    let (mut bx0, mut by0, mut bx1, mut by1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    for y in y0..=y1 {
        for x in x0..=x1 {
            if ink(x, y) > 0.4 {
                bx0 = bx0.min(x);
                bx1 = bx1.max(x);
                by0 = by0.min(y);
                by1 = by1.max(y);
            }
        }
    }
    if bx0 > bx1 || by1 - by0 < 4 {
        return None;
    }
    let scale = 20. / (by1 - by0 + 1) as f32;
    let (cx, cy) = ((bx0 + bx1) as f32 / 2. + 0.5, (by0 + by1) as f32 / 2. + 0.5);
    let sample = |x: f32, y: f32| {
        let (fx, fy) = (x - 0.5, y - 0.5);
        let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
        let (tx, ty) = (fx - ix as f32, fy - iy as f32);
        let at = |x: i32, y: i32| {
            if x < x0 || x > x1 || y < y0 || y > y1 {
                0.
            } else {
                ink(x, y)
            }
        };
        (at(ix, iy) * (1. - tx) + at(ix + 1, iy) * tx) * (1. - ty)
            + (at(ix, iy + 1) * (1. - tx) + at(ix + 1, iy + 1) * tx) * ty
    };
    let mut g = vec![0f32; GW * GH];
    for v in 0..GH {
        for u in 0..GW {
            let mut s = 0.;
            for a in 0..3 {
                for b in 0..3 {
                    let ou = u as f32 + (a as f32 + 0.5) / 3. - GW as f32 / 2.;
                    let ov = v as f32 + (b as f32 + 0.5) / 3. - GH as f32 / 2.;
                    s += sample(cx + ou / scale, cy + ov / scale);
                }
            }
            g[v * GW + u] = s / 9.;
        }
    }
    let mean = g.iter().sum::<f32>() / g.len() as f32;
    g.iter_mut().for_each(|x| *x -= mean);
    let norm = g.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
    g.iter_mut().for_each(|x| *x /= norm);
    Some(g)
}

fn templates() -> &'static Vec<(u8, Glyph)> {
    static T: OnceLock<Vec<(u8, Glyph)>> = OnceLock::new();
    T.get_or_init(|| {
        let sheet = image::load_from_memory(include_bytes!("../assets/glyphs.png"))
            .unwrap()
            .to_rgb8();
        let (cw, ch) = (sheet.width() as i32 / 26, 84);
        let ink = |x: i32, y: i32| 1. - lum(sheet.get_pixel(x as u32, y as u32).0) / 255.;
        let mut out = vec![];
        for r in 0..sheet.height() as i32 / ch {
            for i in 0..26 {
                let (x0, y0) = (i * cw, r * ch);
                if let Some(g) = normalize(ink, x0, y0, x0 + cw - 1, y0 + ch - 1) {
                    out.push((b'A' + i as u8, g));
                }
            }
        }
        out
    })
}

/// Correlation with each letter's best-matching template.
fn scores(g: &Glyph) -> [f32; 26] {
    let mut s = [-1f32; 26];
    for (letter, t) in templates() {
        let c: f32 = g.iter().zip(t).map(|(a, b)| a * b).sum();
        let k = (letter - b'A') as usize;
        s[k] = s[k].max(c);
    }
    s
}

/// The tile's letter as ink: contrast with the tile color, scaled by contrast with the text.
/// A small inset keeps the rounded corners and the board behind them out.
fn glyph(img: &RgbImage, t: &Tile) -> Option<Glyph> {
    let inset = (0.1 * t.w().min(t.h())).ceil() as i32;
    let text = if t.bg < 110. { 255. } else { 0. };
    let contrast = (text - t.bg).abs().max(30.);
    let ink = |x: i32, y: i32| {
        ((lum(img.get_pixel(x as u32, y as u32).0) - t.bg).abs() / contrast).min(1.)
    };
    normalize(ink, t.x0 + inset, t.y0 + inset, t.x1 - inset, t.y1 - inset)
}

fn all_words() -> &'static Vec<Word> {
    static W: OnceLock<Vec<Word>> = OnceLock::new();
    W.get_or_init(|| {
        include_str!("../assets/words.txt")
            .lines()
            .map(word)
            .collect()
    })
}

fn code(digits: [u8; 5]) -> u8 {
    digits.iter().fold(0, |c, &d| c * 3 + d)
}

pub fn scan(img: &RgbImage) -> Result<Scan, String> {
    if img.width() < 80 || img.height() < 32 {
        return Err(NO_BOARDS.into());
    }
    // Very large captures are reduced so tiles stay well above the minimum size.
    let small;
    let img = if img.width().max(img.height()) > 2600 {
        let f = 2600. / img.width().max(img.height()) as f32;
        small = image::imageops::resize(
            img,
            (img.width() as f32 * f) as u32,
            (img.height() as f32 * f) as u32,
            image::imageops::FilterType::Triangle,
        );
        &small
    } else {
        img
    };
    let tiles = components(img);
    let Some(boards) = boards(&runs(&tiles)) else {
        // The page scrolls to a separate results panel on many screens.
        let answers = results::read(img).ok_or(NO_BOARDS)?;
        return Ok(Scan::panel(answers));
    };
    let n = boards.iter().map(Vec::len).max().unwrap();
    // Letter scores summed over every board that shows the guess.
    let mut votes = vec![[[0f32; 26]; 5]; n];
    let mut seen = vec![0f32; n];
    let mut colors = [vec![], vec![], vec![], vec![]];
    for (b, rows) in boards.iter().enumerate() {
        for (r, run) in rows.iter().enumerate() {
            colors[b].push(run.tiles.map(|i| tiles[i].kind as u8));
            seen[r] += 1.;
            for (c, &i) in run.tiles.iter().enumerate() {
                let g = glyph(img, &tiles[i])
                    .ok_or("Some tiles in that image have no letter. Capture a finished game.")?;
                for (v, s) in votes[r][c].iter_mut().zip(scores(&g)) {
                    *v += s;
                }
            }
        }
    }
    // Ranked letter choices for each square, with the average correlation.
    let ranked: Vec<[Vec<(u8, f32)>; 5]> = (0..n)
        .map(|r| {
            std::array::from_fn(|c| {
                let mut v: Vec<(u8, f32)> = (0..26)
                    .map(|k| (b'A' + k as u8, votes[r][c][k] / seen[r]))
                    .collect();
                v.sort_by(|a, b| b.1.total_cmp(&a.1));
                v.truncate(4);
                v
            })
        })
        .collect();
    let mut guesses: Vec<Word> = ranked
        .iter()
        .map(|r| std::array::from_fn(|c| r[c][0].0))
        .collect();
    let mut doubtful: Vec<usize> = vec![];
    for (r, row) in ranked.iter().enumerate() {
        if row.iter().any(|c| c[0].1 < 0.55 || c[0].1 - c[1].1 < 0.04) {
            doubtful.push(r);
        }
    }
    for (b, rows) in colors.iter().enumerate() {
        let solved = rows.last().is_some_and(|d| d.iter().all(|&x| x == 2));
        if rows.len() < n && !solved {
            return Err(format!(
                "Board {} stops before the last guess without being solved. Capture a finished game.",
                b + 1
            ));
        }
    }
    // Letters must reproduce the colors on solved boards. Try other likely letters if not.
    let mismatches = |g: &[Word]| -> usize {
        colors
            .iter()
            .filter(|rows| rows.last().is_some_and(|d| d.iter().all(|&x| x == 2)))
            .map(|rows| {
                let answer = g[rows.len() - 1];
                rows.iter()
                    .zip(g)
                    .filter(|(d, w)| feedback(**w, answer) != code(**d))
                    .count()
            })
            .sum()
    };
    // Low-resolution captures can make S/B and Q/O indistinguishable. Break a
    // close tie only for a single plausible dictionary correction, keeping it
    // marked for review and never introducing additional color conflicts.
    for &r in &doubtful {
        if all_words().contains(&guesses[r]) {
            continue;
        }
        let mut alternatives = Vec::new();
        for (c, choices) in ranked[r].iter().enumerate() {
            for &(letter, score) in &choices[1..] {
                if choices[0].1 - score > 0.06 {
                    break;
                }
                let mut candidate = guesses[r];
                candidate[c] = letter;
                if all_words().contains(&candidate) {
                    alternatives.push(candidate);
                }
            }
        }
        if let [candidate] = alternatives[..] {
            let mut trial = guesses.clone();
            trial[r] = candidate;
            if mismatches(&trial) <= mismatches(&guesses) {
                guesses = trial;
            }
        }
    }
    let mut wrong = mismatches(&guesses);
    while wrong > 0 {
        let mut best: Option<(usize, f32, usize, usize, u8)> = None;
        for r in 0..n {
            for c in 0..5 {
                for &(letter, score) in &ranked[r][c][1..] {
                    let mut trial = guesses.clone();
                    trial[r][c] = letter;
                    let m = mismatches(&trial);
                    let cost = ranked[r][c][0].1 - score;
                    if m < wrong && best.is_none_or(|b| (m, cost) < (b.0, b.1)) {
                        best = Some((m, cost, r, c, letter));
                    }
                }
            }
        }
        let Some((m, _, r, c, letter)) = best else {
            break;
        };
        guesses[r][c] = letter;
        doubtful.push(r);
        wrong = m;
    }
    let mut answers: [String; 4] = Default::default();
    for (b, rows) in colors.iter().enumerate() {
        let solved = rows.last().unwrap().iter().all(|&x| x == 2);
        if solved {
            answers[b] = name(guesses[rows.len() - 1]);
            for (i, (digits, guess)) in rows.iter().zip(&guesses).enumerate() {
                if feedback(*guess, guesses[rows.len() - 1]) != code(*digits) {
                    doubtful.push(i);
                    doubtful.push(rows.len() - 1);
                }
            }
            if doubtful.contains(&(rows.len() - 1)) {
                doubtful.push(9 + b);
            }
            continue;
        }
        let fits: Vec<Word> = all_words()
            .iter()
            .copied()
            .filter(|&a| {
                rows.iter()
                    .zip(&guesses)
                    .all(|(d, &g)| feedback(g, a) == code(*d))
            })
            .collect();
        // Even a unique dictionary match can be wrong if the answer is outside it.
        doubtful.push(9 + b);
        if let [only] = fits[..] {
            answers[b] = name(only);
        }
    }
    doubtful.sort();
    doubtful.dedup();
    let board = Scan {
        guesses: guesses.into_iter().map(name).collect(),
        answers,
        patterns: colors.map(|rows| rows.into_iter().map(code).collect()),
        doubtful,
    };
    if board.doubtful.iter().any(|&i| i >= 9)
        && let Some(answers) = results::read(img)
        && let Ok(combined) = board.clone().pair(Scan::panel(answers))
    {
        return Ok(combined);
    }
    Ok(board)
}
