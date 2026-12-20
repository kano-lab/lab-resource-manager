use super::take_yielded_time::take_yielded_time;
use crate::application::error::ApplicationError;
use crate::domain::aggregates::reservation::errors::ReservationError;
use crate::domain::aggregates::reservation::value_objects::{GpuRequirement, Sharing};
use crate::domain::aggregates::reservation::{
    Reservation, ReservationId, ResourceCatalog, ResourceSelection,
};
use crate::domain::common::EmailAddress;
use crate::domain::common::TimePeriod;
use crate::domain::ports::YieldNotifier;
use crate::domain::ports::repositories::{ReservationRepository, ReservedSlotQuery};
use crate::domain::services::ResourceConflictChecker;
use std::sync::Arc;
use tracing::info;

/// 予約に添える取り決め
///
/// 何も決めなければ、条件を持たず、他の人に使わせない予約になる。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReservationTerms {
    /// 求めた条件。指定したリソースはこの条件を満たしていなければならない
    pub requirement: Option<GpuRequirement>,
    /// 他の人が重ねてよいか
    pub sharing: Sharing,
}

impl ReservationTerms {
    /// 条件と、他の人が重ねてよいかから作る
    pub fn new(requirement: Option<GpuRequirement>, sharing: Sharing) -> Self {
        Self {
            requirement,
            sharing,
        }
    }
}

/// 単発予約を作るユースケース
pub struct CreateReservationUseCase<R: ReservationRepository + ReservedSlotQuery> {
    repository: Arc<R>,
    catalog: Arc<ResourceCatalog>,
    conflict_checker: ResourceConflictChecker,
    yield_notifier: Option<Arc<dyn YieldNotifier>>,
}

impl<R: ReservationRepository + ReservedSlotQuery> CreateReservationUseCase<R> {
    /// 新しいインスタンスを作成
    ///
    /// # Arguments
    /// * `repository` - 予約を保存し、既存の予約枠との競合を確かめるリポジトリ
    /// * `catalog` - 予約できるリソースの一覧
    pub fn new(repository: Arc<R>, catalog: Arc<ResourceCatalog>) -> Self {
        Self {
            repository,
            catalog,
            conflict_checker: ResourceConflictChecker::new(),
            yield_notifier: None,
        }
    }

    /// 譲ってよい予約から時間を譲ってもらったとき、元の予約者へ知らせる口を加える
    ///
    /// 加えなければ、譲ってもらっても誰にも知らせない。
    pub fn with_yield_notifier(self, notifier: Arc<dyn YieldNotifier>) -> Self {
        Self {
            yield_notifier: Some(notifier),
            ..self
        }
    }

    /// 単発予約を作る
    ///
    /// # Arguments
    /// * `holder_email` - 予約者のメールアドレス
    /// * `time_period` - 期間
    /// * `selection` - 押さえるリソースの指定
    /// * `notes` - 備考（オプション）
    ///
    /// # Returns
    /// 作られた単発予約のID（その予約枠のIDと同じ）
    ///
    /// # Errors
    /// - 指定されたリソースが予約できるリソースの一覧に無い場合
    /// - 指定期間に、同じリソースを押さえる予約枠がある場合
    /// - リポジトリエラー
    pub async fn execute(
        &self,
        holder_email: EmailAddress,
        time_period: TimePeriod,
        selection: &ResourceSelection,
        notes: Option<String>,
    ) -> Result<ReservationId, ApplicationError> {
        self.execute_with_terms(
            holder_email,
            time_period,
            selection,
            notes,
            ReservationTerms::default(),
        )
        .await
    }

    /// 取り決めを添えて単発予約を作る
    ///
    /// # Arguments
    /// `execute`の引数に加えて
    /// * `terms` - 求めた条件と、他の人が重ねてよいか
    ///
    /// 譲ってよい予約と重なるときは、新しい予約を保存したあと、重なった時間を
    /// その予約に譲らせ、元の予約者へ知らせる。
    ///
    /// # Errors
    /// `execute`のものに加えて、指定したリソースが条件を満たさない場合
    pub async fn execute_with_terms(
        &self,
        holder_email: EmailAddress,
        time_period: TimePeriod,
        selection: &ResourceSelection,
        notes: Option<String>,
        terms: ReservationTerms,
    ) -> Result<ReservationId, ApplicationError> {
        let resources = self.catalog.select(selection)?;
        if let Some(requirement) = &terms.requirement
            && !requirement.is_met_by(&resources, &self.catalog)
        {
            return Err(ReservationError::RequirementNotMet(requirement.clone()).into());
        }
        let yieldable = self
            .conflict_checker
            .check_conflicts_taking_yieldable(
                self.repository.as_ref(),
                &time_period,
                &resources,
                terms.sharing,
                None,
            )
            .await?;

        let mut reservation =
            Reservation::one_time(holder_email, time_period.clone(), resources, notes)?
                .with_requirement(terms.requirement)
                .with_sharing(terms.sharing);
        self.repository.save(&mut reservation).await?;
        take_yielded_time(
            self.repository.as_ref(),
            self.yield_notifier.as_deref(),
            yieldable,
            &time_period,
            reservation.holder_email(),
        )
        .await;

        info!(
            reservation_id = %reservation.id().as_str(),
            holder = %reservation.holder_email().as_str(),
            resources = %reservation
                .resources()
                .iter()
                .map(|resource| resource.to_string())
                .collect::<Vec<_>>()
                .join(", "),
            "reservation created"
        );

        Ok(reservation.id().clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::aggregates::reservation::ReservedSlotId;
    use crate::domain::aggregates::reservation::value_objects::{Gpu, Resource};
    use crate::testing::InMemoryReservationRepository;
    use chrono::{Duration, Utc};

    fn email(address: &str) -> EmailAddress {
        EmailAddress::new(address.to_string()).unwrap()
    }

    fn gpu() -> ResourceSelection {
        ResourceSelection::gpus("Thalys", vec![0])
    }

    fn usecase(
        repository: &Arc<InMemoryReservationRepository>,
    ) -> CreateReservationUseCase<InMemoryReservationRepository> {
        let catalog = ResourceCatalog::new([Resource::Gpu(Gpu::new(
            "Thalys".to_string(),
            0,
            "A100".to_string(),
        ))]);
        CreateReservationUseCase::new(repository.clone(), Arc::new(catalog))
    }

    #[tokio::test]
    async fn a_new_one_time_reservation_shows_up_as_one_slot_with_the_same_id() {
        let repository = Arc::new(InMemoryReservationRepository::new());
        let start = Utc::now() + Duration::hours(1);
        let period = TimePeriod::new(start, start + Duration::hours(2)).unwrap();

        let id = usecase(&repository)
            .execute(email("holder@example.com"), period.clone(), &gpu(), None)
            .await
            .unwrap();

        let slot = repository
            .find_slot(&ReservedSlotId::from_string(id.as_str().to_string()))
            .await
            .unwrap()
            .expect("単発予約の予約枠は予約と同じIDで読める");
        assert_eq!(slot.time_period(), &period);
        assert_eq!(slot.holder_email(), &email("holder@example.com"));
    }

    #[tokio::test]
    async fn a_reservation_that_overlaps_an_existing_slot_is_refused() {
        let repository = Arc::new(InMemoryReservationRepository::new());
        let usecase = usecase(&repository);
        let start = Utc::now() + Duration::hours(1);
        let period = TimePeriod::new(start, start + Duration::hours(2)).unwrap();
        usecase
            .execute(email("first@example.com"), period.clone(), &gpu(), None)
            .await
            .unwrap();

        let error = usecase
            .execute(email("second@example.com"), period.clone(), &gpu(), None)
            .await
            .unwrap_err();

        assert!(
            matches!(error, ApplicationError::ResourceConflict { .. }),
            "{error:?}"
        );
        assert_eq!(
            repository
                .find_slots_overlapping(&period)
                .await
                .unwrap()
                .len(),
            1
        );
    }

    #[tokio::test]
    async fn a_reservation_may_start_exactly_when_another_ends_but_not_a_moment_earlier() {
        let repository = Arc::new(InMemoryReservationRepository::new());
        let usecase = usecase(&repository);
        let ten = Utc::now() + Duration::hours(1);
        let twelve = ten + Duration::hours(2);
        let fourteen = ten + Duration::hours(4);
        usecase
            .execute(
                email("first@example.com"),
                TimePeriod::new(ten, twelve).unwrap(),
                &gpu(),
                None,
            )
            .await
            .unwrap();

        let a_minute_early = usecase
            .execute(
                email("second@example.com"),
                TimePeriod::new(twelve - Duration::minutes(1), fourteen).unwrap(),
                &gpu(),
                None,
            )
            .await;
        let right_after = usecase
            .execute(
                email("second@example.com"),
                TimePeriod::new(twelve, fourteen).unwrap(),
                &gpu(),
                None,
            )
            .await;

        assert!(
            matches!(
                a_minute_early,
                Err(ApplicationError::ResourceConflict { .. })
            ),
            "{a_minute_early:?}"
        );
        assert!(right_after.is_ok(), "続けて予約できる: {right_after:?}");
    }

    #[tokio::test]
    async fn a_resource_outside_the_catalog_is_refused_before_anything_is_saved() {
        let repository = Arc::new(InMemoryReservationRepository::new());
        let start = Utc::now() + Duration::hours(1);
        let period = TimePeriod::new(start, start + Duration::hours(2)).unwrap();

        let error = usecase(&repository)
            .execute(
                email("holder@example.com"),
                period.clone(),
                &ResourceSelection::room("会議室Z"),
                None,
            )
            .await
            .unwrap_err();

        assert!(
            matches!(error, ApplicationError::UnknownResource(_)),
            "{error:?}"
        );
        assert!(
            repository
                .find_slots_overlapping(&period)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn terms_are_kept_on_the_reservation() {
        use crate::domain::aggregates::reservation::value_objects::GpuAmount;
        use std::num::NonZeroU32;

        let repository = Arc::new(InMemoryReservationRepository::new());
        let start = Utc::now() + Duration::hours(1);
        let period = TimePeriod::new(start, start + Duration::hours(2)).unwrap();
        let requirement =
            GpuRequirement::new(None, GpuAmount::Count(NonZeroU32::new(1).unwrap()), false);
        let terms = ReservationTerms::new(Some(requirement.clone()), Sharing::Shared);

        let id = usecase(&repository)
            .execute_with_terms(email("holder@example.com"), period, &gpu(), None, terms)
            .await
            .unwrap();

        let reservation = repository.find(&id).await.unwrap().unwrap();
        assert_eq!(reservation.requirement(), Some(&requirement));
        assert_eq!(reservation.sharing(), Sharing::Shared);
    }

    #[tokio::test]
    async fn devices_that_do_not_meet_the_requirement_are_refused() {
        use crate::domain::aggregates::reservation::value_objects::GpuAmount;
        use std::num::NonZeroU32;

        let repository = Arc::new(InMemoryReservationRepository::new());
        let start = Utc::now() + Duration::hours(1);
        let period = TimePeriod::new(start, start + Duration::hours(2)).unwrap();
        let two_gpus =
            GpuRequirement::new(None, GpuAmount::Count(NonZeroU32::new(2).unwrap()), false);

        let error = usecase(&repository)
            .execute_with_terms(
                email("holder@example.com"),
                period.clone(),
                &gpu(),
                None,
                ReservationTerms::new(Some(two_gpus), Sharing::Exclusive),
            )
            .await
            .unwrap_err();

        assert!(
            matches!(
                error,
                ApplicationError::Reservation(ReservationError::RequirementNotMet(_))
            ),
            "{error:?}"
        );
        assert!(
            repository
                .find_slots_overlapping(&period)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn a_shared_reservation_may_join_another_shared_one() {
        let repository = Arc::new(InMemoryReservationRepository::new());
        let usecase = usecase(&repository);
        let start = Utc::now() + Duration::hours(1);
        let period = TimePeriod::new(start, start + Duration::hours(2)).unwrap();
        let shared = || ReservationTerms::new(None, Sharing::Shared);
        usecase
            .execute_with_terms(
                email("first@example.com"),
                period.clone(),
                &gpu(),
                None,
                shared(),
            )
            .await
            .unwrap();

        usecase
            .execute_with_terms(
                email("second@example.com"),
                period.clone(),
                &gpu(),
                None,
                shared(),
            )
            .await
            .unwrap();

        assert_eq!(
            repository
                .find_slots_overlapping(&period)
                .await
                .unwrap()
                .len(),
            2
        );
    }

    mod yielding {
        use super::*;
        use crate::domain::ports::{NotificationError, YieldNotice};
        use async_trait::async_trait;
        use std::sync::Mutex;

        #[derive(Default)]
        struct RecordingYieldNotifier {
            notices: Mutex<Vec<YieldNotice>>,
        }

        #[async_trait]
        impl YieldNotifier for RecordingYieldNotifier {
            async fn notify_yielded(&self, notice: &YieldNotice) -> Result<(), NotificationError> {
                self.notices.lock().unwrap().push(notice.clone());
                Ok(())
            }
        }

        #[tokio::test]
        async fn booking_over_a_yieldable_reservation_shortens_it_and_tells_its_holder() {
            let repository = Arc::new(InMemoryReservationRepository::new());
            let notifier = Arc::new(RecordingYieldNotifier::default());
            let usecase = usecase(&repository).with_yield_notifier(notifier.clone());
            let start = Utc::now() + Duration::hours(1);
            let long = TimePeriod::new(start, start + Duration::hours(8)).unwrap();
            let first = usecase
                .execute_with_terms(
                    email("first@example.com"),
                    long.clone(),
                    &gpu(),
                    None,
                    ReservationTerms::new(None, Sharing::Yieldable),
                )
                .await
                .unwrap();
            let later =
                TimePeriod::new(start + Duration::hours(5), start + Duration::hours(7)).unwrap();

            usecase
                .execute(email("second@example.com"), later.clone(), &gpu(), None)
                .await
                .unwrap();

            let shortened = repository.find(&first).await.unwrap().unwrap();
            let slot = shortened.slot(&crate::domain::aggregates::reservation::OccurrenceKey::Only);
            assert_eq!(
                slot.map(|s| s.time_period().clone()),
                Some(TimePeriod::new(start, start + Duration::hours(5)).unwrap())
            );
            let notices = notifier.notices.lock().unwrap();
            assert_eq!(notices.len(), 1);
            assert_eq!(notices[0].holder_email, email("first@example.com"));
            assert_eq!(notices[0].taker_email, email("second@example.com"));
            assert_eq!(notices[0].yielded.original(), &long);
            assert_eq!(notices[0].taken, later);
        }

        #[tokio::test]
        async fn booking_the_middle_keeps_both_ends_of_a_yieldable_reservation() {
            let repository = Arc::new(InMemoryReservationRepository::new());
            let notifier = Arc::new(RecordingYieldNotifier::default());
            let usecase = usecase(&repository).with_yield_notifier(notifier.clone());
            let start = Utc::now() + Duration::hours(1);
            let hour = |h: i64| start + Duration::hours(h);
            usecase
                .execute_with_terms(
                    email("first@example.com"),
                    TimePeriod::new(hour(0), hour(10)).unwrap(),
                    &gpu(),
                    Some("学習".to_string()),
                    ReservationTerms::new(None, Sharing::Yieldable),
                )
                .await
                .unwrap();

            usecase
                .execute(
                    email("second@example.com"),
                    TimePeriod::new(hour(3), hour(6)).unwrap(),
                    &gpu(),
                    None,
                )
                .await
                .unwrap();

            let mut kept: Vec<(String, TimePeriod)> = repository
                .find_slots_overlapping(&TimePeriod::new(hour(0), hour(10)).unwrap())
                .await
                .unwrap()
                .into_iter()
                .map(|slot| {
                    (
                        slot.holder_email().as_str().to_string(),
                        slot.time_period().clone(),
                    )
                })
                .collect();
            kept.sort_by_key(|(_, period)| period.start());
            assert_eq!(
                kept,
                vec![
                    (
                        "first@example.com".to_string(),
                        TimePeriod::new(hour(0), hour(3)).unwrap()
                    ),
                    (
                        "second@example.com".to_string(),
                        TimePeriod::new(hour(3), hour(6)).unwrap()
                    ),
                    (
                        "first@example.com".to_string(),
                        TimePeriod::new(hour(6), hour(10)).unwrap()
                    ),
                ]
            );
            let notices = notifier.notices.lock().unwrap();
            assert_eq!(
                notices[0].yielded.split_off(),
                Some(&TimePeriod::new(hour(6), hour(10)).unwrap())
            );
        }

        #[tokio::test]
        async fn without_a_notifier_the_time_is_still_taken() {
            let repository = Arc::new(InMemoryReservationRepository::new());
            let usecase = usecase(&repository);
            let start = Utc::now() + Duration::hours(1);
            let period = TimePeriod::new(start, start + Duration::hours(2)).unwrap();
            let first = usecase
                .execute_with_terms(
                    email("first@example.com"),
                    period.clone(),
                    &gpu(),
                    None,
                    ReservationTerms::new(None, Sharing::Yieldable),
                )
                .await
                .unwrap();

            usecase
                .execute(email("second@example.com"), period.clone(), &gpu(), None)
                .await
                .unwrap();

            assert!(
                repository.find(&first).await.unwrap().is_none(),
                "すべて譲った単発予約は消える"
            );
            assert_eq!(
                repository
                    .find_slots_overlapping(&period)
                    .await
                    .unwrap()
                    .len(),
                1
            );
        }
    }
}
