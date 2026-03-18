-- Recreate memory_vectors with 384 dimensions for local embedding model
-- (was 1024 for Voyage AI). Existing embeddings are dropped; text memories
-- in the `memories` table are preserved and will be re-embedded on access.
DROP TABLE IF EXISTS memory_vectors;
CREATE VIRTUAL TABLE memory_vectors USING vec0(
    memory_id INTEGER PRIMARY KEY,
    embedding FLOAT[384]
);
