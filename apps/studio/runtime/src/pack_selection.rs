//! Apply a persisted pack selection to Studio preflight.

use crate::{StudioRuntime, preflight::CheckStatus};
use live_quiz_persistence_sqlite::LocalDatabase;
pub use live_quiz_persistence_sqlite::{
    PersistenceError,
    pack_selection::{InstalledPackPage, PackSummary},
};

impl StudioRuntime {
    /// Run on a blocking thread. The page and selection use one read snapshot.
    pub fn pack_picker_page(
        &mut self,
        after: Option<&str>,
    ) -> Result<InstalledPackPage, PersistenceError> {
        let page = LocalDatabase::open(&self.database_path)?.installed_pack_page(after)?;
        self.set_pack_readiness(page.selected.is_some());
        Ok(page)
    }

    /// Run on a blocking thread. An unavailable target leaves a different valid selection in place.
    pub fn select_pack(&mut self, package_id: &str) -> Result<PackSummary, PersistenceError> {
        let mut database = LocalDatabase::open(&self.database_path)?;
        let result = database.select_installed_pack(package_id);
        let current = database.selected_pack()?;
        self.set_pack_readiness(current.is_some());
        let selected = result?;
        current
            .filter(|pack| pack.package_id == selected.package_id)
            .ok_or(PersistenceError::GamePackUnavailable)
    }

    /// Run on a blocking thread before presenting preflight after catalog changes.
    pub fn refresh_pack_check(&mut self) -> Result<(), PersistenceError> {
        let current =
            LocalDatabase::open(&self.database_path).and_then(|database| database.selected_pack());
        self.set_pack_readiness(current.as_ref().is_ok_and(Option::is_some));
        current.map(|_| ())
    }

    fn set_pack_readiness(&mut self, has_selected_pack: bool) {
        let mut report = self.preflight();
        report.game_pack = if has_selected_pack {
            CheckStatus::Passed
        } else {
            CheckStatus::Blocker
        };
        self.update_preflight(report);
    }
}
