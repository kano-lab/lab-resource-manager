//! 予約と予約枠に関するドメインサービス
//!
//! 予約（Reservation）と予約枠（ReservedSlotView）に関連するビジネスロジックを提供する。
//!
//! # 概要
//!
//! このモジュールは、複数のReservedSlotViewエンティティにまたがる操作や、
//! 外部リポジトリとの連携が必要なドメインロジックを実装します。
//!
//! # モジュール
//!
//! - `availability` - 対象期間における各リソースの空きを算出
//! - `candidate_search` - 条件を満たす予約の候補を探す
//! - `change_interpreter` - 予約枠の見え方の変化から、予約に起きた出来事を読み取る
//! - `conflict_checker` - リソースの時間的競合をチェック
//! - `errors` - サービス層のエラー型定義
//! - `length_suggestions` - 最近の予約の長さから、長さの選択肢を作る
//! - `slot_activity` - 予約枠が使われているかの見立て

pub mod availability;
pub mod candidate_search;
pub mod change_interpreter;
pub mod conflict_checker;
pub mod errors;
pub mod length_suggestions;
pub mod reserved_slot_activity;

pub use availability::{AvailabilityState, BusyPeriod, ResourceAvailability};
pub use candidate_search::{
    Candidate, SearchOptions, YieldingSlot, find_candidates, find_candidates_among,
    find_candidates_with, find_room_candidates, find_room_candidates_with,
};
pub use change_interpreter::{InterpretedChanges, ReservationChangeInterpreter};
pub use conflict_checker::ResourceConflictChecker;
pub use errors::ResourceConflictError;
pub use reserved_slot_activity::{GpusAtRest, ReservedSlotActivity, judge_reserved_slot_activity};
