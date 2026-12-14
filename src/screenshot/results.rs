//! Read the four underlined answer links in a results panel. The two inner
//! edges line up across rows, even when individual letters vary in width.
use super::{RgbImage, normalize, scores};

#[derive(Clone, Copy, Debug)]
struct Line {
    left: i32,
    right: i32,
    y: i32,
}

impl Line {
    fn width(self) -> i32 {
        self.right - self.left
    }
}

fn colored([r, g, b]: [u8; 3]) -> bool {
    // Rose, green, or high-contrast orange text.
    let (r, g, b) = (r as i32, g as i32, b as i32);
    (r > g + 60 && r > b + 50) || (g > r + 50 && g > b + 25)
}

fn lines(img: &RgbImage) -> Vec<Line> {
    let mut lines: Vec<Line> = vec![];
    for (y, row) in img.rows().enumerate() {
        let mut start = 0;
        let mut last = None;
        let mut count = 0;
        for (x, ink) in row.map(|p| colored(p.0)).chain([false]).enumerate() {
            // Browsers interrupt an underline at the tail of a Q.
            if ink {
                if last.is_none_or(|prev| x > prev + 11) {
                    start = x;
                    count = 0;
                }
                last = Some(x);
                count += 1;
                continue;
            }
            if last.is_none_or(|prev| prev + 1 != x) {
                continue;
            }
            let width = x - start;
            if (24..=440).contains(&width) && count * 10 >= width * 9 && y > width / 4 {
                let line = Line {
                    left: start as i32,
                    right: x as i32,
                    y: y as i32,
                };
                // Only keep the top edge of an underline.
                let prev = img.get_pixel((start + width / 2) as u32, y as u32 - 1).0;
                if !colored(prev) {
                    lines.push(line);
                    if lines.len() > 1000 {
                        return vec![];
                    }
                }
            }
        }
    }
    lines
}

pub(super) fn read(img: &RgbImage) -> Option<[String; 4]> {
    let lines = lines(img);
    for (i, &a) in lines.iter().enumerate() {
        for &b in lines[i + 1..].iter().take_while(|b| b.y - a.y <= 2) {
            let gap = b.left - a.right;
            let plausible = |l: Line| (gap / 3..=gap * 9 / 10).contains(&l.width());
            if !plausible(a) || !plausible(b) {
                continue;
            }
            let lower =
                |l: &&Line| (gap / 4..=gap * 9 / 20).contains(&(l.y - a.y)) && plausible(**l);
            let mut bottom = lines[i + 1..].iter().filter(lower);
            let Some(&c) = bottom.find(|c| (c.right - a.right).abs() <= 2) else {
                continue;
            };
            let Some(&d) = bottom.find(|d| (d.left - b.left).abs() <= 2 && (d.y - c.y).abs() <= 2)
            else {
                continue;
            };
            let [Some(w), Some(x), Some(y), Some(z)] =
                [a, b, c, d].map(|l| read_word(img, l, c.y - a.y))
            else {
                continue;
            };
            let answers = [w, x, y, z];
            if answers
                .iter()
                .enumerate()
                .all(|(i, w)| !answers[..i].contains(w))
            {
                return Some(answers);
            }
        }
    }
    None
}

fn read_word(img: &RgbImage, line: Line, pitch: i32) -> Option<String> {
    let bottom = line.y - 1;
    let top = (line.y - pitch * 2 / 3).max(0);
    // Normalize the contrast of antialiased text against its own background.
    let pixel = |x: i32, y: i32| img.get_pixel(x as u32, y as u32).0.map(f32::from);
    let bg = pixel(line.left, top);
    let fg = pixel(line.left + line.width() / 2, line.y);
    let contrast = |p: [f32; 3]| {
        (0..3)
            .map(|k| (p[k] - bg[k]) * (fg[k] - bg[k]))
            .sum::<f32>()
    };
    let scale = contrast(fg);
    if scale < 2500. {
        return None;
    }
    let ink = |x, y| (contrast(pixel(x, y)) / scale).clamp(0., 1.);
    let mut spans = vec![];
    let mut start = None;
    for x in line.left..=line.right {
        if x < line.right && (top..=bottom).any(|y| ink(x, y) > 0.46) {
            start.get_or_insert(x);
        } else if let Some(left) = start.take() {
            spans.push((left, x));
        }
    }
    let recognize = |(left, right)| {
        let shape = normalize(ink, left, top, right - 1, bottom)?;
        let (k, confidence) = scores(&shape)
            .into_iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(&b.1))?;
        let mut letter = (b'A' + k as u8) as char;
        if letter == 'O' && (left..right).any(|x| ink(x, line.y) < 0.3) {
            letter = 'Q';
        }
        Some((letter, confidence))
    };
    // Adjacent glyphs such as AT can overlap horizontally. Split the pair
    // where the two halves most resemble independent letters.
    if !(3..=5).contains(&spans.len()) {
        return None;
    }
    while spans.len() < 5 {
        let (i, &(l, r)) = spans.iter().enumerate().max_by_key(|&(_, &(l, r))| r - l)?;
        let (_, mid) = (l + pitch / 6..=r - pitch / 6)
            .filter_map(|mid| {
                let a = recognize((l, mid))?.1;
                let b = recognize((mid, r))?.1;
                Some((a + b, mid))
            })
            .max_by(|a, b| a.0.total_cmp(&b.0))?;
        spans.splice(i..=i, [(l, mid), (mid, r)]);
    }
    spans
        .into_iter()
        .map(|span| {
            let (letter, confidence) = recognize(span)?;
            (confidence >= 0.5).then_some(letter)
        })
        .collect()
}
