use crate::application::error::ApplicationError;
use crate::domain::aggregates::reservation::value_objects::ReservedSlotId;
use crate::domain::common::EmailAddress;
use crate::domain::common::TimePeriod;
use crate::domain::ports::repositories::{
    RepositoryError, ReservationRepository, ReservedSlotQuery,
};
use crate::domain::services::ResourceConflictChecker;
use std::sync::Arc;
use tracing::info;

/// 予約枠を更新するユースケース
pub struct UpdateReservedSlotUseCase<R: ReservationRepository + ReservedSlotQuery> {
    repository: Arc<R>,
    conflict_checker: ResourceConflictChecker,
}

impl<R: ReservationRepository + ReservedSlotQuery> UpdateReservedSlotUseCase<R> {
    /// 新しいUpdateReservedSlotUseCaseインスタンスを作成
    ///
    /// # Arguments
    /// * `repository` - 予約を読み書きし、他の予約枠との競合を確かめるリポジトリ
    pub fn new(repository: Arc<R>) -> Self {
        Self {
            repository,
            conflict_checker: ResourceConflictChecker::new(),
        }
    }

    /// 予約枠を更新
    ///
    /// # Arguments
    /// * `id` - 予約枠ID
    /// * `requested_by` - 操作者のメールアドレス（予約者本人であること）
    /// * `new_time_period` - 新しい使用期間（Noneの場合は変更なし）
    /// * `new_notes` - 新しい備考（Noneの場合は変更なし）
    ///
    /// 変えるものが何も指定されていなければ、何もしない。
    ///
    /// # Returns
    /// 更新成功
    ///
    /// # Errors
    /// - 指定されたIDの予約枠が見つからない場合
    /// - 操作者が予約者でない場合
    /// - 新しい時間枠が競合する場合
    /// - 読んだあとに予約が変更またはキャンセルされていた場合（`RepositoryError::Conflict`）
    /// - リポジトリエラー
    pub async fn execute(
        &self,
        id: &ReservedSlotId,
        requested_by: &EmailAddress,
        new_time_period: Option<TimePeriod>,
        new_notes: Option<String>,
    ) -> Result<(), ApplicationError> {
        if new_time_period.is_none() && new_notes.is_none() {
            return Ok(());
        }

        let mut reservation = self
            .repository
            .find(id.reservation_id())
            .await?
            .ok_or(ApplicationError::Repository(RepositoryError::NotFound))?;

        if let Some(new_period) = new_time_period {
            // 予約者でなければここで断る。競合の判定より先に行い、他人の予約枠の
            // 重なり具合を予約者以外へ見せない
            reservation.reschedule_slot(id.key(), new_period.clone(), requested_by)?;
            // 新しい期間が他の予約枠と重ならないか（自分自身は除く）
            self.conflict_checker
                .check_conflicts(
                    self.repository.as_ref(),
                    &new_period,
                    reservation.resources(),
                    reservation.sharing(),
                    Some(id),
                )
                .await?;
        }

        if let Some(notes) = new_notes {
            reservation.change_slot_notes(id.key(), notes, requested_by)?;
        }

        self.repository.save(&mut reservation).await?;
        let slot = reservation
            .slot(id.key())
            .ok_or(ApplicationError::Repository(RepositoryError::NotFound))?;

        info!(
            reserved_slot_id = %id.as_str(),
            holder = %reservation.holder_email().as_str(),
            start = %slot.time_period().start(),
            end = %slot.time_period().end(),
            "reserved slot updated"
        );

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::aggregates::reservation::value_objects::{Gpu, Resource};
    use crate::domain::read_models::ReservedSlotView;
    use crate::testing::InMemoryReservationRepository;
    use chrono::{DateTime, Duration, Utc};

    fn email(address: &str) -> EmailAddress {
        EmailAddress::new(address.to_string()).unwrap()
    }

    fn slot_of(holder: &str, start: DateTime<Utc>, end: DateTime<Utc>) -> ReservedSlotView {
        crate::testing::reserved_slot_of_new_one_time_reservation(
            email(holder),
            TimePeriod::new(start, end).unwrap(),
            vec![Resource::Gpu(Gpu::new(
                "Thalys".to_string(),
                0,
                "A100".to_string(),
            ))],
            None,
        )
        .unwrap()
    }

    #[tokio::test]
    async fn the_holder_can_move_the_slot_and_rewrite_its_notes() {
        let start = Utc::now() + Duration::hours(1);
        let slot = slot_of("holder@example.com", start, start + Duration::hours(1));
        let repository = Arc::new(InMemoryReservationRepository::new());
        repository.put_slot(&slot);
        let later =
            TimePeriod::new(start + Duration::hours(2), start + Duration::hours(4)).unwrap();

        UpdateReservedSlotUseCase::new(repository.clone())
            .execute(
                slot.id(),
                &email("holder@example.com"),
                Some(later.clone()),
                Some("学習の続き".to_string()),
            )
            .await
            .unwrap();

        let stored = repository.find_slot(slot.id()).await.unwrap().unwrap();
        assert_eq!(stored.time_period(), &later);
        assert_eq!(stored.notes().map(String::as_str), Some("学習の続き"));
    }

    #[tokio::test]
    async fn someone_else_is_refused_before_learning_about_conflicts() {
        let start = Utc::now() + Duration::hours(1);
        let mine = slot_of("holder@example.com", start, start + Duration::hours(1));
        let theirs = slot_of(
            "other@example.com",
            start + Duration::hours(2),
            start + Duration::hours(3),
        );
        let repository = Arc::new(InMemoryReservationRepository::new());
        repository.put_slot(&mine);
        repository.put_slot(&theirs);
        let onto_theirs = theirs.time_period().clone();

        let error = UpdateReservedSlotUseCase::new(repository.clone())
            .execute(
                mine.id(),
                &email("intruder@example.com"),
                Some(onto_theirs),
                None,
            )
            .await
            .unwrap_err();

        assert!(
            matches!(error, ApplicationError::Unauthorized(_)),
            "予約者でない人には、他の予約枠との重なりを答えない: {error:?}"
        );
        let stored = repository.find_slot(mine.id()).await.unwrap().unwrap();
        assert_eq!(stored, mine, "断った操作は予約枠を変えない");
    }

    #[tokio::test]
    async fn moving_onto_another_slot_is_refused_as_a_conflict() {
        let start = Utc::now() + Duration::hours(1);
        let mine = slot_of("holder@example.com", start, start + Duration::hours(1));
        let theirs = slot_of(
            "other@example.com",
            start + Duration::hours(2),
            start + Duration::hours(3),
        );
        let repository = Arc::new(InMemoryReservationRepository::new());
        repository.put_slot(&mine);
        repository.put_slot(&theirs);

        let error = UpdateReservedSlotUseCase::new(repository.clone())
            .execute(
                mine.id(),
                &email("holder@example.com"),
                Some(theirs.time_period().clone()),
                None,
            )
            .await
            .unwrap_err();

        assert!(
            matches!(error, ApplicationError::ResourceConflict { .. }),
            "{error:?}"
        );
        let stored = repository.find_slot(mine.id()).await.unwrap().unwrap();
        assert_eq!(stored, mine);
    }

    #[tokio::test]
    async fn the_holder_can_extend_the_slot_over_its_own_time() {
        // 10–11時を10–12時へ延ばす。延ばした先は元の自分と重なるが、競合ではない
        let start = Utc::now() + Duration::hours(1);
        let mine = slot_of("holder@example.com", start, start + Duration::hours(1));
        let repository = Arc::new(InMemoryReservationRepository::new());
        repository.put_slot(&mine);
        let extended = TimePeriod::new(start, start + Duration::hours(2)).unwrap();

        UpdateReservedSlotUseCase::new(repository.clone())
            .execute(
                mine.id(),
                &email("holder@example.com"),
                Some(extended.clone()),
                None,
            )
            .await
            .unwrap();

        let stored = repository.find_slot(mine.id()).await.unwrap().unwrap();
        assert_eq!(stored.time_period(), &extended);
    }

    #[tokio::test]
    async fn the_slot_can_end_exactly_when_another_begins() {
        let start = Utc::now() + Duration::hours(1);
        let mine = slot_of("holder@example.com", start, start + Duration::hours(1));
        let theirs = slot_of(
            "other@example.com",
            start + Duration::hours(2),
            start + Duration::hours(3),
        );
        let repository = Arc::new(InMemoryReservationRepository::new());
        repository.put_slot(&mine);
        repository.put_slot(&theirs);
        let up_to_theirs = TimePeriod::new(start, theirs.time_period().start()).unwrap();

        UpdateReservedSlotUseCase::new(repository.clone())
            .execute(
                mine.id(),
                &email("holder@example.com"),
                Some(up_to_theirs.clone()),
                None,
            )
            .await
            .unwrap();

        let stored = repository.find_slot(mine.id()).await.unwrap().unwrap();
        assert_eq!(stored.time_period(), &up_to_theirs);
    }

    #[tokio::test]
    async fn rescheduling_one_occurrence_moves_only_that_slot() {
        use crate::application::usecases::test_support::weekly_reservation;
        use crate::domain::aggregates::reservation::OccurrenceKey;
        let first = Utc::now() + Duration::days(1);
        let repository = Arc::new(InMemoryReservationRepository::new());
        let weekly = weekly_reservation(first);
        repository.put_reservation(&weekly);
        let second_start = first + Duration::days(7);
        let second = OccurrenceKey::At(second_start);
        let later = TimePeriod::new(
            second_start + Duration::hours(3),
            second_start + Duration::hours(5),
        )
        .unwrap();

        UpdateReservedSlotUseCase::new(repository.clone())
            .execute(
                &ReservedSlotId::new(weekly.id().clone(), second.clone()),
                &email("holder@example.com"),
                Some(later.clone()),
                None,
            )
            .await
            .unwrap();

        let stored = repository.find(weekly.id()).await.unwrap().unwrap();
        assert_eq!(stored.slot(&second).unwrap().time_period(), &later);
        assert_eq!(
            stored
                .slot(&OccurrenceKey::At(first))
                .unwrap()
                .time_period()
                .start(),
            first,
            "ほかの回は動かない"
        );
    }

    #[tokio::test]
    async fn an_occurrence_cannot_be_moved_onto_another_occurrence_of_the_same_reservation() {
        use crate::application::usecases::test_support::weekly_reservation;
        use crate::domain::aggregates::reservation::OccurrenceKey;
        let first = Utc::now() + Duration::days(1);
        let repository = Arc::new(InMemoryReservationRepository::new());
        let weekly = weekly_reservation(first);
        repository.put_reservation(&weekly);
        let second = OccurrenceKey::At(first + Duration::days(7));

        // 2回目を、1回目と同じ時間へ動かす。同じGPUを同じ時間に二重に押さえることになる
        let error = UpdateReservedSlotUseCase::new(repository.clone())
            .execute(
                &ReservedSlotId::new(weekly.id().clone(), second.clone()),
                &email("holder@example.com"),
                Some(TimePeriod::new(first, first + Duration::hours(2)).unwrap()),
                None,
            )
            .await
            .unwrap_err();

        assert!(
            matches!(error, ApplicationError::ResourceConflict { .. }),
            "{error:?}"
        );
        let stored = repository.find(weekly.id()).await.unwrap().unwrap();
        assert_eq!(
            stored.slot(&second).unwrap().time_period().start(),
            first + Duration::days(7)
        );
    }

    #[tokio::test]
    async fn a_reservation_changed_after_reading_is_reported_as_a_conflict() {
        use crate::application::usecases::test_support::ChangedAfterReading;
        use crate::domain::ports::repositories::RepositoryError;
        let start = Utc::now() + Duration::hours(1);
        let mine = slot_of("holder@example.com", start, start + Duration::hours(1));
        let stored = InMemoryReservationRepository::new();
        stored.put_slot(&mine);
        let repository = Arc::new(ChangedAfterReading(stored.clone()));

        let error = UpdateReservedSlotUseCase::new(repository)
            .execute(
                mine.id(),
                &email("holder@example.com"),
                None,
                Some("書き換え".to_string()),
            )
            .await
            .unwrap_err();

        assert!(
            matches!(
                error,
                ApplicationError::Repository(RepositoryError::Conflict)
            ),
            "{error:?}"
        );
        let after = stored.find_slot(mine.id()).await.unwrap().unwrap();
        assert_eq!(
            after.notes(),
            None,
            "読んだあとに変わった予約は書き戻さない"
        );
    }
}
