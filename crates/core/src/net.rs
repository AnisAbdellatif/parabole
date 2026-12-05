//! The one place HTTP clients start from, so the TLS backend is chosen by feature.
use reqwest::blocking::ClientBuilder;

/// aws-lc (reqwest's default rustls) when `tls-aws-lc` is on; otherwise ring + webpki roots.
#[cfg(any(feature = "tls-aws-lc", not(feature = "tls-ring")))]
pub fn client_builder() -> ClientBuilder {
    reqwest::blocking::Client::builder()
}

#[cfg(all(feature = "tls-ring", not(feature = "tls-aws-lc")))]
pub fn client_builder() -> ClientBuilder {
    use std::sync::Arc;
    let roots = rustls::RootCertStore {
        roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
    };
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let builder = reqwest::blocking::Client::builder();
    match rustls::ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
    {
        Ok(b) => {
            builder.tls_backend_preconfigured(b.with_root_certificates(roots).with_no_client_auth())
        }
        // the ring provider always supports the default protocol versions
        Err(_) => builder,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn builds_a_client() {
        super::client_builder().build().unwrap();
    }
}
