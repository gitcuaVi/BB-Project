//! `liveChatMessageListResponse` (YouTube Data API v3) → `InboundEvent` của connector-core.
//!
//! Connector chỉ map dữ liệu; normalization (giới hạn, timestamp, identity) do core làm chung.
//! Identity người chơi là `authorDetails.channelId`, không bao giờ là display name.
use live_quiz_connector_core::{ConnectorHealth, InboundContent, InboundEvent, InboundUser};
use serde::Deserialize;

/// Một trang kết quả. Field không dùng bị bỏ qua để chịu được thay đổi bổ sung của API.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessagePage {
    #[serde(default)]
    pub next_page_token: Option<String>,
    #[serde(default)]
    pub polling_interval_millis: Option<u64>,
    /// Có giá trị khi chat đã kết thúc.
    #[serde(default)]
    pub offline_at: Option<String>,
    #[serde(default)]
    pub items: Vec<Message>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub snippet: Snippet,
    #[serde(default)]
    pub author_details: Option<AuthorDetails>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    #[serde(rename = "type")]
    pub kind: String,
    pub live_chat_id: String,
    #[serde(default)]
    pub author_channel_id: Option<String>,
    #[serde(default)]
    pub published_at: Option<String>,
    #[serde(default)]
    pub display_message: Option<String>,
    #[serde(default)]
    pub text_message_details: Option<TextMessageDetails>,
    #[serde(default)]
    pub super_chat_details: Option<SuperChatDetails>,
    #[serde(default)]
    pub super_sticker_details: Option<SuperStickerDetails>,
    #[serde(default)]
    pub new_sponsor_details: Option<SponsorDetails>,
    #[serde(default)]
    pub member_milestone_chat_details: Option<SponsorDetails>,
    #[serde(default)]
    pub membership_gifting_details: Option<MembershipGiftingDetails>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TextMessageDetails {
    pub message_text: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuperChatDetails {
    #[serde(default)]
    pub amount_display_string: Option<String>,
    #[serde(default)]
    pub currency: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuperStickerDetails {
    #[serde(default)]
    pub amount_display_string: Option<String>,
    #[serde(default)]
    pub super_sticker_metadata: Option<StickerMetadata>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StickerMetadata {
    #[serde(default)]
    pub sticker_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SponsorDetails {
    #[serde(default)]
    pub member_level_name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MembershipGiftingDetails {
    #[serde(default)]
    pub gift_memberships_count: Option<u64>,
    #[serde(default)]
    pub gift_memberships_level_name: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorDetails {
    pub channel_id: String,
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub profile_image_url: Option<String>,
}

/// YouTube ghi `publishedAt` dạng `…+00:00`, còn contract chỉ nhận hậu tố `Z`; nếu không đổi thì
/// core bỏ mọi timestamp nền tảng. Offset khác 0 giữ nguyên để core loại theo quy tắc chung.
fn utc_timestamp(published_at: Option<&String>) -> Option<String> {
    published_at.map(|value| match value.strip_suffix("+00:00") {
        Some(instant) => format!("{instant}Z"),
        None => value.clone(),
    })
}

/// Kết quả map một message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mapped {
    Event(InboundEvent),
    /// Loại message không dùng cho game (xóa tin, ban, poll...): bỏ qua có chủ đích.
    Ignored,
    /// `chatEndedEvent`: live đã kết thúc.
    ChatEnded(InboundEvent),
}

pub fn map_message(message: &Message) -> Mapped {
    let snippet = &message.snippet;
    let content = match snippet.kind.as_str() {
        "textMessageEvent" => {
            let text = snippet
                .text_message_details
                .as_ref()
                .map(|details| details.message_text.clone())
                .or_else(|| snippet.display_message.clone());
            match text {
                Some(text) => InboundContent::Comment { text },
                None => return Mapped::Ignored,
            }
        }
        "superChatEvent" => {
            let details = snippet.super_chat_details.as_ref();
            InboundContent::Gift {
                gift_id: format!(
                    "super_chat:{}",
                    details
                        .and_then(|d| d.currency.as_deref())
                        .unwrap_or("unknown")
                ),
                gift_name: details
                    .and_then(|d| d.amount_display_string.clone())
                    .map_or_else(
                        || "Super Chat".to_owned(),
                        |amount| format!("Super Chat {amount}"),
                    ),
                gift_count: 1,
            }
        }
        "superStickerEvent" => {
            let details = snippet.super_sticker_details.as_ref();
            InboundContent::Gift {
                gift_id: format!(
                    "super_sticker:{}",
                    details
                        .and_then(|d| d.super_sticker_metadata.as_ref())
                        .and_then(|m| m.sticker_id.as_deref())
                        .unwrap_or("unknown")
                ),
                gift_name: details
                    .and_then(|d| d.amount_display_string.clone())
                    .map_or_else(
                        || "Super Sticker".to_owned(),
                        |amount| format!("Super Sticker {amount}"),
                    ),
                gift_count: 1,
            }
        }
        "membershipGiftingEvent" => {
            let details = snippet.membership_gifting_details.as_ref();
            InboundContent::Gift {
                gift_id: "membership_gift".to_owned(),
                gift_name: details
                    .and_then(|d| d.gift_memberships_level_name.clone())
                    .unwrap_or_else(|| "Membership".to_owned()),
                gift_count: details.and_then(|d| d.gift_memberships_count).unwrap_or(1),
            }
        }
        "newSponsorEvent" => InboundContent::Subscription {
            tier_name: snippet
                .new_sponsor_details
                .as_ref()
                .and_then(|d| d.member_level_name.clone()),
        },
        "memberMilestoneChatEvent" => InboundContent::Subscription {
            tier_name: snippet
                .member_milestone_chat_details
                .as_ref()
                .and_then(|d| d.member_level_name.clone()),
        },
        "chatEndedEvent" => {
            return Mapped::ChatEnded(InboundEvent {
                event_id: message.id.clone(),
                room_id: snippet.live_chat_id.clone(),
                user: None,
                content: InboundContent::ConnectorStatus {
                    status: ConnectorHealth::Disconnected,
                    error_code: Some("live_ended".to_owned()),
                },
                platform_created_at: utc_timestamp(snippet.published_at.as_ref()),
                extensions: None,
            });
        }
        _ => return Mapped::Ignored,
    };
    // Message người dùng phải có channel ID; thiếu thì core sẽ loại vì thiếu identity.
    let user = message.author_details.as_ref().map(|author| InboundUser {
        platform_user_id: author.channel_id.clone(),
        display_name: display_name_or_placeholder(&author.display_name),
        avatar_url: author.profile_image_url.clone(),
    });
    let user = user.or_else(|| {
        snippet
            .author_channel_id
            .clone()
            .map(|channel_id| InboundUser {
                platform_user_id: channel_id,
                display_name: display_name_or_placeholder(""),
                avatar_url: None,
            })
    });
    Mapped::Event(InboundEvent {
        event_id: message.id.clone(),
        room_id: snippet.live_chat_id.clone(),
        user,
        content,
        platform_created_at: utc_timestamp(snippet.published_at.as_ref()),
        extensions: None,
    })
}

/// Tên hiển thị dùng khi YouTube không gửi tên. Người xem vẫn chơi được: định danh là channel ID.
const UNNAMED_VIEWER: &str = "Khán giả YouTube";

fn display_name_or_placeholder(name: &str) -> String {
    if name.trim().is_empty() {
        UNNAMED_VIEWER.to_owned()
    } else {
        name.to_owned()
    }
}

#[cfg(test)]
mod placeholder_tests {
    use super::*;

    #[test]
    fn a_blank_display_name_is_replaced_so_the_viewer_can_still_play() {
        assert_eq!(display_name_or_placeholder(""), UNNAMED_VIEWER);
        assert_eq!(display_name_or_placeholder("  \t"), UNNAMED_VIEWER);
        assert_eq!(display_name_or_placeholder("Lan"), "Lan");
    }
}
