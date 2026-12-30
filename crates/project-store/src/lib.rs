use rusqlite::{Connection, Result};

pub const SCHEMA_VERSION: &str = "1.0";

pub fn open_and_migrate(path: impl AsRef<std::path::Path>) -> Result<Connection> {
    let conn = Connection::open(path)?;
    migrate(&conn)?;
    Ok(conn)
}

pub fn migrate(conn: &Connection) -> Result<()> {
    conn.execute_batch("BEGIN IMMEDIATE;
        CREATE TABLE IF NOT EXISTS schema_version (version TEXT PRIMARY KEY NOT NULL);
        CREATE TABLE IF NOT EXISTS project_root (
            singleton INTEGER PRIMARY KEY CHECK(singleton = 1), format TEXT NOT NULL,
            version TEXT NOT NULL, project_id TEXT NOT NULL, name TEXT NOT NULL,
            created_utc TEXT NOT NULL, modified_utc TEXT NOT NULL,
            active_revision INTEGER NOT NULL, active_branch TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS sequences (id TEXT PRIMARY KEY, name TEXT NOT NULL, ordinal INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS tracks (id TEXT PRIMARY KEY, sequence_id TEXT NOT NULL REFERENCES sequences(id), name TEXT NOT NULL, kind TEXT NOT NULL, ordinal INTEGER NOT NULL);
        CREATE TABLE IF NOT EXISTS clips (id TEXT PRIMARY KEY, track_id TEXT NOT NULL REFERENCES tracks(id), start INTEGER NOT NULL, length INTEGER NOT NULL CHECK(length > 0), source TEXT);
        CREATE TABLE IF NOT EXISTS takes (id TEXT PRIMARY KEY, track_id TEXT REFERENCES tracks(id), started_utc TEXT NOT NULL, status TEXT NOT NULL, resource_id TEXT);
        CREATE TABLE IF NOT EXISTS inventory (id TEXT PRIMARY KEY, kind TEXT NOT NULL, location TEXT NOT NULL, size_bytes INTEGER, content_hash TEXT);
        CREATE TABLE IF NOT EXISTS history (revision INTEGER PRIMARY KEY, parent_revision INTEGER, branch TEXT NOT NULL, operation TEXT NOT NULL, created_utc TEXT NOT NULL);
        INSERT OR IGNORE INTO schema_version(version) VALUES ('1.0');
        COMMIT;")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn opens_file_migrates_and_verifies_v1_schema() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "nexus-music-schema-{}-{stamp}.nmp",
            std::process::id()
        ));
        let conn = open_and_migrate(&path).unwrap();
        migrate(&conn).unwrap();
        let version: String = conn
            .query_row("SELECT version FROM schema_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        for table in [
            "project_root",
            "sequences",
            "tracks",
            "clips",
            "takes",
            "inventory",
            "history",
        ] {
            let found: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(found, 1, "missing {table}");
        }
        drop(conn);
        std::fs::remove_file(path).unwrap();
    }
}
