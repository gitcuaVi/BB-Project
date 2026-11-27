//! `semantic_version` from the shared game vocabulary: published versions only, no pre-release.

use std::{cmp::Ordering, fmt};

const MAX_COMPONENT_DIGITS: usize = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StudioVersion([u32; 3]);

impl StudioVersion {
    /// `^(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})\.(0|[1-9][0-9]{0,8})$`
    pub fn parse(value: &str) -> Option<Self> {
        let mut components = value.split('.');
        let mut parsed = [0; 3];
        for slot in &mut parsed {
            *slot = parse_component(components.next()?)?;
        }
        components.next().is_none().then_some(Self(parsed))
    }
}

impl Ord for StudioVersion {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.cmp(&other.0)
    }
}

impl fmt::Display for StudioVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [major, minor, patch] = self.0;
        write!(formatter, "{major}.{minor}.{patch}")
    }
}

impl PartialOrd for StudioVersion {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn parse_component(digits: &str) -> Option<u32> {
    let is_canonical = !digits.is_empty()
        && digits.len() <= MAX_COMPONENT_DIGITS
        && digits.bytes().all(|byte| byte.is_ascii_digit())
        && (digits == "0" || !digits.starts_with('0'));
    is_canonical.then(|| digits.parse().ok()).flatten()
}

#[cfg(test)]
mod tests {
    use super::StudioVersion;

    #[test]
    fn accepts_only_canonical_published_versions() {
        for valid in ["0.0.0", "1.2.3", "10.0.999999999"] {
            assert!(StudioVersion::parse(valid).is_some(), "{valid}");
        }
        for invalid in [
            "1.2",
            "1.2.3.4",
            "01.2.3",
            "1.2.3-beta",
            "1..3",
            "1.2.1234567890",
            "v1.2.3",
        ] {
            assert!(StudioVersion::parse(invalid).is_none(), "{invalid}");
        }
    }

    #[test]
    fn compares_numerically_not_lexically() {
        let older = StudioVersion::parse("1.9.0");
        let newer = StudioVersion::parse("1.10.0");
        assert!(older < newer);
    }
}
