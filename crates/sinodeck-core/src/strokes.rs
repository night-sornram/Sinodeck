use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StrokeEvaluation {
    pub accepted: bool,
    pub score: f64,
    pub is_reversed: bool,
    pub feedback: String,
}

/// Converts a Make Me a Hanzi median coordinate `[x, y_glyph]` into a `0..1024 x 0..1024`
/// top-left origin screen coordinate `[x, 900.0 - y_glyph]`.
pub fn hanzi_median_to_screen(median_glyph: &[[f64; 2]]) -> Vec<[f64; 2]> {
    median_glyph
        .iter()
        .map(|p| [p[0], 900.0 - p[1]])
        .collect()
}

fn dist(a: [f64; 2], b: [f64; 2]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

pub fn polyline_length(pts: &[[f64; 2]]) -> f64 {
    pts.windows(2).map(|w| dist(w[0], w[1])).sum()
}

/// Resamples a 2D polyline to `n` equidistant points along its arc length.
pub fn resample_polyline(pts: &[[f64; 2]], n: usize) -> Vec<[f64; 2]> {
    if pts.is_empty() || n == 0 {
        return Vec::new();
    }
    if pts.len() == 1 || n == 1 {
        return vec![pts[0]; n];
    }
    let total_len = polyline_length(pts);
    if total_len < 1e-6 {
        return vec![pts[0]; n];
    }

    let step = total_len / ((n - 1) as f64);
    let mut out = Vec::with_capacity(n);
    out.push(pts[0]);

    let mut acc = 0.0;
    let mut seg_idx = 0;
    let mut seg_start = pts[0];

    while out.len() < n - 1 && seg_idx < pts.len() - 1 {
        let seg_end = pts[seg_idx + 1];
        let seg_len = dist(seg_start, seg_end);
        if acc + seg_len >= step {
            let t = (step - acc) / seg_len.max(1e-9);
            let next_pt = [
                seg_start[0] + t * (seg_end[0] - seg_start[0]),
                seg_start[1] + t * (seg_end[1] - seg_start[1]),
            ];
            out.push(next_pt);
            seg_start = next_pt;
            acc = 0.0;
        } else {
            acc += seg_len;
            seg_idx += 1;
            seg_start = pts[seg_idx];
        }
    }

    while out.len() < n {
        out.push(*pts.last().unwrap());
    }
    out
}

fn average_tangent_cosine(a: &[[f64; 2]], b: &[[f64; 2]]) -> f64 {
    let count = a.len().min(b.len()).saturating_sub(1);
    if count == 0 {
        return 1.0;
    }
    let mut sum = 0.0;
    let mut valid = 0;
    for i in 0..count {
        let va = [a[i + 1][0] - a[i][0], a[i + 1][1] - a[i][1]];
        let vb = [b[i + 1][0] - b[i][0], b[i + 1][1] - b[i][1]];
        let ma = (va[0] * va[0] + va[1] * va[1]).sqrt();
        let mb = (vb[0] * vb[0] + vb[1] * vb[1]).sqrt();
        if ma > 1e-5 && mb > 1e-5 {
            sum += (va[0] * vb[0] + va[1] * vb[1]) / (ma * mb);
            valid += 1;
        }
    }
    if valid == 0 {
        1.0
    } else {
        sum / (valid as f64)
    }
}

/// Evaluates a user-drawn stroke (already scaled into `0..1024 x 0..1024` screen space)
/// against an expected Make Me a Hanzi glyph-space median.
pub fn evaluate_user_stroke(
    user_screen_1024: &[[f64; 2]],
    expected_glyph_median: &[[f64; 2]],
) -> StrokeEvaluation {
    if user_screen_1024.len() < 2 || expected_glyph_median.len() < 2 {
        return StrokeEvaluation {
            accepted: false,
            score: 0.0,
            is_reversed: false,
            feedback: "Draw a complete stroke across the grid.".to_string(),
        };
    }

    let expected_screen = hanzi_median_to_screen(expected_glyph_median);
    let user_len = polyline_length(user_screen_1024);
    let expected_len = polyline_length(&expected_screen);

    let min_len = (expected_len * 0.30).clamp(24.0, 95.0);
    if user_len < min_len {
        return StrokeEvaluation {
            accepted: false,
            score: 0.1,
            is_reversed: false,
            feedback: "Stroke is too short.".to_string(),
        };
    }

    let n = 24;
    let u = resample_polyline(user_screen_1024, n);
    let e = resample_polyline(&expected_screen, n);

    let tangent_cos = average_tangent_cosine(&u, &e);
    let start_dist = dist(u[0], e[0]);
    let end_dist = dist(u[n - 1], e[n - 1]);
    let reversed_start_dist = dist(u[0], e[n - 1]);
    let reversed_end_dist = dist(u[n - 1], e[0]);

    // Detect reversed stroke direction explicitly
    if tangent_cos < -0.15
        && (reversed_start_dist + reversed_end_dist) < (start_dist + end_dist) * 0.85
    {
        return StrokeEvaluation {
            accepted: false,
            score: 0.15,
            is_reversed: true,
            feedback: "Stroke direction is reversed — check start point.".to_string(),
        };
    }

    let avg_pos_dist: f64 = u
        .iter()
        .zip(e.iter())
        .map(|(&up, &ep)| dist(up, ep))
        .sum::<f64>()
        / (n as f64);

    let len_ratio = (user_len / expected_len.max(40.0)).clamp(0.1, 4.0);
    let len_ok = (0.38..=2.45).contains(&len_ratio);

    // Generous yet accurate calligraphic thresholds in 1024x1024 grid space
    let endpoint_limit = if expected_len < 160.0 { 255.0 } else { 275.0 };
    let avg_limit = if expected_len < 160.0 { 220.0 } else { 235.0 };

    let accepted = tangent_cos >= 0.30
        && start_dist <= endpoint_limit
        && end_dist <= endpoint_limit * 1.12
        && avg_pos_dist <= avg_limit
        && len_ok;

    let raw_score = (1.0 - (avg_pos_dist / 360.0)).clamp(0.0, 1.0) * 0.65
        + ((tangent_cos + 1.0) / 2.0).clamp(0.0, 1.0) * 0.35;

    let feedback = if accepted {
        if raw_score > 0.84 {
            "Crisp stroke!".to_string()
        } else {
            "Good stroke.".to_string()
        }
    } else if start_dist > endpoint_limit {
        "Start closer to the stroke's beginning.".to_string()
    } else if tangent_cos < 0.30 {
        "Check the stroke angle and turn.".to_string()
    } else if !len_ok {
        "Adjust stroke length to match character proportion.".to_string()
    } else {
        "Not quite that stroke — check stroke order.".to_string()
    };

    StrokeEvaluation {
        accepted,
        score: (raw_score * 100.0).round() / 100.0,
        is_reversed: false,
        feedback,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_forward_horizontal_stroke_and_rejects_reversed() {
        // Horizontal stroke '一' in glyph space (y ~ 450 -> screen y ~ 450)
        let glyph_median = [[140.0, 450.0], [512.0, 465.0], [880.0, 475.0]];

        // Forward left-to-right stroke in screen space
        let good_user = [[155.0, 455.0], [500.0, 440.0], [860.0, 430.0]];
        let res_good = evaluate_user_stroke(&good_user, &glyph_median);
        assert!(res_good.accepted, "expected accepted, got {:?}", res_good);

        // Reversed right-to-left stroke in screen space
        let rev_user = [[860.0, 430.0], [500.0, 440.0], [155.0, 455.0]];
        let res_rev = evaluate_user_stroke(&rev_user, &glyph_median);
        assert!(!res_rev.accepted);
        assert!(res_rev.is_reversed);
    }

    #[test]
    fn rejects_wrong_stroke_position() {
        // Top dot of 氵 in 汉: [[231, 767], [311, 720], [340, 680]] -> screen y ~ 133..220
        let top_dot_glyph = [[231.0, 767.0], [311.0, 720.0], [340.0, 680.0]];
        // User draws bottom-right press instead
        let wrong_stroke = [[450.0, 480.0], [700.0, 720.0], [920.0, 830.0]];
        let res = evaluate_user_stroke(&wrong_stroke, &top_dot_glyph);
        assert!(!res.accepted);
    }
}
