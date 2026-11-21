//! Voice Runtime (10): tạo announcement và audio cho kết quả vòng do Engine/Domain đã quyết định.
//! Không chấm điểm, không xác định người thắng, không chặn Game Engine.
pub mod template;
pub mod username;

pub use template::{
    Announcement, AnnouncementKind, MAX_ANNOUNCEMENT_CHARS, TEMPLATE_VERSION, announce,
};
pub use username::{MAX_SPOKEN_GRAPHEMES, MAX_SPOKEN_WORDS, SpokenName, spoken_name};
