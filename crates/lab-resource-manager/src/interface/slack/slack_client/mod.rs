//! Slack APIクライアント
//!
//! Slack APIへのラッパー関数を提供します。
//!
//! ## 責務
//!
//! Slack公式APIの呼び出しをカプセル化し、アプリケーション全体で
//! 一貫したインターフェースでSlack APIを使用できるようにします。
//!
//! このモジュールは、slack-morphismクレートのAPI呼び出しをラップし、
//! エラーハンドリングやログ出力を統一的に行います。
//!
//! ## Slack API との対応
//!
//! | Slack API | このモジュール |
//! |-----------|---------------|
//! | `views.open` | `modals::open()` |
//! | `views.update` | `modals::update()` |
//! | `chat.postMessage` | `messages::send_followup()` |
//! | `chat.postEphemeral` | `messages::send_ephemeral()` |
//! | `files.getUploadURLExternal` / `files.completeUploadExternal` | `pictures::upload()` |
//! | `files.delete` | `pictures::delete_later()` |
//!
//! ## モジュール
//!
//! - `messages`: メッセージ送信（通常メッセージ、エフェメラルメッセージ）
//! - `modals`: モーダル操作（開く、更新）
//! - `pictures`: 画像のアップロードと削除

pub mod messages;
pub mod modals;
pub mod pictures;
