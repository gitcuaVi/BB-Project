//! Sole lifecycle owner. No SQL, UI, platform SDK or direct clock reads (03.01).

mod engine;
mod error;
mod event;
pub mod rounds;
mod snapshot;
mod types;

pub use engine::{SessionEngine, SessionStore};
pub use error::{EngineError, SessionError};
pub use event::{
    SessionCommand, SessionEvent, SessionEventKind, SessionOutcome, SessionTransition,
};
pub use snapshot::SessionSnapshot;
pub use types::{
    AbortReason, CommandId, GamePackId, PackVersion, PackageId, PinnedGamePack,
    PinnedGamePackRecord, SessionState, SessionTime,
};
