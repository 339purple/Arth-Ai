pub mod commands;
pub mod extraction;
mod repository;

use crate::{error::AppResult, inference::LlamaCppService, storage::Database};
use serde::Serialize;

pub const MODEL_ID: &str = "bge-small-en-v1.5-q8";
pub const MODEL_KEY: &str = "bge-small-en-v1.5:ec38e8da:cls:384:v1";
pub const DIMENSION: usize = 384;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub id: String,
    pub content: String,
    pub importance: f32,
    pub category: String,
    pub source_conversation_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub indexed: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryStatus {
    pub enabled: bool,
    pub automatic: bool,
    pub model_installed: bool,
    pub total: usize,
    pub indexed: usize,
}

#[derive(Clone)]
pub struct MemoryService {
    pub database: Database,
    pub engine: LlamaCppService,
}

impl MemoryService {
    pub fn status(&self) -> AppResult<MemoryStatus> {
        let items = self.database.list_memories()?;
        Ok(MemoryStatus {
            enabled: self.database.memory_setting("memory_enabled", false)?,
            automatic: self.database.memory_setting("memory_automatic", false)?,
            model_installed: self
                .database
                .model_path(MODEL_ID)
                .map(|p| std::path::Path::new(&p).is_file())
                .unwrap_or(false),
            total: items.len(),
            indexed: items.iter().filter(|m| m.indexed).count(),
        })
    }

    pub async fn index(&self) -> AppResult<usize> {
        if !self.database.memory_setting("memory_enabled", false)? {
            return Ok(0);
        }
        let path = self.database.model_path(MODEL_ID)?;
        let mut count = 0;
        for item in self
            .database
            .list_memories()?
            .into_iter()
            .filter(|m| !m.indexed)
        {
            if !self.database.memory_setting("memory_enabled", false)? {
                break;
            }
            let vector = self.engine.embed(&path, &item.content).await?;
            count += self
                .database
                .index_memory(&item.id, &item.content, &vector)?;
        }
        Ok(count)
    }

    pub async fn prepare_context(&self, conversation: &str, query: &str) -> AppResult<Vec<Memory>> {
        if !self.database.memory_allowed(conversation)? {
            return Ok(vec![]);
        }
        if self.database.memory_setting("memory_automatic", false)? {
            for fact in extraction::extract(query) {
                self.database.add_memory(
                    &fact.content,
                    fact.importance,
                    &fact.category,
                    Some(conversation),
                )?;
            }
        }
        if !self.status()?.model_installed || self.database.list_memories()?.is_empty() {
            return Ok(vec![]);
        }
        self.index().await?;
        let path = self.database.model_path(MODEL_ID)?;
        let input = format!(
            "Represent this sentence for searching relevant passages: {}",
            query.chars().take(900).collect::<String>()
        );
        let result = self.engine.embed(&path, &input).await;
        let vector = result?;
        if !self.database.memory_allowed(conversation)? {
            return Ok(vec![]);
        }
        self.database.search_memories(&vector, 5)
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[tokio::test]
    #[ignore = "requires a verified llama.cpp runtime and BGE GGUF fixture"]
    async fn real_local_embeddings_retrieve_a_fact_in_a_new_conversation() {
        let root = std::path::PathBuf::from(
            std::env::var("ARTHAI_TEST_RESOURCE_ROOT").expect("runtime root"),
        );
        let path = std::path::PathBuf::from(
            std::env::var("ARTHAI_TEST_EMBEDDING_MODEL").expect("embedding fixture"),
        );
        let data = std::fs::read(&path).unwrap();
        assert_eq!(
            hex::encode(Sha256::digest(&data)),
            "ec38e8da142596baa913124ae50550de284b6916bf59577ef2f0cb9660c2f514"
        );
        drop(data);
        let db = Database::memory();
        let engine = LlamaCppService::new(root);
        let service = MemoryService {
            database: db.clone(),
            engine: engine.clone(),
        };
        db.register_catalog_model(
            MODEL_ID,
            "BGE test",
            &path,
            "BGE",
            "33M",
            "Q8_0",
            36_806_944,
            "ec38e8da142596baa913124ae50550de284b6916bf59577ef2f0cb9660c2f514",
            &["embedding".into()],
            512,
            "MIT",
            "https://huggingface.co/ChristianAzinn/bge-small-en-v1.5-gguf",
        )
        .unwrap();
        assert!(db.set_active_model(MODEL_ID).is_err());
        db.set_memory_settings(true, true).unwrap();
        let first = db.create_conversation(false).unwrap();
        let result = service
            .prepare_context(&first.id, "My project is called Atlas.")
            .await;
        if let Err(error) = &result {
            engine.unload().await;
            panic!("{error}");
        }
        let second = db.create_conversation(false).unwrap();
        let found = service
            .prepare_context(&second.id, "What is my project called?")
            .await;
        engine.unload().await;
        assert!(found.unwrap().iter().any(|m| m.content.contains("Atlas")));
        assert!(db.list_memories().unwrap().iter().all(|m| m.indexed));
    }
}
