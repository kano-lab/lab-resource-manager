//! # Value Objects（値オブジェクト）
//!
//! DDDにおける値オブジェクトは、識別子を持たず、その属性の値によってのみ定義されるオブジェクトです。
//!
//! ## 値オブジェクトの特徴
//!
//! - **不変性**: 一度作成されたら変更できない
//! - **等価性**: すべての属性が等しければ同じオブジェクトとみなされる
//! - **自己検証**: 生成時に不正な値を拒否し、常に有効な状態を保つ
//! - **副作用なし**: メソッドは新しい値オブジェクトを返し、自身を変更しない

/// GPUのメモリ量とNVLinkのつながり
pub mod gpu_capacity;
/// 予約と予約枠の識別子
pub mod ids;
/// 繰り返しの規則
pub mod recurrence;
/// 予約が求めた条件
pub mod requirement;
/// リソース（GPU、部屋など）の値オブジェクト
pub mod resource;
/// 予約できるリソースの一覧と、利用者の指定からの解決
pub mod resource_catalog;
/// 他の人が予約に重ねてよいか
pub mod sharing;

pub use gpu_capacity::{GpuMemory, NvlinkGroup};
pub use ids::{OccurrenceKey, ReservationId, ReservedSlotId, Version};
pub use recurrence::{RecurrenceEnd, RecurrenceFrequency, RecurrenceRule, RecurrenceRuleError};
pub use requirement::{GpuAmount, GpuRequirement, NvlinkPreference};
pub use resource::{Gpu, Resource};
pub use resource_catalog::{ResourceCatalog, ResourceSelection, ResourceSelectionError};
pub use sharing::Sharing;
