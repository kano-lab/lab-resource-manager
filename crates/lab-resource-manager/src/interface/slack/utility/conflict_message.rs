//! リソース競合メッセージ構築
//!
//! `ApplicationError::ResourceConflict`が持つ構造化データ（競合したリソースと
//! 既存の予約枠の一覧）から、通知メッセージと同じ仕組み（`TemplateRenderer`）を
//! 使ってユーザー向けメッセージを組み立てます。
//!
//! 複数リソースをまとめて予約しようとして複数件が競合した場合は、
//! 1件ずつメッセージを組み立てて連結する。
//!
//! 競合先リソースに設定された通知設定（テンプレート・フォーマットスタイル・
//! タイムゾーン）を流用することで、`/reserve`と更新モーダルの両方で
//! 一貫した表示になります。

use crate::domain::ports::repositories::IdentityLinkRepository;
use crate::domain::services::reservation::errors::ResourceConflictError;
use crate::infrastructure::config::{NotificationCustomization, ResourceConfig};
use crate::infrastructure::notifier::template_renderer::TemplateRenderer;
use crate::interface::slack::utility::user_resolver;
use std::sync::Arc;

/// リソース競合エラー（複数件）からユーザー向けメッセージを構築
///
/// # 引数
/// * `conflicts` - 競合した全件（競合したリソースと既存の予約枠の組）
/// * `resource_config` - リソース設定（競合先リソースの通知設定を参照するため）
/// * `identity_repo` - ID紐付けリポジトリ（既存予約の予約者表示名解決のため）
///
/// # 動作
/// - 1件の競合: `conflict` テンプレートを使用（見出し含む）
/// - 複数の競合: 見出し省略し件数行を先頭に付ける
pub async fn build(
    conflicts: &[ResourceConflictError],
    resource_config: &ResourceConfig,
    identity_repo: &Arc<dyn IdentityLinkRepository>,
) -> String {
    if conflicts.is_empty() {
        return String::new();
    }

    if conflicts.len() == 1 {
        // 1件の競合は従来通り見出しを含めてレンダリング
        return build_one(&conflicts[0], resource_config, identity_repo).await;
    }

    // 複数競合時：件数行 + 各競合を簡潔版で表示
    let mut items = Vec::with_capacity(conflicts.len());
    for conflict in conflicts {
        items.push(build_item(conflict, resource_config, identity_repo).await);
    }

    // 件数行を先頭に付ける
    format!(
        "{}件の予約と重複しています。\n\n{}",
        conflicts.len(),
        items.join("\n\n")
    )
}

/// 競合のレンダリングに必要な customization と timezone を取得する
///
/// 競合先リソースに紐づく通知設定から、テンプレート・フォーマット・タイムゾーンを
/// 抽出します。複数リソースの競合でも同一予約に属するため、最初のリソースの設定を
/// 流用すれば十分です。
fn render_customization_for_conflict(
    conflict: &ResourceConflictError,
    resource_config: &ResourceConfig,
) -> (NotificationCustomization, Option<String>) {
    let notification_config = conflict
        .resources
        .first()
        .map(|resource| resource_config.get_notifications_for_resource(resource))
        .unwrap_or_default()
        .into_iter()
        .next();

    let customization = notification_config
        .as_ref()
        .map(|c| c.customization())
        .unwrap_or_default();
    let timezone_owned = notification_config
        .as_ref()
        .and_then(|c| c.timezone())
        .map(str::to_string);

    (customization, timezone_owned)
}

/// 1件分のリソース競合エラーからユーザー向けメッセージを構築（見出し付き）
async fn build_one(
    conflict: &ResourceConflictError,
    resource_config: &ResourceConfig,
    identity_repo: &Arc<dyn IdentityLinkRepository>,
) -> String {
    let holder_display =
        user_resolver::resolve_display_name(conflict.existing_slot.holder_email(), identity_repo)
            .await;

    let (customization, timezone_owned) =
        render_customization_for_conflict(conflict, resource_config);

    let renderer = TemplateRenderer::new(
        &customization.templates,
        &customization.format,
        timezone_owned.as_deref(),
    );

    renderer.render_conflict(
        &conflict.resources,
        &conflict.existing_slot,
        &holder_display,
    )
}

/// 複数競合時の1項目をレンダリング（見出しなし）
async fn build_item(
    conflict: &ResourceConflictError,
    resource_config: &ResourceConfig,
    identity_repo: &Arc<dyn IdentityLinkRepository>,
) -> String {
    let holder_display =
        user_resolver::resolve_display_name(conflict.existing_slot.holder_email(), identity_repo)
            .await;

    let (customization, timezone_owned) =
        render_customization_for_conflict(conflict, resource_config);

    let renderer = TemplateRenderer::new(
        &customization.templates,
        &customization.format,
        timezone_owned.as_deref(),
    );

    renderer.render_conflict_item(
        &conflict.resources,
        &conflict.existing_slot,
        &holder_display,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::aggregates::identity_link::entity::IdentityLink;
    use crate::domain::aggregates::identity_link::value_objects::ExternalSystem;
    use crate::domain::aggregates::reservation::value_objects::{Gpu, Resource};
    use crate::domain::common::EmailAddress;
    use crate::domain::common::TimePeriod;
    use crate::domain::ports::repositories::RepositoryError;
    use crate::domain::read_models::ReservedSlotView;
    use crate::infrastructure::config::{DeviceConfig, ServerConfig};
    use async_trait::async_trait;
    use chrono::{Duration, Utc};

    /// 表示名を解決しないテスト用リポジトリ（メールアドレスがそのまま表示される）
    struct NoLinks;

    #[async_trait]
    impl IdentityLinkRepository for NoLinks {
        async fn find_by_email(
            &self,
            _email: &EmailAddress,
        ) -> Result<Option<IdentityLink>, RepositoryError> {
            Ok(None)
        }

        async fn find_by_external_user_id(
            &self,
            _system: &ExternalSystem,
            _user_id: &str,
        ) -> Result<Option<IdentityLink>, RepositoryError> {
            unimplemented!("このテストでは使用しない")
        }

        async fn save(&self, _identity_link: IdentityLink) -> Result<(), RepositoryError> {
            unimplemented!("このテストでは使用しない")
        }
    }

    fn gpu(device_number: u32) -> Resource {
        Resource::Gpu(Gpu::new(
            "Thalys".to_string(),
            device_number,
            "A100 80GB PCIe".to_string(),
        ))
    }

    fn config() -> ResourceConfig {
        ResourceConfig {
            servers: vec![ServerConfig {
                name: "Thalys".to_string(),
                devices: (0..4)
                    .map(|id| DeviceConfig {
                        id,
                        model: "A100 80GB PCIe".to_string(),
                        memory_gb: None,
                    })
                    .collect(),
                notifications: vec![],
                nvlink: Vec::new(),
            }],
            rooms: vec![],
        }
    }

    fn reservation(holder: &str, resources: Vec<Resource>) -> ReservedSlotView {
        let now = Utc::now();
        crate::testing::reserved_slot_of_new_one_time_reservation(
            EmailAddress::new(holder.to_string()).unwrap(),
            TimePeriod::new(now, now + Duration::hours(2)).unwrap(),
            resources,
            None,
        )
        .unwrap()
    }

    #[tokio::test]
    async fn conflicts_with_one_reservation_are_reported_as_one_message() {
        let existing = reservation("holder@example.com", vec![gpu(0), gpu(1), gpu(2)]);
        let conflicts = vec![ResourceConflictError::new(
            vec![gpu(0), gpu(1), gpu(2)],
            existing,
        )];
        let repo: Arc<dyn IdentityLinkRepository> = Arc::new(NoLinks);

        let message = build(&conflicts, &config(), &repo).await;

        assert_eq!(
            message.matches("予約が重複しています").count(),
            1,
            "同じ予約との競合は1つのメッセージにまとめるべき: {message}"
        );
        for device in ["GPU:0", "GPU:1", "GPU:2"] {
            assert!(
                message.contains(device),
                "競合した全リソースを載せるべき ({device}): {message}"
            );
        }
    }

    #[tokio::test]
    async fn conflicts_with_separate_reservations_are_reported_separately() {
        let first = reservation("holder-a@example.com", vec![gpu(0)]);
        let second = reservation("holder-b@example.com", vec![gpu(1)]);
        let conflicts = vec![
            ResourceConflictError::new(vec![gpu(0)], first),
            ResourceConflictError::new(vec![gpu(1)], second),
        ];
        let repo: Arc<dyn IdentityLinkRepository> = Arc::new(NoLinks);

        let message = build(&conflicts, &config(), &repo).await;

        // 複数競合の場合、見出しは1回だけ（件数行）
        assert_eq!(
            message.matches("予約が重複しています").count(),
            0,
            "複数競合は見出し（⚠️）なしで表示されるべき: {message}"
        );
        // 件数行が先頭にある
        assert!(
            message.starts_with("2件の予約と重複しています"),
            "複数競合は件数行を先頭に付けるべき: {message}"
        );
        assert!(message.contains("holder-a@example.com"));
        assert!(message.contains("holder-b@example.com"));
    }

    #[tokio::test]
    async fn single_conflict_shows_heading() {
        let existing = reservation("holder@example.com", vec![gpu(0)]);
        let conflicts = vec![ResourceConflictError::new(vec![gpu(0)], existing)];
        let repo: Arc<dyn IdentityLinkRepository> = Arc::new(NoLinks);

        let message = build(&conflicts, &config(), &repo).await;

        // 1件の競合は見出しを含める
        assert!(
            message.contains("⚠️ 予約が重複しています"),
            "単一の競合は見出しを含めるべき: {message}"
        );
        assert!(!message.starts_with("1件の予約と重複しています"));
    }

    #[tokio::test]
    async fn multiple_conflicts_show_count_without_heading() {
        let first = reservation("holder-a@example.com", vec![gpu(0)]);
        let second = reservation("holder-b@example.com", vec![gpu(1)]);
        let third = reservation("holder-c@example.com", vec![gpu(2)]);
        let conflicts = vec![
            ResourceConflictError::new(vec![gpu(0)], first),
            ResourceConflictError::new(vec![gpu(1)], second),
            ResourceConflictError::new(vec![gpu(2)], third),
        ];
        let repo: Arc<dyn IdentityLinkRepository> = Arc::new(NoLinks);

        let message = build(&conflicts, &config(), &repo).await;

        // 件数行が先頭
        assert!(
            message.starts_with("3件の予約と重複しています"),
            "複数競合は件数行を先頭に付けるべき: {message}"
        );
        // ⚠️見出しはない
        assert_eq!(
            message.matches("⚠️ 予約が重複しています").count(),
            0,
            "複数競合は個別の見出し（⚠️）を含まないべき: {message}"
        );
    }
}
