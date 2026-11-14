//! Capability flags: không giả định mọi nền tảng đều có quà tặng, avatar hay timestamp.

use crate::content::EventType;

/// Những gì một connector thật sự cung cấp. `connector_status` luôn được hỗ trợ.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct ConnectorCapabilities {
    pub comments: bool,
    pub gifts: bool,
    pub like_batches: bool,
    pub follows: bool,
    pub shares: bool,
    pub joins: bool,
    pub subscriptions: bool,
    /// Có `avatar_url` của người gửi.
    pub avatars: bool,
    /// Có `platform_created_at`.
    pub platform_timestamps: bool,
    /// Có cursor/token để resume sau reconnect mà không mất event.
    pub resume: bool,
}

impl ConnectorCapabilities {
    pub fn supports(self, event_type: EventType) -> bool {
        match event_type {
            EventType::Comment => self.comments,
            EventType::Gift => self.gifts,
            EventType::LikeBatch => self.like_batches,
            EventType::Follow => self.follows,
            EventType::Share => self.shares,
            EventType::Join => self.joins,
            EventType::Subscription => self.subscriptions,
            EventType::ConnectorStatus => true,
        }
    }

    /// Có thể dùng cho game đố vui: bắt buộc nhận được comment.
    pub fn can_run_quiz(self) -> bool {
        self.comments
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn connector_status_is_always_supported() {
        assert!(ConnectorCapabilities::default().supports(EventType::ConnectorStatus));
        assert!(!ConnectorCapabilities::default().supports(EventType::Gift));
    }

    #[test]
    fn quiz_requires_comments() {
        let gifts_only = ConnectorCapabilities {
            gifts: true,
            ..ConnectorCapabilities::default()
        };
        assert!(!gifts_only.can_run_quiz());
        assert!(
            ConnectorCapabilities {
                comments: true,
                ..gifts_only
            }
            .can_run_quiz()
        );
    }
}
