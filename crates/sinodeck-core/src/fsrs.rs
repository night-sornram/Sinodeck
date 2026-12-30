use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};

/// FSRS-5 default parameter vector (19 optimized weights).
pub const DEFAULT_FSRS_WEIGHTS: [f64; 19] = [
    0.40255, 1.18385, 3.173, 15.69105, 7.1949, 0.5345, 1.4604, 0.0046, 1.54575, 0.1192, 1.01925,
    1.9395, 0.11, 0.29605, 2.2698, 0.2315, 2.9898, 0.51655, 0.6621,
];

const DECAY: f64 = -0.5;
const FACTOR: f64 = 19.0 / 81.0; // 0.9^(-1/DECAY) - 1

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum CardState {
    New = 0,
    Learning = 1,
    Review = 2,
    Relearning = 3,
}

impl CardState {
    pub fn from_i64(v: i64) -> Self {
        match v {
            1 => Self::Learning,
            2 => Self::Review,
            3 => Self::Relearning,
            _ => Self::New,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum Rating {
    Again = 1,
    Hard = 2,
    Good = 3,
    Easy = 4,
}

impl Rating {
    pub fn from_i64(v: i64) -> Option<Self> {
        match v {
            1 => Some(Self::Again),
            2 => Some(Self::Hard),
            3 => Some(Self::Good),
            4 => Some(Self::Easy),
            _ => None,
        }
    }

    pub fn as_f64(self) -> f64 {
        (self as u8) as f64
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FsrsCard {
    pub state: CardState,
    pub stability: f64,
    pub difficulty: f64,
    pub due_at: DateTime<Utc>,
    pub last_review_at: Option<DateTime<Utc>>,
    pub reps: u32,
    pub lapses: u32,
}

impl FsrsCard {
    pub fn new(now: DateTime<Utc>) -> Self {
        Self {
            state: CardState::New,
            stability: 0.0,
            difficulty: 0.0,
            due_at: now,
            last_review_at: None,
            reps: 0,
            lapses: 0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RatingPreview {
    pub again: String,
    pub hard: String,
    pub good: String,
    pub easy: String,
}

#[derive(Debug, Clone)]
pub struct ReplayEvent {
    pub rating: Rating,
    pub reviewed_at: DateTime<Utc>,
}

pub fn retrievability(elapsed_days: f64, stability: f64) -> f64 {
    if stability <= 0.0 || elapsed_days <= 0.0 {
        return 1.0;
    }
    (1.0 + FACTOR * elapsed_days / stability).powf(DECAY)
}

fn clamp_difficulty(d: f64) -> f64 {
    d.clamp(1.0, 10.0)
}

fn clamp_stability(s: f64) -> f64 {
    s.clamp(0.05, 36500.0)
}

fn init_stability(rating: Rating, w: &[f64; 19]) -> f64 {
    clamp_stability(w[(rating as usize) - 1])
}

fn init_difficulty(rating: Rating, w: &[f64; 19]) -> f64 {
    let g = rating.as_f64();
    clamp_difficulty(w[4] - (w[5] * (g - 1.0)).exp() + 1.0)
}

fn next_difficulty(d: f64, rating: Rating, w: &[f64; 19]) -> f64 {
    let g = rating.as_f64();
    let delta_d = -w[6] * (g - 3.0);
    let d_prime = d + delta_d * (10.0 - d) / 9.0;
    let d_init_easy = init_difficulty(Rating::Easy, w);
    clamp_difficulty(w[7] * d_init_easy + (1.0 - w[7]) * d_prime)
}

fn short_term_stability(s: f64, rating: Rating, w: &[f64; 19]) -> f64 {
    let g = rating.as_f64();
    clamp_stability(s * (w[17] * (g - 3.0 + w[18])).exp())
}

fn next_recall_stability(d: f64, s: f64, r: f64, rating: Rating, w: &[f64; 19]) -> f64 {
    let hard_penalty = if rating == Rating::Hard { w[15] } else { 1.0 };
    let easy_bonus = if rating == Rating::Easy { w[16] } else { 1.0 };
    let inc = w[8].exp()
        * (11.0 - d)
        * s.powf(-w[9])
        * (((1.0 - r) * w[10]).exp() - 1.0)
        * hard_penalty
        * easy_bonus;
    clamp_stability(s * (1.0 + inc))
}

fn next_forget_stability(d: f64, s: f64, r: f64, w: &[f64; 19]) -> f64 {
    let s_f = w[11] * d.powf(-w[12]) * ((s + 1.0).powf(w[13]) - 1.0) * ((1.0 - r) * w[14]).exp();
    clamp_stability(s_f.min(s))
}

fn interval_days(stability: f64, target_retention: f64) -> i64 {
    let r = target_retention.clamp(0.70, 0.98);
    let raw = (stability / FACTOR) * (r.powf(1.0 / DECAY) - 1.0);
    raw.round().clamp(1.0, 36500.0) as i64
}

pub fn schedule_card(
    current: &FsrsCard,
    rating: Rating,
    now: DateTime<Utc>,
    target_retention: f64,
) -> FsrsCard {
    let w = &DEFAULT_FSRS_WEIGHTS;
    let elapsed_days = current
        .last_review_at
        .map(|prev| ((now - prev).num_seconds().max(0) as f64) / 86_400.0)
        .unwrap_or(0.0);

    match current.state {
        CardState::New => {
            let s = init_stability(rating, w);
            let d = init_difficulty(rating, w);
            let (state, due_at) = match rating {
                Rating::Again => (CardState::Learning, now + Duration::minutes(1)),
                Rating::Hard => (CardState::Learning, now + Duration::minutes(6)),
                Rating::Good => (CardState::Learning, now + Duration::minutes(10)),
                Rating::Easy => {
                    let days = interval_days(s, target_retention).max(2);
                    (CardState::Review, now + Duration::days(days))
                }
            };
            FsrsCard {
                state,
                stability: s,
                difficulty: d,
                due_at,
                last_review_at: Some(now),
                reps: current.reps + 1,
                lapses: current.lapses,
            }
        }
        CardState::Learning | CardState::Relearning => {
            let base_s = if current.stability > 0.0 {
                current.stability
            } else {
                init_stability(rating, w)
            };
            let base_d = if current.difficulty > 0.0 {
                current.difficulty
            } else {
                init_difficulty(rating, w)
            };
            let s = short_term_stability(base_s, rating, w);
            let d = next_difficulty(base_d, rating, w);

            let (state, due_at) = match rating {
                Rating::Again => (current.state, now + Duration::minutes(1)),
                Rating::Hard => (current.state, now + Duration::minutes(8)),
                Rating::Good => {
                    let days = interval_days(s, target_retention).max(1);
                    (CardState::Review, now + Duration::days(days))
                }
                Rating::Easy => {
                    let days = (interval_days(s, target_retention) + 1).max(3);
                    (CardState::Review, now + Duration::days(days))
                }
            };

            FsrsCard {
                state,
                stability: s,
                difficulty: d,
                due_at,
                last_review_at: Some(now),
                reps: current.reps + 1,
                lapses: current.lapses,
            }
        }
        CardState::Review => {
            let s_prev = current.stability.max(0.1);
            let d_prev = current.difficulty.clamp(1.0, 10.0);
            let r = retrievability(elapsed_days.max(0.01), s_prev);
            let d = next_difficulty(d_prev, rating, w);

            if rating == Rating::Again {
                let s = next_forget_stability(d_prev, s_prev, r, w);
                FsrsCard {
                    state: CardState::Relearning,
                    stability: s,
                    difficulty: d,
                    due_at: now + Duration::minutes(10),
                    last_review_at: Some(now),
                    reps: current.reps + 1,
                    lapses: current.lapses + 1,
                }
            } else {
                let s = next_recall_stability(d_prev, s_prev, r, rating, w);
                let mut days = interval_days(s, target_retention);
                if rating == Rating::Easy {
                    days = days.max(interval_days(s_prev, target_retention) + 2);
                }
                FsrsCard {
                    state: CardState::Review,
                    stability: s,
                    difficulty: d,
                    due_at: now + Duration::days(days),
                    last_review_at: Some(now),
                    reps: current.reps + 1,
                    lapses: current.lapses,
                }
            }
        }
    }
}

pub fn format_duration_compact(from: DateTime<Utc>, to: DateTime<Utc>) -> String {
    let secs = (to - from).num_seconds().max(30);
    if secs < 3600 {
        format!("{}m", (secs as f64 / 60.0).round().max(1.0) as i64)
    } else if secs < 86_400 {
        format!("{}h", (secs as f64 / 3600.0).round().max(1.0) as i64)
    } else {
        let days = secs as f64 / 86_400.0;
        if days < 30.0 {
            format!("{}d", days.round().max(1.0) as i64)
        } else if days < 365.0 {
            format!("{:.1}mo", days / 30.0)
        } else {
            format!("{:.1}y", days / 365.0)
        }
    }
}

pub fn preview_intervals(
    current: &FsrsCard,
    now: DateTime<Utc>,
    target_retention: f64,
) -> RatingPreview {
    let c_again = schedule_card(current, Rating::Again, now, target_retention);
    let c_hard = schedule_card(current, Rating::Hard, now, target_retention);
    let c_good = schedule_card(current, Rating::Good, now, target_retention);
    let c_easy = schedule_card(current, Rating::Easy, now, target_retention);
    RatingPreview {
        again: format_duration_compact(now, c_again.due_at),
        hard: format_duration_compact(now, c_hard.due_at),
        good: format_duration_compact(now, c_good.due_at),
        easy: format_duration_compact(now, c_easy.due_at),
    }
}

/// Deterministically derives a card's FSRS state by replaying its chronologically ordered
/// append-only `review_logs`. Used during local-first sync merges when two devices reviewed
/// the same card while offline.
pub fn replay_reviews(
    created_at: DateTime<Utc>,
    events: &[ReplayEvent],
    target_retention: f64,
) -> FsrsCard {
    let mut state = FsrsCard::new(created_at);
    let mut sorted = events.to_vec();
    sorted.sort_by_key(|e| e.reviewed_at);
    for ev in sorted {
        state = schedule_card(&state, ev.rating, ev.reviewed_at, target_retention);
    }
    state
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fsrs_progresses_from_new_to_expanding_review_intervals() {
        let t0 = Utc::now();
        let card = FsrsCard::new(t0);

        // First see: Good -> Learning (10m)
        let c1 = schedule_card(&card, Rating::Good, t0, 0.90);
        assert_eq!(c1.state, CardState::Learning);
        assert!(c1.stability > 2.5);

        // Graduate from Learning: Good -> Review
        let c2 = schedule_card(&c1, Rating::Good, c1.due_at, 0.90);
        assert_eq!(c2.state, CardState::Review);
        let ivl2 = (c2.due_at - c1.due_at).num_days();
        assert!(ivl2 >= 2);

        // Successful Review -> stability & interval grow
        let c3 = schedule_card(&c2, Rating::Good, c2.due_at, 0.90);
        let ivl3 = (c3.due_at - c2.due_at).num_days();
        assert!(c3.stability > c2.stability);
        assert!(ivl3 > ivl2);

        // Lapse (Again) -> Relearning & lapses incremented
        let c4 = schedule_card(&c3, Rating::Again, c3.due_at, 0.90);
        assert_eq!(c4.state, CardState::Relearning);
        assert_eq!(c4.lapses, 1);
        assert!(c4.stability < c3.stability);
    }

    #[test]
    fn replay_reviews_is_order_independent_for_concurrent_sync() {
        let t0 = Utc::now();
        let e1 = ReplayEvent {
            rating: Rating::Good,
            reviewed_at: t0 + Duration::minutes(5),
        };
        let e2 = ReplayEvent {
            rating: Rating::Easy,
            reviewed_at: t0 + Duration::hours(2),
        };
        let a = replay_reviews(t0, &[e1.clone(), e2.clone()], 0.90);
        let b = replay_reviews(t0, &[e2, e1], 0.90);
        assert_eq!(a.state, b.state);
        assert!((a.stability - b.stability).abs() < 1e-9);
        assert_eq!(a.due_at, b.due_at);
    }
}
