//! # Infrastructure Layer
//!
//! このディレクトリはクリーンアーキテクチャのInfrastructure層を表す。
//!
//! ## Infrastructure層とは
//!
//! 外部システムやフレームワークとの接続を担当し、データベース、API、通知サービスなどの具体的な実装を提供する層。
//! ドメイン層で定義されたポート（トレイト）を実装し、技術的詳細をカプセル化する。
//!
//! ## 依存のルール
//!
//! Infrastructure層はDomain層とApplication層に依存できる。
//! 外部サービス（GoogleカレンダーAPI、Slack等）との統合を担当する。
pub mod config;
pub mod idle_reserved_slot_notifier;
pub mod notifier;
pub mod repositories;
pub mod reservation_proposal;
pub mod resource_collection_access;
pub mod resource_usage_observer;
pub mod slack_button_actions;
pub mod slack_direct_message;
pub mod tls;
pub mod unauthorized_usage_notifier;
pub mod yield_notifier;
