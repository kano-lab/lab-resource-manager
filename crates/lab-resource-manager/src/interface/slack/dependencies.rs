//! Slackボットが必要とする依存
//!
//! ボットが呼び出すユースケースと参照するリポジトリを、それぞれひとつの束として扱います。
//!
//! ## 束ねる理由
//!
//! これらは常に一緒に組み立てられ、一緒に`SlackApp`へ渡ります。個別の引数として
//! 並べると、機能をひとつ足すたびにフィールド・引数・初期化・アクセサ・
//! コンポジションルートの5箇所を触ることになり、追加のたびに同じ場所を
//! 編集し続けることになります。束にすれば、触るのは束の定義と組み立て側の2箇所です。

use crate::application::usecases::{
    AcceptReservationProposalUseCase, CancelReservedSlotUseCase, CheckResourceAvailabilityUseCase,
    CreateReservationUseCase, DescribeMonitoringUseCase, EndReservedSlotEarlyUseCase,
    FindCandidatesUseCase, GetReservedSlotUseCase, GrantUserResourceAccessUseCase,
    ListReservedSlotsHeldByUseCase, SuggestLengthsUseCase, UpdateReservedSlotUseCase,
};
use crate::domain::ports::repositories::{
    IdentityLinkRepository, McpTokenRepository, ReservationRepository, ReservedSlotQuery,
};
use std::sync::Arc;

/// Slackボットが呼び出すユースケース
pub struct SlackUseCases<R>
where
    R: ReservationRepository + ReservedSlotQuery,
{
    /// リソースへのアクセス権を付与する
    pub grant_access: Arc<GrantUserResourceAccessUseCase>,
    /// 予約を作成する
    pub create_reservation: Arc<CreateReservationUseCase<R>>,
    /// 事後予約の提案を受諾する
    pub accept_reservation_proposal: Arc<AcceptReservationProposalUseCase<R>>,
    /// 予約枠を読む（変更用のフォームに今の内容を入れるため）
    pub get_reserved_slot: Arc<GetReservedSlotUseCase<R>>,
    /// 予約を更新する
    pub update_reserved_slot: Arc<UpdateReservedSlotUseCase<R>>,
    /// 予約をキャンセルする
    pub cancel_reserved_slot: Arc<CancelReservedSlotUseCase<R>>,
    /// 進行中の予約を今の時点で締める
    pub end_reserved_slot_early: Arc<EndReservedSlotEarlyUseCase<R>>,
    /// リソースの空きを調べる
    pub check_resource_availability:
        Arc<CheckResourceAvailabilityUseCase<dyn ReservedSlotQuery + Send + Sync>>,
    /// 条件と長さから予約の候補を探す
    pub find_candidates: Arc<FindCandidatesUseCase<dyn ReservedSlotQuery + Send + Sync>>,
    /// 最近の予約の長さから長さの選択肢を作る
    pub suggest_lengths: Arc<SuggestLengthsUseCase<dyn ReservedSlotQuery + Send + Sync>>,
    /// 本人の予約枠を、メモリ上の写しから引く（確認画面の過去の備考）
    pub recent_slots_held_by:
        Arc<ListReservedSlotsHeldByUseCase<dyn ReservedSlotQuery + Send + Sync>>,
    /// 実利用の監視の稼働状況を答える
    pub describe_monitoring: Arc<DescribeMonitoringUseCase>,
}

/// Slackボットが参照するリポジトリ
///
/// 予約リポジトリはユースケースの内側にあるため、ここには現れない。
pub struct SlackRepositories {
    /// 識別情報とメールアドレスの紐付け
    pub identity_link: Arc<dyn IdentityLinkRepository>,
    /// MCPアクセストークン
    pub mcp_token: Arc<dyn McpTokenRepository>,
}
