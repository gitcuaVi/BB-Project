//! Session/round owner and bounded event ingress. No SQL, UI, platform SDK or direct clock reads.

mod engine;
mod error;
mod event;
pub mod idempotency;
pub mod ingestion;
pub mod recovery;
pub mod rounds;
mod snapshot;
mod types;

pub use engine::{SessionEngine, SessionStore};
pub use error::{EngineError, SessionError};
pub use event::{
    SessionCommand, SessionEvent, SessionEventKind, SessionOutcome, SessionTransition,
};
pub use snapshot::{SessionSnapshot, SessionView};
pub use types::{
    AbortReason, CommandId, GamePackId, MAX_PACK_TITLE_CHARS, PackVersion, PackageId,
    PinnedGamePack, PinnedGamePackRecord, SessionState, SessionTime,
};
