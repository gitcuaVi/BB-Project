//! Typed `game-pack-content` v1. Each question is validated by the Domain `Question` type.

use super::manifest::is_opaque_id;
use super::version::StudioVersion;
use live_quiz_domain::Question;
use serde::Deserialize;

const MAX_QUESTIONS: usize = 500;

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GamePackContent {
    schema_version: u8,
    pub(super) game_pack_id: String,
    pub(super) game_pack_version: String,
    pub(super) questions: Vec<Question>,
}

impl GamePackContent {
    /// Parse UTF-8 JSON and apply the schema rules; `None` means `content_invalid`.
    pub(super) fn parse(bytes: &[u8]) -> Option<Self> {
        let content: Self = serde_json::from_slice(bytes).ok()?;
        let satisfies_schema = content.schema_version == 1
            && is_opaque_id(&content.game_pack_id)
            && StudioVersion::parse(&content.game_pack_version).is_some()
            && (1..=MAX_QUESTIONS).contains(&content.questions.len());
        satisfies_schema.then_some(content)
    }
}
