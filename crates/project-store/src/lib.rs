use rusqlite::{Connection, Result, TransactionBehavior};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const SCHEMA_VERSION: &str = "1.0";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectDocument {
    pub project_id: String,
    pub name: String,
    pub created_utc: String,
    pub modified_utc: String,
    pub active_revision: i64,
    pub active_branch: String,
    pub tracks: Vec<ProjectTrack>,
    pub clips: Vec<ProjectClip>,
    pub takes: Vec<ProjectTake>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectTrack {
    pub id: String,
    pub sequence_id: String,
    pub name: String,
    pub kind: String,
    pub ordinal: i64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectClip {
    pub id: String,
    pub track_id: String,
    pub start: i64,
    pub length: i64,
    pub source: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectTake {
    pub id: String,
    pub track_id: Option<String>,
    pub started_utc: String,
    pub status: String,
    pub resource_id: Option<String>,
}

impl ProjectDocument {
    pub fn empty(name: impl Into<String>, created_utc: impl Into<String>) -> Self {
        let created_utc = created_utc.into();
        Self {
            project_id: format!("nmp-{}", created_utc.replace([':', '-', '.'], "")),
            name: name.into(),
            created_utc: created_utc.clone(),
            modified_utc: created_utc,
            active_revision: 0,
            active_branch: "main".into(),
            tracks: vec![ProjectTrack {
                id: "track-audio-1".into(),
                sequence_id: "seq-main".into(),
                name: "Audio 1".into(),
                kind: "audio".into(),
                ordinal: 0,
            }],
            clips: Vec::new(),
            takes: Vec::new(),
        }
    }
}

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

pub fn save_project(path: impl AsRef<Path>, project: &ProjectDocument) -> Result<()> {
    let mut conn = open_and_migrate(path)?;
    let tx = conn.transaction_with_behavior(TransactionBehavior::Immediate)?;
    tx.execute_batch(
        "DELETE FROM clips; DELETE FROM takes; DELETE FROM tracks; DELETE FROM sequences;",
    )?;
    tx.execute("INSERT INTO project_root(singleton,format,version,project_id,name,created_utc,modified_utc,active_revision,active_branch)
        VALUES(1,'NMP','1.0',?1,?2,?3,?4,?5,?6)
        ON CONFLICT(singleton) DO UPDATE SET format=excluded.format,version=excluded.version,project_id=excluded.project_id,name=excluded.name,created_utc=excluded.created_utc,modified_utc=excluded.modified_utc,active_revision=excluded.active_revision,active_branch=excluded.active_branch",
        rusqlite::params![project.project_id, project.name, project.created_utc, project.modified_utc, project.active_revision, project.active_branch])?;
    tx.execute(
        "INSERT INTO sequences(id,name,ordinal) VALUES('seq-main','Main',0)",
        [],
    )?;
    for track in &project.tracks {
        tx.execute(
            "INSERT INTO tracks(id,sequence_id,name,kind,ordinal) VALUES(?1,?2,?3,?4,?5)",
            rusqlite::params![
                track.id,
                track.sequence_id,
                track.name,
                track.kind,
                track.ordinal
            ],
        )?;
    }
    for clip in &project.clips {
        tx.execute(
            "INSERT INTO clips(id,track_id,start,length,source) VALUES(?1,?2,?3,?4,?5)",
            rusqlite::params![clip.id, clip.track_id, clip.start, clip.length, clip.source],
        )?;
    }
    for take in &project.takes {
        tx.execute(
            "INSERT INTO takes(id,track_id,started_utc,status,resource_id) VALUES(?1,?2,?3,?4,?5)",
            rusqlite::params![
                take.id,
                take.track_id,
                take.started_utc,
                take.status,
                take.resource_id
            ],
        )?;
    }
    tx.commit()
}

pub fn load_project(path: impl AsRef<Path>) -> Result<ProjectDocument> {
    let conn = open_and_migrate(path)?;
    let root = conn.query_row("SELECT project_id,name,created_utc,modified_utc,active_revision,active_branch FROM project_root WHERE singleton=1", [], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?,row.get(3)?,row.get(4)?,row.get(5)?)))?;
    let mut tracks_stmt =
        conn.prepare("SELECT id,sequence_id,name,kind,ordinal FROM tracks ORDER BY ordinal,id")?;
    let tracks = tracks_stmt
        .query_map([], |row| {
            Ok(ProjectTrack {
                id: row.get(0)?,
                sequence_id: row.get(1)?,
                name: row.get(2)?,
                kind: row.get(3)?,
                ordinal: row.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>>>()?;
    let mut clips_stmt =
        conn.prepare("SELECT id,track_id,start,length,source FROM clips ORDER BY start,id")?;
    let clips = clips_stmt
        .query_map([], |row| {
            Ok(ProjectClip {
                id: row.get(0)?,
                track_id: row.get(1)?,
                start: row.get(2)?,
                length: row.get(3)?,
                source: row.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>>>()?;
    let mut takes_stmt = conn.prepare(
        "SELECT id,track_id,started_utc,status,resource_id FROM takes ORDER BY started_utc,id",
    )?;
    let takes = takes_stmt
        .query_map([], |row| {
            Ok(ProjectTake {
                id: row.get(0)?,
                track_id: row.get(1)?,
                started_utc: row.get(2)?,
                status: row.get(3)?,
                resource_id: row.get(4)?,
            })
        })?
        .collect::<Result<Vec<_>>>()?;
    Ok(ProjectDocument {
        project_id: root.0,
        name: root.1,
        created_utc: root.2,
        modified_utc: root.3,
        active_revision: root.4,
        active_branch: root.5,
        tracks,
        clips,
        takes,
    })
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

    #[test]
    fn saves_and_reopens_minimal_project_with_tracks_clips_and_takes() {
        let path = std::env::temp_dir().join(format!(
            "nexus-roundtrip-{}-{}.nmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut project = ProjectDocument::empty("F0 Session", "2027-01-01T00:00:00Z");
        project.clips.push(ProjectClip {
            id: "clip-1".into(),
            track_id: "track-audio-1".into(),
            start: 0,
            length: 48_000,
            source: Some("take-1".into()),
        });
        project.takes.push(ProjectTake {
            id: "take-1".into(),
            track_id: Some("track-audio-1".into()),
            started_utc: "2027-01-01T00:00:00Z".into(),
            status: "complete".into(),
            resource_id: Some("recordings/take.wav".into()),
        });
        save_project(&path, &project).unwrap();
        assert_eq!(load_project(&path).unwrap(), project);
        std::fs::remove_file(path).unwrap();
    }
}
