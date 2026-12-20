use crate::application::error::ApplicationError;
use crate::domain::common::{EmailAddress, TimePeriod};
use crate::domain::ports::repositories::ReservedSlotQuery;
use crate::domain::read_models::ReservedSlotView;
use crate::domain::services::reservation::length_suggestions;
use chrono::{DateTime, Duration, Utc};
use std::sync::Arc;

/// どこまでさかのぼって予約の長さを見るか
const LOOKBACK_DAYS: i64 = 90;

/// 最近の予約の長さから、長さの選択肢を作るユースケース
///
/// 本人の予約が十分にあれば本人の、無ければ研究室全体の長さから作る。
/// どちらも少なければ既定の選択肢にする。
pub struct SuggestLengthsUseCase<R: ReservedSlotQuery + ?Sized> {
    slots: Arc<R>,
}

impl<R: ReservedSlotQuery + ?Sized> SuggestLengthsUseCase<R> {
    /// 新しいインスタンスを作成
    ///
    /// # Arguments
    /// * `slots` - 予約枠を引く読み取りの口（過去90日を持つ写しを想定）
    pub fn new(slots: Arc<R>) -> Self {
        Self { slots }
    }

    /// 長さの選択肢（短い順）
    ///
    /// # Errors
    /// リポジトリエラー
    pub async fn execute(
        &self,
        holder: &EmailAddress,
        now: DateTime<Utc>,
    ) -> Result<Vec<Duration>, ApplicationError> {
        Ok(suggest_from_recent(self.slots.as_ref(), holder, now)
            .await?
            .unwrap_or_else(length_suggestions::default_lengths))
    }
}

/// 最近の予約の長さからの選択肢。本人の分でも研究室全体でも作れなければ`None`
pub(crate) async fn suggest_from_recent<R: ReservedSlotQuery + ?Sized>(
    slots: &R,
    holder: &EmailAddress,
    now: DateTime<Utc>,
) -> Result<Option<Vec<Duration>>, ApplicationError> {
    let recent = TimePeriod::new(now - Duration::days(LOOKBACK_DAYS), now)?;
    let own = slots.find_slots_held_by(holder, &recent).await?;
    if let Some(lengths) = length_suggestions::suggest(&lengths_of(&own)) {
        return Ok(Some(lengths));
    }
    let everyone = slots.find_slots_overlapping(&recent).await?;
    Ok(length_suggestions::suggest(&lengths_of(&everyone)))
}

fn lengths_of(slots: &[ReservedSlotView]) -> Vec<Duration> {
    slots
        .iter()
        .map(|slot| slot.time_period().end() - slot.time_period().start())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::aggregates::reservation::Reservation;
    use crate::domain::aggregates::reservation::value_objects::{Gpu, Resource};
    use crate::testing::InMemoryReservationRepository;
    use chrono::TimeZone;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 8, 3, 0, 0, 0).unwrap()
    }

    fn email(address: &str) -> EmailAddress {
        EmailAddress::new(address.to_string()).unwrap()
    }

    fn reserve(repository: &InMemoryReservationRepository, holder: &str, day: i64, hours: i64) {
        let start = now() - Duration::days(day);
        let reservation = Reservation::one_time(
            email(holder),
            TimePeriod::new(start, start + Duration::hours(hours)).unwrap(),
            vec![Resource::Gpu(Gpu::new(
                "Thalys".to_string(),
                (day % 4) as u32,
                "A100".to_string(),
            ))],
            None,
        )
        .unwrap();
        repository.put_reservation(&reservation);
    }

    fn as_hours(lengths: &[Duration]) -> Vec<i64> {
        lengths.iter().map(Duration::num_hours).collect()
    }

    #[tokio::test]
    async fn the_holders_own_lengths_win_when_there_are_enough() {
        let repository = Arc::new(InMemoryReservationRepository::new());
        for day in 1..=12 {
            reserve(&repository, "me@example.com", day, 2);
            reserve(&repository, "other@example.com", day + 20, 72);
        }

        let lengths = SuggestLengthsUseCase::new(repository)
            .execute(&email("me@example.com"), now())
            .await
            .unwrap();

        assert_eq!(as_hours(&lengths), vec![2]);
    }

    #[tokio::test]
    async fn a_newcomer_gets_the_labs_lengths_then_the_defaults() {
        let repository = Arc::new(InMemoryReservationRepository::new());
        let use_case = SuggestLengthsUseCase::new(repository.clone());

        let empty = use_case
            .execute(&email("new@example.com"), now())
            .await
            .unwrap();
        assert_eq!(empty, length_suggestions::default_lengths());

        for day in 1..=12 {
            reserve(&repository, "other@example.com", day, 72);
        }
        let lab = use_case
            .execute(&email("new@example.com"), now())
            .await
            .unwrap();
        assert_eq!(as_hours(&lab), vec![72]);
    }

    #[tokio::test]
    async fn reservations_older_than_ninety_days_do_not_count() {
        let repository = Arc::new(InMemoryReservationRepository::new());
        for day in 100..=112 {
            reserve(&repository, "me@example.com", day, 2);
        }

        let lengths = SuggestLengthsUseCase::new(repository)
            .execute(&email("me@example.com"), now())
            .await
            .unwrap();

        assert_eq!(lengths, length_suggestions::default_lengths());
    }
}
