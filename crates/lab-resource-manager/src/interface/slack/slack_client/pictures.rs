//! 画像のアップロードと削除
//!
//! 共有先のチャンネルを指定せずにアップロードするため、画像はどのチャンネルにも現れません。
//! メッセージのimageブロックからファイルIDで参照します。

use futures::future::try_join_all;
use slack_morphism::prelude::*;
use std::sync::Arc;
use std::time::Duration;
use tracing::{debug, warn};

/// 画像を残しておく時間
///
/// `/free`の画像は、時間が経つと実際の空きと合わなくなる。残すとSlackの保存容量を使い続ける。
const LIFETIME: Duration = Duration::from_secs(24 * 60 * 60);

type UploadError = Box<dyn std::error::Error + Send + Sync>;

/// PNGをアップロードし、ファイルIDを同じ順で返す
///
/// Botトークンに`files:write`が必要。
pub async fn upload(
    client: &Arc<SlackHyperClient>,
    token: &SlackApiToken,
    http_client: &reqwest::Client,
    pictures: Vec<Vec<u8>>,
    alt_text: &str,
) -> Result<Vec<SlackFileId>, UploadError> {
    let session = client.open_session(token);

    let files = try_join_all(pictures.into_iter().map(|picture| {
        let session = &session;
        async move {
            let request = SlackApiFilesGetUploadUrlExternalRequest::new(
                "availability.png".to_string(),
                picture.len(),
            )
            .with_alt_txt(alt_text.to_string());
            let target = session.get_upload_url_external(&request).await?;

            http_client
                .post(target.upload_url.value().clone())
                .header(http::header::CONTENT_TYPE, "image/png")
                .body(picture)
                .send()
                .await?
                .error_for_status()?;

            Ok::<_, UploadError>(target.file_id)
        }
    }))
    .await?;

    session
        .files_complete_upload_external(&SlackApiFilesCompleteUploadExternalRequest::new(
            files
                .iter()
                .cloned()
                .map(SlackApiFilesComplete::new)
                .collect(),
        ))
        .await?;
    debug!(pictures = files.len(), "pictures uploaded");

    Ok(files)
}

/// しばらくしたら画像を消す
///
/// 終了時にこれを待つと止まれなくなるため、処理の完了を待つ対象には含めない。
/// 待っている間にボットが終了した場合、画像は残る。
pub fn delete_later(client: Arc<SlackHyperClient>, token: SlackApiToken, files: Vec<SlackFileId>) {
    if files.is_empty() {
        return;
    }

    tokio::spawn(async move {
        tokio::time::sleep(LIFETIME).await;
        let session = client.open_session(&token);
        for file in files {
            if let Err(e) = session
                .files_delete(&SlackApiFilesDeleteRequest::new(file))
                .await
            {
                warn!(error = %e, "deleting an old picture failed");
            }
        }
    });
}
