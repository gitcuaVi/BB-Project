//! Serves cached question images to the Overlay through the Local API.

use live_quiz_local_api::question_images::{QuestionImage, QuestionImageSource, QuestionImageType};
use live_quiz_persistence_sqlite::LocalDatabase;
use std::{error::Error, path::PathBuf};

/// Opens a connection per image: a question loads its image once, and the Engine keeps its own.
#[derive(Debug)]
pub(crate) struct SessionImages {
    pub(crate) database_path: PathBuf,
}

impl QuestionImageSource for SessionImages {
    fn load(&self, asset_id: &str) -> Result<Option<QuestionImage>, Box<dyn Error + Send + Sync>> {
        let Some(image) = LocalDatabase::open(&self.database_path)?.open_session_image(asset_id)?
        else {
            return Ok(None);
        };
        let image_type = QuestionImageType::from_media_type(&image.media_type)
            .ok_or("cached question image has an unsupported media type")?;
        Ok(Some(QuestionImage {
            image_type,
            bytes: image.content,
        }))
    }
}
