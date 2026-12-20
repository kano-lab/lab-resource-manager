//! 応答時間のメッセージ
//!
//! `/lrm-status` の一部として、Slack からの操作にどれくらいで応答できているかを見せる。
//! 遅い操作を見つけられるよう、種類ごとに中央値・99%・最大を並べる。

use crate::interface::slack::latency::{LatencyHistogram, OperationLatency};
use std::time::Duration;

const HEADING: &str =
    "⏱️ 応答時間（操作を受け取ってから処理を終えるまで。Slack・Google カレンダーとの通信を含む）";

/// 操作の種類ごとの応答時間を、メッセージ本文に整形する
pub fn build(operations: &[OperationLatency]) -> String {
    if operations.is_empty() {
        return format!(
            "{HEADING}\n\nまだ記録がありません（起動してから Slack の操作がありません）。"
        );
    }
    let lines: Vec<String> = operations.iter().map(build_line).collect();
    format!("{HEADING}\n\n{}", lines.join("\n"))
}

/// 1種類の操作の行（例: "• `/free`　直近1時間: 3回 中央値 120ms・99% 340ms・最大 340ms ／ 起動から: …"）
fn build_line(operation: &OperationLatency) -> String {
    format!(
        "• `{}`　直近1時間: {} ／ 起動から: {}",
        operation.operation,
        summarize(&operation.last_hour),
        summarize(&operation.since_start)
    )
}

fn summarize(histogram: &LatencyHistogram) -> String {
    match (
        histogram.quantile(0.5),
        histogram.quantile(0.99),
        histogram.max(),
    ) {
        (Some(median), Some(p99), Some(max)) => format!(
            "{}回 中央値 {}・99% {}・最大 {}",
            histogram.count(),
            format_duration(median),
            format_duration(p99),
            format_duration(max)
        ),
        _ => "なし".to_string(),
    }
}

/// 応答時間を読みやすい単位で（例: "0.4ms", "120ms", "1.2s"）
fn format_duration(duration: Duration) -> String {
    let millis = duration.as_secs_f64() * 1000.0;
    if millis < 1.0 {
        format!("{millis:.1}ms")
    } else if millis < 1000.0 {
        format!("{}ms", millis.round() as u64)
    } else {
        format!("{:.1}s", millis / 1000.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::interface::slack::latency::InteractionLatency;

    #[test]
    fn nothing_recorded_says_so() {
        let text = build(&[]);
        assert!(text.contains("まだ記録がありません"));
    }

    #[test]
    fn each_operation_gets_a_line_with_its_numbers() {
        let latency = InteractionLatency::new();
        latency.record("/free", Duration::from_millis(120));
        latency.record("free_show_day", Duration::from_micros(400));

        let text = build(&latency.snapshot());

        assert!(text.contains("• `/free`　直近1時間: 1回"), "{text}");
        assert!(text.contains("最大 120ms"), "{text}");
        assert!(text.contains("• `free_show_day`"), "{text}");
        assert!(text.contains("最大 0.4ms"), "{text}");
    }

    #[test]
    fn durations_use_a_readable_unit() {
        assert_eq!(format_duration(Duration::from_micros(400)), "0.4ms");
        assert_eq!(format_duration(Duration::from_millis(120)), "120ms");
        assert_eq!(format_duration(Duration::from_millis(1234)), "1.2s");
    }
}
