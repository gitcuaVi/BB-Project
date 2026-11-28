use super::*;
use crate::device_vault::tests::{FixtureVault, device_credentials};
use std::{cell::Cell, time::Duration};

fn expired() -> DeviceRequestError {
    CatalogError::DeviceAccess(DeviceAccessError::TokenExpired).into()
}

fn operation() -> Arc<DeviceOperation> {
    Onboarding::from_origin_setting(Err(std::env::VarError::NotPresent))
        .begin_device_operation()
        .expect("acquire device operation")
}

#[test]
fn retries_catalog_once_after_rotated_credentials_are_durable() {
    let vault = FixtureVault::new();
    let original = device_credentials("studio-fixture", ('A', 'B'), 4096);
    let next = device_credentials("studio-fixture", ('C', 'D'), 4096);
    vault
        .0
        .save_activation(&original)
        .expect("initial activation");
    let sync_attempts = Cell::new(0);
    let reopened = vault.reopen();
    let sync_attempts = &sync_attempts;
    let reopened = &reopened;
    let original = &original;

    let page = tauri::async_runtime::block_on(with_device_credentials(
        &vault.0,
        &operation(),
        |current| async move {
            assert!(current.expose_refresh_token() == original.expose_refresh_token());
            assert!(matches!(
                reopened.load(),
                Err(VaultError::ActivationRequired)
            ));
            Ok(next)
        },
        |credentials| async move {
            let attempt = sync_attempts.get() + 1;
            sync_attempts.set(attempt);
            if attempt == 1 {
                assert!(credentials.expose_access_token() == original.expose_access_token());
                return Err(expired());
            }
            let durable = reopened
                .load()
                .expect("read after rotation")
                .expect("saved rotation");
            assert!(credentials.expose_access_token() == durable.expose_access_token());
            assert!(durable.expose_access_token() != original.expose_access_token());
            Ok(2)
        },
    ));
    assert_eq!(page.expect("catalog sync"), 2);
    assert_eq!(sync_attempts.get(), 2);
}

#[test]
fn rate_limit_restores_previous_record_for_a_later_attempt() {
    let vault = FixtureVault::new();
    let original = device_credentials("studio-fixture", ('A', 'B'), 64);
    vault
        .0
        .save_activation(&original)
        .expect("initial activation");
    let error = tauri::async_runtime::block_on(with_device_credentials::<(), _, _>(
        &vault.0,
        &operation(),
        |_| async {
            Err(RefreshError::RateLimited {
                retry_after: Duration::from_secs(30),
            })
        },
        |_| async { Err(expired()) },
    ))
    .expect_err("refresh limited");
    assert_eq!(
        (error.code, error.retry_after_s),
        ("rate_limited", Some(30))
    );
    let durable = vault
        .reopen()
        .load()
        .expect("read after throttle")
        .expect("previous activation");
    assert!(durable.expose_refresh_token() == original.expose_refresh_token());
}

#[test]
fn unknown_refresh_outcome_prevents_another_request_after_restart() {
    let vault = FixtureVault::new();
    let original = device_credentials("studio-fixture", ('A', 'B'), 64);
    vault
        .0
        .save_activation(&original)
        .expect("initial activation");
    let error = tauri::async_runtime::block_on(with_device_credentials::<(), _, _>(
        &vault.0,
        &operation(),
        |_| async { Err(RefreshError::Uncertain) },
        |_| async { Err(expired()) },
    ))
    .expect_err("unknown refresh");
    assert_eq!(error.code, "refresh_uncertain");

    let result = tauri::async_runtime::block_on(with_device_credentials::<(), _, _>(
        &vault.reopen(),
        &operation(),
        |_| async { panic!("refresh token may already be consumed") },
        |_| async { panic!("catalog call needs a current credential") },
    ));
    assert_eq!(
        result.expect_err("reactivation required").code,
        "activation_required"
    );
}

#[test]
fn revoked_access_skips_refresh_and_requires_reactivation() {
    let vault = FixtureVault::new();
    vault
        .0
        .save_activation(&device_credentials("studio-fixture", ('A', 'B'), 64))
        .expect("initial activation");
    let result = tauri::async_runtime::block_on(with_device_credentials::<(), _, _>(
        &vault.0,
        &operation(),
        |_| async { panic!("revoked devices cannot refresh") },
        |_| async { Err(CatalogError::DeviceAccess(DeviceAccessError::DeviceRevoked).into()) },
    ));
    assert_eq!(
        result.expect_err("device revoked").code,
        "activation_required"
    );
    assert!(matches!(
        vault.reopen().load(),
        Err(VaultError::ActivationRequired)
    ));
}
