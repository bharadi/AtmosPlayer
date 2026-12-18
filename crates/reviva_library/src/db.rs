use anyhow::Result;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LibraryTrack {
    pub id: i64,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub genre: String,
    pub year: u32,
    pub track_num: u32,
    pub duration_secs: f32,
    pub sample_rate: u32,
    pub bit_depth: u32,
    pub format_badge: String,
    pub is_dsd: bool,
    pub play_count: u32,
    pub is_favorite: bool,
    pub track_rg_db: f32,
    pub album_rg_db: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DacHardwareProfile {
    pub device_id: String,
    pub device_name: String,
    pub target_sample_rate: u32,
    pub pure_direct: bool,
    pub buffer_ms: u32,
    pub dse_json: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlaylistRecord {
    pub id: i64,
    pub name: String,
    pub track_count: usize,
}

pub struct LibraryDb {
    conn: Connection,
}

impl LibraryDb {
    pub fn open(db_path: &Path) -> Result<Self> {
        if let Some(parent) = db_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(db_path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS tracks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                path TEXT UNIQUE NOT NULL,
                title TEXT NOT NULL,
                artist TEXT NOT NULL,
                album TEXT NOT NULL,
                album_artist TEXT NOT NULL,
                genre TEXT NOT NULL,
                year INTEGER NOT NULL DEFAULT 0,
                track_num INTEGER NOT NULL DEFAULT 0,
                duration_secs REAL NOT NULL DEFAULT 0,
                sample_rate INTEGER NOT NULL DEFAULT 44100,
                bit_depth INTEGER NOT NULL DEFAULT 16,
                format_badge TEXT NOT NULL,
                is_dsd INTEGER NOT NULL DEFAULT 0,
                play_count INTEGER NOT NULL DEFAULT 0,
                is_favorite INTEGER NOT NULL DEFAULT 0,
                track_rg_db REAL NOT NULL DEFAULT 0,
                album_rg_db REAL NOT NULL DEFAULT 0
            );
            CREATE TABLE IF NOT EXISTS playlists (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT UNIQUE NOT NULL
            );
            CREATE TABLE IF NOT EXISTS playlist_items (
                playlist_id INTEGER NOT NULL,
                track_path TEXT NOT NULL,
                position INTEGER NOT NULL,
                PRIMARY KEY (playlist_id, track_path)
            );
            CREATE TABLE IF NOT EXISTS dac_profiles (
                device_id TEXT PRIMARY KEY,
                device_name TEXT NOT NULL,
                target_sample_rate INTEGER NOT NULL,
                pure_direct INTEGER NOT NULL DEFAULT 0,
                buffer_ms INTEGER NOT NULL DEFAULT 60,
                dse_json TEXT NOT NULL
            );",
        )?;
        Ok(Self { conn })
    }

    pub fn upsert_track(&self, t: &LibraryTrack) -> Result<()> {
        self.conn.execute(
            "INSERT INTO tracks (
                path, title, artist, album, album_artist, genre, year, track_num,
                duration_secs, sample_rate, bit_depth, format_badge, is_dsd,
                play_count, is_favorite, track_rg_db, album_rg_db
            ) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17)
            ON CONFLICT(path) DO UPDATE SET
                title=excluded.title, artist=excluded.artist, album=excluded.album,
                album_artist=excluded.album_artist, genre=excluded.genre,
                year=excluded.year, track_num=excluded.track_num,
                duration_secs=excluded.duration_secs, sample_rate=excluded.sample_rate,
                bit_depth=excluded.bit_depth, format_badge=excluded.format_badge,
                is_dsd=excluded.is_dsd",
            params![
                t.path,
                t.title,
                t.artist,
                t.album,
                t.album_artist,
                t.genre,
                t.year,
                t.track_num,
                t.duration_secs,
                t.sample_rate,
                t.bit_depth,
                t.format_badge,
                if t.is_dsd { 1 } else { 0 },
                t.play_count,
                if t.is_favorite { 1 } else { 0 },
                t.track_rg_db,
                t.album_rg_db,
            ],
        )?;
        Ok(())
    }

    pub fn list_tracks(&self, search: &str) -> Result<Vec<LibraryTrack>> {
        let q = format!("%{}%", search.trim().to_lowercase());
        let mut stmt = self.conn.prepare(
            "SELECT id, path, title, artist, album, album_artist, genre, year, track_num,
                    duration_secs, sample_rate, bit_depth, format_badge, is_dsd,
                    play_count, is_favorite, track_rg_db, album_rg_db
             FROM tracks
             WHERE lower(title) LIKE ?1 OR lower(artist) LIKE ?1 OR lower(album) LIKE ?1 OR lower(format_badge) LIKE ?1
             ORDER BY artist, album, track_num, title",
        )?;
        let rows = stmt.query_map(params![q], |r| {
            Ok(LibraryTrack {
                id: r.get(0)?,
                path: r.get(1)?,
                title: r.get(2)?,
                artist: r.get(3)?,
                album: r.get(4)?,
                album_artist: r.get(5)?,
                genre: r.get(6)?,
                year: r.get(7)?,
                track_num: r.get(8)?,
                duration_secs: r.get(9)?,
                sample_rate: r.get(10)?,
                bit_depth: r.get(11)?,
                format_badge: r.get(12)?,
                is_dsd: r.get::<_, i32>(13)? != 0,
                play_count: r.get(14)?,
                is_favorite: r.get::<_, i32>(15)? != 0,
                track_rg_db: r.get(16)?,
                album_rg_db: r.get(17)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn toggle_favorite(&self, path: &str) -> Result<bool> {
        self.conn.execute(
            "UPDATE tracks SET is_favorite = 1 - is_favorite WHERE path = ?1",
            params![path],
        )?;
        let fav: i32 = self.conn.query_row(
            "SELECT is_favorite FROM tracks WHERE path = ?1",
            params![path],
            |r| r.get(0),
        )?;
        Ok(fav != 0)
    }

    pub fn increment_play_count(&self, path: &str) -> Result<()> {
        self.conn.execute(
            "UPDATE tracks SET play_count = play_count + 1 WHERE path = ?1",
            params![path],
        )?;
        Ok(())
    }

    pub fn create_playlist(&self, name: &str) -> Result<()> {
        self.conn.execute(
            "INSERT OR IGNORE INTO playlists (name) VALUES (?1)",
            params![name.trim()],
        )?;
        Ok(())
    }

    pub fn list_playlists(&self) -> Result<Vec<PlaylistRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT p.id, p.name, COUNT(pi.track_path)
             FROM playlists p
             LEFT JOIN playlist_items pi ON pi.playlist_id = p.id
             GROUP BY p.id, p.name
             ORDER BY p.name",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(PlaylistRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                track_count: r.get::<_, i64>(2)? as usize,
            })
        })?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }

    pub fn export_m3u8(&self, paths: &[String], out_file: &Path) -> Result<()> {
        let mut body = String::from("#EXTM3U\n");
        for p in paths {
            body.push_str(p);
            body.push('\n');
        }
        std::fs::write(out_file, body)?;
        Ok(())
    }

    pub fn save_dac_profile(&self, p: &DacHardwareProfile) -> Result<()> {
        self.conn.execute(
            "INSERT INTO dac_profiles (device_id, device_name, target_sample_rate, pure_direct, buffer_ms, dse_json)
             VALUES (?1,?2,?3,?4,?5,?6)
             ON CONFLICT(device_id) DO UPDATE SET
                device_name=excluded.device_name,
                target_sample_rate=excluded.target_sample_rate,
                pure_direct=excluded.pure_direct,
                buffer_ms=excluded.buffer_ms,
                dse_json=excluded.dse_json",
            params![
                p.device_id,
                p.device_name,
                p.target_sample_rate,
                if p.pure_direct { 1 } else { 0 },
                p.buffer_ms,
                p.dse_json
            ],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_db_crud_roundtrip() {
        let tmp = std::env::temp_dir().join("reviva_test_lib.db");
        let _ = std::fs::remove_file(&tmp);
        let db = LibraryDb::open(&tmp).unwrap();
        let t = LibraryTrack {
            id: 0,
            path: "C:\\Music\\track.dsf".to_string(),
            title: "Audiophile Test".to_string(),
            artist: "Test Artist".to_string(),
            album: "SACD Master".to_string(),
            album_artist: "Test Artist".to_string(),
            genre: "Jazz".to_string(),
            year: 2024,
            track_num: 1,
            duration_secs: 240.0,
            sample_rate: 2_822_400,
            bit_depth: 1,
            format_badge: "DSD64".to_string(),
            is_dsd: true,
            play_count: 0,
            is_favorite: false,
            track_rg_db: 0.0,
            album_rg_db: 0.0,
        };
        db.upsert_track(&t).unwrap();
        let list = db.list_tracks("dsd64").unwrap();
        assert_eq!(list.len(), 1);
        assert!(db.toggle_favorite(&t.path).unwrap());
        let _ = std::fs::remove_file(&tmp);
    }
}
