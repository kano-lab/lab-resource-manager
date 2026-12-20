//! 予約を書いたら、予約枠の写しを読み直すリポジトリ
//!
//! 写し（[`ReservedSlotSnapshot`](crate::infrastructure::repositories::reservation::snapshot::ReservedSlotSnapshot)）は一定の間隔で読み直されるが、このアプリ自身が予約を
//! 作ったり変えたりした直後に、空きの表示が古いままでは困る。書き込みが成功したら、
//! その場で写しの読み直しを始める。読み直しは書き込みの応答を待たせない。
//!
//! 読み書きはすべて元のリポジトリにそのまま渡す。競合の判定も元のリポジトリで行う。

use super::snapshot::ReservedSlotSnapshot;
use crate::domain::aggregates::reservation::{Reservation, ReservationId};
use crate::domain::common::{EmailAddress, TimePeriod};
use crate::domain::ports::repositories::{
    RepositoryError, ReservationRepository, ReservedSlotQuery,
};
use crate::domain::read_models::ReservedSlotView;
use async_trait::async_trait;
use std::sync::Arc;
use tracing::warn;

/// 書き込みのあとに予約枠の写しを読み直すリポジトリ
pub struct RefreshSnapshotOnWrite<R> {
    inner: Arc<R>,
    snapshot: Arc<ReservedSlotSnapshot>,
}

impl<R> RefreshSnapshotOnWrite<R> {
    pub fn new(inner: Arc<R>, snapshot: Arc<ReservedSlotSnapshot>) -> Self {
        Self { inner, snapshot }
    }

    fn refresh_in_background(&self) {
        let snapshot = self.snapshot.clone();
        tokio::spawn(async move {
            if let Err(e) = snapshot.refresh().await {
                warn!(error = %e, "refreshing the reserved slot snapshot after a write failed");
            }
        });
    }
}

#[async_trait]
impl<R> ReservationRepository for RefreshSnapshotOnWrite<R>
where
    R: ReservationRepository + Send + Sync,
{
    async fn find(&self, id: &ReservationId) -> Result<Option<Reservation>, RepositoryError> {
        self.inner.find(id).await
    }

    async fn find_overlapping(
        &self,
        time_period: &TimePeriod,
    ) -> Result<Vec<Reservation>, RepositoryError> {
        self.inner.find_overlapping(time_period).await
    }

    async fn save(&self, reservation: &mut Reservation) -> Result<(), RepositoryError> {
        self.inner.save(reservation).await?;
        self.refresh_in_background();
        Ok(())
    }
}

#[async_trait]
impl<R> ReservedSlotQuery for RefreshSnapshotOnWrite<R>
where
    R: ReservedSlotQuery + Send + Sync,
{
    async fn find_slots_overlapping(
        &self,
        time_period: &TimePeriod,
    ) -> Result<Vec<ReservedSlotView>, RepositoryError> {
        self.inner.find_slots_overlapping(time_period).await
    }

    async fn find_slots_held_by(
        &self,
        holder_email: &EmailAddress,
        time_period: &TimePeriod,
    ) -> Result<Vec<ReservedSlotView>, RepositoryError> {
        self.inner
            .find_slots_held_by(holder_email, time_period)
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::aggregates::reservation::value_objects::{Gpu, Resource};
    use crate::testing::InMemoryReservationRepository;
    use chrono::{Duration, Utc};

    #[tokio::test]
    async fn a_saved_reservation_shows_up_in_the_snapshot_without_waiting_for_the_interval() {
        let source = Arc::new(InMemoryReservationRepository::new());
        let snapshot = Arc::new(ReservedSlotSnapshot::new(
            source.clone(),
            Duration::days(1),
            Duration::days(60),
            Duration::minutes(5),
        ));
        snapshot.refresh().await.unwrap();
        let repository = RefreshSnapshotOnWrite::new(source.clone(), snapshot.clone());

        let now = Utc::now();
        let period = TimePeriod::new(now + Duration::hours(1), now + Duration::hours(2)).unwrap();
        let mut reservation = Reservation::one_time(
            EmailAddress::new("a@example.com".to_string()).unwrap(),
            period.clone(),
            vec![Resource::Gpu(Gpu::new(
                "Thalys".to_string(),
                0,
                "A100".to_string(),
            ))],
            None,
        )
        .unwrap();
        repository.save(&mut reservation).await.unwrap();

        // 読み直しは裏で走るので、反映されるまで少し待つ
        for _ in 0..100 {
            if !snapshot
                .find_slots_overlapping(&period)
                .await
                .unwrap()
                .is_empty()
            {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        panic!("保存した予約が写しに現れませんでした");
    }
}
