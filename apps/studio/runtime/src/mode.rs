use std::path::{Path, PathBuf};

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum StudioMode {
    #[default]
    Live,
    Simulator,
}

impl StudioMode {
    /// Select the profile before opening, writing or advertising any local runtime data.
    pub fn data_dir(self, root: &Path) -> PathBuf {
        match self {
            Self::Live => root.to_owned(),
            Self::Simulator => root.join("simulator"),
        }
    }

    pub fn is_simulator(self) -> bool {
        self == Self::Simulator
    }
}
