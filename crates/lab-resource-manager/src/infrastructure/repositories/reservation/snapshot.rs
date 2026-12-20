//! 予約枠の写しをメモリに持つ、読み取り専用の口
//!
//! 空きを調べる問い合わせは、条件を変えるたびに何度も来る。そのたびに Google カレンダーへ
//! 問い合わせると数百ミリ秒かかるため、決まった範囲の予約枠をメモリに持ち、範囲内の
//! 問い合わせにはメモリから答える。
//!
//! # 書き込みの判断には使わない
//! 写しは最大で読み直しの間隔ぶん古い。予約の作成・変更での競合の判定は、写しではなく
//! 元のリポジトリに問い合わせる。ここを通すのは「空きを見せる」問い合わせだけにする。
//!
//! # 写しで答えられないとき
//! 次の場合は元のリポジトリにそのまま問い合わせる。遅くはなるが、答えは正しい。
//! - まだ一度も読み込めていない
//! - 最後に読み込んでから`stale_after`より長くたった（読み直しが失敗し続けている）
//! - 問い合わせの期間が写しの範囲からはみ出す

use crate::domain::common::{EmailAddress, TimePeriod};
use crate::domain::ports::repositories::{RepositoryError, ReservedSlotQuery};
use crate::domain::read_models::ReservedSlotView;
use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use std::sync::{Arc, RwLock};
use tracing::{debug, warn};

/// 元にする予約枠の問い合わせ口
pub type SlotSource = Arc<dyn ReservedSlotQuery + Send + Sync>;

/// ある時点で読み込んだ予約枠の写し
struct Copy {
    /// 写しが答えられる範囲
    window: TimePeriod,
    /// 範囲に重なる予約枠
    slots: Vec<ReservedSlotView>,
    /// 読み込んだ時刻
    fetched_at: DateTime<Utc>,
}

/// 予約枠の写しをメモリに持つ`ReservedSlotQuery`
pub struct ReservedSlotSnapshot {
    source: SlotSource,
    /// 今から過去へさかのぼって持つ長さ
    lookback: Duration,
    /// 今から先へ持つ長さ
    horizon: Duration,
    /// これより古い写しでは答えない
    stale_after: Duration,
    /// 写し。読み直しのたびに丸ごと差し替え、読み取りを待たせない
    copy: RwLock<Option<Arc<Copy>>>,
}

impl ReservedSlotSnapshot {
    /// # Arguments
    /// * `source` - 元にする問い合わせ口（Google カレンダーのリポジトリなど）
    /// * `lookback` - 今から過去へさかのぼって持つ長さ
    /// * `horizon` - 今から先へ持つ長さ
    /// * `stale_after` - これより古い写しでは答えず、元に問い合わせる
    pub fn new(
        source: SlotSource,
        lookback: Duration,
        horizon: Duration,
        stale_after: Duration,
    ) -> Self {
        Self {
            source,
            lookback,
            horizon,
            stale_after,
            copy: RwLock::new(None),
        }
    }

    /// 元から読み直して写しを差し替える
    ///
    /// 失敗したときは前の写しを残す（古くなりすぎた写しは使われない）。
    ///
    /// # Errors
    /// 元のリポジトリから読めない場合
    pub async fn refresh(&self) -> Result<(), RepositoryError> {
        self.refresh_at(Utc::now()).await
    }

    async fn refresh_at(&self, now: DateTime<Utc>) -> Result<(), RepositoryError> {
        let window = TimePeriod::new(now - self.lookback, now + self.horizon)
            .map_err(|e| RepositoryError::Unknown(format!("写しの範囲を作れません: {e}")))?;
        let slots = self.source.find_slots_overlapping(&window).await?;
        debug!(slots = slots.len(), "refreshed the reserved slot snapshot");
        let copy = Arc::new(Copy {
            window,
            slots,
            fetched_at: now,
        });
        *self.copy.write().unwrap_or_else(|e| e.into_inner()) = Some(copy);
        Ok(())
    }

    /// `period`に写しで答えられるなら、その写し
    fn usable_copy(&self, period: &TimePeriod, now: DateTime<Utc>) -> Option<Arc<Copy>> {
        let copy = self
            .copy
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()?;
        if now - copy.fetched_at > self.stale_after {
            warn!(
                fetched_at = %copy.fetched_at,
                "the reserved slot snapshot is stale; asking the source"
            );
            return None;
        }
        let covered = copy.window.start() <= period.start() && period.end() <= copy.window.end();
        covered.then_some(copy)
    }

    async fn overlapping_at(
        &self,
        period: &TimePeriod,
        now: DateTime<Utc>,
    ) -> Result<Vec<ReservedSlotView>, RepositoryError> {
        match self.usable_copy(period, now) {
            Some(copy) => Ok(copy
                .slots
                .iter()
                .filter(|slot| slot.time_period().overlaps_with(period))
                .cloned()
                .collect()),
            None => self.source.find_slots_overlapping(period).await,
        }
    }
}

#[async_trait]
impl ReservedSlotQuery for ReservedSlotSnapshot {
    async fn find_slots_overlapping(
        &self,
        time_period: &TimePeriod,
    ) -> Result<Vec<ReservedSlotView>, RepositoryError> {
        self.overlapping_at(time_period, Utc::now()).await
    }

    async fn find_slots_held_by(
        &self,
        holder_email: &EmailAddress,
        time_period: &TimePeriod,
    ) -> Result<Vec<ReservedSlotView>, RepositoryError> {
        Ok(self
            .overlapping_at(time_period, Utc::now())
            .await?
            .into_iter()
            .filter(|slot| slot.holder_email() == holder_email)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::aggregates::reservation::Reservation;
    use crate::domain::aggregates::reservation::value_objects::{Gpu, Resource};
    use crate::testing::InMemoryReservationRepository;
    use chrono::TimeZone;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// 元への問い合わせ回数を数える
    struct Counting {
        inner: InMemoryReservationRepository,
        calls: AtomicUsize,
    }

    #[async_trait]
    impl ReservedSlotQuery for Counting {
        async fn find_slots_overlapping(
            &self,
            time_period: &TimePeriod,
        ) -> Result<Vec<ReservedSlotView>, RepositoryError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.inner.find_slots_overlapping(time_period).await
        }

        async fn find_slots_held_by(
            &self,
            holder_email: &EmailAddress,
            time_period: &TimePeriod,
        ) -> Result<Vec<ReservedSlotView>, RepositoryError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.inner
                .find_slots_held_by(holder_email, time_period)
                .await
        }
    }

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2027, 6, 7, 12, 0, 0).unwrap()
    }

    fn period(start_hour: i64, end_hour: i64) -> TimePeriod {
        TimePeriod::new(
            now() + Duration::hours(start_hour),
            now() + Duration::hours(end_hour),
        )
        .unwrap()
    }

    fn email(name: &str) -> EmailAddress {
        EmailAddress::new(format!("{name}@example.com")).unwrap()
    }

    fn reservation(holder: &str, start: i64, end: i64) -> Reservation {
        Reservation::one_time(
            email(holder),
            period(start, end),
            vec![Resource::Gpu(Gpu::new(
                "Thalys".to_string(),
                0,
                "A100".to_string(),
            ))],
            None,
        )
        .unwrap()
    }

    async fn source_with(reservations: &[(&str, i64, i64)]) -> Arc<Counting> {
        let inner = InMemoryReservationRepository::new();
        for (holder, start, end) in reservations {
            inner.put_reservation(&reservation(holder, *start, *end));
        }
        Arc::new(Counting {
            inner,
            calls: AtomicUsize::new(0),
        })
    }

    fn snapshot_of(source: &Arc<Counting>) -> ReservedSlotSnapshot {
        ReservedSlotSnapshot::new(
            source.clone(),
            Duration::days(1),
            Duration::days(60),
            Duration::minutes(5),
        )
    }

    fn ids(slots: &[ReservedSlotView]) -> Vec<String> {
        let mut ids: Vec<_> = slots.iter().map(|s| s.id().as_str().to_string()).collect();
        ids.sort();
        ids
    }

    #[tokio::test]
    async fn within_the_window_it_answers_like_the_source_without_asking_it() {
        let source = source_with(&[("a", 1, 3), ("b", 2, 5), ("a", 10, 12), ("c", 3, 4)]).await;
        let snapshot = snapshot_of(&source);
        snapshot.refresh_at(now()).await.unwrap();
        let calls_after_refresh = source.calls.load(Ordering::SeqCst);

        for (start, end) in [(0, 2), (2, 3), (3, 4), (4, 11), (0, 24), (12, 13)] {
            let asked = period(start, end);
            let from_copy = snapshot.overlapping_at(&asked, now()).await.unwrap();
            let from_source = source.inner.find_slots_overlapping(&asked).await.unwrap();
            assert_eq!(ids(&from_copy), ids(&from_source), "{start}..{end}");
        }
        assert_eq!(source.calls.load(Ordering::SeqCst), calls_after_refresh);
    }

    #[tokio::test]
    async fn slots_held_by_someone_are_filtered_from_the_copy() {
        let source = source_with(&[("a", 1, 3), ("b", 2, 5)]).await;
        let snapshot = snapshot_of(&source);
        snapshot.refresh_at(now()).await.unwrap();

        let held = snapshot
            .find_slots_held_by(&email("a"), &period(0, 24))
            .await
            .unwrap();
        assert_eq!(held.len(), 1);
        assert_eq!(held[0].holder_email(), &email("a"));
    }

    #[tokio::test]
    async fn before_the_first_refresh_it_asks_the_source() {
        let source = source_with(&[("a", 1, 3)]).await;
        let snapshot = snapshot_of(&source);

        let slots = snapshot
            .overlapping_at(&period(0, 24), now())
            .await
            .unwrap();
        assert_eq!(slots.len(), 1);
        assert_eq!(source.calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_period_outside_the_window_goes_to_the_source() {
        let source = source_with(&[("a", 1, 3)]).await;
        let snapshot = snapshot_of(&source);
        snapshot.refresh_at(now()).await.unwrap();
        let before = source.calls.load(Ordering::SeqCst);

        let far = period(24 * 61, 24 * 62);
        snapshot.overlapping_at(&far, now()).await.unwrap();
        assert_eq!(source.calls.load(Ordering::SeqCst), before + 1);
    }

    #[tokio::test]
    async fn a_stale_copy_is_not_used() {
        let source = source_with(&[("a", 1, 3)]).await;
        let snapshot = snapshot_of(&source);
        snapshot.refresh_at(now()).await.unwrap();
        let before = source.calls.load(Ordering::SeqCst);

        let later = now() + Duration::minutes(6);
        snapshot
            .overlapping_at(&period(0, 24), later)
            .await
            .unwrap();
        assert_eq!(source.calls.load(Ordering::SeqCst), before + 1);
    }

    #[tokio::test]
    async fn a_refresh_picks_up_new_reservations() {
        let source = source_with(&[("a", 1, 3)]).await;
        let snapshot = snapshot_of(&source);
        snapshot.refresh_at(now()).await.unwrap();

        source.inner.put_reservation(&reservation("b", 5, 6));
        assert_eq!(
            snapshot
                .overlapping_at(&period(0, 24), now())
                .await
                .unwrap()
                .len(),
            1
        );

        snapshot.refresh_at(now()).await.unwrap();
        assert_eq!(
            snapshot
                .overlapping_at(&period(0, 24), now())
                .await
                .unwrap()
                .len(),
            2
        );
    }
}
