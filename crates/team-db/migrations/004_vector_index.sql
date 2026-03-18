-- Vector embeddings for memory similarity search (sqlite-vec)
CREATE VIRTUAL TABLE memory_vectors USING vec0(
    memory_id INTEGER PRIMARY KEY,
    embedding FLOAT[1024]
);
