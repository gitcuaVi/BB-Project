//! Event Simulator (06): phát PlatformEvent giả vào Local API để phát triển/kiểm thử không cần
//! livestream thật. Simulator chỉ sinh và gửi event; Engine quyết định dedup, cửa sổ và điểm.
pub mod generator;
pub mod player;
pub mod rng;
pub mod run;
pub mod sink;
pub mod summary;
pub mod timeline;

pub use generator::{Burst, Scenario, ScenarioError, generate};
pub use player::Player;
pub use run::{Control, Pacing, parse_control, play};
pub use sink::{HttpSink, SinkError, TOKEN_ENV};
pub use summary::Summary;
pub use timeline::{FixtureError, TimedEvent, load_jsonl, to_jsonl};
