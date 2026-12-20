//! Slack からの操作の応答時間
//!
//! 操作を受け取ってから処理を終えるまでの時間を、操作の種類ごとに度数分布で持つ。
//! 起動からの分布と、直近1時間（1分ごとの分布を60個）の分布を返せる。
//! 運用者が `/lrm-status` で「いまどれくらいで応答できているか」を確かめるためのもの。
//!
//! 時間には、処理の中で行う Slack や Google カレンダーとの通信も含まれる。

use slack_morphism::prelude::*;
use std::collections::{HashMap, VecDeque};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// 度数分布の区間の数
///
/// 区間 i の上端は 2^((i+1)/4) マイクロ秒。1区間で約19%ずつ広がり、最後の区間は約14分まで届く。
const BUCKETS: usize = 96;

/// 1区間あたりの対数の刻み（2を何分割するか）
const STEPS_PER_DOUBLING: f64 = 4.0;

/// 直近として数える分数
const RECENT_MINUTES: u64 = 60;

/// 応答時間の度数分布
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LatencyHistogram {
    counts: Vec<u64>,
    total: u64,
    max: Duration,
}

impl Default for LatencyHistogram {
    fn default() -> Self {
        Self {
            counts: vec![0; BUCKETS],
            total: 0,
            max: Duration::ZERO,
        }
    }
}

impl LatencyHistogram {
    fn record(&mut self, elapsed: Duration) {
        self.counts[bucket_of(elapsed)] += 1;
        self.total += 1;
        self.max = self.max.max(elapsed);
    }

    fn merge(&mut self, other: &LatencyHistogram) {
        for (count, added) in self.counts.iter_mut().zip(&other.counts) {
            *count += added;
        }
        self.total += other.total;
        self.max = self.max.max(other.max);
    }

    /// 記録した回数
    pub fn count(&self) -> u64 {
        self.total
    }

    /// 最も遅かった応答時間（記録がなければ`None`）
    pub fn max(&self) -> Option<Duration> {
        (self.total > 0).then_some(self.max)
    }

    /// 分位点（`quantile`は0〜1）。区間の上端で返すため、実際より最大約19%大きく出る
    pub fn quantile(&self, quantile: f64) -> Option<Duration> {
        if self.total == 0 {
            return None;
        }
        let rank = ((quantile.clamp(0.0, 1.0) * self.total as f64).ceil() as u64).max(1);
        let mut seen = 0;
        for (bucket, count) in self.counts.iter().enumerate() {
            seen += count;
            if seen >= rank {
                return Some(upper_bound_of(bucket).min(self.max));
            }
        }
        Some(self.max)
    }
}

/// 応答時間が入る区間
fn bucket_of(elapsed: Duration) -> usize {
    let micros = elapsed.as_secs_f64() * 1_000_000.0;
    if micros <= 1.0 {
        return 0;
    }
    let bucket = (micros.log2() * STEPS_PER_DOUBLING).floor() as usize;
    bucket.min(BUCKETS - 1)
}

/// 区間の上端
fn upper_bound_of(bucket: usize) -> Duration {
    let micros = 2f64.powf((bucket as f64 + 1.0) / STEPS_PER_DOUBLING);
    Duration::from_secs_f64(micros / 1_000_000.0)
}

/// 1種類の操作の応答時間
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationLatency {
    /// 操作の種類（スラッシュコマンド名、ボタンの action_id、モーダルの callback_id）
    pub operation: String,
    /// 直近1時間の分布
    pub last_hour: LatencyHistogram,
    /// 起動からの分布
    pub since_start: LatencyHistogram,
}

#[derive(Default)]
struct OperationRecord {
    since_start: LatencyHistogram,
    /// 1分ごとの分布（古い順）。分は記録を始めてからの経過分
    recent: VecDeque<(u64, LatencyHistogram)>,
}

impl OperationRecord {
    fn record(&mut self, elapsed: Duration, minute: u64) {
        self.since_start.record(elapsed);
        match self.recent.back_mut() {
            Some((last, histogram)) if *last == minute => histogram.record(elapsed),
            _ => {
                let mut histogram = LatencyHistogram::default();
                histogram.record(elapsed);
                self.recent.push_back((minute, histogram));
            }
        }
        self.forget_before(minute);
    }

    fn forget_before(&mut self, minute: u64) {
        while let Some((oldest, _)) = self.recent.front() {
            if oldest + RECENT_MINUTES > minute {
                break;
            }
            self.recent.pop_front();
        }
    }

    fn last_hour(&self, minute: u64) -> LatencyHistogram {
        let mut merged = LatencyHistogram::default();
        for (_, histogram) in self
            .recent
            .iter()
            .filter(|(at, _)| at + RECENT_MINUTES > minute)
        {
            merged.merge(histogram);
        }
        merged
    }
}

/// Slack からの操作の応答時間の記録
pub struct InteractionLatency {
    started: Instant,
    operations: Mutex<HashMap<String, OperationRecord>>,
}

impl Default for InteractionLatency {
    fn default() -> Self {
        Self::new()
    }
}

impl InteractionLatency {
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            operations: Mutex::new(HashMap::new()),
        }
    }

    /// 1回の操作にかかった時間を記録する
    pub fn record(&self, operation: &str, elapsed: Duration) {
        self.record_at(operation, elapsed, self.current_minute());
    }

    /// 操作の種類ごとの応答時間を、種類の名前順に返す
    pub fn snapshot(&self) -> Vec<OperationLatency> {
        self.snapshot_at(self.current_minute())
    }

    fn record_at(&self, operation: &str, elapsed: Duration, minute: u64) {
        self.lock()
            .entry(operation.to_string())
            .or_default()
            .record(elapsed, minute);
    }

    fn snapshot_at(&self, minute: u64) -> Vec<OperationLatency> {
        let operations = self.lock();
        let mut snapshot: Vec<OperationLatency> = operations
            .iter()
            .map(|(operation, record)| OperationLatency {
                operation: operation.clone(),
                last_hour: record.last_hour(minute),
                since_start: record.since_start.clone(),
            })
            .collect();
        snapshot.sort_by(|a, b| a.operation.cmp(&b.operation));
        snapshot
    }

    fn current_minute(&self) -> u64 {
        self.started.elapsed().as_secs() / 60
    }

    /// 記録の途中で別のスレッドが落ちても、記録は数えるだけなので使い続ける
    fn lock(&self) -> MutexGuard<'_, HashMap<String, OperationRecord>> {
        self.operations
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

/// 操作の種類の名前（記録しない操作は`None`）
///
/// ボタンは action_id、モーダルの送信は callback_id を使う。日付や分数が付いた
/// action_id（`free_show_day_2026-12-20`など）は、付いた部分を除いて1つの種類にまとめる。
pub fn operation_of(event: &SlackInteractionEvent) -> Option<String> {
    match event {
        SlackInteractionEvent::BlockActions(block_actions) => block_actions
            .actions
            .as_ref()
            .and_then(|actions| actions.first())
            .map(|action| without_variable_suffix(action.action_id.as_ref())),
        SlackInteractionEvent::ViewSubmission(view_submission) => {
            match &view_submission.view.view {
                SlackView::Modal(modal) => modal.callback_id.as_ref().map(|id| id.to_string()),
                _ => None,
            }
        }
        _ => None,
    }
}

/// 末尾の、数字を含む区切り（`_2026-12-20`、`_120`）を取り除く
fn without_variable_suffix(action_id: &str) -> String {
    match action_id.rsplit_once('_') {
        Some((head, tail)) if tail.chars().any(|c| c.is_ascii_digit()) => head.to_string(),
        _ => action_id.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    #[test]
    fn quantiles_are_read_from_the_recorded_times() {
        let mut histogram = LatencyHistogram::default();
        for millis in 1..=100 {
            histogram.record(ms(millis));
        }

        let median = histogram.quantile(0.5).unwrap();
        let p99 = histogram.quantile(0.99).unwrap();

        // 区間の上端で返すので、実際の値以上・約19%増し以内
        assert!(median >= ms(50) && median <= ms(60), "{median:?}");
        assert!(p99 >= ms(99) && p99 <= ms(100), "{p99:?}");
        assert_eq!(histogram.max(), Some(ms(100)));
        assert_eq!(histogram.count(), 100);
    }

    #[test]
    fn an_empty_histogram_has_no_quantiles() {
        let histogram = LatencyHistogram::default();
        assert_eq!(histogram.quantile(0.5), None);
        assert_eq!(histogram.max(), None);
    }

    #[test]
    fn very_short_and_very_long_times_stay_in_range() {
        let mut histogram = LatencyHistogram::default();
        histogram.record(Duration::ZERO);
        histogram.record(Duration::from_secs(3600));
        assert_eq!(histogram.count(), 2);
        assert_eq!(histogram.max(), Some(Duration::from_secs(3600)));
    }

    #[test]
    fn the_last_hour_forgets_older_minutes_but_since_start_keeps_them() {
        let latency = InteractionLatency::new();
        latency.record_at("/free", ms(10), 0);
        latency.record_at("/free", ms(20), 30);
        latency.record_at("/free", ms(30), 70);

        let snapshot = latency.snapshot_at(70);
        let free = &snapshot[0];
        assert_eq!(free.operation, "/free");
        // 0分の記録は60分より前なので直近には入らない
        assert_eq!(free.last_hour.count(), 2);
        assert_eq!(free.since_start.count(), 3);
    }

    #[test]
    fn operations_are_kept_apart_and_listed_by_name() {
        let latency = InteractionLatency::new();
        latency.record_at("free_show_day", ms(5), 0);
        latency.record_at("/free", ms(5), 0);
        latency.record_at("/free", ms(5), 0);

        let snapshot = latency.snapshot_at(0);
        let names: Vec<_> = snapshot.iter().map(|o| o.operation.as_str()).collect();
        assert_eq!(names, vec!["/free", "free_show_day"]);
        assert_eq!(snapshot[0].since_start.count(), 2);
    }

    #[test]
    fn dates_and_minutes_in_action_ids_are_folded_into_one_operation() {
        assert_eq!(
            without_variable_suffix("free_show_day_2026-12-20"),
            "free_show_day"
        );
        assert_eq!(
            without_variable_suffix("accept_reservation_proposal_120"),
            "accept_reservation_proposal"
        );
        assert_eq!(without_variable_suffix("free_reserve"), "free_reserve");
    }
}
