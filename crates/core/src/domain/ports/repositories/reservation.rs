use crate::domain::{
    aggregates::reservation::{Reservation, ReservationId},
    common::TimePeriod,
    ports::repositories::RepositoryError,
};
use async_trait::async_trait;

/// 予約のリポジトリポート（書く側）
///
/// 予約集約を丸ごと読み（`find`）、丸ごと書き戻す（`save`）。予約枠は予約の中の回なので、
/// 予約枠だけを保存する口は無い。
///
/// # 版
/// 読んだ予約は保存先での版を持つ。`save`は、保存先の版が読んだときのままのときだけ
/// 書き、違えば`RepositoryError::Conflict`で断る。読んでから書くまでの間に、誰かが
/// 予約を変えたりキャンセルしたりしていても、それを上書きしたり作り直したりしない。
#[async_trait]
pub trait ReservationRepository {
    /// IDで予約を読む（版つき）
    ///
    /// キャンセルされた予約は保存先に無いので`None`を返す。
    async fn find(&self, id: &ReservationId) -> Result<Option<Reservation>, RepositoryError>;

    /// 予約枠が期間に重なる予約を読む（版つき）
    ///
    /// 予約に起きた変化を監視するために、監視範囲の予約を集約のまま読む。
    /// 定期予約は、期間に重なる回があるときだけ含まれる。回と回の合間にあたる期間には
    /// 現れない（Google カレンダーの一覧もそう振る舞う）。
    async fn find_overlapping(
        &self,
        time_period: &TimePeriod,
    ) -> Result<Vec<Reservation>, RepositoryError>;

    /// 予約を書き戻す
    ///
    /// 予約の状態と版から、することを決める。書いたあとの版を予約に記録する。
    ///
    /// | 状態 | 版 | すること |
    /// | --- | --- | --- |
    /// | 有効 | なし | 作る |
    /// | 有効 | あり | 保存先の版が同じなら書き換える |
    /// | キャンセル済み | あり | 保存先の版が同じなら消す |
    /// | キャンセル済み | なし | 何もしない（保存する前にキャンセルした） |
    ///
    /// # Errors
    /// 保存先の版が違う、保存先から消えている、または作ろうとした予約のIDがすでに使われている
    /// 場合、`RepositoryError::Conflict`
    async fn save(&self, reservation: &mut Reservation) -> Result<(), RepositoryError>;
}
