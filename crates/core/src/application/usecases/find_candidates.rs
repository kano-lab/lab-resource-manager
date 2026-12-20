use crate::application::error::ApplicationError;
use crate::domain::aggregates::reservation::value_objects::{GpuRequirement, ResourceCatalog};
use crate::domain::common::TimePeriod;
use crate::domain::ports::repositories::ReservedSlotQuery;
use crate::domain::services::reservation::candidate_search::{self, Candidate};
use chrono::Duration;
use std::sync::Arc;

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
        if length <= Duration::zero() {
            return Ok(Vec::new());
        }
        let reach = TimePeriod::new(starts.start(), starts.end() + length)?;
        let slots = self.slots.find_slots_overlapping(&reach).await?;
        Ok(candidate_search::find_candidates(
            requirement,
            length,
            starts,
            &self.catalog,
            &slots,
        ))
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
}
