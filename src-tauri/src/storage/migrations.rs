use rusqlite::Connection;

pub fn migrate(connection: &mut Connection) -> rusqlite::Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(
        r#"
        CREATE TABLE IF NOT EXISTS schema_migrations (
          version INTEGER PRIMARY KEY,
          applied_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS conversations (
          id TEXT PRIMARY KEY,
          title TEXT NOT NULL,
          model_id TEXT,
          temporary INTEGER NOT NULL DEFAULT 0,
          created_at TEXT NOT NULL,
          updated_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS messages (
          id TEXT PRIMARY KEY,
          conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
          role TEXT NOT NULL CHECK(role IN ('system','user','assistant')),
          content TEXT NOT NULL,
          status TEXT NOT NULL DEFAULT 'complete',
          created_at TEXT NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_messages_conversation_created
          ON messages(conversation_id, created_at);
        CREATE TABLE IF NOT EXISTS attachments (
          id TEXT PRIMARY KEY, conversation_id TEXT NOT NULL, message_id TEXT,
          original_name TEXT NOT NULL, local_path TEXT NOT NULL, media_type TEXT NOT NULL,
          size_bytes INTEGER NOT NULL, sha256 TEXT NOT NULL, created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS memories (
          id TEXT PRIMARY KEY, content TEXT NOT NULL, importance REAL NOT NULL,
          embedding BLOB, source_conversation_id TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS documents (
          id TEXT PRIMARY KEY, name TEXT NOT NULL, local_path TEXT NOT NULL, media_type TEXT NOT NULL,
          status TEXT NOT NULL, sha256 TEXT NOT NULL, created_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS document_chunks (
          id TEXT PRIMARY KEY, document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
          content TEXT NOT NULL, page INTEGER, ordinal INTEGER NOT NULL, embedding BLOB
        );
        CREATE TABLE IF NOT EXISTS models (
          id TEXT PRIMARY KEY, name TEXT NOT NULL, local_path TEXT NOT NULL UNIQUE,
          family TEXT, parameters TEXT, quantization TEXT, size_bytes INTEGER NOT NULL,
          sha256 TEXT, capabilities TEXT NOT NULL DEFAULT '["chat"]', installed_at TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS settings (key TEXT PRIMARY KEY, value TEXT NOT NULL);
        CREATE TABLE IF NOT EXISTS web_sources (
          id TEXT PRIMARY KEY, conversation_id TEXT NOT NULL, message_id TEXT,
          title TEXT NOT NULL, url TEXT NOT NULL, excerpt TEXT, accessed_at TEXT NOT NULL
        );
        INSERT OR IGNORE INTO schema_migrations(version, applied_at)
          VALUES (1, strftime('%Y-%m-%dT%H:%M:%fZ','now'));
        "#,
    )?;
    let version_two_exists: i64 = transaction.query_row(
        "SELECT count(*) FROM schema_migrations WHERE version=2",
        [],
        |row| row.get(0),
    )?;
    if version_two_exists == 0 {
        transaction.execute_batch(
            r#"
            ALTER TABLE models ADD COLUMN managed INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE models ADD COLUMN context_window INTEGER;
            ALTER TABLE models ADD COLUMN license TEXT;
            ALTER TABLE models ADD COLUMN source_url TEXT;
            INSERT INTO schema_migrations(version, applied_at)
              VALUES (2, strftime('%Y-%m-%dT%H:%M:%fZ','now'));
            "#,
        )?;
    }
    let memory_exists: i64 = transaction.query_row(
        "SELECT count(*) FROM schema_migrations WHERE version=3",
        [],
        |row| row.get(0),
    )?;
    if memory_exists == 0 {
        transaction.execute_batch(
            r#"
            ALTER TABLE conversations ADD COLUMN memory_enabled INTEGER NOT NULL DEFAULT 1;
            ALTER TABLE memories ADD COLUMN embedding_model TEXT;
            ALTER TABLE memories ADD COLUMN dimension INTEGER;
            ALTER TABLE memories ADD COLUMN category TEXT NOT NULL DEFAULT 'fact';
            CREATE INDEX idx_memories_embedding_model ON memories(embedding_model,dimension);
            INSERT INTO schema_migrations VALUES (3,strftime('%Y-%m-%dT%H:%M:%fZ','now'));
        "#,
        )?;
    }
    let visual_history_exists: i64 = transaction.query_row(
        "SELECT count(*) FROM schema_migrations WHERE version=4",
        [],
        |row| row.get(0),
    )?;
    if visual_history_exists == 0 {
        transaction.execute_batch("ALTER TABLE messages ADD COLUMN image_id TEXT; ALTER TABLE messages ADD COLUMN image_name TEXT; INSERT INTO schema_migrations VALUES (4,strftime('%Y-%m-%dT%H:%M:%fZ','now'));")?;
    }
    let documents_exist: i64 = transaction.query_row(
        "SELECT count(*) FROM schema_migrations WHERE version=5",
        [],
        |row| row.get(0),
    )?;
    if documents_exist == 0 {
        transaction.execute_batch(r#"
            ALTER TABLE documents ADD COLUMN conversation_id TEXT REFERENCES conversations(id) ON DELETE CASCADE;
            ALTER TABLE documents ADD COLUMN enabled INTEGER NOT NULL DEFAULT 1;
            ALTER TABLE documents ADD COLUMN size_bytes INTEGER NOT NULL DEFAULT 0;
            ALTER TABLE documents ADD COLUMN chunk_bytes INTEGER NOT NULL DEFAULT 448;
            ALTER TABLE documents ADD COLUMN overlap_bytes INTEGER NOT NULL DEFAULT 64;
            ALTER TABLE document_chunks ADD COLUMN locator TEXT NOT NULL DEFAULT '';
            ALTER TABLE document_chunks ADD COLUMN embedding_model TEXT;
            CREATE INDEX idx_documents_conversation ON documents(conversation_id);
            CREATE INDEX idx_document_chunks_document ON document_chunks(document_id,ordinal);
            CREATE TABLE document_sources (
                document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
                section INTEGER NOT NULL, locator TEXT NOT NULL, content TEXT NOT NULL,
                PRIMARY KEY(document_id,section)
            );
            ALTER TABLE messages ADD COLUMN citations TEXT NOT NULL DEFAULT '[]';
            INSERT INTO schema_migrations VALUES (5,strftime('%Y-%m-%dT%H:%M:%fZ','now'));
        "#)?;
    }
    let reasoning_exists: i64 = transaction.query_row(
        "SELECT count(*) FROM schema_migrations WHERE version=6",
        [],
        |row| row.get(0),
    )?;
    if reasoning_exists == 0 {
        transaction.execute_batch("ALTER TABLE messages ADD COLUMN reasoning TEXT NOT NULL DEFAULT ''; INSERT INTO schema_migrations VALUES (6,strftime('%Y-%m-%dT%H:%M:%fZ','now'));")?;
    }
    transaction.commit()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn migration_is_idempotent_and_creates_core_tables() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db).unwrap();
        migrate(&mut db).unwrap();
        let count: i64 = db
            .query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table' AND name='messages'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1);
    }
}
