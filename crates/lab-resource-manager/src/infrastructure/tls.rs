//! TLSの暗号化プロバイダ
//!
//! rustlsは依存の都合でringとaws-lc-rsの両方を持つため、どちらを使うか選んでおかないと
//! TLSの準備で止まる。aws-lc-rsを選ぶのは、耐量子暗号の鍵交換（X25519MLKEM768）に
//! 対応しているため。

/// プロセス全体で使う暗号化プロバイダとしてaws-lc-rsを入れる
///
/// すでに入っていれば何もしない（並列に走るテストが先に入れた場合など）。
pub fn install_crypto_provider() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_installed_provider_offers_post_quantum_key_exchange() {
        install_crypto_provider();
        let provider = rustls::crypto::CryptoProvider::get_default()
            .expect("暗号化プロバイダが入っていません");
        assert!(
            provider
                .kx_groups
                .iter()
                .any(|group| group.name() == rustls::NamedGroup::X25519MLKEM768)
        );
        // このプロバイダで、既定のプロトコルの版を使うTLSの設定が組み立てられる
        rustls::ClientConfig::builder_with_provider(provider.clone())
            .with_safe_default_protocol_versions()
            .expect("既定のプロトコルの版を使えません")
            .with_root_certificates(rustls::RootCertStore::empty())
            .with_no_client_auth();
    }
}
