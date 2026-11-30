use crate::StudioRuntime;
pub use live_quiz_local_api::commands::{NativeRoundAction, NativeRoundCursor, NativeRoundStatus};
use live_quiz_local_api::commands::{NativeRoundControl, NativeSessionError};
use std::sync::Arc;
use tokio::sync::Semaphore;

#[derive(Debug)]
pub struct StudioRoundControls {
    worker: NativeRoundControl,
    slot: Arc<Semaphore>,
}

impl StudioRuntime {
    pub fn round_controls(&self) -> StudioRoundControls {
        StudioRoundControls {
            worker: self.round_control.clone(),
            slot: self.simulator_round_slot.clone(),
        }
    }
}

impl StudioRoundControls {
    pub async fn status(&self) -> Result<Option<NativeRoundStatus>, NativeSessionError> {
        let mut status = self.worker.status().await?;
        if self.slot.available_permits() == 0
            && let Some(status) = &mut status
        {
            status.actions.clear();
        }
        Ok(status)
    }

    pub async fn apply(
        &self,
        cursor: NativeRoundCursor,
        action: NativeRoundAction,
    ) -> Result<(), NativeSessionError> {
        let _permit = self
            .slot
            .try_acquire()
            .map_err(|_| NativeSessionError::Rejected("round_control_busy"))?;
        self.worker.apply(cursor, action).await
    }
}
