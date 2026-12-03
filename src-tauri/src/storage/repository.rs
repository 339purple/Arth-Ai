use crate::error::{AppError, AppResult};
use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::Serialize;
use std::{
    path::Path,
    sync::{Arc, Mutex},
};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub model_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub temporary: bool,
    pub memory_enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub id: String,
    pub conversation_id: String,
    pub role: String,
    pub content: String,
    pub reasoning: String,
    pub status: String,
    pub created_at: String,
    pub image_id: Option<String>,
    pub image_name: Option<String>,
    pub citations: Vec<crate::documents::Citation>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelSummary {
    pub id: String,
    pub name: String,
    pub path: String,
    pub quantization: Option<String>,
    pub size_bytes: u64,
    pub installed: bool,
    pub managed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: String,
    pub active_model_id: Option<String>,
    pub temperature: f32,
    pub max_tokens: u32,
    pub context_size: u32,
    pub system_prompt: String,
}

#[derive(Clone)]
pub struct Database(Arc<Mutex<Connection>>);

impl Database {
    pub fn open(path: &Path) -> AppResult<Self> {
        super::vectors::register();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut connection = Connection::open(path)?;
        connection.execute_batch(
            "PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;",
        )?;
        super::migrations::migrate(&mut connection)?;
        Ok(Self(Arc::new(Mutex::new(connection))))
    }

    #[cfg(test)]
    pub fn memory() -> Self {
        super::vectors::register();
        let mut connection = Connection::open_in_memory().unwrap();
        connection.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        super::migrations::migrate(&mut connection).unwrap();
        Self(Arc::new(Mutex::new(connection)))
    }

    pub(crate) fn connection(&self) -> AppResult<std::sync::MutexGuard<'_, Connection>> {
        self.0
            .lock()
            .map_err(|_| AppError::Internal("Database lock was poisoned".into()))
    }

    pub fn list_conversations(&self) -> AppResult<Vec<Conversation>> {
        let db = self.connection()?;
        let mut statement = db.prepare("SELECT id,title,model_id,created_at,updated_at,temporary,memory_enabled FROM conversations WHERE temporary=0 ORDER BY updated_at DESC")?;
        let rows = statement.query_map([], |row| {
            Ok(Conversation {
                id: row.get(0)?,
                title: row.get(1)?,
                model_id: row.get(2)?,
                created_at: row.get(3)?,
                updated_at: row.get(4)?,
                temporary: row.get::<_, i64>(5)? != 0,
                memory_enabled: row.get(6)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn create_conversation(&self, temporary: bool) -> AppResult<Conversation> {
        let timestamp = Utc::now().to_rfc3339();
        let conversation = Conversation {
            id: Uuid::new_v4().to_string(),
            title: "New conversation".into(),
            model_id: self.active_model_id()?,
            created_at: timestamp.clone(),
            updated_at: timestamp,
            temporary,
            memory_enabled: true,
        };
        self.connection()?.execute("INSERT INTO conversations(id,title,model_id,temporary,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6)", params![conversation.id, conversation.title, conversation.model_id, conversation.temporary, conversation.created_at, conversation.updated_at])?;
        Ok(conversation)
    }

    pub fn rename_conversation(&self, id: &str, title: &str) -> AppResult<()> {
        let clean = title.trim();
        if clean.is_empty() || clean.chars().count() > 120 {
            return Err(AppError::Validation(
                "Title must contain 1–120 characters".into(),
            ));
        }
        self.connection()?.execute(
            "UPDATE conversations SET title=?1,updated_at=?2 WHERE id=?3",
            params![clean, Utc::now().to_rfc3339(), id],
        )?;
        Ok(())
    }

    pub fn list_messages(&self, conversation_id: &str) -> AppResult<Vec<Message>> {
        let db = self.connection()?;
        let mut statement = db.prepare("SELECT id,conversation_id,role,content,status,created_at,image_id,image_name,citations,reasoning FROM messages WHERE conversation_id=?1 ORDER BY rowid")?;
        let rows = statement.query_map([conversation_id], |row| {
            Ok(Message {
                id: row.get(0)?,
                conversation_id: row.get(1)?,
                role: row.get(2)?,
                content: row.get(3)?,
                reasoning: row.get(9)?,
                status: row.get(4)?,
                created_at: row.get(5)?,
                image_id: row.get(6)?,
                image_name: row.get(7)?,
                citations: serde_json::from_str(&row.get::<_, String>(8)?).map_err(|e| {
                    rusqlite::Error::FromSqlConversionFailure(
                        8,
                        rusqlite::types::Type::Text,
                        Box::new(e),
                    )
                })?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn add_message(
        &self,
        conversation_id: &str,
        role: &str,
        content: &str,
        status: &str,
    ) -> AppResult<Message> {
        self.add_message_with_image(conversation_id, role, content, status, None)
    }

    pub fn add_message_with_image(
        &self,
        conversation_id: &str,
        role: &str,
        content: &str,
        status: &str,
        image_id: Option<&str>,
    ) -> AppResult<Message> {
        if !["user", "assistant", "system"].contains(&role) {
            return Err(AppError::Validation("Invalid message role".into()));
        }
        let mut connection = self.connection()?;
        let db = connection.transaction()?;
        let image_name = match image_id {
            Some(id) if role == "user" => Some(
                db.query_row(
                    "SELECT original_name FROM attachments WHERE id=?1 AND conversation_id=?2",
                    params![id, conversation_id],
                    |row| row.get::<_, String>(0),
                )
                .optional()?
                .ok_or_else(|| {
                    AppError::Validation("Image does not belong to this conversation".into())
                })?,
            ),
            Some(_) => {
                return Err(AppError::Validation(
                    "Images may only be associated with user messages".into(),
                ))
            }
            None => None,
        };
        let message = Message {
            id: Uuid::new_v4().to_string(),
            conversation_id: conversation_id.into(),
            role: role.into(),
            content: content.into(),
            reasoning: String::new(),
            status: status.into(),
            created_at: Utc::now().to_rfc3339(),
            image_id: image_id.map(str::to_owned),
            image_name,
            citations: vec![],
        };
        db.execute("INSERT INTO messages(id,conversation_id,role,content,status,created_at,image_id,image_name) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)", params![message.id,message.conversation_id,message.role,message.content,message.status,message.created_at,message.image_id,message.image_name])?;
        db.execute(
            "UPDATE conversations SET updated_at=?1 WHERE id=?2",
            params![message.created_at, conversation_id],
        )?;
        let count: i64 = db.query_row(
            "SELECT count(*) FROM messages WHERE conversation_id=?1 AND role='user'",
            [conversation_id],
            |row| row.get(0),
        )?;
        if role == "user" && count == 1 {
            let title: String = content.chars().take(52).collect();
            db.execute(
                "UPDATE conversations SET title=?1 WHERE id=?2 AND title='New conversation'",
                params![title, conversation_id],
            )?;
        }
        db.commit()?;
        Ok(message)
    }

    pub fn finish_message(&self, id: &str, content: &str, reasoning: &str) -> AppResult<()> {
        self.connection()?.execute(
            "UPDATE messages SET content=?1,reasoning=?2,status='complete' WHERE id=?3",
            params![content, reasoning, id],
        )?;
        Ok(())
    }

    pub fn delete_message(&self, id: &str) -> AppResult<()> {
        self.connection()?
            .execute("DELETE FROM messages WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn register_model(
        &self,
        canonical_path: &Path,
        size_bytes: u64,
    ) -> AppResult<ModelSummary> {
        let name = canonical_path
            .file_stem()
            .and_then(|value| value.to_str())
            .ok_or_else(|| AppError::Validation("Model filename is not valid Unicode".into()))?
            .to_string();
        let path = canonical_path.to_string_lossy().to_string();
        let id = format!("local-{}", Uuid::new_v4());
        let installed_at = Utc::now().to_rfc3339();
        let db = self.connection()?;
        db.execute("INSERT OR IGNORE INTO models(id,name,local_path,size_bytes,installed_at,managed) VALUES (?1,?2,?3,?4,?5,0)", params![id,name,path,size_bytes,installed_at])?;
        let result = db.query_row("SELECT id,name,local_path,quantization,size_bytes,managed FROM models WHERE local_path=?1", [path], |row| Ok(ModelSummary { id: row.get(0)?, name: row.get(1)?, path: row.get(2)?, quantization: row.get(3)?, size_bytes: row.get::<_,i64>(4)? as u64, installed: true, managed: row.get::<_,i64>(5)? != 0 }))?;
        Ok(result)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn register_catalog_model(
        &self,
        id: &str,
        name: &str,
        path: &Path,
        family: &str,
        parameters: &str,
        quantization: &str,
        size_bytes: u64,
        sha256: &str,
        capabilities: &[String],
        context_window: u32,
        license: &str,
        source_url: &str,
    ) -> AppResult<ModelSummary> {
        let path_string = path.to_string_lossy().to_string();
        self.connection()?.execute(
            "INSERT INTO models(id,name,local_path,family,parameters,quantization,size_bytes,sha256,capabilities,installed_at,managed,context_window,license,source_url) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,1,?11,?12,?13) ON CONFLICT(id) DO UPDATE SET name=excluded.name,local_path=excluded.local_path,size_bytes=excluded.size_bytes,sha256=excluded.sha256,installed_at=excluded.installed_at,managed=1",
            params![id,name,path_string,family,parameters,quantization,size_bytes,sha256,serde_json::to_string(capabilities).unwrap_or_else(|_| "[]".into()),Utc::now().to_rfc3339(),context_window,license,source_url],
        )?;
        Ok(ModelSummary {
            id: id.into(),
            name: name.into(),
            path: path_string,
            quantization: Some(quantization.into()),
            size_bytes,
            installed: true,
            managed: true,
        })
    }

    pub fn list_models(&self) -> AppResult<Vec<ModelSummary>> {
        let db = self.connection()?;
        let mut statement = db.prepare("SELECT id,name,local_path,quantization,size_bytes,managed FROM models ORDER BY installed_at DESC")?;
        let rows = statement.query_map([], |row| {
            let path: String = row.get(2)?;
            Ok(ModelSummary {
                id: row.get(0)?,
                name: row.get(1)?,
                path: path.clone(),
                quantization: row.get(3)?,
                size_bytes: row.get::<_, i64>(4)? as u64,
                installed: Path::new(&path).is_file(),
                managed: row.get::<_, i64>(5)? != 0,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn remove_model(&self, id: &str) -> AppResult<(String, bool)> {
        let db = self.connection()?;
        let record: (String, i64) = db
            .query_row(
                "SELECT local_path,managed FROM models WHERE id=?1",
                [id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?
            .ok_or_else(|| AppError::Validation("Model is not installed".into()))?;
        db.execute("DELETE FROM models WHERE id=?1", [id])?;
        db.execute(
            "DELETE FROM settings WHERE key='active_model_id' AND value=?1",
            [id],
        )?;
        Ok((record.0, record.1 != 0))
    }

    pub fn model_path(&self, id: &str) -> AppResult<String> {
        self.connection()?
            .query_row("SELECT local_path FROM models WHERE id=?1", [id], |row| {
                row.get(0)
            })
            .optional()?
            .ok_or_else(|| AppError::Validation("Selected model is not installed".into()))
    }

    pub fn active_model_id(&self) -> AppResult<Option<String>> {
        Ok(self
            .connection()?
            .query_row(
                "SELECT value FROM settings WHERE key='active_model_id'",
                [],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn set_active_model(&self, id: &str) -> AppResult<()> {
        self.model_path(id)?;
        let capabilities: String = self.connection()?.query_row(
            "SELECT capabilities FROM models WHERE id=?1",
            [id],
            |row| row.get(0),
        )?;
        let capabilities: Vec<String> = serde_json::from_str(&capabilities).unwrap_or_default();
        if !capabilities.iter().any(|value| value == "chat") {
            return Err(AppError::Validation(
                "This is a support model, not a chat model".into(),
            ));
        }
        self.connection()?.execute("INSERT INTO settings(key,value) VALUES ('active_model_id',?1) ON CONFLICT(key) DO UPDATE SET value=excluded.value", [id])?;
        Ok(())
    }

    pub fn settings(&self) -> AppResult<AppSettings> {
        let db = self.connection()?;
        let temperature: f32 = db
            .query_row(
                "SELECT value FROM settings WHERE key='temperature'",
                [],
                |r| r.get(0),
            )
            .optional()?
            .and_then(|v: String| v.parse().ok())
            .unwrap_or(0.7);
        let max_tokens: u32 = db
            .query_row(
                "SELECT value FROM settings WHERE key='max_tokens'",
                [],
                |r| r.get(0),
            )
            .optional()?
            .and_then(|v: String| v.parse().ok())
            .unwrap_or(1024);
        let context_size: u32 = db
            .query_row(
                "SELECT value FROM settings WHERE key='context_size'",
                [],
                |r| r.get(0),
            )
            .optional()?
            .and_then(|v: String| v.parse().ok())
            .unwrap_or(4096);
        let system_prompt: String = db.query_row("SELECT value FROM settings WHERE key='system_prompt'", [], |r| r.get(0)).optional()?.unwrap_or_else(|| "You are Arthai, a thoughtful and concise local AI assistant. User data is private and local.".into());
        let theme: String = db
            .query_row("SELECT value FROM settings WHERE key='theme'", [], |r| {
                r.get(0)
            })
            .optional()?
            .unwrap_or_else(|| "dark".into());
        // Reuse the held connection: calling active_model_id() here would try
        // to acquire the same non-reentrant mutex and deadlock every startup.
        let active_model_id = db
            .query_row(
                "SELECT value FROM settings WHERE key='active_model_id'",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(AppSettings {
            theme,
            active_model_id,
            temperature,
            max_tokens,
            context_size,
            system_prompt,
        })
    }

    pub fn set_settings(&self, key: &str, value: &str) -> AppResult<()> {
        self.connection()?.execute(
            "INSERT INTO settings(key,value) VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            rusqlite::params![key, value],
        )?;
        Ok(())
    }

    pub fn web_settings(&self) -> AppResult<crate::web::WebSettings> {
        let db = self.connection()?;
        let enabled: bool = db
            .query_row(
                "SELECT value FROM settings WHERE key='web_enabled'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .map(|v| v == "1" || v == "true")
            .unwrap_or(false);
        let max_pages: usize = db
            .query_row(
                "SELECT value FROM settings WHERE key='web_max_pages'",
                [],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .and_then(|v| v.parse().ok())
            .unwrap_or(4);
        Ok(crate::web::WebSettings { enabled, max_pages })
    }

    pub fn set_web_settings(&self, enabled: bool, max_pages: usize) -> AppResult<()> {
        let capped = max_pages.clamp(1, 8);
        self.set_settings("web_enabled", if enabled { "1" } else { "0" })?;
        self.set_settings("web_max_pages", &capped.to_string())?;
        Ok(())
    }

    pub fn save_web_sources(
        &self,
        conversation_id: &str,
        pages: &[crate::web::PageContent],
    ) -> AppResult<Vec<crate::web::WebSource>> {
        let db = self.connection()?;
        let mut sources = Vec::new();
        for (index, page) in pages.iter().enumerate() {
            let label = format!("[W{}]", index + 1);
            let id = uuid::Uuid::new_v4().to_string();
            let excerpt: String = page.text.chars().take(300).collect();
            db.execute(
                "INSERT INTO web_sources(id,conversation_id,title,url,excerpt,accessed_at) VALUES (?1,?2,?3,?4,?5,?6)",
                rusqlite::params![id, conversation_id, page.title, page.url, excerpt, chrono::Utc::now().to_rfc3339()],
            )?;
            sources.push(crate::web::WebSource {
                label,
                url: page.url.clone(),
                title: page.title.clone(),
                excerpt,
            });
        }
        Ok(sources)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn startup_settings_and_subsequent_db_calls_do_not_deadlock() {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let db = Database::memory();
            let defaults = db.settings().unwrap();
            assert_eq!(defaults.active_model_id, None);
            assert_eq!(defaults.context_size, 4096);
            db.set_settings("active_model_id", "test-model").unwrap();
            db.set_settings("temperature", "0.25").unwrap();
            let updated = db.settings().unwrap();
            assert_eq!(updated.active_model_id.as_deref(), Some("test-model"));
            assert_eq!(updated.temperature, 0.25);
            db.create_conversation(false).unwrap();
            sender.send(db.list_conversations().unwrap().len()).unwrap();
        });
        assert_eq!(
            receiver
                .recv_timeout(std::time::Duration::from_secs(3))
                .expect("Settings blocked the database (possible recursive mutex lock)"),
            1
        );
    }
    #[test]
    fn conversations_and_messages_round_trip() {
        let db = Database::memory();
        let conversation = db.create_conversation(false).unwrap();
        db.add_message(
            &conversation.id,
            "user",
            "A useful title from the first message",
            "complete",
        )
        .unwrap();
        assert_eq!(db.list_messages(&conversation.id).unwrap().len(), 1);
        assert!(db.list_conversations().unwrap()[0]
            .title
            .starts_with("A useful title"));
    }

    #[test]
    fn assistant_reasoning_survives_message_reload() {
        let db = Database::memory();
        let conversation = db.create_conversation(false).unwrap();
        let assistant = db.add_message(&conversation.id, "assistant", "", "streaming").unwrap();
        db.finish_message(&assistant.id, "Answer", "Consider the evidence.").unwrap();
        let saved = db.list_messages(&conversation.id).unwrap();
        assert_eq!(saved[0].content, "Answer");
        assert_eq!(saved[0].reasoning, "Consider the evidence.");
    }
}
