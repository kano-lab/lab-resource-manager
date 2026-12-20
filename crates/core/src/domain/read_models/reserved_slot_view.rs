use crate::domain::aggregates::reservation::{
    Reservation, ReservationId, ReservedSlot, ReservedSlotId,
    errors::ReservationError,
    value_objects::{Resource, Sharing},
};
use crate::domain::common::{EmailAddress, TimePeriod};

/// 予約枠の写し（読み取りモデル）
///
/// 予約枠を期間で引くための、予約者とリソースを添えた写し。書き込みには使わない。
/// 予約枠を変えるときは、属する予約を読んで操作する（`ReservationRepository`）。
#[derive(Debug, Clone, PartialEq)]
pub struct ReservedSlotView {
    id: ReservedSlotId,
    holder_email: EmailAddress,
    time_period: TimePeriod,
    resources: Vec<Resource>,
    notes: Option<String>,
    sharing: Sharing,
}

impl ReservedSlotView {
    /// 予約枠の写しを、既存のIDで再構築する（読み取りの口からの再構築用）
    ///
    /// 予約枠を新しく作る手段ではない。予約枠は予約を作ることで生まれる
    /// （[`Reservation::one_time`]）。
    ///
    /// # Arguments
    /// * `id` - 既存の予約枠ID
    /// * `holder_email` - 予約者のメールアドレス
    /// * `time_period` - 期間
    /// * `resources` - 押さえるリソース
    /// * `notes` - 備考（オプション）
    ///
    /// # Errors
    /// リソースが空の場合、`ReservationError::NoResourceItems`を返す
    pub fn reconstruct(
        id: ReservedSlotId,
        holder_email: EmailAddress,
        time_period: TimePeriod,
        resources: Vec<Resource>,
        notes: Option<String>,
    ) -> Result<Self, ReservationError> {
        if resources.is_empty() {
            return Err(ReservationError::NoResourceItems);
        }
        Ok(Self {
            id,
            holder_email,
            time_period,
            resources,
            notes,
            sharing: Sharing::default(),
        })
    }

    /// 予約とその予約枠から写しを作る
    pub fn of(reservation: &Reservation, slot: &ReservedSlot) -> Self {
        Self {
            id: reservation.slot_id(slot.key().clone()),
            holder_email: reservation.holder_email().clone(),
            time_period: slot.time_period().clone(),
            resources: reservation.resources().to_vec(),
            notes: slot.notes().cloned(),
            sharing: reservation.sharing(),
        }
    }

    /// 予約枠IDを取得
    pub fn id(&self) -> &ReservedSlotId {
        &self.id
    }

    /// この予約枠が属する予約のID
    ///
    /// 単発予約の予約枠は、その予約と同じIDを持つ。
    pub fn reservation_id(&self) -> &ReservationId {
        self.id.reservation_id()
    }

    /// 定期予約の予約枠か（定期予約の予約枠は、回の本来の開始時刻で識別される）
    pub fn belongs_to_recurring_reservation(&self) -> bool {
        matches!(
            self.id.key(),
            crate::domain::aggregates::reservation::OccurrenceKey::At(_)
        )
    }

    /// 予約者のメールアドレスを取得
    pub fn holder_email(&self) -> &EmailAddress {
        &self.holder_email
    }

    /// 期間を取得
    pub fn time_period(&self) -> &TimePeriod {
        &self.time_period
    }

    /// 押さえるリソースを取得
    pub fn resources(&self) -> &[Resource] {
        &self.resources
    }

    /// 備考を取得
    pub fn notes(&self) -> Option<&String> {
        self.notes.as_ref()
    }

    /// 他の人が重ねてよいか（属する予約の決めたこと）
    pub fn sharing(&self) -> Sharing {
        self.sharing
    }

    /// 他の人が重ねてよいかを決めた写しを返す（読み取りの口からの再構築用）
    pub fn with_sharing(self, sharing: Sharing) -> Self {
        Self { sharing, ..self }
    }
}
