use crate::domain::aggregates::reservation::value_objects::{ReservedSlotId, Resource, Sharing};
use crate::domain::common::TimePeriod;
use crate::domain::ports::repositories::ReservedSlotQuery;
use crate::domain::services::reservation::errors::{ConflictCheckError, ResourceConflictError};
use std::collections::HashMap;

/// リソース競合チェックサービス
///
/// 指定された時間帯とリソースが既存の予約と競合しないかをチェックする
///
/// # 判定の範囲
/// 判定の対象は予約である。永続化層にあって予約として解釈されないレコードは
/// 予約ではないため、競合の対象にならない（`ReservedSlotQuery`を参照）。
///
/// したがって競合なしとは「予約と重ならない」ことであり、そのリソースが実際に
/// 使われていないことは意味しない。予約されないまま使われるリソースは
/// 実利用の観測側で扱う。
#[derive(Debug, Clone, Default)]
pub struct ResourceConflictChecker;

impl ResourceConflictChecker {
    pub fn new() -> Self {
        Self
    }

    /// リソース競合をチェック
    ///
    /// # Arguments
    /// * `repository` - 予約リポジトリ
    /// * `time_period` - チェック対象の時間帯
    /// * `resources` - チェック対象のリソースリスト
    /// * `newcomer` - 新しく重ねる予約が、他の人の利用をどう決めているか。既存の予約枠が
    ///   これを受け入れるなら（[`Sharing::admits`]）、重なっても競合としない
    /// * `exclude_slot_id` - チェックから除外する予約枠ID（更新時に自分自身を除外するため）
    ///
    /// # Returns
    /// 競合がない場合はOk(())、競合がある場合はエラー。
    ///
    /// 競合は既存予約ごとに1件へまとめ、その予約と重なったリソースを併せて返す。
    /// 打ち切りは行わない。複数のリソースが競合していれば全件を、ひとつのリソースが
    /// 複数の予約と競合していれば（既存の予約同士が重複している場合に起こりうる）
    /// その全ての予約を返す。時間をずらせば解決するのか、他にも障害があるのかを
    /// 呼び出し側が判断できる必要がある。
    ///
    /// # Errors
    /// - 競合するリソースがある場合
    /// - リポジトリエラー
    pub async fn check_conflicts<R: ReservedSlotQuery + ?Sized>(
        &self,
        repository: &R,
        time_period: &TimePeriod,
        resources: &[Resource],
        newcomer: Sharing,
        exclude_slot_id: Option<&ReservedSlotId>,
    ) -> Result<(), ConflictCheckError> {
        // 指定期間と重複する予約を検索
        let overlapping = repository.find_slots_overlapping(time_period).await?;

        // 競合は既存予約ごとに1件へまとめる。ひとつの予約が複数のリソースを押さえている
        // 場合、リソースごとに分けて返すと受け取った側がまとめ直すことになる。
        // 検出した順序を保つため、予約IDから収集先の位置を引く。
        let mut conflicts: Vec<ResourceConflictError> = Vec::new();
        let mut position_of: HashMap<ReservedSlotId, usize> = HashMap::new();

        for new_resource in resources {
            for existing_slot in &overlapping {
                // 除外対象の場合はスキップ
                if let Some(exclude_id) = exclude_slot_id
                    && existing_slot.id() == exclude_id
                {
                    continue;
                }
                if existing_slot.sharing().admits(newcomer) {
                    continue;
                }

                let conflicts_with_this_slot = existing_slot
                    .resources()
                    .iter()
                    .any(|existing_resource| new_resource.conflicts_with(existing_resource));

                if conflicts_with_this_slot {
                    match position_of.get(existing_slot.id()) {
                        Some(&position) => {
                            conflicts[position].resources.push(new_resource.clone());
                        }
                        None => {
                            position_of.insert(existing_slot.id().clone(), conflicts.len());
                            conflicts.push(ResourceConflictError::new(
                                vec![new_resource.clone()],
                                existing_slot.clone(),
                            ));
                        }
                    }
                }
            }
        }

        if conflicts.is_empty() {
            Ok(())
        } else {
            Err(ConflictCheckError::Conflict(conflicts))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::aggregates::reservation::value_objects::Gpu;
    use crate::domain::common::EmailAddress;
    use crate::domain::ports::repositories::RepositoryError;
    use crate::domain::read_models::ReservedSlotView;
    use async_trait::async_trait;
    use chrono::{TimeZone, Utc};

    /// `find_slots_overlapping`の戻り値だけを固定できるテスト用リポジトリ
    struct StubRepository {
        overlapping: Vec<ReservedSlotView>,
    }

    #[async_trait]
    impl ReservedSlotQuery for StubRepository {
        async fn find_slots_overlapping(
            &self,
            _time_period: &TimePeriod,
        ) -> Result<Vec<ReservedSlotView>, RepositoryError> {
            Ok(self.overlapping.clone())
        }

        async fn find_slots_held_by(
            &self,
            _holder_email: &EmailAddress,
            _time_period: &TimePeriod,
        ) -> Result<Vec<ReservedSlotView>, RepositoryError> {
            unimplemented!("このテストでは使用しない")
        }
    }

    fn test_period() -> TimePeriod {
        let start = Utc.with_ymd_and_hms(2024, 1, 15, 10, 0, 0).unwrap();
        let end = Utc.with_ymd_and_hms(2024, 1, 15, 12, 0, 0).unwrap();
        TimePeriod::new(start, end).unwrap()
    }

    fn slot_with(holder: &str, resources: Vec<Resource>) -> ReservedSlotView {
        crate::testing::reserved_slot_of_new_one_time_reservation(
            EmailAddress::new(holder.to_string()).unwrap(),
            test_period(),
            resources,
            None,
        )
        .unwrap()
    }

    #[tokio::test]
    async fn collects_all_conflicting_resources_not_just_the_first() {
        let alice_slot = slot_with(
            "alice@example.com",
            vec![Resource::Gpu(Gpu::new(
                "Thalys".to_string(),
                0,
                "A100".to_string(),
            ))],
        );
        let bob_slot = slot_with(
            "bob@example.com",
            vec![Resource::Gpu(Gpu::new(
                "Thalys".to_string(),
                1,
                "A100".to_string(),
            ))],
        );
        let repository = StubRepository {
            overlapping: vec![alice_slot, bob_slot],
        };

        // GPU:0(alice)とGPU:1(bob)の両方をまとめて予約しようとして、両方競合する
        let requested = vec![
            Resource::Gpu(Gpu::new("Thalys".to_string(), 0, "A100".to_string())),
            Resource::Gpu(Gpu::new("Thalys".to_string(), 1, "A100".to_string())),
        ];

        let checker = ResourceConflictChecker::new();
        let result = checker
            .check_conflicts(
                &repository,
                &test_period(),
                &requested,
                Sharing::Exclusive,
                None,
            )
            .await;

        let Err(ConflictCheckError::Conflict(conflicts)) = result else {
            panic!("expected Conflict, got {result:?}");
        };

        // 最初の1件で打ち切らず、両方の競合が報告される
        assert_eq!(conflicts.len(), 2);
        let holders: Vec<&str> = conflicts
            .iter()
            .map(|c| c.existing_slot.holder_email().as_str())
            .collect();
        assert!(holders.contains(&"alice@example.com"));
        assert!(holders.contains(&"bob@example.com"));
    }

    #[tokio::test]
    async fn no_conflict_when_resources_are_disjoint() {
        let alice_slot = slot_with(
            "alice@example.com",
            vec![Resource::Gpu(Gpu::new(
                "Thalys".to_string(),
                0,
                "A100".to_string(),
            ))],
        );
        let repository = StubRepository {
            overlapping: vec![alice_slot],
        };

        let requested = vec![Resource::Gpu(Gpu::new(
            "Thalys".to_string(),
            1,
            "A100".to_string(),
        ))];

        let checker = ResourceConflictChecker::new();
        let result = checker
            .check_conflicts(
                &repository,
                &test_period(),
                &requested,
                Sharing::Exclusive,
                None,
            )
            .await;

        assert!(result.is_ok());
    }
    #[tokio::test]
    async fn conflicts_with_one_reservation_are_reported_as_a_single_entry() {
        // ひとつの予約が3枚を押さえていて、その3枚をまとめて予約しようとする
        let existing = slot_with(
            "alice@example.com",
            vec![
                Resource::Gpu(Gpu::new("Thalys".to_string(), 0, "A100".to_string())),
                Resource::Gpu(Gpu::new("Thalys".to_string(), 1, "A100".to_string())),
                Resource::Gpu(Gpu::new("Thalys".to_string(), 2, "A100".to_string())),
            ],
        );
        let repository = StubRepository {
            overlapping: vec![existing],
        };

        let requested = vec![
            Resource::Gpu(Gpu::new("Thalys".to_string(), 0, "A100".to_string())),
            Resource::Gpu(Gpu::new("Thalys".to_string(), 1, "A100".to_string())),
            Resource::Gpu(Gpu::new("Thalys".to_string(), 2, "A100".to_string())),
        ];

        let checker = ResourceConflictChecker::new();
        let result = checker
            .check_conflicts(
                &repository,
                &test_period(),
                &requested,
                Sharing::Exclusive,
                None,
            )
            .await;

        let Err(ConflictCheckError::Conflict(conflicts)) = result else {
            panic!("expected Conflict, got {result:?}");
        };

        assert_eq!(
            conflicts.len(),
            1,
            "同じ予約との競合は1件にまとめるべき（受け取った側がまとめ直さずに済むように）"
        );
        assert_eq!(
            conflicts[0].resources.len(),
            3,
            "競合した全リソースを持つべき"
        );
    }

    #[tokio::test]
    async fn a_resource_conflicting_with_several_reservations_reports_all_of_them() {
        // 既存の予約同士が重複している状況（同じGPUを2件が押さえている）
        let repository = StubRepository {
            overlapping: vec![
                slot_with("alice@example.com", vec![gpu0()]),
                slot_with("bob@example.com", vec![gpu0()]),
            ],
        };

        let checker = ResourceConflictChecker::new();
        let result = checker
            .check_conflicts(
                &repository,
                &test_period(),
                &[gpu0()],
                Sharing::Exclusive,
                None,
            )
            .await;

        let Err(ConflictCheckError::Conflict(conflicts)) = result else {
            panic!("expected Conflict, got {result:?}");
        };

        // 片方だけ知らせると、時間をずらしてもまた失敗する
        assert_eq!(
            conflicts.len(),
            2,
            "ひとつのリソースが複数の予約と競合するなら、その全てを知らせるべき"
        );
        let holders: Vec<&str> = conflicts
            .iter()
            .map(|c| c.existing_slot.holder_email().as_str())
            .collect();
        assert!(holders.contains(&"alice@example.com"));
        assert!(holders.contains(&"bob@example.com"));
    }

    #[tokio::test]
    async fn the_slot_being_changed_does_not_conflict_with_itself() {
        // 自分の予約枠を延ばすとき、元の自分の予約枠とは重なって当然
        let mine = slot_with("alice@example.com", vec![gpu0()]);
        let repository = StubRepository {
            overlapping: vec![mine.clone()],
        };

        let checker = ResourceConflictChecker::new();
        let result = checker
            .check_conflicts(
                &repository,
                &test_period(),
                &[gpu0()],
                Sharing::Exclusive,
                Some(mine.id()),
            )
            .await;

        assert!(result.is_ok(), "自分自身は競合ではない: {result:?}");
    }

    #[tokio::test]
    async fn excluding_one_slot_still_reports_the_others() {
        let mine = slot_with("alice@example.com", vec![gpu0()]);
        let bobs = slot_with("bob@example.com", vec![gpu0()]);
        let repository = StubRepository {
            overlapping: vec![mine.clone(), bobs],
        };

        let checker = ResourceConflictChecker::new();
        let result = checker
            .check_conflicts(
                &repository,
                &test_period(),
                &[gpu0()],
                Sharing::Exclusive,
                Some(mine.id()),
            )
            .await;

        let Err(ConflictCheckError::Conflict(conflicts)) = result else {
            panic!("expected Conflict, got {result:?}");
        };
        let holders: Vec<&str> = conflicts
            .iter()
            .map(|c| c.existing_slot.holder_email().as_str())
            .collect();
        assert_eq!(holders, vec!["bob@example.com"]);
    }

    fn gpu0() -> Resource {
        Resource::Gpu(Gpu::new("Thalys".to_string(), 0, "A100".to_string()))
    }

    fn gpu0_slot_shared_as(sharing: Sharing) -> ReservedSlotView {
        slot_with("alice@example.com", vec![gpu0()]).with_sharing(sharing)
    }

    async fn conflicts(existing: Sharing, newcomer: Sharing) -> bool {
        let repository = StubRepository {
            overlapping: vec![gpu0_slot_shared_as(existing)],
        };
        ResourceConflictChecker::new()
            .check_conflicts(&repository, &test_period(), &[gpu0()], newcomer, None)
            .await
            .is_err()
    }

    #[tokio::test]
    async fn two_shared_reservations_may_overlap() {
        assert!(!conflicts(Sharing::Shared, Sharing::Shared).await);
    }

    #[tokio::test]
    async fn sharing_needs_both_sides_to_agree() {
        assert!(conflicts(Sharing::Shared, Sharing::Exclusive).await);
        assert!(conflicts(Sharing::Exclusive, Sharing::Shared).await);
        assert!(conflicts(Sharing::Exclusive, Sharing::Exclusive).await);
    }
}
