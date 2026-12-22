//! HTTP settings shared by every Studio client that talks to Cloud.

use reqwest::{Client, ClientBuilder};

/// Extra root CA for a Cloud running on the developer's machine (docs/operations/LOCAL_CLOUD.md).
/// Release builds do not contain this path and trust only the bundled public roots.
#[cfg(debug_assertions)]
const DEV_CA_VARIABLE: &str = "LIVE_QUIZ_CLOUD_DEV_CA";

/// Cloud requests go straight to the configured origin and are never replayed implicitly.
pub(crate) fn client_builder() -> ClientBuilder {
    let builder = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never());
    #[cfg(debug_assertions)]
    let builder = match std::env::var_os(DEV_CA_VARIABLE) {
        Some(path) => with_dev_ca(builder, std::path::Path::new(&path)),
        None => builder,
    };
    builder
}

/// A missing or malformed file leaves the public roots in place, so TLS to the local Cloud then
/// fails closed. The reason goes to stderr because only a developer can see this path.
#[cfg(debug_assertions)]
fn with_dev_ca(builder: ClientBuilder, path: &std::path::Path) -> ClientBuilder {
    match read_dev_ca(path) {
        Ok(certificate) => builder.add_root_certificate(certificate),
        Err(error) => {
            eprintln!("{DEV_CA_VARIABLE} is ignored: {error}");
            builder
        }
    }
}

#[cfg(debug_assertions)]
fn read_dev_ca(
    path: &std::path::Path,
) -> Result<reqwest::Certificate, Box<dyn std::error::Error + Send + Sync>> {
    let pem = std::fs::read(path)?;
    // `Certificate::from_pem` accepts any bytes and only fails later, when the client is built.
    if !pem.starts_with(b"-----BEGIN CERTIFICATE-----") {
        return Err("the file is not a PEM certificate".into());
    }
    Ok(reqwest::Certificate::from_pem(&pem)?)
}

#[cfg(all(test, debug_assertions))]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    #[test]
    fn an_unusable_dev_ca_keeps_the_client_working_with_public_roots() -> TestResult {
        let directory = tempfile::tempdir()?;
        let not_pem = directory.path().join("ca.crt");
        std::fs::write(&not_pem, "not a certificate")?;

        assert!(read_dev_ca(&not_pem).is_err());
        assert!(read_dev_ca(&directory.path().join("missing.crt")).is_err());
        with_dev_ca(Client::builder(), &not_pem).build()?;
        Ok(())
    }
}
