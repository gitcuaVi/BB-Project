//! HTTP settings shared by every Studio client that talks to Cloud.

use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Certificate, Client, ClientBuilder, Url};
use std::error::Error;

/// Root CA of a Cloud running on this computer, set when Studio is built for it: base64 of the
/// DER certificate (infrastructure/release/build-installer.ps1 -LocalCloud, ADR 0059).
const BUILT_IN_LOCAL_CA: Option<&str> = option_env!("LIVE_QUIZ_BUILT_IN_LOCAL_CA");

/// Path of the same CA for a developer who runs a debug build. A release build ignores the
/// environment, so nothing at run time can add a trusted root to it.
#[cfg(debug_assertions)]
const DEV_CA_VARIABLE: &str = "LIVE_QUIZ_CLOUD_DEV_CA";

/// Cloud requests go straight to the configured origin and are never replayed implicitly.
pub(crate) fn client_builder(origin: &Url) -> ClientBuilder {
    let builder = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never());
    local_cas(origin)
        .into_iter()
        .fold(builder, ClientBuilder::add_root_certificate)
}

/// The local CAs, only for an origin on this computer. Anyone who holds the local CA key can
/// therefore not impersonate a hosted Cloud, whatever this Studio was built with.
fn local_cas(origin: &Url) -> Vec<Certificate> {
    if !is_loopback(origin) {
        return Vec::new();
    }
    let built_in = BUILT_IN_LOCAL_CA.map(|encoded| ("The built-in local CA", decode_ca(encoded)));
    #[cfg(debug_assertions)]
    let from_environment = std::env::var_os(DEV_CA_VARIABLE)
        .map(|path| (DEV_CA_VARIABLE, read_dev_ca(std::path::Path::new(&path))));
    #[cfg(not(debug_assertions))]
    let from_environment = None;
    [built_in, from_environment]
        .into_iter()
        .flatten()
        .filter_map(|(source, certificate)| usable(source, certificate))
        .collect()
}

/// An unusable CA leaves the public roots in place, so TLS to the local Cloud then fails closed.
/// The build script checks the built-in one, so only a developer can see this message.
fn usable(source: &str, certificate: Result<Certificate, CaError>) -> Option<Certificate> {
    certificate
        .inspect_err(|error| eprintln!("{source} is ignored: {error}"))
        .ok()
}

type CaError = Box<dyn Error + Send + Sync>;

fn is_loopback(origin: &Url) -> bool {
    // `host_str` keeps the brackets of an IPv6 literal.
    origin.host_str().is_some_and(|host| {
        host == "localhost"
            || host
                .trim_matches(['[', ']'])
                .parse::<std::net::IpAddr>()
                .is_ok_and(|address| address.is_loopback())
    })
}

fn decode_ca(encoded: &str) -> Result<Certificate, CaError> {
    checked(Certificate::from_der(&STANDARD.decode(encoded)?)?)
}

#[cfg(debug_assertions)]
fn read_dev_ca(path: &std::path::Path) -> Result<Certificate, CaError> {
    let pem = std::fs::read(path)?;
    // Without a PEM header the parser finds no certificate and reports no error.
    if !pem.starts_with(b"-----BEGIN CERTIFICATE-----") {
        return Err("the file is not a PEM certificate".into());
    }
    checked(Certificate::from_pem(&pem)?)
}

/// `Certificate` accepts any bytes and only fails later, when a client is built with it.
fn checked(certificate: Certificate) -> Result<Certificate, CaError> {
    Client::builder()
        .tls_built_in_root_certs(false)
        .add_root_certificate(certificate.clone())
        .build()?;
    Ok(certificate)
}

#[cfg(test)]
mod tests {
    use super::*;

    type TestResult = Result<(), Box<dyn Error>>;

    /// Public certificate of a throwaway CA; its private key was never kept.
    const CA: &str = "MIIBQzCB6aADAgECAghcLtTczjiQODAKBggqhkjOPQQDAjAcMRowGAYDVQQDExFMaXZlIFF1aXogdGVzdCBDQTAgFw0yNTEyMzExNzAwMDBaGA8yMDU1MTIzMTE3MDAwMFowHDEaMBgGA1UEAxMRTGl2ZSBRdWl6IHRlc3QgQ0EwWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAAQZcNCDnHG1QFcNiIzWvj+Dk84tIfQAgq08RlnRAQwkbDZ0uwa8BbLHyaLCid7RC9s/GzFHa8bY5zO9Z7MZnRuToxMwETAPBgNVHRMBAf8EBTADAQH/MAoGCCqGSM49BAMCA0kAMEYCIQDTt/JQCJa7Jx/ktjSMrWrAUpmnFWibpJ1MJo0adFHCyQIhAPJP+2f1MESMRW6Yd8nIIZGvPI5uTMArJQDylaQ+V4ob";

    #[test]
    fn only_an_origin_on_this_computer_may_use_a_local_ca() -> TestResult {
        for origin in [
            "https://localhost:8443",
            "https://127.0.0.1",
            "https://[::1]:8443",
        ] {
            assert!(is_loopback(&Url::parse(origin)?), "{origin}");
        }
        for origin in [
            "https://cloud.example.test",
            "https://localhost.example.test",
            "https://192.168.1.10:8443",
            "https://0.0.0.0",
        ] {
            assert!(!is_loopback(&Url::parse(origin)?), "{origin}");
            assert!(local_cas(&Url::parse(origin)?).is_empty(), "{origin}");
        }
        Ok(())
    }

    #[test]
    fn built_in_ca_is_the_base64_of_a_certificate() {
        assert!(decode_ca(CA).is_ok());
        for unusable in ["", "not base64!", "bm90IGEgY2VydGlmaWNhdGU="] {
            assert!(decode_ca(unusable).is_err(), "{unusable:?}");
        }
    }

    #[test]
    fn unusable_ca_keeps_the_client_working_with_public_roots() -> TestResult {
        assert!(usable("test CA", decode_ca("not base64!")).is_none());
        client_builder(&Url::parse("https://localhost:8443")?).build()?;
        Ok(())
    }

    #[cfg(debug_assertions)]
    #[test]
    fn dev_ca_file_must_be_a_pem_certificate() -> TestResult {
        let directory = tempfile::tempdir()?;
        let file = directory.path().join("ca.crt");
        assert!(read_dev_ca(&file).is_err());
        std::fs::write(&file, "not a certificate")?;
        assert!(read_dev_ca(&file).is_err());
        std::fs::write(
            &file,
            format!("-----BEGIN CERTIFICATE-----\n{CA}\n-----END CERTIFICATE-----\n"),
        )?;
        assert!(read_dev_ca(&file).is_ok());
        Ok(())
    }
}
