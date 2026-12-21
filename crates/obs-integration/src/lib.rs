//! OBS Integration (11): kết nối OBS WebSocket v5 trên loopback và giảm nhạc nền khi voice phát.
//! Không điều khiển game state, không start/stop stream hay recording.
mod auth;
mod client;
mod ducking;
mod error;

pub use auth::ObsPassword;
pub use client::{MAX_VOLUME_DB, MIN_VOLUME_DB, ObsClient, ObsEndpoint, ObsVersion};
pub use ducking::{AudioMixer, DuckError, DuckOutcome, Ducker, RestoreOutcome};
pub use error::ObsError;
