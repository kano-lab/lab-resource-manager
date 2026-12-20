use crate::application::error::ApplicationError;
use crate::domain::aggregates::reservation::value_objects::{
    GpuRequirement, ResourceCatalog, ResourceSelection,
};
use crate::domain::common::TimePeriod;
use crate::domain::ports::repositories::ReservedSlotQuery;
use crate::domain::read_models::ReservedSlotView;
use crate::domain::services::reservation::candidate_search::{self, Candidate, SearchOptions};
use chrono::Duration;
use std::sync::Arc;

/// 候補の絞り方
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct CandidateFilter {
    /// 選んだリソースの中だけから探す（GPU を個別に選んだとき、部屋を選んだとき）
    pub among: Option<ResourceSelection>,
    /// 譲渡可の予約と重なる候補を出さない
    pub avoid_yieldable: bool,
    /// 部屋の利用人数（部屋を探すときだけ使う）
    pub people: Option<u32>,
}

impl CandidateFilter {
    /// 選んだリソースと、譲渡可の予約を避けるかから作る
    pub fn new(among: Option<ResourceSelection>, avoid_yieldable: bool) -> Self {
        Self {
            among,
            avoid_yieldable,
            people: None,
        }
    }

    /// 部屋の利用人数を加えた絞り方を返す
    pub fn with_people(self, people: Option<u32>) -> Self {
        Self { people, ..self }
    }
}

/// 条件と長さから、予約の候補を探すユースケース
///
/// `R`には`dyn ReservedSlotQuery`も使える。メモリ上の写しを渡せば、カレンダーに
/// 問い合わせずに答えられる。
pub struct FindCandidatesUseCase<R: ReservedSlotQuery + ?Sized> {
    slots: Arc<R>,
    catalog: Arc<ResourceCatalog>,
}

impl<R: ReservedSlotQuery + ?Sized> FindCandidatesUseCase<R> {
    /// 新しいFindCandidatesUseCaseインスタンスを作成
    ///
    /// # Arguments
    /// * `slots` - 予約枠を引く読み取りの口
    /// * `catalog` - 予約できるリソースの一覧
    pub fn new(slots: Arc<R>, catalog: Arc<ResourceCatalog>) -> Self {
        Self { slots, catalog }
    }

    /// サーバーごとに、いちばん早く始められる候補を探す
    ///
    /// # Arguments
    /// * `requirement` - 求める条件
    /// * `length` - 使う長さ
    /// * `starts` - 始めてよい時刻の範囲。どこまで先を見るかは呼び出し側が決める
    ///
    /// # Returns
    /// 開始の早い順の候補。条件を満たせないサーバーは含まない
    ///
    /// # Errors
    /// - リポジトリエラー
    pub async fn execute(
        &self,
        requirement: &GpuRequirement,
        length: Duration,
        starts: &TimePeriod,
    ) -> Result<Vec<Candidate>, ApplicationError> {
        let Some(slots) = self.slots_for(length, starts).await? else {
            return Ok(Vec::new());
        };
        Ok(candidate_search::find_candidates(
            requirement,
            length,
            starts,
            &self.catalog,
            &slots,
        ))
    }

    /// 絞り方を決めて、サーバーごとにいちばん早く始められる候補を探す
    ///
    /// # Errors
    /// - 選んだリソースが予約できるリソースの一覧に無い場合
    /// - リポジトリエラー
    pub async fn execute_with(
        &self,
        requirement: &GpuRequirement,
        length: Duration,
        starts: &TimePeriod,
        filter: &CandidateFilter,
    ) -> Result<Vec<Candidate>, ApplicationError> {
        let among = self.resources_of(filter)?;
        let Some(slots) = self.slots_for(length, starts).await? else {
            return Ok(Vec::new());
        };
        let options = SearchOptions {
            among: among.as_deref(),
            avoid_yieldable: filter.avoid_yieldable,
            people: None,
        };
        Ok(candidate_search::find_candidates_with(
            requirement,
            length,
            starts,
            &self.catalog,
            &slots,
            &options,
        ))
    }

    /// 絞り方を決めて、部屋ごとにいちばん早く始められる候補を探す
    ///
    /// # Errors
    /// `execute_with`と同じ
    pub async fn execute_rooms_with(
        &self,
        length: Duration,
        starts: &TimePeriod,
        filter: &CandidateFilter,
    ) -> Result<Vec<Candidate>, ApplicationError> {
        let among = self.resources_of(filter)?;
        let Some(slots) = self.slots_for(length, starts).await? else {
            return Ok(Vec::new());
        };
        let options = SearchOptions {
            among: among.as_deref(),
            avoid_yieldable: filter.avoid_yieldable,
            people: filter.people,
        };
        Ok(candidate_search::find_room_candidates_with(
            length,
            starts,
            &self.catalog,
            &slots,
            &options,
        ))
    }

    fn resources_of(
        &self,
        filter: &CandidateFilter,
    ) -> Result<
        Option<Vec<crate::domain::aggregates::reservation::value_objects::Resource>>,
        ApplicationError,
    > {
        Ok(match &filter.among {
            Some(selection) => Some(self.catalog.select(selection)?),
            None => None,
        })
    }

    /// 選んだGPUの中から、いちばん早く始められる候補を探す
    ///
    /// # Errors
    /// - 選んだGPUが予約できるリソースの一覧に無い場合
    /// - リポジトリエラー
    pub async fn execute_among(
        &self,
        requirement: &GpuRequirement,
        length: Duration,
        starts: &TimePeriod,
        selection: &ResourceSelection,
    ) -> Result<Vec<Candidate>, ApplicationError> {
        let filter = CandidateFilter::new(Some(selection.clone()), false);
        self.execute_with(requirement, length, starts, &filter)
            .await
    }

    /// 部屋ごとに、いちばん早く始められる候補を探す
    ///
    /// # Errors
    /// - リポジトリエラー
    pub async fn execute_rooms(
        &self,
        length: Duration,
        starts: &TimePeriod,
    ) -> Result<Vec<Candidate>, ApplicationError> {
        self.execute_rooms_with(length, starts, &CandidateFilter::default())
            .await
    }

    /// 候補を探すのに要る予約枠（長さが正でなければ`None`）
    async fn slots_for(
        &self,
        length: Duration,
        starts: &TimePeriod,
    ) -> Result<Option<Vec<ReservedSlotView>>, ApplicationError> {
        if length <= Duration::zero() {
            return Ok(None);
        }
        let reach = TimePeriod::new(starts.start(), starts.end() + length)?;
        Ok(Some(self.slots.find_slots_overlapping(&reach).await?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::aggregates::reservation::Reservation;
    use crate::domain::aggregates::reservation::value_objects::Gpu;
    use crate::domain::aggregates::reservation::value_objects::{GpuAmount, Resource};
    use crate::domain::common::EmailAddress;
    use crate::testing::InMemoryReservationRepository;
    use chrono::{TimeZone, Utc};
    use std::num::NonZeroU32;

    fn gpu(device_number: u32) -> Resource {
        Resource::Gpu(Gpu::new(
            "Thalys".to_string(),
            device_number,
            "A100".to_string(),
        ))
    }

    #[tokio::test]
    async fn a_reservation_running_past_the_last_start_still_counts() {
        let at = |hour| Utc.with_ymd_and_hms(2026, 8, 1, hour, 0, 0).unwrap();
        let repository = Arc::new(InMemoryReservationRepository::new());
        // 9時に始めたいが、0 は 9時から11時まで埋まっている
        let busy = Reservation::one_time(
            EmailAddress::new("someone@example.com".to_string()).unwrap(),
            TimePeriod::new(at(9), at(11)).unwrap(),
            vec![gpu(0)],
            None,
        )
        .unwrap();
        repository.put_reservation(&busy);
        let use_case =
            FindCandidatesUseCase::new(repository, Arc::new(ResourceCatalog::new([gpu(0)])));
        let requirement =
            GpuRequirement::new(None, GpuAmount::Count(NonZeroU32::new(1).unwrap()), false);

        let candidates = use_case
            .execute(
                &requirement,
                Duration::hours(1),
                &TimePeriod::new(at(9), at(10)).unwrap(),
            )
            .await
            .unwrap();

        assert!(
            candidates.is_empty(),
            "10時までに始めて1時間空く時間は無い: {candidates:?}"
        );
    }

    #[tokio::test]
    async fn a_filter_can_pick_resources_and_avoid_yieldable_time() {
        use crate::domain::aggregates::reservation::value_objects::Sharing;

        let at = |hour| Utc.with_ymd_and_hms(2026, 8, 1, hour, 0, 0).unwrap();
        let repository = Arc::new(InMemoryReservationRepository::new());
        let yieldable = Reservation::one_time(
            EmailAddress::new("someone@example.com".to_string()).unwrap(),
            TimePeriod::new(at(9), at(11)).unwrap(),
            vec![gpu(0)],
            None,
        )
        .unwrap()
        .with_sharing(Sharing::Yieldable);
        repository.put_reservation(&yieldable);
        let use_case = FindCandidatesUseCase::new(
            repository,
            Arc::new(ResourceCatalog::new([gpu(0), gpu(1)])),
        );
        let one = GpuRequirement::new(None, GpuAmount::Count(NonZeroU32::new(1).unwrap()), false);
        let starts = TimePeriod::new(at(9), at(18)).unwrap();
        let only_gpu0 = ResourceSelection::gpus("Thalys", vec![0]);

        let taking = use_case
            .execute_with(
                &one,
                Duration::hours(1),
                &starts,
                &CandidateFilter::new(Some(only_gpu0.clone()), false),
            )
            .await
            .unwrap();
        let avoiding = use_case
            .execute_with(
                &one,
                Duration::hours(1),
                &starts,
                &CandidateFilter::new(Some(only_gpu0), true),
            )
            .await
            .unwrap();

        assert_eq!(taking[0].period().start(), at(9));
        assert!(taking[0].takes_yieldable());
        assert_eq!(avoiding[0].period().start(), at(11));
    }
}
