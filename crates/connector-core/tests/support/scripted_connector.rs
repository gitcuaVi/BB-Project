//! Deterministic connector with an optional transport failure between pages.
use live_quiz_connector_core::{
    ConnectorCapabilities, ConnectorError, ConnectorErrorCode, ConnectorHealth, InboundBatch,
    InboundContent, InboundEvent, InboundUser, LiveReference, PlatformConnector, ResumeCursor,
};
use live_quiz_domain::Platform;

pub const COMMENTS_WITH_RESUME: ConnectorCapabilities = ConnectorCapabilities {
    comments: true,
    gifts: false,
    like_batches: false,
    follows: false,
    shares: false,
    joins: false,
    subscriptions: false,
    avatars: false,
    platform_timestamps: true,
    resume: true,
};

pub fn comment(id: &str, user: &str, text: &str) -> InboundEvent {
    InboundEvent {
        event_id: id.to_owned(),
        room_id: "room-1".to_owned(),
        user: Some(InboundUser {
            platform_user_id: user.to_owned(),
            display_name: user.to_owned(),
            avatar_url: None,
        }),
        content: InboundContent::Comment {
            text: text.to_owned(),
        },
        platform_created_at: None,
        extensions: None,
    }
}

/// Phát lại các trang đã ghi; cursor là chỉ số trang kế tiếp. Có thể ngắt kết nối sau `fail_after` lô.
pub struct ScriptedConnector {
    pages: Vec<Vec<InboundEvent>>,
    position: usize,
    fail_after: Option<usize>,
    delivered: usize,
    health: ConnectorHealth,
}

impl ScriptedConnector {
    pub fn new(pages: Vec<Vec<InboundEvent>>, fail_after: Option<usize>) -> Self {
        Self {
            pages,
            position: 0,
            fail_after,
            delivered: 0,
            health: ConnectorHealth::Disconnected,
        }
    }
}

impl PlatformConnector for ScriptedConnector {
    fn platform(&self) -> Platform {
        Platform::Simulator
    }

    fn capabilities(&self) -> ConnectorCapabilities {
        COMMENTS_WITH_RESUME
    }

    fn health(&self) -> ConnectorHealth {
        self.health
    }

    async fn connect(
        &mut self,
        _live: &LiveReference,
        resume_from: Option<&ResumeCursor>,
    ) -> Result<(), ConnectorError> {
        self.position = match resume_from {
            Some(cursor) => cursor
                .as_str()
                .parse()
                .map_err(|_| ConnectorError::new(ConnectorErrorCode::PayloadInvalid))?,
            None => 0,
        };
        self.health = ConnectorHealth::Connected;
        Ok(())
    }

    async fn next_batch(&mut self) -> Result<InboundBatch, ConnectorError> {
        if self.fail_after == Some(self.delivered) {
            self.fail_after = None;
            self.health = ConnectorHealth::Reconnecting;
            return Err(ConnectorError::new(ConnectorErrorCode::StreamClosed));
        }
        let events = self.pages.get(self.position).cloned().unwrap_or_default();
        self.position += 1;
        self.delivered += 1;
        let cursor = ResumeCursor::new(self.position.to_string())
            .map_err(|_| ConnectorError::new(ConnectorErrorCode::Internal))?;
        Ok(InboundBatch {
            events,
            cursor: Some(cursor),
        })
    }

    async fn disconnect(&mut self) {
        self.health = ConnectorHealth::Disconnected;
    }
}
