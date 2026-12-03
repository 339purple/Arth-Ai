use crate::{
    error::{AppError, AppResult},
    storage::Database,
};
use chrono::Utc;
use rusqlite::params;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
};
use uuid::Uuid;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImageAttachment {
    pub id: String,
    pub conversation_id: String,
    pub original_name: String,
    pub media_type: String,
    pub size_bytes: u64,
    pub created_at: String,
}

#[derive(Clone)]
pub struct AttachmentService {
    database: Database,
    root: PathBuf,
}

impl AttachmentService {
    pub fn delete_conversation(&self, conversation: &str) -> AppResult<()> {
        let mut db = self.database.connection()?;
        let ids = {
            let mut query = db.prepare("SELECT id FROM attachments WHERE conversation_id=?1")?;
            let rows = query.query_map([conversation], |r| r.get::<_, String>(0))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        // Keep the database lock through filesystem cleanup so a concurrent
        // import cannot insert an orphan between enumeration and deletion.
        for id in ids {
            match std::fs::remove_file(self.owned_path(&id)?) {
                Ok(()) => (),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.into()),
            }
        }
        let tx = db.transaction()?;
        tx.execute(
            "DELETE FROM attachments WHERE conversation_id=?1",
            [conversation],
        )?;
        tx.execute("DELETE FROM conversations WHERE id=?1", [conversation])?;
        tx.commit()?;
        Ok(())
    }
    pub fn new(database: Database, root: PathBuf) -> Self {
        Self { database, root }
    }

    pub fn import(&self, conversation: &str, source: &Path) -> AppResult<ImageAttachment> {
        // Read once through a bounded stream: a changing source cannot bypass the limit.
        let mut file = std::fs::File::open(source)?;
        if !file.metadata()?.is_file() {
            return Err(AppError::Validation("Choose a regular image file".into()));
        }
        let mut bytes = Vec::new();
        (&mut file)
            .take(20 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        let media_type = media_type(&bytes)?;
        let db = self.database.connection()?;
        let exists: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM conversations WHERE id=?1)",
            [conversation],
            |r| r.get(0),
        )?;
        if !exists {
            return Err(AppError::Validation("Conversation does not exist".into()));
        }
        let count: i64 = db.query_row(
            "SELECT count(*) FROM attachments WHERE conversation_id=?1",
            [conversation],
            |r| r.get(0),
        )?;
        if count >= 20 {
            return Err(AppError::Validation(
                "This conversation already has 20 images. Remove an image first.".into(),
            ));
        }
        let attachment = ImageAttachment {
            id: Uuid::new_v4().to_string(),
            conversation_id: conversation.into(),
            original_name: source
                .file_name()
                .and_then(|v| v.to_str())
                .unwrap_or("Image")
                .chars()
                .take(200)
                .collect(),
            media_type: media_type.into(),
            size_bytes: bytes.len() as u64,
            created_at: Utc::now().to_rfc3339(),
        };
        std::fs::create_dir_all(&self.root)?;
        let path = self.root.join(format!("{}.image", attachment.id));
        let mut output = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        let save = (|| -> AppResult<()> {
            output.write_all(&bytes)?;
            output.sync_all()?;
            drop(output);
            db.execute("INSERT INTO attachments(id,conversation_id,original_name,local_path,media_type,size_bytes,sha256,created_at) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)", params![attachment.id,conversation,attachment.original_name,path.to_string_lossy(),attachment.media_type,attachment.size_bytes,hex::encode(Sha256::digest(&bytes)),attachment.created_at])?;
            Ok(())
        })();
        if let Err(error) = save {
            let _ = std::fs::remove_file(&path);
            return Err(error);
        }
        Ok(attachment)
    }

    pub fn list(&self, conversation: &str) -> AppResult<Vec<ImageAttachment>> {
        let db = self.database.connection()?;
        let mut statement = db.prepare("SELECT id,conversation_id,original_name,media_type,size_bytes,created_at FROM attachments WHERE conversation_id=?1 ORDER BY rowid")?;
        let rows = statement.query_map([conversation], |r| {
            Ok(ImageAttachment {
                id: r.get(0)?,
                conversation_id: r.get(1)?,
                original_name: r.get(2)?,
                media_type: r.get(3)?,
                size_bytes: r.get(4)?,
                created_at: r.get(5)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    fn owned_path(&self, id: &str) -> AppResult<PathBuf> {
        let uuid = Uuid::parse_str(id)
            .map_err(|_| AppError::Validation("Invalid image identifier".into()))?;
        let path = self.root.join(format!("{uuid}.image"));
        if path.exists() {
            let canonical = path.canonicalize()?;
            if canonical.parent() != Some(self.root.canonicalize()?.as_path()) {
                return Err(AppError::Validation(
                    "Image path is outside local attachment storage".into(),
                ));
            }
        }
        Ok(path)
    }

    pub fn image_path(&self, conversation: &str, id: &str) -> AppResult<PathBuf> {
        let expected: String = self.database.connection()?.query_row(
            "SELECT sha256 FROM attachments WHERE id=?1 AND conversation_id=?2",
            params![id, conversation],
            |r| r.get(0),
        )?;
        let path = self.owned_path(id)?;
        let mut bytes = Vec::new();
        std::fs::File::open(&path)?
            .take(20 * 1024 * 1024 + 1)
            .read_to_end(&mut bytes)?;
        media_type(&bytes)?;
        if hex::encode(Sha256::digest(&bytes)) != expected {
            return Err(AppError::Validation(
                "The stored image has changed or is damaged. Attach it again.".into(),
            ));
        }
        Ok(path)
    }

    pub fn remove(&self, conversation: &str, id: &str) -> AppResult<()> {
        let db = self.database.connection()?;
        let exists: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM attachments WHERE id=?1 AND conversation_id=?2)",
            params![id, conversation],
            |r| r.get(0),
        )?;
        if !exists {
            return Err(AppError::Validation(
                "Image does not belong to this conversation".into(),
            ));
        }
        let path = self.owned_path(id)?;
        match std::fs::remove_file(path) {
            Ok(()) => (),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
            Err(e) => return Err(e.into()),
        }
        db.execute(
            "DELETE FROM attachments WHERE id=?1 AND conversation_id=?2",
            params![id, conversation],
        )?;
        Ok(())
    }
}

fn media_type(bytes: &[u8]) -> AppResult<&'static str> {
    if !(12..=20 * 1024 * 1024).contains(&bytes.len()) {
        return Err(AppError::Validation(
            "Choose a PNG or JPEG image under 20 MB".into(),
        ));
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok("image/png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Ok("image/jpeg")
    } else {
        Err(AppError::Validation(
            "Only PNG and JPEG image contents are accepted".into(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn images_persist_and_are_scoped_and_tamper_checked() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open(&dir.path().join("test.db")).unwrap();
        let first = db.create_conversation(false).unwrap();
        let second = db.create_conversation(false).unwrap();
        let source = dir.path().join("original.png");
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend_from_slice(&[0; 20]);
        std::fs::write(&source, &bytes).unwrap();
        let root = dir.path().join("attachments");
        let service = AttachmentService::new(db.clone(), root.clone());
        let image = service.import(&first.id, &source).unwrap();
        let message = db
            .add_message_with_image(
                &first.id,
                "user",
                "Read the text",
                "complete",
                Some(&image.id),
            )
            .unwrap();
        assert_eq!(message.image_name.as_deref(), Some("original.png"));
        assert!(db
            .add_message_with_image(
                &second.id,
                "user",
                "Wrong conversation",
                "complete",
                Some(&image.id)
            )
            .is_err());
        assert!(db.list_messages(&second.id).unwrap().is_empty());
        assert!(db
            .add_message_with_image(
                &first.id,
                "assistant",
                "Wrong role",
                "complete",
                Some(&image.id)
            )
            .is_err());
        let history = Database::open(&dir.path().join("test.db"))
            .unwrap()
            .list_messages(&first.id)
            .unwrap();
        assert_eq!(history[0].image_id.as_deref(), Some(image.id.as_str()));
        assert_eq!(history[0].image_name.as_deref(), Some("original.png"));
        let reopened =
            AttachmentService::new(Database::open(&dir.path().join("test.db")).unwrap(), root);
        assert_eq!(reopened.list(&first.id).unwrap().len(), 1);
        assert!(service.image_path(&second.id, &image.id).is_err());
        assert!(service.remove(&second.id, &image.id).is_err());
        let stored = service.image_path(&first.id, &image.id).unwrap();
        std::fs::write(&stored, b"tampered image data").unwrap();
        assert!(service.image_path(&first.id, &image.id).is_err());
        service.remove(&first.id, &image.id).unwrap();
        assert_eq!(
            db.list_messages(&first.id).unwrap()[0]
                .image_name
                .as_deref(),
            Some("original.png")
        );
        assert!(source.exists());
        assert!(!stored.exists());
    }
    #[test]
    fn rejects_disguised_files_and_unknown_conversations() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("pretend.jpg");
        std::fs::write(&source, b"not really an image").unwrap();
        let service = AttachmentService::new(Database::memory(), dir.path().join("attachments"));
        assert!(service.import("missing", &source).is_err());
        assert!(service.owned_path("../../anything").is_err());
        assert!(!dir.path().join("attachments").exists());
    }

    #[test]
    fn conversation_cleanup_removes_only_owned_copies() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::memory();
        let chat = db.create_conversation(false).unwrap();
        let source = dir.path().join("image.jpg");
        let mut bytes = vec![0xff, 0xd8, 0xff];
        bytes.extend_from_slice(&[0; 20]);
        std::fs::write(&source, bytes).unwrap();
        let service = AttachmentService::new(db.clone(), dir.path().join("owned"));
        let image = service.import(&chat.id, &source).unwrap();
        let stored = service.image_path(&chat.id, &image.id).unwrap();
        service.delete_conversation(&chat.id).unwrap();
        assert!(db.list_conversations().unwrap().is_empty());
        assert!(service.list(&chat.id).unwrap().is_empty());
        assert!(!stored.exists());
        assert!(source.exists());
    }
}
