# Local documents and RAG — Phase 5

## Using documents

1. Open the paperclip **Conversation attachments** panel.
2. Choose **Add document**, or drop one file with the panel open. Imports accept
   PDF, DOCX, UTF-8 TXT/Markdown/CSV and the source-code extensions in the picker.
   Images use the separate OpenCV/PaddleOCR/Qwen3-VL panel.
3. Optionally adjust chunk size (64–480 UTF-8 bytes) and overlap (0–half the size)
   before importing. Defaults are 448/64, bounded for BGE's 512-token encoder.
4. If needed, explicitly download the pinned BGE embedding model (~35 MiB).
   Documents do not require enabling personal memory. Nothing downloads on import.
5. Click **Index locally**. Counts show completed chunks. **Pause** preserves
   completed vectors; **Resume indexing** processes only missing/version-mismatched
   vectors. After an interrupted application run, indexing becomes resumable.
6. Leave documents checked to search them on each chat question. Uncheck to exclude
   them. Included but incomplete indexes block document chat rather than silently
   returning an answer without those documents.
7. Answers receive numbered evidence references. Click a recognized `[D1]` or its
   source card to inspect the exact saved excerpt, filename, page/line locator,
   and original file hash. **View extracted text** displays the imported text.

## Local architecture

Extraction uses pinned native Rust libraries: lopdf 0.45.0 (PDF), zip 4.6.1 and
quick-xml 0.42.0 (DOCX). No external office application or customer-installed
Python/Node runtime is needed. XML relationships are not fetched, ZIP entries
are never unpacked to user-selected paths, and document contents are not executed.

SQLite migration 5 stores conversation-owned documents, extracted sections,
overlapping chunks, versioned BGE vectors and message evidence snapshots.
The application's already bundled llama.cpp engine performs embeddings and
generation over authenticated loopback HTTP with proxy bypass and offline mode.
The shared operation lock serializes imports/indexing/generation/model removal.

Retrieval uses sqlite-vec cosine distance, the current BGE model/version key,
conversation and inclusion filters, a 0.35 minimum similarity heuristic, exact
excerpt deduplication, at most three chunks per document and five overall.
The final context budget can reduce that set further. Only excerpts actually
supplied to the model appear in saved evidence cards. Similarity is not a factual
confidence score; model claims still require checking. Unrecognized source labels
are never converted into trusted evidence controls. Remote Markdown images are
not fetched by the message renderer.

Extracted text and vectors are local snapshots, not live links to original files.
Original files are never modified or deleted. Removing an import deletes its
sections/chunks/vectors, but historical answer excerpts remain, as disclosed in
the confirmation. Deleting the conversation removes those historical snapshots
as well. Original paths are not retained; no arbitrary local path is opened by
model-generated citation text. The source viewer shows extracted text, not a
pixel-identical PDF/Word rendering.

## Explicit support boundaries

- 20 documents per conversation; 20 MiB original-file limit; 1 MiB total extracted
  UTF-8 text and 6,000 chunks per document. Oversize input is rejected, not truncated.
- PDF: 1–500 pages with extractable text; page numbers preserved. Encrypted PDFs
  and pages with no text (including scan-only/blank pages) are rejected with the
  affected page indicated. No silently incomplete index. Automated scanned-PDF
  rasterization/OCR is not implemented; use searchable PDFs or image OCR.
- PDF stream decompression has 4 MiB limits per loaded stream/page. DOCX body XML
  is bounded to 4 MiB/100 nesting levels and 2,000 archive entries; DTDs/entities
  requiring declarations are rejected. These guards are not a completed hostile
  document fuzzing audit or an OS process sandbox.
- DOCX: body paragraph/table text, tabs and breaks, with extracted-line citations.
  Pagination, headers/footers, notes, tracked-change semantics and embedded images
  are not reproduced. Complex PDF layout/font encodings can affect reading order.
- Text/code/CSV are plain text, not executed or semantically parsed. CSV locators
  are physical source lines, not necessarily logical rows with multiline fields.
- BGE-small-en-v1.5 is English-oriented. Retrieval quality across languages,
  long multi-part questions and diverse corpora needs broader evaluation.
- PPTX/XLSX are the original brief's later formats and are not included here.

## Verification

Automated native tests cover Unicode chunk boundaries, limits, real structured
PDF/DOCX extraction, malformed XML/ZIP/PDF inputs, transaction rollback, duplicate
imports, conversation isolation, exclusion, vector ranking, restart persistence,
removal/cascades, historical citations and prompt/context bounds.

The opt-in `real_pdf_rag_embeddings_resume_and_cited_answer` test passed on Windows
with bundled llama.cpp b11146, the previously hash-verified BGE Q8 fixture and the
previously hash-verified Qwen3-VL 2B Q8 weights running **text-only, without a
projector**. A generated two-page PDF contained a backup launch code on page 2;
real local retrieval/generation returned:

> The backup launch code in atlas.pdf is ORCHID-72. [D1]

This confirms a native service pipeline, not every chat-model family, UI file
dialog, offline OS sandbox, clean-machine installer, macOS or Linux support.
React tests exercise controls, error states, explicit download, native-drop
dispatch, safe source rendering and citation expansion; the preview is only a
layout check, never evidence of native inference.

Contributor test environment variables:

```text
ARTHAI_TEST_RESOURCE_ROOT=<workspace>/src-tauri
ARTHAI_TEST_EMBEDDING_MODEL=<verified BGE GGUF path>
ARTHAI_TEST_CHAT_MODEL=<verified compatible chat GGUF path>
cargo test --manifest-path src-tauri/Cargo.toml --lib real_pdf_rag_embeddings_resume_and_cited_answer -- --ignored --nocapture
```

Release packaging, diverse-corpus accuracy and cross-platform acceptance remain
explicit release gates. See PROGRESS.md and THIRD_PARTY.md.
