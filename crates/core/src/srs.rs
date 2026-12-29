//! Spaced-repetition scheduling.
//!
//! An SM-2 style scheduler with short learning steps, the same shape Anki uses.
//! It is a pure function of (state, grade, time), so it is easy to test and to
//! swap for another algorithm later without touching storage or the UI.

use serde::{Deserialize, Serialize};

pub const DAY: i64 = 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// Seen in a lesson, still on the short same-day steps.
    Learning,
    /// Scheduled in days.
    Review,
    /// Forgotten in review; back on short steps until it sticks again.
    Relearning,
}

impl Phase {
    pub fn to_i64(self) -> i64 {
        match self {
            Phase::Learning => 0,
            Phase::Review => 1,
            Phase::Relearning => 2,
        }
    }
    pub fn from_i64(v: i64) -> Phase {
        match v {
            1 => Phase::Review,
            2 => Phase::Relearning,
            _ => Phase::Learning,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    Again = 1,
    Hard = 2,
    Good = 3,
    Easy = 4,
}

impl Grade {
    pub fn from_i64(v: i64) -> Option<Grade> {
        match v {
            1 => Some(Grade::Again),
            2 => Some(Grade::Hard),
            3 => Some(Grade::Good),
            4 => Some(Grade::Easy),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CardState {
    pub phase: Phase,
    /// Index into the learning or relearning steps.
    pub step: u32,
    /// Current interval in days (meaningful in Review and Relearning).
    pub interval: f64,
    pub ease: f64,
    /// Unix seconds.
    pub due: i64,
    pub reps: u32,
    pub lapses: u32,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub learning_steps: Vec<i64>,
    pub relearning_steps: Vec<i64>,
    pub graduating_interval: f64,
    pub easy_interval: f64,
    pub starting_ease: f64,
    pub minimum_ease: f64,
    pub easy_bonus: f64,
    pub hard_factor: f64,
    /// A forgotten card keeps this share of its interval.
    pub lapse_factor: f64,
    pub maximum_interval: f64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            learning_steps: vec![60, 600],
            relearning_steps: vec![600],
            graduating_interval: 1.0,
            easy_interval: 4.0,
            starting_ease: 2.5,
            minimum_ease: 1.3,
            easy_bonus: 1.3,
            hard_factor: 1.2,
            lapse_factor: 0.25,
            maximum_interval: 365.0,
        }
    }
}

/// State for a card whose item was just taught in a lesson: it comes back once
/// more the same day before moving on to day-sized intervals.
pub fn new_card(now: i64, cfg: &Config) -> CardState {
    let step = cfg.learning_steps.len().saturating_sub(1);
    CardState {
        phase: Phase::Learning,
        step: step as u32,
        interval: 0.0,
        ease: cfg.starting_ease,
        due: now + cfg.learning_steps.get(step).copied().unwrap_or(600),
        reps: 0,
        lapses: 0,
    }
}

/// Apply one answer. `fuzz` spreads long intervals so cards learned together
/// do not all come due on the same day; pass 1.0 for no fuzz.
pub fn review(s: &CardState, grade: Grade, now: i64, cfg: &Config, fuzz: f64) -> CardState {
    let mut n = *s;
    n.reps += 1;
    match s.phase {
        Phase::Learning | Phase::Relearning => {
            let steps = if s.phase == Phase::Learning {
                &cfg.learning_steps
            } else {
                &cfg.relearning_steps
            };
            let step_secs = |i: usize| steps.get(i).copied().unwrap_or(600);
            let graduate = |n: &mut CardState, days: f64| {
                n.phase = Phase::Review;
                n.step = 0;
                n.interval = days.clamp(1.0, cfg.maximum_interval);
                n.due = now + (n.interval * DAY as f64) as i64;
            };
            // What the card graduates to: new cards start small, relearned cards
            // go back to the (already reduced) interval they had.
            let base = if s.phase == Phase::Learning {
                cfg.graduating_interval
            } else {
                s.interval.max(1.0)
            };
            match grade {
                Grade::Again => {
                    n.step = 0;
                    n.due = now + step_secs(0);
                }
                Grade::Hard => {
                    n.due = now + step_secs(s.step as usize);
                }
                Grade::Good => {
                    let next = s.step as usize + 1;
                    if next >= steps.len() {
                        graduate(&mut n, base);
                    } else {
                        n.step = next as u32;
                        n.due = now + step_secs(next);
                    }
                }
                Grade::Easy => {
                    let days = if s.phase == Phase::Learning {
                        cfg.easy_interval
                    } else {
                        base + 1.0
                    };
                    graduate(&mut n, days);
                }
            }
        }
        Phase::Review => {
            let late = ((now - s.due).max(0) as f64) / DAY as f64;
            let grow = |days: f64| days.max(s.interval + 1.0);
            match grade {
                Grade::Again => {
                    n.lapses += 1;
                    n.ease = (s.ease - 0.2).max(cfg.minimum_ease);
                    n.interval = (s.interval * cfg.lapse_factor).max(1.0);
                    n.phase = Phase::Relearning;
                    n.step = 0;
                    n.due = now + cfg.relearning_steps.first().copied().unwrap_or(600);
                    return n;
                }
                Grade::Hard => {
                    n.ease = (s.ease - 0.15).max(cfg.minimum_ease);
                    n.interval = grow(s.interval * cfg.hard_factor);
                }
                Grade::Good => {
                    n.interval = grow((s.interval + late / 2.0) * s.ease);
                }
                Grade::Easy => {
                    n.ease = s.ease + 0.15;
                    n.interval = grow((s.interval + late) * s.ease * cfg.easy_bonus);
                }
            }
            if n.interval > 2.0 {
                n.interval *= fuzz;
            }
            n.interval = n.interval.clamp(1.0, cfg.maximum_interval);
            n.due = now + (n.interval * DAY as f64) as i64;
        }
    }
    n
}

/// An interval of three weeks or more counts as "mature" for progress figures.
pub const MATURE_DAYS: f64 = 21.0;

#[cfg(test)]
mod tests {
    use super::*;

    const T0: i64 = 1_700_000_000;

    fn cfg() -> Config {
        Config::default()
    }

    #[test]
    fn new_card_comes_back_the_same_day_then_graduates() {
        let c = new_card(T0, &cfg());
        assert_eq!(c.phase, Phase::Learning);
        assert_eq!(c.due, T0 + 600);
        let g = review(&c, Grade::Good, T0 + 600, &cfg(), 1.0);
        assert_eq!(g.phase, Phase::Review);
        assert_eq!(g.interval, 1.0);
        assert_eq!(g.due, T0 + 600 + DAY);
    }

    #[test]
    fn again_in_learning_restarts_the_steps() {
        let c = new_card(T0, &cfg());
        let a = review(&c, Grade::Again, T0, &cfg(), 1.0);
        assert_eq!((a.phase, a.step, a.due), (Phase::Learning, 0, T0 + 60));
        let b = review(&a, Grade::Good, T0 + 60, &cfg(), 1.0);
        assert_eq!((b.phase, b.step, b.due), (Phase::Learning, 1, T0 + 60 + 600));
        let c2 = review(&b, Grade::Good, T0 + 700, &cfg(), 1.0);
        assert_eq!(c2.phase, Phase::Review);
    }

    #[test]
    fn easy_skips_ahead() {
        let c = new_card(T0, &cfg());
        let e = review(&c, Grade::Easy, T0, &cfg(), 1.0);
        assert_eq!(e.phase, Phase::Review);
        assert_eq!(e.interval, 4.0);
    }

    #[test]
    fn good_reviews_grow_by_ease() {
        let mut c = review(&new_card(T0, &cfg()), Grade::Good, T0, &cfg(), 1.0);
        let mut now = c.due;
        let mut intervals = vec![];
        for _ in 0..5 {
            c = review(&c, Grade::Good, now, &cfg(), 1.0);
            intervals.push(c.interval);
            now = c.due;
        }
        assert_eq!(intervals[0], 2.5);
        assert!(intervals.windows(2).all(|w| w[1] > w[0] * 2.0));
        assert_eq!(c.ease, 2.5);
    }

    #[test]
    fn grades_order_the_next_interval() {
        let base = CardState {
            phase: Phase::Review,
            step: 0,
            interval: 10.0,
            ease: 2.5,
            due: T0,
            reps: 5,
            lapses: 0,
        };
        let hard = review(&base, Grade::Hard, T0, &cfg(), 1.0);
        let good = review(&base, Grade::Good, T0, &cfg(), 1.0);
        let easy = review(&base, Grade::Easy, T0, &cfg(), 1.0);
        assert!(hard.interval < good.interval && good.interval < easy.interval);
        assert!(hard.ease < good.ease && good.ease < easy.ease);
    }

    #[test]
    fn a_lapse_shrinks_the_interval_and_relearns() {
        let base = CardState {
            phase: Phase::Review,
            step: 0,
            interval: 40.0,
            ease: 2.5,
            due: T0,
            reps: 8,
            lapses: 0,
        };
        let l = review(&base, Grade::Again, T0, &cfg(), 1.0);
        assert_eq!(l.phase, Phase::Relearning);
        assert_eq!(l.lapses, 1);
        assert_eq!(l.interval, 10.0);
        assert_eq!(l.due, T0 + 600);
        assert!((l.ease - 2.3).abs() < 1e-9);
        let back = review(&l, Grade::Good, T0 + 600, &cfg(), 1.0);
        assert_eq!(back.phase, Phase::Review);
        assert_eq!(back.interval, 10.0);
    }

    #[test]
    fn ease_and_interval_stay_in_bounds() {
        let mut c = CardState {
            phase: Phase::Review,
            step: 0,
            interval: 300.0,
            ease: 1.35,
            due: T0,
            reps: 1,
            lapses: 0,
        };
        c = review(&c, Grade::Easy, T0, &cfg(), 1.05);
        assert_eq!(c.interval, 365.0);
        for _ in 0..10 {
            c = review(&c, Grade::Hard, c.due, &cfg(), 1.0);
        }
        assert!(c.ease >= 1.3);
    }

    #[test]
    fn late_reviews_get_credit() {
        let base = CardState {
            phase: Phase::Review,
            step: 0,
            interval: 10.0,
            ease: 2.5,
            due: T0,
            reps: 3,
            lapses: 0,
        };
        let on_time = review(&base, Grade::Good, T0, &cfg(), 1.0);
        let late = review(&base, Grade::Good, T0 + 10 * DAY, &cfg(), 1.0);
        assert!(late.interval > on_time.interval);
    }
}
