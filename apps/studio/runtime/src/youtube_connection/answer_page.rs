//! What the person sees in their own browser after the Google consent screen (08.07).
//!
//! Static on purpose: nothing from the request is echoed. The policy allows this style block and
//! nothing else, so the page cannot load or run anything. Colours follow `shell/theme.css`.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};

pub(super) struct AnswerPage {
    /// Class that picks the colour. The symbol says the same without it.
    tone: &'static str,
    symbol: &'static str,
    title: &'static str,
    message: &'static str,
}

/// Google has answered; whether the channel could be connected shows in Studio a moment later.
pub(super) const SIGNED_IN: AnswerPage = AnswerPage {
    tone: "good",
    symbol: "✓",
    title: "Đã đăng nhập Google",
    message: "Quay lại Live Quiz Studio để xem kết quả kết nối. Bạn có thể đóng tab này.",
};
pub(super) const DENIED: AnswerPage = AnswerPage {
    tone: "wait",
    symbol: "–",
    title: "Chưa cấp quyền",
    message: "Bạn đã từ chối quyền truy cập. Quay lại Live Quiz Studio nếu muốn thử lại.",
};
pub(super) const REJECTED: AnswerPage = AnswerPage {
    tone: "bad",
    symbol: "!",
    title: "Yêu cầu không hợp lệ",
    message: "Hãy quay lại Live Quiz Studio và kết nối YouTube từ đó.",
};

const STYLE: &str = r#"
:root { color-scheme: dark; }
.good { --tone: #60d6a1; }
.wait { --tone: #ffd54a; }
.bad { --tone: #ff5c7a; }
body {
  display: grid;
  place-items: center;
  min-height: 100vh;
  margin: 0;
  background: #0c131e;
  color: #dde6f2;
  font: 1.0625rem/1.55 "Segoe UI", system-ui, sans-serif;
}
main {
  box-sizing: border-box;
  width: min(32rem, 100% - 2rem);
  padding: 1.75rem 2.25rem 2.5rem;
  border-radius: 1rem;
  background: #141e2e;
  background: linear-gradient(color-mix(in srgb, var(--tone) 20%, #141e2e), #141e2e 11rem);
  box-shadow: inset 0 1px rgba(255, 255, 255, 0.13), inset 0 -4px rgba(0, 0, 0, 0.36);
}
p { margin: 0; text-wrap: pretty; }
.brand {
  display: flex;
  align-items: center;
  gap: 0.625rem;
  margin-bottom: 2.25rem;
  color: #fff;
  font-weight: 600;
}
svg { width: 2rem; height: 2rem; }
h1 {
  display: flex;
  align-items: center;
  gap: 0.75rem;
  margin: 0 0 0.625rem;
  color: #fff;
  font-size: 1.75rem;
  line-height: 1.2;
}
h1 span {
  flex: none;
  display: grid;
  place-items: center;
  width: 2.25rem;
  height: 2.25rem;
  border-radius: 50%;
  background: var(--tone);
  color: #0c131e;
  font-size: 1.25rem;
}
"#;

/// The mark of `icons/icon.svg`.
const MARK: &str = r##"<svg viewBox="0 0 32 32" aria-hidden="true"><rect y="3" width="32" height="29" rx="8" fill="#2f9b6d"/><rect width="32" height="29" rx="8" fill="#60d6a1"/><path d="M12 8v13l11-6.5z" fill="#0c131e" stroke="#0c131e" stroke-width="2" stroke-linejoin="round"/></svg>"##;

impl AnswerPage {
    pub(super) fn html(&self) -> String {
        let Self {
            tone,
            symbol,
            title,
            message,
        } = self;
        format!(
            "<!doctype html><html lang=\"vi\"><head><meta charset=\"utf-8\">\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
             <title>{title} · Live Quiz Studio</title><style>{STYLE}</style></head>\
             <body><main class=\"{tone}\"><p class=\"brand\">{MARK}Live Quiz Studio</p>\
             <h1><span aria-hidden=\"true\">{symbol}</span>{title}</h1><p>{message}</p>\
             </main></body></html>"
        )
    }
}

pub(super) fn content_security_policy() -> String {
    let hash = STANDARD.encode(Sha256::digest(STYLE.as_bytes()));
    format!("default-src 'none'; style-src 'sha256-{hash}'; base-uri 'none'; form-action 'none'")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGES: [AnswerPage; 3] = [SIGNED_IN, DENIED, REJECTED];

    #[test]
    fn policy_allows_the_style_of_every_page() -> Result<(), &'static str> {
        for page in PAGES {
            let html = page.html();
            let (_, rest) = html.split_once("<style>").ok_or("no style")?;
            let (style, _) = rest.split_once("</style>").ok_or("open style")?;
            // Browsers hash the block after turning CRLF into LF.
            assert!(!style.contains('\r'));
            let hash = STANDARD.encode(Sha256::digest(style.as_bytes()));
            assert!(content_security_policy().contains(&format!("style-src 'sha256-{hash}'")));
        }
        Ok(())
    }

    #[test]
    fn pages_say_what_happened_and_load_nothing() {
        for page in PAGES {
            let html = page.html();
            assert!(html.contains(page.title) && html.contains(page.message));
            for source in ["<script", "src=", "href=", "url(", "@import", " style="] {
                assert!(!html.contains(source), "{source} in {}", page.title);
            }
        }
    }
}
