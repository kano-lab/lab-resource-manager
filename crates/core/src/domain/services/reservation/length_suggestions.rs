//! 最近の予約の長さから、長さの選択肢を作る
//!
//! 研究室によって、よくある予約の長さは違う（数時間が多いところも、数日が多いところもある）。
//! 最近の予約の長さのうち、ありそうな範囲（両端の10%を除く）を対数で5つほどに分け、
//! 覚えやすい長さに丸めて選択肢にする。

use chrono::Duration;

/// 両端から除く割合
const TRIM: f64 = 0.1;
/// 選択肢の数の目安
const STEPS: usize = 5;
/// これより少ない長さからは作らない（偏りが大きすぎる）
pub const MIN_SAMPLES: usize = 10;

/// 丸める先の長さ（分）
const FRIENDLY_MINUTES: [i64; 17] = [
    30,
    60,
    120,
    180,
    240,
    360,
    480,
    720,
    24 * 60,
    2 * 24 * 60,
    3 * 24 * 60,
    4 * 24 * 60,
    5 * 24 * 60,
    7 * 24 * 60,
    10 * 24 * 60,
    14 * 24 * 60,
    21 * 24 * 60,
];

/// 何も分からないときの選択肢（2時間・8時間・1日・3日・5日）
pub fn default_lengths() -> Vec<Duration> {
    [120, 480, 24 * 60, 3 * 24 * 60, 5 * 24 * 60]
        .into_iter()
        .map(Duration::minutes)
        .collect()
}

/// 長さの選択肢（短い順、重なりなし）
///
/// 長さが[`MIN_SAMPLES`]に満たなければ`None`。
pub fn suggest(lengths: &[Duration]) -> Option<Vec<Duration>> {
    let mut minutes: Vec<i64> = lengths
        .iter()
        .map(Duration::num_minutes)
        .filter(|m| *m > 0)
        .collect();
    if minutes.len() < MIN_SAMPLES {
        return None;
    }
    minutes.sort_unstable();
    let trim = (minutes.len() as f64 * TRIM).floor() as usize;
    let kept = &minutes[trim..minutes.len() - trim];
    let low = (kept[0] as f64).ln();
    let high = (kept[kept.len() - 1] as f64).ln();

    let mut steps: Vec<i64> = (0..STEPS)
        .map(|i| {
            let ratio = i as f64 / (STEPS - 1) as f64;
            friendly((low + (high - low) * ratio).exp())
        })
        .collect();
    steps.dedup();
    Some(steps.into_iter().map(Duration::minutes).collect())
}

/// いちばん近い覚えやすい長さ（対数で近いもの）
fn friendly(minutes: f64) -> i64 {
    FRIENDLY_MINUTES
        .into_iter()
        .min_by(|a, b| {
            let da = ((*a as f64).ln() - minutes.ln()).abs();
            let db = ((*b as f64).ln() - minutes.ln()).abs();
            da.total_cmp(&db)
        })
        .unwrap_or(60)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hours(values: &[i64]) -> Vec<Duration> {
        values.iter().map(|h| Duration::hours(*h)).collect()
    }

    fn as_hours(lengths: &[Duration]) -> Vec<i64> {
        lengths.iter().map(Duration::num_hours).collect()
    }

    #[test]
    fn too_few_lengths_say_nothing() {
        assert_eq!(suggest(&hours(&[1, 2, 3])), None);
        assert_eq!(default_lengths().len(), 5);
    }

    #[test]
    fn a_lab_of_short_jobs_gets_short_choices() {
        let lengths = hours(&[1, 1, 1, 2, 2, 2, 3, 3, 4, 4, 6, 8, 100]);

        let suggested = suggest(&lengths).unwrap();

        assert_eq!(as_hours(&suggested), vec![1, 2, 3, 4, 8]);
    }

    #[test]
    fn a_lab_of_long_runs_gets_days() {
        let lengths = hours(&[12, 24, 24, 48, 48, 72, 72, 96, 120, 120, 168, 216]);

        let suggested = suggest(&lengths).unwrap();

        assert_eq!(as_hours(&suggested), vec![24, 48, 72, 96, 168]);
    }

    #[test]
    fn identical_lengths_collapse_to_one_choice() {
        let suggested = suggest(&hours(&[2; 12])).unwrap();

        assert_eq!(as_hours(&suggested), vec![2]);
    }

    #[test]
    fn extremes_are_trimmed_away() {
        let mut lengths = hours(&[2; 18]);
        lengths.extend(hours(&[500, 600]));

        assert_eq!(as_hours(&suggest(&lengths).unwrap()), vec![2]);
    }
}
