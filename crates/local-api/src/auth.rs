//! 05.02 — Ephemeral local session tokens và role control/overlay.
//!
//! Token sinh mới mỗi lần chạy từ OS CSPRNG, chỉ sống trong memory. Server chỉ giữ SHA-256 của
//! token, nên lookup theo digest không lộ timing theo nội dung token và dump memory không chứa
//! token gốc. Token không bao giờ nằm trong discovery file, log hoặc `Debug`.
use crate::voice::{OverlayAuthRejection, OverlayAuthenticator, OverlayClientId};
use axum::http::{HeaderMap, header};
use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fmt,
    sync::{Arc, PoisonError, RwLock},
};

const TOKEN_BYTES: usize = 32;
/// 32 byte → 43 ký tự unpadded base64url.
const TOKEN_CHARS: usize = 43;
/// Mỗi Browser Source một client; giới hạn để token không tăng vô hạn khi Studio cấp lại.
pub const MAX_OVERLAY_CLIENTS: usize = 8;

type TokenDigest = [u8; 32];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocalRole {
    /// Studio Control UI: được gọi command API (05.03).
    Control,
    /// OBS Browser Source: chỉ đọc state/media và gửi playback ACK.
    Overlay,
    /// Cửa sổ xem trước của Studio: chỉ đọc state.
    OverlayPreview,
}

/// Danh tính đã xác thực. Overlay luôn gắn với một client ID do Studio cấp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LocalPrincipal {
    Control,
    Overlay(OverlayClientId),
    OverlayPreview,
}
impl LocalPrincipal {
    pub fn role(&self) -> LocalRole {
        match self {
            Self::Control => LocalRole::Control,
            Self::Overlay(_) => LocalRole::Overlay,
            Self::OverlayPreview => LocalRole::OverlayPreview,
        }
    }
}

/// Bearer token chỉ trao cho Studio (control) hoặc nhúng vào URL Browser Source (overlay).
/// `Debug`/`Display` không in giá trị; dùng `expose` khi thật sự cần trao cho client.
pub struct LocalSessionToken(String);
impl LocalSessionToken {
    pub fn expose(&self) -> &str {
        &self.0
    }
}
impl fmt::Debug for LocalSessionToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("LocalSessionToken(<redacted>)")
    }
}

#[derive(Debug)]
pub enum LocalAuthError {
    /// OS CSPRNG không khả dụng; không fallback sang nguồn yếu hơn.
    Entropy(getrandom::Error),
    /// Đã có đủ `MAX_OVERLAY_CLIENTS` client khác nhau.
    TooManyOverlayClients,
}
impl fmt::Display for LocalAuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Entropy(_) => f.write_str("local auth: OS random source unavailable"),
            Self::TooManyOverlayClients => f.write_str("local auth: overlay client limit reached"),
        }
    }
}
impl std::error::Error for LocalAuthError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Entropy(source) => Some(source),
            Self::TooManyOverlayClients => None,
        }
    }
}

#[derive(Default)]
struct Grants {
    by_digest: HashMap<TokenDigest, LocalPrincipal>,
    overlay_digests: HashMap<OverlayClientId, TokenDigest>,
    preview_digest: Option<TokenDigest>,
}

/// Registry token của một lần chạy. Clone chia sẻ cùng registry.
#[derive(Clone)]
pub struct LocalAuth {
    grants: Arc<RwLock<Grants>>,
}
impl fmt::Debug for LocalAuth {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let grants = self.grants.read().unwrap_or_else(PoisonError::into_inner);
        f.debug_struct("LocalAuth")
            .field("overlay_clients", &grants.overlay_digests.len())
            .finish_non_exhaustive()
    }
}
impl LocalAuth {
    /// Tạo registry mới và token control duy nhất của lần chạy.
    pub fn generate() -> Result<(Self, LocalSessionToken), LocalAuthError> {
        let (control, digest) = new_token()?;
        let grants = Grants {
            by_digest: HashMap::from([(digest, LocalPrincipal::Control)]),
            ..Grants::default()
        };
        Ok((
            Self {
                grants: Arc::new(RwLock::new(grants)),
            },
            control,
        ))
    }

    /// Cấp token overlay cho client. Cấp lại cho cùng client sẽ rotate: token cũ hết hiệu lực.
    pub fn issue_overlay(
        &self,
        client: OverlayClientId,
    ) -> Result<LocalSessionToken, LocalAuthError> {
        let (token, digest) = new_token()?;
        let mut grants = self.grants.write().unwrap_or_else(PoisonError::into_inner);
        if !grants.overlay_digests.contains_key(&client)
            && grants.overlay_digests.len() >= MAX_OVERLAY_CLIENTS
        {
            return Err(LocalAuthError::TooManyOverlayClients);
        }
        if let Some(previous) = grants.overlay_digests.insert(client.clone(), digest) {
            grants.by_digest.remove(&previous);
        }
        grants
            .by_digest
            .insert(digest, LocalPrincipal::Overlay(client));
        Ok(token)
    }

    /// Thu hồi token overlay; trả `false` nếu client chưa từng được cấp.
    pub fn revoke_overlay(&self, client: &OverlayClientId) -> bool {
        let mut grants = self.grants.write().unwrap_or_else(PoisonError::into_inner);
        let Some(digest) = grants.overlay_digests.remove(client) else {
            return false;
        };
        grants.by_digest.remove(&digest);
        true
    }

    /// Cấp một credential xem state riêng, thay thế credential preview trước đó.
    pub fn issue_overlay_preview(&self) -> Result<LocalSessionToken, LocalAuthError> {
        let (token, digest) = new_token()?;
        let mut grants = self.grants.write().unwrap_or_else(PoisonError::into_inner);
        if let Some(previous) = grants.preview_digest.replace(digest) {
            grants.by_digest.remove(&previous);
        }
        grants
            .by_digest
            .insert(digest, LocalPrincipal::OverlayPreview);
        Ok(token)
    }

    /// `None` khi token sai định dạng, không tồn tại hoặc đã bị thu hồi.
    pub fn authenticate(&self, bearer: &str) -> Option<LocalPrincipal> {
        if bearer.len() != TOKEN_CHARS {
            return None;
        }
        let digest: TokenDigest = Sha256::digest(bearer.as_bytes()).into();
        let grants = self.grants.read().unwrap_or_else(PoisonError::into_inner);
        grants.by_digest.get(&digest).cloned()
    }

    /// Xác thực và yêu cầu đúng role: token không hợp lệ → 401, sai role → 403.
    pub fn require(&self, bearer: &str, role: LocalRole) -> Result<LocalPrincipal, AuthRejection> {
        self.authorize(bearer, |actual| actual == role)
    }

    pub(crate) fn require_overlay_stream(
        &self,
        bearer: &str,
    ) -> Result<LocalPrincipal, AuthRejection> {
        self.authorize(bearer, |role| {
            matches!(role, LocalRole::Overlay | LocalRole::OverlayPreview)
        })
    }

    fn authorize(
        &self,
        bearer: &str,
        allows: impl FnOnce(LocalRole) -> bool,
    ) -> Result<LocalPrincipal, AuthRejection> {
        let principal = self
            .authenticate(bearer)
            .ok_or(AuthRejection::Unauthenticated)?;
        if allows(principal.role()) {
            Ok(principal)
        } else {
            Err(AuthRejection::WrongRole)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthRejection {
    Unauthenticated,
    WrongRole,
}

impl OverlayAuthenticator for LocalAuth {
    fn authenticate_overlay(&self, bearer: &str) -> Result<OverlayClientId, OverlayAuthRejection> {
        match self.require(bearer, LocalRole::Overlay) {
            Ok(LocalPrincipal::Overlay(client)) => Ok(client),
            Ok(_) | Err(AuthRejection::WrongRole) => Err(OverlayAuthRejection::WrongRole),
            Err(AuthRejection::Unauthenticated) => Err(OverlayAuthRejection::Unauthenticated),
        }
    }
}

/// Lấy token từ `Authorization: Bearer <token>`. Không bao giờ đọc từ query cho HTTP routes.
pub(crate) fn bearer_from_headers(headers: &HeaderMap) -> Option<&str> {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| {
            let (scheme, token) = value.split_once(' ')?;
            scheme.eq_ignore_ascii_case("bearer").then_some(token)
        })
        .filter(|token| !token.is_empty() && !token.contains(char::is_whitespace))
}

fn new_token() -> Result<(LocalSessionToken, TokenDigest), LocalAuthError> {
    let mut bytes = [0u8; TOKEN_BYTES];
    getrandom::fill(&mut bytes).map_err(LocalAuthError::Entropy)?;
    let token = URL_SAFE_NO_PAD.encode(bytes);
    let digest = Sha256::digest(token.as_bytes()).into();
    Ok((LocalSessionToken(token), digest))
}

#[cfg(test)]
mod tests {
    use super::*;
    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn client(id: &str) -> Result<OverlayClientId, Box<dyn std::error::Error>> {
        Ok(OverlayClientId::new(id)?)
    }

    #[test]
    fn tokens_are_random_base64url_and_never_printed_by_debug() -> TestResult {
        let (auth, control) = LocalAuth::generate()?;
        let overlay = auth.issue_overlay(client("overlay-1")?)?;
        let (_, other_run) = LocalAuth::generate()?;
        for token in [&control, &overlay, &other_run] {
            assert_eq!(token.expose().len(), TOKEN_CHARS);
            assert!(
                token
                    .expose()
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            );
            assert!(!format!("{token:?}").contains(token.expose()));
            assert!(!format!("{auth:?}").contains(token.expose()));
        }
        assert_ne!(control.expose(), overlay.expose());
        assert_ne!(control.expose(), other_run.expose());
        Ok(())
    }

    #[test]
    fn roles_are_separated_and_unknown_tokens_rejected() -> TestResult {
        let (auth, control) = LocalAuth::generate()?;
        let overlay = auth.issue_overlay(client("overlay-1")?)?;
        assert_eq!(
            auth.require(control.expose(), LocalRole::Control),
            Ok(LocalPrincipal::Control)
        );
        assert_eq!(
            auth.require(control.expose(), LocalRole::Overlay),
            Err(AuthRejection::WrongRole)
        );
        assert_eq!(
            auth.require(overlay.expose(), LocalRole::Control),
            Err(AuthRejection::WrongRole)
        );
        assert_eq!(
            auth.authenticate_overlay(overlay.expose()),
            Ok(client("overlay-1")?)
        );
        assert_eq!(
            auth.authenticate_overlay(control.expose()),
            Err(OverlayAuthRejection::WrongRole)
        );
        let (_, foreign) = LocalAuth::generate()?;
        for bearer in [foreign.expose(), "", "short", &"A".repeat(4096)] {
            assert_eq!(auth.authenticate(bearer), None);
        }
        Ok(())
    }

    #[test]
    fn reissue_rotates_revoke_invalidates_and_client_count_is_bounded() -> TestResult {
        let (auth, _) = LocalAuth::generate()?;
        let first = auth.issue_overlay(client("overlay-1")?)?;
        let second = auth.issue_overlay(client("overlay-1")?)?;
        assert_eq!(auth.authenticate(first.expose()), None);
        assert!(auth.authenticate(second.expose()).is_some());
        assert!(auth.revoke_overlay(&client("overlay-1")?));
        assert!(!auth.revoke_overlay(&client("overlay-1")?));
        assert_eq!(auth.authenticate(second.expose()), None);
        for index in 0..MAX_OVERLAY_CLIENTS {
            auth.issue_overlay(client(&format!("overlay-{index}"))?)?;
        }
        assert!(matches!(
            auth.issue_overlay(client("overlay-extra")?),
            Err(LocalAuthError::TooManyOverlayClients)
        ));
        // Rotate client đã có vẫn được khi đạt giới hạn.
        assert!(auth.issue_overlay(client("overlay-0")?).is_ok());
        Ok(())
    }

    #[test]
    fn bearer_parsing_accepts_only_single_bearer_header_value() -> TestResult {
        let mut headers = HeaderMap::new();
        assert_eq!(bearer_from_headers(&headers), None);
        for (value, expected) in [
            ("Bearer abc", Some("abc")),
            ("bearer abc", Some("abc")),
            ("Basic abc", None),
            ("Bearer ", None),
            ("Bearer a b", None),
            ("Bearerabc", None),
        ] {
            headers.insert(header::AUTHORIZATION, value.parse()?);
            assert_eq!(bearer_from_headers(&headers), expected, "{value}");
        }
        Ok(())
    }
}
