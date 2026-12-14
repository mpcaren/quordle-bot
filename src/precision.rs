use crate::engine::{Puzzle, Report, analyze};
use std::{fs, path::PathBuf, time::Instant};

pub fn trials(position: f32) -> usize {
    (64. * 2f32.powf(10. * position.clamp(0., 1.))).round() as usize
}

pub fn duration(seconds: f64) -> String {
    if seconds < 1. {
        format!("{:.0} ms", 1000. * seconds)
    } else {
        format!("{seconds:.2} s")
    }
}

fn path() -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        return std::env::var_os("HOME")
            .map(|h| PathBuf::from(h).join("Library/Application Support/QuordleBot/precision"));
    }
    std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("XDG_CONFIG_HOME"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .map(|p| p.join("QuordleBot").join("precision"))
}

pub fn load() -> f32 {
    path()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|s| s.parse::<f32>().ok())
        .filter(|v| (0.0..=1.).contains(v))
        .unwrap_or(0.5)
}

pub fn save(position: f32) -> std::io::Result<()> {
    let file = path().ok_or(std::io::ErrorKind::NotFound)?;
    fs::create_dir_all(file.parent().unwrap())?;
    fs::write(file, position.to_string())
}

#[derive(Clone, Copy, Default)]
pub struct Timing {
    base: f64,
    slope: f64,
    pub last: f64,
}

impl Timing {
    pub fn estimate(self, position: f32) -> f64 {
        self.base + self.slope * trials(position) as f64
    }

    pub fn run(mut self, puzzle: Puzzle, position: f32) -> (Self, Report) {
        let timed = |puzzle, n| {
            let start = Instant::now();
            let r = analyze(puzzle, n);
            (start.elapsed().as_secs_f64(), r)
        };
        let limit = trials(position);
        if self.slope == 0. {
            // Warm up Rayon and the feedback table outside the timed measurements.
            analyze(Puzzle::sample(), 64);
            let fast = timed(Puzzle::sample(), 64)
                .0
                .min(timed(Puzzle::sample(), 64).0);
            let (slow, r) = timed(Puzzle::sample(), 2048);
            self.slope = ((slow - fast) / 1984.).max(slow / 4096.);
            self.base = (fast - self.slope * 64.).max(0.);
            if puzzle == Puzzle::sample() && limit == 2048 {
                self.last = slow;
                return (self, r);
            }
        }
        let (elapsed, r) = timed(puzzle, limit);
        self.last = elapsed;
        if limit >= 1024 {
            let measured = (elapsed - self.base) / limit as f64;
            self.slope = 0.6 * self.slope + 0.4 * measured.clamp(self.slope * 0.5, self.slope * 2.);
        }
        (self, r)
    }
}
