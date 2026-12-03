use super::{Memory, DIMENSION, MODEL_KEY};
use crate::{
    error::{AppError, AppResult},
    storage::Database,
};
use chrono::Utc;
use rusqlite::{params, OptionalExtension};
use uuid::Uuid;

fn row_memory(row: &rusqlite::Row<'_>) -> rusqlite::Result<Memory> {
    Ok(Memory {
        id: row.get(0)?,
        content: row.get(1)?,
        importance: row.get(2)?,
        category: row.get(3)?,
        source_conversation_id: row.get(4)?,
        created_at: row.get(5)?,
        updated_at: row.get(6)?,
        indexed: row.get(7)?,
    })
}

pub fn encode_vector(values: &[f32]) -> AppResult<Vec<u8>> {
    if values.len() != DIMENSION
        || values.iter().any(|v| !v.is_finite())
        || values.iter().all(|v| *v == 0.0)
    {
        return Err(AppError::Validation(
            "Invalid embedding dimensions or values".into(),
        ));
    }
    Ok(values.iter().flat_map(|v| v.to_le_bytes()).collect())
}

impl Database {
    pub fn memory_setting(&self, key: &str, fallback: bool) -> AppResult<bool> {
        Ok(self
            .connection()?
            .query_row("SELECT value FROM settings WHERE key=?1", [key], |r| {
                r.get::<_, String>(0)
            })
            .optional()?
            .map(|v| v == "true")
            .unwrap_or(fallback))
    }

    pub fn set_memory_settings(&self, enabled: bool, automatic: bool) -> AppResult<()> {
        let mut db = self.connection()?;
        let tx = db.transaction()?;
        for (key, value) in [("memory_enabled", enabled), ("memory_automatic", automatic)] {
            tx.execute("INSERT INTO settings VALUES (?1,?2) ON CONFLICT(key) DO UPDATE SET value=excluded.value", params![key,value.to_string()])?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn memory_allowed(&self, conversation: &str) -> AppResult<bool> {
        if !self.memory_setting("memory_enabled", false)? {
            return Ok(false);
        }
        Ok(self
            .connection()?
            .query_row(
                "SELECT temporary=0 AND memory_enabled=1 FROM conversations WHERE id=?1",
                [conversation],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or(false))
    }

    pub fn set_conversation_memory(&self, id: &str, enabled: bool) -> AppResult<()> {
        self.connection()?.execute(
            "UPDATE conversations SET memory_enabled=?1 WHERE id=?2",
            params![enabled, id],
        )?;
        Ok(())
    }

    pub fn list_memories(&self) -> AppResult<Vec<Memory>> {
        let db = self.connection()?;
        let mut stmt = db.prepare("SELECT id,content,importance,category,source_conversation_id,created_at,updated_at,(embedding IS NOT NULL AND embedding_model=?1 AND dimension=384) FROM memories ORDER BY updated_at DESC,rowid DESC LIMIT 2000")?;
        let rows = stmt.query_map([MODEL_KEY], row_memory)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn add_memory(
        &self,
        content: &str,
        importance: f32,
        category: &str,
        source: Option<&str>,
    ) -> AppResult<()> {
        let content = validate_content(content)?;
        if !importance.is_finite() || !(0.0..=1.0).contains(&importance) {
            return Err(AppError::Validation(
                "Importance must be between 0 and 1".into(),
            ));
        }
        if let Some(id) = source {
            if !self.memory_allowed(id)? {
                return Ok(());
            }
        }
        let db = self.connection()?;
        let exists: bool = db.query_row(
            "SELECT EXISTS(SELECT 1 FROM memories WHERE content=?1 COLLATE NOCASE)",
            [&content],
            |r| r.get(0),
        )?;
        if exists {
            return Ok(());
        }
        let count: i64 = db.query_row("SELECT count(*) FROM memories", [], |r| r.get(0))?;
        if count >= 2000 {
            return Err(AppError::Validation(
                "Memory is full (2,000 facts). Delete unused memories first.".into(),
            ));
        }
        let now = Utc::now().to_rfc3339();
        db.execute("INSERT INTO memories(id,content,importance,category,source_conversation_id,created_at,updated_at) VALUES (?1,?2,?3,?4,?5,?6,?6)", params![Uuid::new_v4().to_string(),content,importance,category,source,now])?;
        Ok(())
    }

    pub fn update_memory(&self, id: &str, content: &str) -> AppResult<()> {
        let content = validate_content(content)?;
        self.connection()?.execute("UPDATE memories SET content=?1,embedding=NULL,embedding_model=NULL,dimension=NULL,updated_at=?2 WHERE id=?3", params![content,Utc::now().to_rfc3339(),id])?;
        Ok(())
    }

    pub fn delete_memory(&self, id: &str) -> AppResult<()> {
        self.connection()?
            .execute("DELETE FROM memories WHERE id=?1", [id])?;
        Ok(())
    }

    pub fn clear_memories(&self) -> AppResult<()> {
        self.connection()?.execute("DELETE FROM memories", [])?;
        Ok(())
    }

    pub fn index_memory(&self, id: &str, content: &str, vector: &[f32]) -> AppResult<usize> {
        let bytes = encode_vector(vector)?;
        Ok(self.connection()?.execute("UPDATE memories SET embedding=?1,embedding_model=?2,dimension=?3 WHERE id=?4 AND content=?5", params![bytes,MODEL_KEY,DIMENSION,id,content])?)
    }

    pub fn search_memories(&self, vector: &[f32], limit: usize) -> AppResult<Vec<Memory>> {
        let bytes = encode_vector(vector)?;
        let db = self.connection()?;
        let mut stmt = db.prepare("SELECT id,content,importance,category,source_conversation_id,created_at,updated_at,1 FROM memories WHERE embedding_model=?1 AND dimension=384 AND length(embedding)=1536 AND (1.0-vec_distance_cosine(embedding,?2))>=0.5 ORDER BY (1.0-vec_distance_cosine(embedding,?2))*0.9+importance*0.1 DESC,updated_at DESC LIMIT ?3")?;
        let rows = stmt.query_map(params![MODEL_KEY, bytes, limit.min(8)], row_memory)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

fn validate_content(content: &str) -> AppResult<String> {
    let clean = content.trim();
    if clean.is_empty() || clean.chars().count() > 500 {
        return Err(AppError::Validation(
            "A memory must contain 1–500 characters".into(),
        ));
    }
    Ok(clean.into())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn vector(axis: usize) -> Vec<f32> {
        let mut v = vec![0.0; DIMENSION];
        v[axis] = 1.0;
        v
    }
    #[test]
    fn vector_retrieval_edit_delete_and_dimension_guards() {
        let db = Database::memory();
        db.add_memory("Atlas project", 0.9, "project", None)
            .unwrap();
        db.add_memory("Green tea", 0.8, "preference", None).unwrap();
        for item in db.list_memories().unwrap() {
            db.index_memory(
                &item.id,
                &item.content,
                &vector(usize::from(item.content == "Green tea")),
            )
            .unwrap();
        }
        let result = db.search_memories(&vector(0), 5).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(result[0].content, "Atlas project");
        db.update_memory(&result[0].id, "New project").unwrap();
        assert!(db.search_memories(&vector(0), 5).unwrap().is_empty());
        assert_eq!(
            db.index_memory(&result[0].id, "Atlas project", &vector(0))
                .unwrap(),
            0
        );
        assert!(db.search_memories(&[1.0], 5).is_err());
        assert!(encode_vector(&vec![f32::NAN; DIMENSION]).is_err());
        db.delete_memory(&result[0].id).unwrap();
        db.clear_memories().unwrap();
        assert!(db.list_memories().unwrap().is_empty());
    }
    #[test]
    fn privacy_controls_and_deduplication() {
        let db = Database::memory();
        let regular = db.create_conversation(false).unwrap();
        let temporary = db.create_conversation(true).unwrap();
        assert!(!db.memory_allowed(&regular.id).unwrap());
        db.set_memory_settings(true, true).unwrap();
        assert!(!db.memory_allowed(&temporary.id).unwrap());
        db.add_memory("secret temporary", 1.0, "fact", Some(&temporary.id))
            .unwrap();
        assert!(db.list_memories().unwrap().is_empty());
        db.add_memory("Atlas", 1.0, "fact", Some(&regular.id))
            .unwrap();
        db.add_memory("atlas", 1.0, "fact", Some(&regular.id))
            .unwrap();
        assert_eq!(db.list_memories().unwrap().len(), 1);
        db.set_conversation_memory(&regular.id, false).unwrap();
        assert!(!db.memory_allowed(&regular.id).unwrap());
    }
    #[test]
    fn memories_persist_across_restart_independent_of_conversations() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.db");
        {
            let db = Database::open(&path).unwrap();
            db.add_memory("Atlas", 1.0, "fact", None).unwrap();
        }
        assert_eq!(
            Database::open(&path).unwrap().list_memories().unwrap()[0].content,
            "Atlas"
        );
    }
}
