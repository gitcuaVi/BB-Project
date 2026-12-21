//! Access tokens for the chat transport. Studio keeps only the refresh token in the vault; this
//! trades it for a short-lived access token, keeps that in memory until shortly before it expires
//! and stores a rotated refresh token when Google issues one.

use crate::{
    secret::{SecretError, SecretKind, SecretStore, SecretValue},
    youtube_connection::OAuthGateway,
};
use live_quiz_connector_youtube::{
    TransportError,
    chat_transport::AccessTokenSource,
    oauth::{AccessToken, OAuthError, RefreshToken},
};
use std::{
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

/// Renew this long before Google's expiry so a request never starts with a dying token.
const EXPIRY_MARGIN: Duration = Duration::from_secs(120);
const REFRESH_TOKEN: SecretKind = SecretKind::YoutubeRefreshToken;

struct Cached {
    token: AccessToken,
    renew_at: Instant,
}

pub struct CachedTokens<S, O> {
    secrets: Arc<S>,
    oauth: Arc<O>,
    cache: Mutex<Option<Cached>>,
}

impl<S, O> std::fmt::Debug for CachedTokens<S, O> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("CachedTokens")
            .finish_non_exhaustive()
    }
}

impl<S, O> CachedTokens<S, O>
where
    S: SecretStore + 'static,
    O: OAuthGateway,
{
    pub fn new(secrets: Arc<S>, oauth: Arc<O>) -> Self {
        Self {
            secrets,
            oauth,
            cache: Mutex::new(None),
        }
    }

    fn fresh(&self) -> Option<AccessToken> {
        let cache = self.cache.lock().unwrap_or_else(PoisonError::into_inner);
        cache
            .as_ref()
            .filter(|cached| Instant::now() < cached.renew_at)
            .map(|cached| cached.token.clone())
    }

    async fn renew(&self) -> Result<AccessToken, TransportError> {
        let stored = self
            .vault(|secrets| secrets.read(REFRESH_TOKEN))
            .await
            .map_err(|_| unavailable())?
            .ok_or_else(rejected)?;
        let refresh_token =
            RefreshToken::from_vault(stored.expose().to_owned()).map_err(|_| rejected())?;
        let access = self
            .oauth
            .refresh(&refresh_token)
            .await
            .map_err(transport_error)?;
        if let Some(rotated) = &access.rotated_refresh_token {
            let value =
                SecretValue::parse(REFRESH_TOKEN, rotated.expose()).map_err(|_| unavailable())?;
            // The person may have disconnected while Google was answering. Writing the token
            // back then would bring the credential back from the dead.
            let still_connected = self
                .vault(|secrets| secrets.is_configured(REFRESH_TOKEN))
                .await
                .map_err(|_| unavailable())?;
            if !still_connected {
                return Err(rejected());
            }
            self.vault(move |secrets| secrets.put(REFRESH_TOKEN, &value))
                .await
                .map_err(|_| unavailable())?;
        }
        let lifetime = access.expires_in.saturating_sub(EXPIRY_MARGIN);
        *self.cache.lock().unwrap_or_else(PoisonError::into_inner) = Some(Cached {
            token: access.access_token.clone(),
            renew_at: Instant::now() + lifetime,
        });
        Ok(access.access_token)
    }

    /// Runs a blocking Credential Manager call off the async runtime.
    async fn vault<T: Send + 'static>(
        &self,
        work: impl FnOnce(&S) -> Result<T, SecretError> + Send + 'static,
    ) -> Result<T, SecretError> {
        let secrets = Arc::clone(&self.secrets);
        tokio::task::spawn_blocking(move || work(&secrets))
            .await
            .map_err(|_| SecretError::Unavailable)?
    }
}

impl<S, O> AccessTokenSource for CachedTokens<S, O>
where
    S: SecretStore + 'static,
    O: OAuthGateway,
{
    async fn access_token(&self) -> Result<AccessToken, TransportError> {
        match self.fresh() {
            Some(token) => Ok(token),
            None => self.renew().await,
        }
    }

    fn invalidate(&self) {
        *self.cache.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

/// The credential no longer works: the connector must stop and the person reconnects.
fn rejected() -> TransportError {
    TransportError {
        status: Some(401),
        reason: Some("authError".to_owned()),
        retry_after_ms: None,
    }
}

/// A local problem or a network failure: worth retrying with backoff.
fn unavailable() -> TransportError {
    TransportError {
        status: None,
        reason: None,
        retry_after_ms: None,
    }
}

fn transport_error(error: OAuthError) -> TransportError {
    if error.is_retryable() {
        unavailable()
    } else {
        // Revoked grant, missing scope, bad client: nothing a retry can fix.
        rejected()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::youtube_connection::RefreshedAccess;
    use live_quiz_connector_youtube::oauth::{AuthorizationCode, PendingAuthorization};
    use reqwest::Url;
    use std::{
        collections::HashMap,
        sync::atomic::{AtomicUsize, Ordering},
    };

    const OLD_REFRESH: &str = "1//old-refresh-token";
    const KEY: &str = "youtube_refresh_token";

    #[derive(Default)]
    struct Vault(Mutex<HashMap<&'static str, String>>);

    impl Vault {
        fn holding(token: &str) -> Arc<Self> {
            let vault = Self::default();
            if let Ok(mut values) = vault.0.lock() {
                values.insert(KEY, token.to_owned());
            }
            Arc::new(vault)
        }

        fn stored(&self) -> Option<String> {
            self.0.lock().ok()?.get(KEY).cloned()
        }
    }

    impl SecretStore for Vault {
        fn is_configured(&self, kind: SecretKind) -> Result<bool, SecretError> {
            Ok(self
                .0
                .lock()
                .map_err(|_| SecretError::Unavailable)?
                .contains_key(kind.storage_name()))
        }

        fn read(&self, kind: SecretKind) -> Result<Option<SecretValue>, SecretError> {
            let values = self.0.lock().map_err(|_| SecretError::Unavailable)?;
            values
                .get(kind.storage_name())
                .map(|stored| SecretValue::parse(kind, stored))
                .transpose()
        }

        fn put(&self, kind: SecretKind, value: &SecretValue) -> Result<(), SecretError> {
            let mut values = self.0.lock().map_err(|_| SecretError::Unavailable)?;
            values.insert(kind.storage_name(), value.expose().to_owned());
            Ok(())
        }

        fn delete(&self, kind: SecretKind) -> Result<(), SecretError> {
            let mut values = self.0.lock().map_err(|_| SecretError::Unavailable)?;
            values.remove(kind.storage_name());
            Ok(())
        }
    }

    struct Oauth {
        calls: AtomicUsize,
        result: Result<(Duration, Option<&'static str>), OAuthError>,
    }

    impl Oauth {
        fn answering(lifetime_s: u64, rotated: Option<&'static str>) -> Arc<Self> {
            Arc::new(Self {
                calls: AtomicUsize::new(0),
                result: Ok((Duration::from_secs(lifetime_s), rotated)),
            })
        }

        fn failing(error: OAuthError) -> Arc<Self> {
            Arc::new(Self {
                calls: AtomicUsize::new(0),
                result: Err(error),
            })
        }
    }

    impl OAuthGateway for Oauth {
        fn begin(&self, _port: u16) -> Result<(Url, PendingAuthorization), OAuthError> {
            Err(OAuthError::InvalidConfig)
        }

        async fn exchange(
            &self,
            _pending: PendingAuthorization,
            _code: AuthorizationCode,
        ) -> Result<RefreshToken, OAuthError> {
            Err(OAuthError::InvalidConfig)
        }

        async fn revoke(&self, _token: &RefreshToken) -> Result<(), OAuthError> {
            Ok(())
        }

        async fn refresh(&self, _token: &RefreshToken) -> Result<RefreshedAccess, OAuthError> {
            let number = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
            let (expires_in, rotated) = self.result?;
            Ok(RefreshedAccess {
                access_token: AccessToken::parse(format!("ya29.access-{number}"))?,
                expires_in,
                rotated_refresh_token: rotated
                    .map(|token| RefreshToken::from_vault(token.to_owned()))
                    .transpose()?,
            })
        }
    }

    type Result_ = Result<(), Box<dyn std::error::Error>>;

    #[tokio::test]
    async fn keeps_one_access_token_until_shortly_before_it_expires() -> Result_ {
        let oauth = Oauth::answering(3_599, None);
        let tokens = CachedTokens::new(Vault::holding(OLD_REFRESH), Arc::clone(&oauth));
        let first = tokens.access_token().await?;
        let second = tokens.access_token().await?;
        assert_eq!(first.expose(), "ya29.access-1");
        assert_eq!(second.expose(), "ya29.access-1");
        assert_eq!(oauth.calls.load(Ordering::SeqCst), 1);
        Ok(())
    }

    #[tokio::test]
    async fn a_token_that_lives_less_than_the_margin_is_renewed_every_time() -> Result_ {
        let oauth = Oauth::answering(60, None);
        let tokens = CachedTokens::new(Vault::holding(OLD_REFRESH), Arc::clone(&oauth));
        tokens.access_token().await?;
        tokens.access_token().await?;
        assert_eq!(oauth.calls.load(Ordering::SeqCst), 2);
        Ok(())
    }

    #[tokio::test]
    async fn invalidate_forces_a_new_token() -> Result_ {
        let oauth = Oauth::answering(3_599, None);
        let tokens = CachedTokens::new(Vault::holding(OLD_REFRESH), Arc::clone(&oauth));
        tokens.access_token().await?;
        tokens.invalidate();
        assert_eq!(tokens.access_token().await?.expose(), "ya29.access-2");
        Ok(())
    }

    #[tokio::test]
    async fn a_rotated_refresh_token_replaces_the_stored_one() -> Result_ {
        let vault = Vault::holding(OLD_REFRESH);
        let tokens = CachedTokens::new(
            Arc::clone(&vault),
            Oauth::answering(3_599, Some("1//rotated-refresh-token")),
        );
        tokens.access_token().await?;
        assert_eq!(vault.stored().as_deref(), Some("1//rotated-refresh-token"));
        Ok(())
    }

    #[tokio::test]
    async fn no_stored_token_or_a_revoked_grant_stops_the_connector() -> Result_ {
        let empty = CachedTokens::new(Arc::new(Vault::default()), Oauth::answering(3_599, None));
        let error = empty.access_token().await.err().ok_or("expected")?;
        assert_eq!(error.status, Some(401));

        for failure in [OAuthError::InvalidGrant, OAuthError::InvalidClient] {
            let revoked = CachedTokens::new(Vault::holding(OLD_REFRESH), Oauth::failing(failure));
            let error = revoked.access_token().await.err().ok_or("expected")?;
            assert_eq!(error.status, Some(401), "{failure:?}");
        }
        Ok(())
    }

    #[tokio::test]
    async fn a_network_problem_is_retryable_and_keeps_the_stored_token() -> Result_ {
        let vault = Vault::holding(OLD_REFRESH);
        for failure in [OAuthError::Unavailable, OAuthError::TimedOut] {
            let tokens = CachedTokens::new(Arc::clone(&vault), Oauth::failing(failure));
            let error = tokens.access_token().await.err().ok_or("expected")?;
            assert_eq!(error.status, None, "{failure:?}");
        }
        assert_eq!(vault.stored().as_deref(), Some(OLD_REFRESH));
        Ok(())
    }
}
