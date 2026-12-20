//! メッセージブロック定義
//!
//! Slackに送信するメッセージの構造を定義します。
//!
//! ## 責務
//!
//! 操作結果のフィードバックメッセージ（成功、エラー）をBlock Kit形式で構築します。
//! これらのメッセージは、バックグラウンドタスク完了後にユーザーに送信されます。
//!
//! ## モジュール
//!
//! - `availability`: 空き状況メッセージ（`/free`の応答）
//! - `confirmation`: 成功メッセージ（予約作成/更新/削除の完了通知）
//! - `error`: エラーメッセージ（操作失敗時の通知）
//! - `latency`: 操作の応答時間（`/lrm-status`の一部）
//! - `monitoring`: 実利用の監視の稼働状況

pub mod availability;
pub mod confirmation;
pub mod error;
pub mod latency;
pub mod monitoring;
