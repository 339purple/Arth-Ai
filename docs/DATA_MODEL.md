# Local data model

The first migration creates the complete application-owned schema so later model changes never own or invalidate user context.

| Table | Purpose |
|---|---|
| `conversations` | Chat identity, title, active model metadata, temporary-chat flag, timestamps |
| `messages` | Ordered role/content/status records and optional image ID/filename snapshots; cascade-deleted with a conversation |
| `attachments` | Local file identity, media type, size, content hash |
| `memories` | Editable facts, versioned 384-dimensional local embedding bytes, and indexing state |
| `documents` | Conversation-owned imported-file state, content hash, inclusion and chunk settings |
| `document_chunks` | Extracted text, source locator/ordinal, versioned BGE embedding bytes |
| `document_sources` | Ordered extracted source sections, cascade-deleted with the import |
| `models` | Local GGUF identity, canonical path, size, checksum, license/source metadata, capabilities, managed-file flag |
| `settings` | Small key/value preferences; secrets will use platform secure storage |
| `web_sources` | Answer provenance without copying browsing state into a model |
| `schema_migrations` | Idempotent migration ledger |

The database lives under Tauri's per-user application-data directory. SQLite WAL and foreign-key enforcement are enabled at every open. Temporary conversations are excluded from normal history and memory extraction; automatic temporary-data cleanup remains pending.

Migration 4 adds nullable `messages.image_id` and `messages.image_name` without
altering existing message text. Image associations are validated against the
conversation when a user message is inserted. The filename is historical
metadata: deleting the image removes its managed file, not that message's badge.
Migration 5 adds conversation ownership/inclusion/chunk settings to documents,
source locators and embedding-version keys to chunks, extracted source sections,
and `messages.citations` JSON snapshots. These snapshots contain only the exact
retrieved evidence supplied to the answer, not arbitrary model-authored metadata.
Document removal cascades to chunks/sections; conversation removal also removes
documents and messages/citation snapshots. Imported originals are never modified.
Interrupted `indexing` states become `pending` at native application startup.
