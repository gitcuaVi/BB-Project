//! Bảng xếp hạng: dòng theo contract `leaderboard_entry`, aggregate theo phiên với tie-break đã khóa,
//! top N theo contract `leaderboard` và snapshot/restore cho recovery.

mod board;
mod entry;
mod snapshot;
mod view;

pub use board::{JoinOrder, Leaderboard, LeaderboardError, RoundApplication};
pub use entry::{LeaderboardEntry, ParticipantStanding, Rank, TotalResponseTimeMs};
pub use snapshot::{
    LEADERBOARD_SNAPSHOT_VERSION, LeaderboardSnapshot, ParticipantSnapshot, PreviousRankSnapshot,
};
pub use view::{LeaderboardView, MAX_LEADERBOARD_ENTRIES};
