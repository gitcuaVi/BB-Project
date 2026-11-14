//! Raw → PlatformEvent: identity, timestamp, giới hạn kích thước và capability.

use live_quiz_connector_core::{
    Adjustment, ConnectorCapabilities, ConnectorHealth, EventContent, InboundContent, InboundEvent,
    InboundUser, NormalizationContext, PlatformEvent, ReceiveStamp, RejectionReason, UtcTimestamp,
    normalize_event,
};
use live_quiz_domain::{MonotonicMs, Platform};

type TestResult = Result<(), Box<dyn std::error::Error>>;

const ALL: ConnectorCapabilities = ConnectorCapabilities {
    comments: true,
    gifts: true,
    like_batches: true,
    follows: true,
    shares: true,
    joins: true,
    subscriptions: true,
    avatars: true,
    platform_timestamps: true,
    resume: true,
};

fn context(capabilities: ConnectorCapabilities) -> NormalizationContext {
    NormalizationContext {
        platform: Platform::Youtube,
        capabilities,
    }
}

fn stamp() -> Result<ReceiveStamp, Box<dyn std::error::Error>> {
    Ok(ReceiveStamp {
        occurred_at: UtcTimestamp::parse("2026-11-14T12:00:05.120Z")?,
        local_received_at: MonotonicMs::new(123_456_789)?,
    })
}

fn user(display_name: &str) -> InboundUser {
    InboundUser {
        platform_user_id: "UC-viewer-1".to_owned(),
        display_name: display_name.to_owned(),
        avatar_url: None,
    }
}

fn comment(text: &str) -> InboundEvent {
    InboundEvent {
        event_id: "yt-msg-1".to_owned(),
        room_id: "yt-room-1".to_owned(),
        user: Some(user("Kyn")),
        content: InboundContent::Comment {
            text: text.to_owned(),
        },
        platform_created_at: Some("2026-11-14T12:00:05.000Z".to_owned()),
        extensions: None,
    }
}

#[test]
fn keeps_comment_text_verbatim_and_uses_monotonic_receive_time() -> TestResult {
    let normalized = normalize_event(context(ALL), comment("  Lighter 🔥 "), stamp()?)?;
    assert_eq!(
        normalized.event.content(),
        &EventContent::Comment {
            text: "  Lighter 🔥 ".to_owned()
        }
    );
    assert_eq!(normalized.event.local_received_at().get(), 123_456_789);
    assert_eq!(
        normalized
            .event
            .platform_created_at()
            .map(UtcTimestamp::as_str),
        Some("2026-11-14T12:00:05.000Z")
    );
    assert!(normalized.adjustments.is_empty());
    // Kết quả luôn là PlatformEvent hợp lệ theo contract.
    let json = serde_json::to_value(&normalized.event)?;
    assert_eq!(PlatformEvent::from_json(json)?, normalized.event);
    Ok(())
}

#[test]
fn rejects_comments_that_would_need_truncating_or_are_empty() -> TestResult {
    assert_eq!(
        normalize_event(context(ALL), comment(&"a".repeat(501)), stamp()?),
        Err(RejectionReason::CommentTooLong)
    );
    assert_eq!(
        normalize_event(context(ALL), comment(""), stamp()?),
        Err(RejectionReason::EmptyComment)
    );
    assert!(normalize_event(context(ALL), comment(&"đ".repeat(500)), stamp()?).is_ok());
    Ok(())
}

#[test]
fn truncates_display_name_but_keeps_identity() -> TestResult {
    let mut inbound = comment("lighter");
    inbound.user = Some(user(&"Ä".repeat(200)));
    let normalized = normalize_event(context(ALL), inbound, stamp()?)?;
    let event_user = normalized.event.user().ok_or("user expected")?;
    assert_eq!(event_user.display_name.as_str().chars().count(), 128);
    assert_eq!(event_user.platform_user_id.as_str(), "UC-viewer-1");
    assert_eq!(normalized.adjustments, [Adjustment::DisplayNameTruncated]);
    Ok(())
}

#[test]
fn rejects_missing_or_empty_identity() -> TestResult {
    let mut no_id = comment("lighter");
    no_id.event_id = String::new();
    assert_eq!(
        normalize_event(context(ALL), no_id, stamp()?),
        Err(RejectionReason::InvalidEventId)
    );

    let mut no_user = comment("lighter");
    no_user.user = None;
    assert_eq!(
        normalize_event(context(ALL), no_user, stamp()?),
        Err(RejectionReason::MissingUser)
    );

    let mut empty_user_id = comment("lighter");
    empty_user_id.user = Some(InboundUser {
        platform_user_id: String::new(),
        ..user("Kyn")
    });
    assert_eq!(
        normalize_event(context(ALL), empty_user_id, stamp()?),
        Err(RejectionReason::InvalidUserId)
    );
    Ok(())
}

#[test]
fn drops_bad_optional_fields_instead_of_the_event() -> TestResult {
    let mut inbound = comment("lighter");
    inbound.user = Some(InboundUser {
        avatar_url: Some("http://example.com/a.png".to_owned()),
        ..user("Kyn")
    });
    inbound.platform_created_at = Some("2026-11-14T19:00:05+07:00".to_owned());
    let mut too_many = serde_json::Map::new();
    for index in 0..33 {
        too_many.insert(format!("key_{index}"), serde_json::Value::Bool(true));
    }
    inbound.extensions = Some(too_many);
    let normalized = normalize_event(context(ALL), inbound, stamp()?)?;
    assert_eq!(
        normalized.adjustments,
        [
            Adjustment::AvatarDropped,
            Adjustment::PlatformTimestampDropped,
            Adjustment::ExtensionsDropped
        ]
    );
    assert!(
        normalized
            .event
            .user()
            .and_then(|user| user.avatar_url.as_ref())
            .is_none()
    );
    assert!(normalized.event.platform_created_at().is_none());
    assert!(normalized.event.extensions().is_none());
    Ok(())
}

#[test]
fn ignores_avatar_when_capability_is_not_declared() -> TestResult {
    let mut inbound = comment("lighter");
    inbound.user = Some(InboundUser {
        avatar_url: Some("https://example.com/a.png".to_owned()),
        ..user("Kyn")
    });
    let normalized = normalize_event(
        context(ConnectorCapabilities {
            avatars: false,
            ..ALL
        }),
        inbound,
        stamp()?,
    )?;
    assert_eq!(normalized.adjustments, [Adjustment::AvatarDropped]);
    Ok(())
}

#[test]
fn rejects_event_types_outside_declared_capabilities() -> TestResult {
    let gift = InboundEvent {
        content: InboundContent::Gift {
            gift_id: "rose".to_owned(),
            gift_name: "Rose".to_owned(),
            gift_count: 1,
        },
        ..comment("x")
    };
    let comments_only = ConnectorCapabilities {
        comments: true,
        ..ConnectorCapabilities::default()
    };
    assert_eq!(
        normalize_event(context(comments_only), gift, stamp()?),
        Err(RejectionReason::UndeclaredCapability)
    );
    Ok(())
}

#[test]
fn validates_counts_and_truncates_gift_names() -> TestResult {
    let gift = |count: u64, name: &str| InboundEvent {
        content: InboundContent::Gift {
            gift_id: "rose".to_owned(),
            gift_name: name.to_owned(),
            gift_count: count,
        },
        ..comment("x")
    };
    assert_eq!(
        normalize_event(context(ALL), gift(0, "Rose"), stamp()?),
        Err(RejectionReason::CountOutOfRange)
    );
    assert_eq!(
        normalize_event(context(ALL), gift(1_000_001, "Rose"), stamp()?),
        Err(RejectionReason::CountOutOfRange)
    );
    let normalized = normalize_event(context(ALL), gift(5, &"R".repeat(300)), stamp()?)?;
    assert_eq!(normalized.adjustments, [Adjustment::GiftNameTruncated]);
    Ok(())
}

#[test]
fn connector_status_has_no_user_and_keeps_only_valid_error_codes() -> TestResult {
    let status = |error_code: &str, with_user: bool| InboundEvent {
        user: with_user.then(|| user("Kyn")),
        content: InboundContent::ConnectorStatus {
            status: ConnectorHealth::Reconnecting,
            error_code: Some(error_code.to_owned()),
        },
        ..comment("x")
    };
    let normalized = normalize_event(context(ALL), status("stream_closed", false), stamp()?)?;
    assert!(normalized.event.user().is_none());
    let normalized = normalize_event(
        context(ALL),
        status("Stream closed: token=abc", false),
        stamp()?,
    )?;
    assert_eq!(normalized.adjustments, [Adjustment::StatusErrorCodeDropped]);
    assert_eq!(
        normalize_event(context(ALL), status("stream_closed", true), stamp()?),
        Err(RejectionReason::UserNotAllowed)
    );
    Ok(())
}
