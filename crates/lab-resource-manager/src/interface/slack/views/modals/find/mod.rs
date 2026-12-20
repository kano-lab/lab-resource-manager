//! 「空きを探す」画面（`/reserve`）
//!
//! いつから・長さ・どれだけを入れると、条件に合う候補が並ぶ。候補の予約ボタンから
//! 確認画面を重ねて開き、そこで予約する。
//!
//! - `form`: 画面の入力と、そこから組み立てる検索
//! - `form_update`: 画面の操作を入力に反映する
//! - `view`: 画面を組み立てる
//! - `candidates`: 候補の並びと、予約ボタンに持たせるデータ
//! - `confirm`: 予約する前の確認画面
//! - `outcome`: 確認画面を送ったあとの画面（予約しています・結果・代わりの候補）

pub mod candidates;
pub mod confirm;
pub mod form;
pub mod form_update;
pub mod outcome;
#[cfg(test)]
mod preview_dump;
#[cfg(test)]
mod speed_tests;
pub mod view;
