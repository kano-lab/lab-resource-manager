//! # Reservation Repository Implementations
//!
//! ReservedSlotQueryポートの具象実装を提供します。
//!
//! - `google_calendar`: Google Calendar APIを使用した実装
//! - `snapshot`: 空きを調べる問い合わせに、メモリ上の写しから答える読み取り専用の実装
//! - `refresh_on_write`: 予約を書いたら写しを読み直す、リポジトリの包み
//!
//! テスト用のインメモリ実装は`lab_resource_manager_core::testing`にある。

#[cfg(test)]
mod contract_tests;
/// Google Calendar APIを使用した予約リポジトリ実装
pub mod google_calendar;
/// 書き込みのあとに予約枠の写しを読み直すリポジトリ
pub mod refresh_on_write;
/// 予約枠の写しをメモリに持つ読み取り専用の口
pub mod snapshot;
/// テスト用のインメモリ予約リポジトリ実装の旧名
#[deprecated(note = "lab_resource_manager_core::testing::InMemoryReservationRepository を使う")]
pub mod mock {
    pub use crate::testing::InMemoryReservationRepository as MockReservationRepository;
}
