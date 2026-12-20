//! 他の人が予約に重ねてよいかの、MCPでの入出力の表現

use crate::domain::aggregates::reservation::value_objects::Sharing;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// 他の人が、この予約と同じリソースを同じ時間に予約してよいか
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SharingDto {
    /// 使わせない（既定）。重ねて予約できない
    #[default]
    Exclusive,
    /// 一緒に使ってよい。同じく shared の予約となら重なってよい
    Shared,
    /// 譲ってよい。他の人が重ねて予約すると、重なった時間を譲る
    Yieldable,
}

impl From<SharingDto> for Sharing {
    fn from(dto: SharingDto) -> Self {
        match dto {
            SharingDto::Exclusive => Sharing::Exclusive,
            SharingDto::Shared => Sharing::Shared,
            SharingDto::Yieldable => Sharing::Yieldable,
        }
    }
}

impl From<Sharing> for SharingDto {
    fn from(sharing: Sharing) -> Self {
        match sharing {
            Sharing::Shared => SharingDto::Shared,
            Sharing::Yieldable => SharingDto::Yieldable,
            _ => SharingDto::Exclusive,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_maps_both_ways_and_reads_as_snake_case() {
        for dto in [
            SharingDto::Exclusive,
            SharingDto::Shared,
            SharingDto::Yieldable,
        ] {
            assert_eq!(SharingDto::from(Sharing::from(dto)), dto);
        }
        let parsed: SharingDto = serde_json::from_str("\"yieldable\"").unwrap();
        assert_eq!(parsed, SharingDto::Yieldable);
    }

    #[test]
    fn a_create_request_without_sharing_keeps_others_out() {
        use crate::interface::mcp::dto::CreateReservationParams;

        let params: CreateReservationParams = serde_json::from_str(
            r#"{"resource_type":"gpu","server":"Thalys","start":"2026-08-01T00:00:00Z","end":"2026-08-01T01:00:00Z"}"#,
        )
        .unwrap();

        assert_eq!(params.sharing, SharingDto::Exclusive);
    }
}
