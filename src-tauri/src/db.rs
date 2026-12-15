//! 履歴・スニペット・設定を入れる SQLite データベース（PCの中だけに保存する）

use base64::Engine;
use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;

pub type Result<T> = rusqlite::Result<T>;

pub struct Db {
    conn: Connection,
}

/// 一覧に出す1件分（画像は小さな見本だけ）
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ItemSummary {
    pub id: i64,
    pub kind: String,
    pub preview: String,
    pub thumb: Option<String>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub source_app: Option<String>,
    pub pinned: bool,
    pub ocr_done: bool,
    pub created_at: i64,
    pub used_at: i64,
    pub char_count: i64,
}

/// 新しく保存するもの
pub struct NewItem {
    pub kind: &'static str,
    pub text: Option<String>,
    pub image: Option<Vec<u8>>,
    pub thumb: Option<Vec<u8>>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub hash: String,
    pub source_app: Option<String>,
}

/// 貼り付けに使う中身
pub struct ItemContent {
    pub kind: String,
    pub text: Option<String>,
    pub image: Option<Vec<u8>>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Snippet {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub updated_at: i64,
}

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS items (
    id          INTEGER PRIMARY KEY,
    kind        TEXT    NOT NULL,
    text        TEXT,
    image       BLOB,
    thumb       BLOB,
    width       INTEGER,
    height      INTEGER,
    hash        TEXT    NOT NULL UNIQUE,
    source_app  TEXT,
    pinned      INTEGER NOT NULL DEFAULT 0,
    ocr_done    INTEGER NOT NULL DEFAULT 0,
    created_at  INTEGER NOT NULL,
    used_at     INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS items_used ON items(used_at DESC);
CREATE TABLE IF NOT EXISTS snippets (
    id          INTEGER PRIMARY KEY,
    title       TEXT    NOT NULL,
    body        TEXT    NOT NULL,
    updated_at  INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS kv (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
"#;

fn like_pattern(term: &str) -> String {
    let escaped = term
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

fn strip_spaces(s: &str) -> String {
    s.chars().filter(|c| !c.is_whitespace()).collect()
}

fn to_data_url(png: &[u8]) -> String {
    format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(png)
    )
}

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        let conn = Connection::open(path)?;
        // auto_vacuum は表を作る前に決める必要がある
        conn.execute_batch(
            "PRAGMA auto_vacuum = INCREMENTAL;
             PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;",
        )?;
        conn.execute_batch(SCHEMA)?;
        Ok(Db { conn })
    }

    /// 同じ中身がすでにあれば「最近使った」を更新するだけ。戻り値は (id, 新規かどうか)
    pub fn upsert(&self, it: &NewItem, now: i64) -> Result<(i64, bool)> {
        let existing: Option<i64> = self
            .conn
            .query_row("SELECT id FROM items WHERE hash = ?1", [&it.hash], |r| r.get(0))
            .optional()?;
        if let Some(id) = existing {
            self.conn.execute(
                "UPDATE items SET used_at = ?1, source_app = COALESCE(?2, source_app) WHERE id = ?3",
                params![now, it.source_app, id],
            )?;
            return Ok((id, false));
        }
        self.conn.execute(
            "INSERT INTO items (kind, text, image, thumb, width, height, hash, source_app, pinned, ocr_done, created_at, used_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, 0, ?9, ?10, ?10)",
            params![
                it.kind,
                it.text,
                it.image,
                it.thumb,
                it.width,
                it.height,
                it.hash,
                it.source_app,
                // 文字はOCR不要なので済みにしておく
                if it.kind == "text" { 1 } else { 0 },
                now
            ],
        )?;
        Ok((self.conn.last_insert_rowid(), true))
    }

    /// 検索。空白で区切った言葉をすべて含むものを新しい順に返す。
    /// 画像は読み取った文字（OCR）でも探せる。日本語OCRは文字の間に空白が入ることがあるので、空白を抜いた形でも比べる。
    pub fn list(&self, query: &str, filter: &str, limit: i64, offset: i64) -> Result<Vec<ItemSummary>> {
        let mut conds: Vec<String> = Vec::new();
        let mut args: Vec<Value> = Vec::new();
        for term in query.split_whitespace() {
            conds.push(
                "(text LIKE ? ESCAPE '\\' OR replace(replace(text, ' ', ''), '　', '') LIKE ? ESCAPE '\\' OR source_app LIKE ? ESCAPE '\\')"
                    .to_string(),
            );
            args.push(Value::Text(like_pattern(term)));
            args.push(Value::Text(like_pattern(&strip_spaces(term))));
            args.push(Value::Text(like_pattern(term)));
        }
        match filter {
            "pinned" => conds.push("pinned = 1".into()),
            "text" => conds.push("kind = 'text'".into()),
            "image" => conds.push("kind = 'image'".into()),
            _ => {}
        }
        let where_sql = if conds.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", conds.join(" AND "))
        };
        let sql = format!(
            "SELECT id, kind, substr(text, 1, 600), thumb, width, height, source_app, pinned, ocr_done, created_at, used_at, length(text)
             FROM items {where_sql} ORDER BY used_at DESC LIMIT ? OFFSET ?"
        );
        args.push(Value::Integer(limit));
        args.push(Value::Integer(offset));
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(args), |r| {
            let thumb: Option<Vec<u8>> = r.get(3)?;
            Ok(ItemSummary {
                id: r.get(0)?,
                kind: r.get(1)?,
                preview: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                thumb: thumb.map(|t| to_data_url(&t)),
                width: r.get(4)?,
                height: r.get(5)?,
                source_app: r.get(6)?,
                pinned: r.get::<_, i64>(7)? != 0,
                ocr_done: r.get::<_, i64>(8)? != 0,
                created_at: r.get(9)?,
                used_at: r.get(10)?,
                char_count: r.get::<_, Option<i64>>(11)?.unwrap_or(0),
            })
        })?;
        rows.collect()
    }

    pub fn count(&self) -> Result<i64> {
        self.conn.query_row("SELECT count(*) FROM items", [], |r| r.get(0))
    }

    pub fn get_content(&self, id: i64) -> Result<Option<ItemContent>> {
        self.conn
            .query_row("SELECT kind, text, image FROM items WHERE id = ?1", [id], |r| {
                Ok(ItemContent {
                    kind: r.get(0)?,
                    text: r.get(1)?,
                    image: r.get(2)?,
                })
            })
            .optional()
    }

    /// 全文（一覧では先頭だけ送っているので、詳しく見るとき用）
    pub fn get_text(&self, id: i64) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT text FROM items WHERE id = ?1", [id], |r| r.get::<_, Option<String>>(0))
            .optional()?
            .flatten())
    }

    pub fn get_image_data_url(&self, id: i64) -> Result<Option<String>> {
        let img: Option<Option<Vec<u8>>> = self
            .conn
            .query_row("SELECT image FROM items WHERE id = ?1", [id], |r| r.get(0))
            .optional()?;
        Ok(img.flatten().map(|b| to_data_url(&b)))
    }

    pub fn touch(&self, id: i64, now: i64) -> Result<()> {
        self.conn
            .execute("UPDATE items SET used_at = ?1 WHERE id = ?2", params![now, id])?;
        Ok(())
    }

    pub fn set_pinned(&self, id: i64, pinned: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE items SET pinned = ?1 WHERE id = ?2",
            params![pinned as i64, id],
        )?;
        Ok(())
    }

    pub fn delete(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM items WHERE id = ?1", [id])?;
        Ok(())
    }

    /// ピン留め以外を全部消す
    pub fn clear_unpinned(&self) -> Result<usize> {
        let n = self.conn.execute("DELETE FROM items WHERE pinned = 0", [])?;
        let _ = self.conn.execute_batch("PRAGMA incremental_vacuum;");
        Ok(n)
    }

    /// 上限を超えた古いもの（ピン留め以外）を消す
    pub fn prune(&self, max_items: i64) -> Result<usize> {
        let n = self.conn.execute(
            "DELETE FROM items WHERE pinned = 0 AND id NOT IN
               (SELECT id FROM items WHERE pinned = 0 ORDER BY used_at DESC LIMIT ?1)",
            [max_items],
        )?;
        if n > 0 {
            let _ = self.conn.execute_batch("PRAGMA incremental_vacuum;");
        }
        Ok(n)
    }

    pub fn pending_ocr(&self) -> Result<Vec<i64>> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM items WHERE kind = 'image' AND ocr_done = 0 ORDER BY used_at DESC")?;
        let rows = stmt.query_map([], |r| r.get(0))?;
        rows.collect()
    }

    pub fn get_image(&self, id: i64) -> Result<Option<Vec<u8>>> {
        let img: Option<Option<Vec<u8>>> = self
            .conn
            .query_row("SELECT image FROM items WHERE id = ?1", [id], |r| r.get(0))
            .optional()?;
        Ok(img.flatten())
    }

    pub fn set_ocr(&self, id: i64, text: Option<&str>) -> Result<()> {
        self.conn.execute(
            "UPDATE items SET text = ?1, ocr_done = 1 WHERE id = ?2",
            params![text.filter(|t| !t.trim().is_empty()), id],
        )?;
        Ok(())
    }

    // ---- スニペット（よく使う文） ----

    pub fn list_snippets(&self, query: &str) -> Result<Vec<Snippet>> {
        let mut conds = Vec::new();
        let mut args: Vec<Value> = Vec::new();
        for term in query.split_whitespace() {
            conds.push("(title LIKE ? ESCAPE '\\' OR body LIKE ? ESCAPE '\\')");
            args.push(Value::Text(like_pattern(term)));
            args.push(Value::Text(like_pattern(term)));
        }
        let where_sql = if conds.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", conds.join(" AND "))
        };
        let sql = format!(
            "SELECT id, title, body, updated_at FROM snippets {where_sql} ORDER BY title COLLATE NOCASE, id"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(args), |r| {
            Ok(Snippet {
                id: r.get(0)?,
                title: r.get(1)?,
                body: r.get(2)?,
                updated_at: r.get(3)?,
            })
        })?;
        rows.collect()
    }

    pub fn save_snippet(&self, id: Option<i64>, title: &str, body: &str, now: i64) -> Result<i64> {
        match id {
            Some(id) => {
                self.conn.execute(
                    "UPDATE snippets SET title = ?1, body = ?2, updated_at = ?3 WHERE id = ?4",
                    params![title, body, now, id],
                )?;
                Ok(id)
            }
            None => {
                self.conn.execute(
                    "INSERT INTO snippets (title, body, updated_at) VALUES (?1, ?2, ?3)",
                    params![title, body, now],
                )?;
                Ok(self.conn.last_insert_rowid())
            }
        }
    }

    pub fn get_snippet(&self, id: i64) -> Result<Option<Snippet>> {
        self.conn
            .query_row(
                "SELECT id, title, body, updated_at FROM snippets WHERE id = ?1",
                [id],
                |r| {
                    Ok(Snippet {
                        id: r.get(0)?,
                        title: r.get(1)?,
                        body: r.get(2)?,
                        updated_at: r.get(3)?,
                    })
                },
            )
            .optional()
    }

    pub fn delete_snippet(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM snippets WHERE id = ?1", [id])?;
        Ok(())
    }

    // ---- 設定（JSONで1行に入れる） ----

    pub fn get_kv(&self, key: &str) -> Result<Option<String>> {
        self.conn
            .query_row("SELECT value FROM kv WHERE key = ?1", [key], |r| r.get(0))
            .optional()
    }

    pub fn set_kv(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO kv (key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}
