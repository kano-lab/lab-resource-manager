//! 予約が時間を譲ったことを、元の予約者へ知らせるポート

use crate::domain::aggregates::reservation::value_objects::{GpuRequirement, Resource};
use crate::domain::aggregates::reservation::{ReservedSlotId, YieldedTime};
use crate::domain::common::{EmailAddress, TimePeriod};
use crate::domain::ports::notifier::NotificationError;
use async_trait::async_trait;

/// 譲ってよい予約が、他の人の予約に時間を譲ったこと
///
/// 元の予約者は、知らないうちに予約が短くなっている。何がどれだけ短くなったかと、
/// 同じ条件で探し直すための手がかり（求めた条件）を添えて知らせる。
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct YieldNotice {
    /// 時間を譲った予約枠
    pub slot_id: ReservedSlotId,
    /// 元の予約者
    pub holder_email: EmailAddress,
    /// 重ねて予約した人
    pub taker_email: EmailAddress,
    /// 譲った予約が押さえていたリソース
    pub resources: Vec<Resource>,
    /// 譲る前と後の期間
    pub yielded: YieldedTime,
    /// 重ねた予約の期間
    pub taken: TimePeriod,
    /// 元の予約が求めた条件（あれば）
    pub requirement: Option<GpuRequirement>,
}

impl YieldNotice {
    /// 知らせを作る
    pub fn new(
        slot_id: ReservedSlotId,
        holder_email: EmailAddress,
        taker_email: EmailAddress,
        resources: Vec<Resource>,
        yielded: YieldedTime,
        taken: TimePeriod,
        requirement: Option<GpuRequirement>,
    ) -> Self {
        Self {
            slot_id,
            holder_email,
            taker_email,
            resources,
            yielded,
            taken,
            requirement,
        }
    }
}

/// 時間を譲ったことを元の予約者へ知らせるポート
///
/// 予約チャンネルへの通知（`Notifier`）とは別に、元の予約者本人へ直接知らせる。
#[async_trait]
pub trait YieldNotifier: Send + Sync {
    /// 元の予約者へ知らせる
    async fn notify_yielded(&self, notice: &YieldNotice) -> Result<(), NotificationError>;
}
