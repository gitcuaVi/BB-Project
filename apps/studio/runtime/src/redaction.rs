//! Removes secrets from text before it is written to a log or shown in a diagnostic.

const REDACTED: &str = "[redacted]";
const OPENAI_PREFIX: &[u8] = b"sk-";
const OPENAI_MIN_BODY: usize = 8;
const BEARER: &[u8] = b"bearer ";
/// Keys whose value is secret in `key=value`, `key: value` and JSON `"key":"value"` forms.
const SECRET_KEYS: [&[u8]; 12] = [
    b"access_token",
    b"refresh_token",
    b"token",
    b"api_key",
    b"api-key",
    b"apikey",
    b"password",
    b"secret",
    b"client_secret",
    b"activation_code",
    b"preview",
    b"x-api-key",
];
/// Header names whose whole remaining line is secret, including the auth scheme.
const WHOLE_VALUE_KEYS: [&[u8]; 2] = [b"authorization", b"proxy-authorization"];

type Span = (usize, usize);

/// Returns a single-line copy of `message` with secrets replaced by `[redacted]`.
///
/// Control characters become spaces so logged text cannot forge extra log lines.
pub fn redact(message: &str) -> String {
    let flat: String = message
        .chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();
    let flat = replace_spans(&flat, assignment_value);
    let flat = replace_spans(&flat, bearer_token);
    replace_spans(&flat, openai_key)
}

/// Replaces the account name in Windows profile paths, which is often a person's real name.
///
/// The name may contain spaces, so everything up to the next separator or quote is masked.
pub fn mask_user_folder(line: &str) -> String {
    const USERS: &str = "users";
    let lower = line.to_ascii_lowercase();
    let is_separator = |byte: &u8| matches!(byte, b'\\' | b'/');
    let mut output = String::with_capacity(line.len());
    let mut copied = 0;
    for (index, _) in lower.match_indices(USERS) {
        let bytes = line.as_bytes();
        let after = index + USERS.len();
        let separators = bytes[after..]
            .iter()
            .take_while(|b| is_separator(b))
            .count();
        let has_leading_separator = index > 0 && is_separator(&bytes[index - 1]);
        if index < copied || !has_leading_separator || separators == 0 {
            continue;
        }
        let start = after + separators;
        let end = bytes[start..]
            .iter()
            .position(|byte| is_separator(byte) || matches!(byte, b'"' | b'\''))
            .map_or(line.len(), |offset| start + offset);
        output.push_str(&line[copied..start]);
        output.push_str("[user]");
        copied = end;
    }
    output.push_str(&line[copied..]);
    output
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn is_terminator(byte: u8) -> bool {
    matches!(
        byte,
        b'&' | b' ' | b'"' | b'\'' | b',' | b';' | b'#' | b'}' | b')'
    )
}

fn starts_at_boundary(lower: &[u8], index: usize) -> bool {
    index == 0 || !is_word(lower[index - 1])
}

/// Replaces each span a finder reports; the finder receives the lowercased text and the index.
fn replace_spans(text: &str, find: impl Fn(&[u8], &[u8], usize) -> Option<Span>) -> String {
    let lower = text.to_ascii_lowercase();
    let mut output = String::with_capacity(text.len());
    let (mut copied, mut index) = (0, 0);
    while index < text.len() {
        match find(text.as_bytes(), lower.as_bytes(), index) {
            Some((start, end)) if end > start => {
                output.push_str(&text[copied..start]);
                output.push_str(REDACTED);
                copied = end;
                index = end;
            }
            _ => index += 1,
        }
    }
    output.push_str(&text[copied..]);
    output
}

fn assignment_value(text: &[u8], lower: &[u8], index: usize) -> Option<Span> {
    if !starts_at_boundary(lower, index) {
        return None;
    }
    let rest = &lower[index..];
    let whole_value = WHOLE_VALUE_KEYS.iter().find(|key| rest.starts_with(key));
    let key = whole_value.or_else(|| SECRET_KEYS.iter().find(|key| rest.starts_with(key)))?;
    let mut position = index + key.len();
    if matches!(text.get(position), Some(b'"' | b'\'')) {
        position += 1;
    }
    position = skip_spaces(text, position);
    if !matches!(text.get(position), Some(b'=' | b':')) {
        return None;
    }
    position = skip_spaces(text, position + 1);
    if matches!(text.get(position), Some(b'"' | b'\'')) {
        position += 1;
    }
    let end = if whole_value.is_some() {
        text.len()
    } else {
        text[position..]
            .iter()
            .position(|byte| is_terminator(*byte))
            .map_or(text.len(), |offset| position + offset)
    };
    Some((position, end))
}

fn skip_spaces(text: &[u8], mut position: usize) -> usize {
    while text.get(position) == Some(&b' ') {
        position += 1;
    }
    position
}

fn bearer_token(text: &[u8], lower: &[u8], index: usize) -> Option<Span> {
    if !starts_at_boundary(lower, index) || !lower[index..].starts_with(BEARER) {
        return None;
    }
    let start = index + BEARER.len();
    let end = text[start..]
        .iter()
        .position(|byte| is_terminator(*byte))
        .map_or(text.len(), |offset| start + offset);
    Some((start, end))
}

fn openai_key(text: &[u8], lower: &[u8], index: usize) -> Option<Span> {
    let boundary = index == 0 || !(is_word(lower[index - 1]) || lower[index - 1] == b'-');
    if !boundary || !lower[index..].starts_with(OPENAI_PREFIX) {
        return None;
    }
    let start = index + OPENAI_PREFIX.len();
    let body = text[start..]
        .iter()
        .take_while(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        .count();
    (body >= OPENAI_MIN_BODY).then_some((start, start + body))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY: &str = "sk-proj-abcdefghijklmnopqrstuvwxyz0123456789";

    #[test]
    fn hides_openai_keys_wherever_they_appear() {
        let message = redact(&format!("request failed for {KEY}, retrying ({KEY})"));
        assert_eq!(
            message,
            "request failed for sk-[redacted], retrying (sk-[redacted])"
        );
    }

    #[test]
    fn hides_authorization_headers_and_bearer_tokens() {
        assert_eq!(
            redact("sent Authorization: Bearer abc.def.ghi to cloud"),
            "sent Authorization: [redacted]"
        );
        assert_eq!(
            redact("header authorization=Basic Zm9v"),
            "header authorization=[redacted]"
        );
        assert_eq!(
            redact("rejected bearer abc123 after retry"),
            "rejected bearer [redacted] after retry"
        );
    }

    #[test]
    fn hides_query_and_json_secret_values_but_keeps_the_rest() {
        assert_eq!(
            redact("GET /overlay/?token=abc123&client=obs failed"),
            "GET /overlay/?token=[redacted]&client=obs failed"
        );
        assert_eq!(
            redact("opened http://127.0.0.1:1/overlay/#preview=xyz now"),
            "opened http://127.0.0.1:1/overlay/#preview=[redacted] now"
        );
        assert_eq!(
            redact(r#"body {"access_token":"AAA","refresh_token": "BBB","scopes":["studio"]}"#),
            r#"body {"access_token":"[redacted]","refresh_token": "[redacted]","scopes":["studio"]}"#
        );
        assert_eq!(
            redact("activation_code=ABCD-1234"),
            "activation_code=[redacted]"
        );
    }

    #[test]
    fn leaves_ordinary_text_and_similar_words_alone() {
        for text in [
            "Studio runtime started",
            "tokenizer finished",
            "the sky-high estimate",
            "sk-short",
            "task-list ready",
            "token without separator",
            "Không thể lưu phiên trước khi thoát.",
        ] {
            assert_eq!(redact(text), text);
        }
    }

    #[test]
    fn flattens_control_characters_so_a_message_cannot_forge_log_lines() {
        assert_eq!(
            redact("first\n1700000000 forged\r\nline"),
            "first 1700000000 forged  line"
        );
    }

    #[test]
    fn masks_the_account_name_in_plain_escaped_and_url_paths() {
        for (line, expected) in [
            (
                r"open C:\Users\Trần A\x.db failed",
                r"open C:\Users\[user]\x.db failed",
            ),
            (
                r#"path "C:\\users\\A B" missing"#,
                r#"path "C:\\users\\[user]" missing"#,
            ),
            (
                "file:///C:/Users/a/x and C:/Users/b/y",
                "file:///C:/Users/[user]/x and C:/Users/[user]/y",
            ),
            (r"C:\Users\Trần A", r"C:\Users\[user]"),
            ("3 users connected", "3 users connected"),
            ("GET /v1/users", "GET /v1/users"),
        ] {
            assert_eq!(mask_user_folder(line), expected);
        }
    }

    #[test]
    fn keeps_non_ascii_text_around_a_secret_intact() {
        assert_eq!(
            redact("lỗi token=bí-mật&còn lại"),
            "lỗi token=[redacted]&còn lại"
        );
    }
}
