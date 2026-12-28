//! Minimal SQLite access through the C API (system libsqlite3) and the Magvault schema.
//!
//! Schema: PLAN.md "SQLite schema" as refined by docs/audits/technical-review-and-spec.md §7.1
//! and PLAN.md "Implementation defaults" (camera is a profile id or empty, no `archived`
//! status, cold-pull requests link to their export, relative paths only).

use crate::error::{Error, ErrorKind, Result};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;
use std::ptr;
use std::rc::Rc;

#[allow(non_camel_case_types)]
type sqlite3 = c_void;
#[allow(non_camel_case_types)]
type sqlite3_stmt = c_void;

const SQLITE_OK: c_int = 0;
const SQLITE_BUSY: c_int = 5;
const SQLITE_LOCKED: c_int = 6;
const SQLITE_CORRUPT: c_int = 11;
const SQLITE_NOTADB: c_int = 26;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;
const SQLITE_OPEN_READONLY: c_int = 0x0000_0001;
const SQLITE_OPEN_READWRITE: c_int = 0x0000_0002;
const SQLITE_OPEN_CREATE: c_int = 0x0000_0004;
const SQLITE_OPEN_URI: c_int = 0x0000_0040;
const SQLITE_INTEGER: c_int = 1;
const SQLITE_NULL: c_int = 5;
const SQLITE_TRANSIENT: isize = -1;

#[link(name = "sqlite3")]
extern "C" {
    fn sqlite3_open_v2(filename: *const c_char, db: *mut *mut sqlite3, flags: c_int, vfs: *const c_char) -> c_int;
    fn sqlite3_close_v2(db: *mut sqlite3) -> c_int;
    fn sqlite3_errmsg(db: *mut sqlite3) -> *const c_char;
    fn sqlite3_busy_timeout(db: *mut sqlite3, ms: c_int) -> c_int;
    fn sqlite3_exec(
        db: *mut sqlite3,
        sql: *const c_char,
        cb: *const c_void,
        arg: *mut c_void,
        errmsg: *mut *mut c_char,
    ) -> c_int;
    fn sqlite3_free(p: *mut c_void);
    fn sqlite3_prepare_v2(
        db: *mut sqlite3,
        sql: *const c_char,
        n: c_int,
        stmt: *mut *mut sqlite3_stmt,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_bind_text(stmt: *mut sqlite3_stmt, i: c_int, v: *const c_char, n: c_int, destructor: isize) -> c_int;
    fn sqlite3_bind_int64(stmt: *mut sqlite3_stmt, i: c_int, v: i64) -> c_int;
    fn sqlite3_bind_null(stmt: *mut sqlite3_stmt, i: c_int) -> c_int;
    fn sqlite3_step(stmt: *mut sqlite3_stmt) -> c_int;
    fn sqlite3_column_count(stmt: *mut sqlite3_stmt) -> c_int;
    fn sqlite3_column_name(stmt: *mut sqlite3_stmt, i: c_int) -> *const c_char;
    fn sqlite3_column_type(stmt: *mut sqlite3_stmt, i: c_int) -> c_int;
    fn sqlite3_column_int64(stmt: *mut sqlite3_stmt, i: c_int) -> i64;
    fn sqlite3_column_text(stmt: *mut sqlite3_stmt, i: c_int) -> *const u8;
    fn sqlite3_column_bytes(stmt: *mut sqlite3_stmt, i: c_int) -> c_int;
    fn sqlite3_finalize(stmt: *mut sqlite3_stmt) -> c_int;
    fn sqlite3_changes(db: *mut sqlite3) -> c_int;
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Int(i64),
    Text(String),
}

impl Value {
    pub fn text(&self) -> Option<&str> {
        match self {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }
    pub fn int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            Value::Text(s) => s.parse().ok(),
            Value::Null => None,
        }
    }
    /// Text value or empty string.
    pub fn s(&self) -> String {
        match self {
            Value::Text(s) => s.clone(),
            Value::Int(i) => i.to_string(),
            Value::Null => String::new(),
        }
    }
}

impl From<&str> for Value {
    fn from(s: &str) -> Self {
        Value::Text(s.to_string())
    }
}
impl From<String> for Value {
    fn from(s: String) -> Self {
        Value::Text(s)
    }
}
impl From<&String> for Value {
    fn from(s: &String) -> Self {
        Value::Text(s.clone())
    }
}
impl From<i64> for Value {
    fn from(i: i64) -> Self {
        Value::Int(i)
    }
}
impl From<u64> for Value {
    fn from(i: u64) -> Self {
        Value::Int(i as i64)
    }
}
impl From<bool> for Value {
    fn from(b: bool) -> Self {
        Value::Int(b as i64)
    }
}
impl<T: Into<Value>> From<Option<T>> for Value {
    fn from(o: Option<T>) -> Self {
        o.map(Into::into).unwrap_or(Value::Null)
    }
}

pub type Row = Vec<Value>;

/// The error kind for an SQLite result code: locked past the busy timeout is [`ErrorKind::Busy`],
/// a file that is damaged or no database is [`ErrorKind::Integrity`].
fn kind_of(rc: c_int) -> ErrorKind {
    match rc {
        SQLITE_BUSY | SQLITE_LOCKED => ErrorKind::Busy,
        SQLITE_CORRUPT | SQLITE_NOTADB => ErrorKind::Integrity,
        _ => ErrorKind::Other,
    }
}

/// A row with its column names, for [`FromRow`]. A NULL is never turned into a default:
/// [`NamedRow::text`] and [`NamedRow::int`] refuse it, the `opt_` variants return `None`.
#[derive(Debug, Clone)]
pub struct NamedRow {
    names: Rc<[String]>,
    values: Row,
}

impl NamedRow {
    /// # Errors
    /// [`ErrorKind::Parse`] when the query has no such column.
    pub fn get(&self, col: &str) -> Result<&Value> {
        self.names
            .iter()
            .position(|n| n == col)
            .map(|i| &self.values[i])
            .ok_or_else(|| Error::with(ErrorKind::Parse, format!("database: the query has no column {col:?}")))
    }

    /// # Errors
    /// No such column, or NULL ([`ErrorKind::Parse`]).
    pub fn text(&self, col: &str) -> Result<String> {
        self.opt_text(col)?.ok_or_else(|| Error::with(ErrorKind::Parse, format!("database: column {col:?} is NULL")))
    }

    /// # Errors
    /// No such column ([`ErrorKind::Parse`]).
    pub fn opt_text(&self, col: &str) -> Result<Option<String>> {
        Ok(match self.get(col)? {
            Value::Null => None,
            v => Some(v.s()),
        })
    }

    /// # Errors
    /// No such column, NULL, or not a number ([`ErrorKind::Parse`]).
    pub fn int(&self, col: &str) -> Result<i64> {
        self.opt_int(col)?.ok_or_else(|| Error::with(ErrorKind::Parse, format!("database: column {col:?} is NULL")))
    }

    /// # Errors
    /// No such column, or a value that is not a number ([`ErrorKind::Parse`]).
    pub fn opt_int(&self, col: &str) -> Result<Option<i64>> {
        match self.get(col)? {
            Value::Null => Ok(None),
            v => v
                .int()
                .map(Some)
                .ok_or_else(|| Error::with(ErrorKind::Parse, format!("database: column {col:?} is not a number"))),
        }
    }

    /// A typed text column ([`crate::text_enum`] types, …).
    ///
    /// # Errors
    /// No such column, NULL, or text the type does not accept.
    pub fn parse<T: std::str::FromStr<Err = Error>>(&self, col: &str) -> Result<T> {
        self.text(col)?.parse()
    }
}

/// A type read from one database row by column name.
pub trait FromRow: Sized {
    /// # Errors
    /// A missing column, a NULL where a value is required, or an unexpected value.
    fn from_row(row: &NamedRow) -> Result<Self>;
}

pub struct Db {
    raw: *mut sqlite3,
}

impl Drop for Db {
    fn drop(&mut self) {
        // SAFETY: raw came from sqlite3_open_v2 and is closed exactly once.
        unsafe {
            sqlite3_close_v2(self.raw);
        }
    }
}

fn cstring(s: &str) -> Result<CString> {
    CString::new(s).map_err(|_| Error::new("text contains a NUL byte".into()))
}

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        Db::open_flags(path, SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE)
    }

    /// The server's database, which must exist: only `magvault init` makes one (owner,
    /// 21 December 2026). A missing file is a wrong `path.conf` or an unmounted dataset, and
    /// starting on an empty catalogue would hide it.
    ///
    /// # Errors
    /// No file at `path`, or it cannot be opened.
    pub fn open_existing(path: &Path) -> Result<Db> {
        if !path.exists() {
            return Err(crate::error::Error::with(
                crate::error::ErrorKind::NotSetUp,
                format!(
                    "no database at {}: check path.conf; a lost one comes back with `magvault database restore`, \
                     and a new server's is made by `magvault init`",
                    path.display()
                ),
            ));
        }
        Db::open_flags(path, SQLITE_OPEN_READWRITE)
    }

    /// Read-only (PLAN.md "Producer key": `magvault-producer` reads the database; every write
    /// goes through `serve`). The file must exist; nothing is created or migrated.
    pub fn open_readonly(path: &Path) -> Result<Db> {
        if !path.exists() {
            crate::bail!("database {} does not exist (run `magvault init` and start serve first)", path.display());
        }
        Db::open_flags(path, SQLITE_OPEN_READONLY)
    }

    /// A new database file to fill from another one ([`Db::attach_readonly`]), with no
    /// journal and no syncs: the caller syncs the file and renames it into place.
    ///
    /// # Errors
    /// The file cannot be made.
    pub fn create_unsynced(path: &Path) -> Result<Db> {
        let db = Db::open_flags(path, SQLITE_OPEN_READWRITE | SQLITE_OPEN_CREATE | SQLITE_OPEN_URI)?;
        db.exec("PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF; PRAGMA temp_store = MEMORY;")?;
        Ok(db)
    }

    /// Attach the database at `path` as `name`, read-only.
    ///
    /// # Errors
    /// It cannot be opened.
    pub fn attach_readonly(&self, path: &Path, name: &str) -> Result<()> {
        let mut uri = String::from("file:");
        for b in path.to_string_lossy().bytes() {
            match b {
                b'/' | b'.' | b'-' | b'_' | b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' => uri.push(char::from(b)),
                _ => uri.push_str(&format!("%{b:02X}")),
            }
        }
        uri.push_str("?mode=ro");
        self.execute(&format!("ATTACH DATABASE ?1 AS {name}"), &[uri.into()]).map(|_| ())
    }

    /// SQLite's `data_version`: another number once another connection has committed.
    ///
    /// # Errors
    /// A database error.
    pub fn data_version(&self) -> Result<i64> {
        let row = self.query_one("PRAGMA data_version", &[])?;
        Ok(row.and_then(|r| r.first().and_then(Value::int)).unwrap_or(0))
    }

    /// The file this database is in; `None` for one in memory.
    ///
    /// # Errors
    /// A database error.
    pub fn file(&self) -> Result<Option<std::path::PathBuf>> {
        let rows = self.query("PRAGMA database_list", &[])?;
        let main = rows.iter().find(|r| r.get(1).is_some_and(|n| n.text() == Some("main")));
        Ok(main.and_then(|r| r.get(2)).map(Value::s).filter(|f| !f.is_empty()).map(Into::into))
    }

    fn open_flags(path: &Path, flags: c_int) -> Result<Db> {
        let p = cstring(&path.to_string_lossy())?;
        let mut raw = ptr::null_mut();
        // SAFETY: valid C string, out-pointer to our local.
        let rc = unsafe { sqlite3_open_v2(p.as_ptr(), &mut raw, flags, ptr::null()) };
        let db = Db { raw };
        if rc != SQLITE_OK {
            return Err(Error::new(format!("cannot open database {}: {}", path.display(), db.errmsg())));
        }
        // SAFETY: open handle.
        unsafe {
            sqlite3_busy_timeout(raw, 5000);
        }
        db.exec("PRAGMA foreign_keys = ON;")?;
        Ok(db)
    }

    fn errmsg(&self) -> String {
        if self.raw.is_null() {
            return "out of memory".into();
        }
        // SAFETY: sqlite returns a NUL-terminated string owned by the connection.
        unsafe { CStr::from_ptr(sqlite3_errmsg(self.raw)).to_string_lossy().into_owned() }
    }

    /// Run one or more statements without parameters.
    pub fn exec(&self, sql: &str) -> Result<()> {
        let c = cstring(sql)?;
        let mut err: *mut c_char = ptr::null_mut();
        // SAFETY: valid handle and C string; err is freed with sqlite3_free.
        let rc = unsafe { sqlite3_exec(self.raw, c.as_ptr(), ptr::null(), ptr::null_mut(), &mut err) };
        if rc != SQLITE_OK {
            let msg = if err.is_null() {
                self.errmsg()
            } else {
                // SAFETY: err points to a sqlite-allocated C string.
                let m = unsafe { CStr::from_ptr(err).to_string_lossy().into_owned() };
                unsafe { sqlite3_free(err as *mut c_void) };
                m
            };
            return Err(Error::with(kind_of(rc), format!("database error: {msg}")));
        }
        Ok(())
    }

    fn run(&self, sql: &str, params: &[Value], mut on_row: impl FnMut(&Rc<[String]>, Row)) -> Result<usize> {
        let c = cstring(sql)?;
        let mut stmt = ptr::null_mut();
        // SAFETY: valid handle and SQL; stmt finalized below on every path.
        let rc = unsafe { sqlite3_prepare_v2(self.raw, c.as_ptr(), -1, &mut stmt, ptr::null_mut()) };
        if rc != SQLITE_OK {
            return Err(Error::with(
                kind_of(rc),
                format!("database error: {} (in: {})", self.errmsg(), first_line(sql)),
            ));
        }
        // SAFETY: stmt is prepared; each name is a NUL-terminated string owned by stmt and
        // copied before the statement is finalized.
        let names: Rc<[String]> = unsafe {
            (0..sqlite3_column_count(stmt))
                .map(|i| {
                    let p = sqlite3_column_name(stmt, i);
                    if p.is_null() {
                        String::new()
                    } else {
                        CStr::from_ptr(p).to_string_lossy().into_owned()
                    }
                })
                .collect()
        };
        let result = (|| {
            for (i, p) in params.iter().enumerate() {
                let idx = (i + 1) as c_int;
                // SAFETY: stmt is a prepared statement; text is copied (TRANSIENT).
                let rc = unsafe {
                    match p {
                        Value::Null => sqlite3_bind_null(stmt, idx),
                        Value::Int(v) => sqlite3_bind_int64(stmt, idx, *v),
                        Value::Text(s) => sqlite3_bind_text(
                            stmt,
                            idx,
                            s.as_ptr() as *const c_char,
                            s.len() as c_int,
                            SQLITE_TRANSIENT,
                        ),
                    }
                };
                if rc != SQLITE_OK {
                    return Err(Error::new(format!("database bind error: {}", self.errmsg())));
                }
            }
            loop {
                // SAFETY: stepping a prepared statement.
                let rc = unsafe { sqlite3_step(stmt) };
                match rc {
                    SQLITE_ROW => {
                        let n = unsafe { sqlite3_column_count(stmt) };
                        let mut row = Vec::with_capacity(n as usize);
                        for i in 0..n {
                            // SAFETY: i < column count; text pointer valid until next step.
                            let v = unsafe {
                                match sqlite3_column_type(stmt, i) {
                                    SQLITE_NULL => Value::Null,
                                    SQLITE_INTEGER => Value::Int(sqlite3_column_int64(stmt, i)),
                                    _ => {
                                        let p = sqlite3_column_text(stmt, i);
                                        let len = sqlite3_column_bytes(stmt, i) as usize;
                                        if p.is_null() {
                                            Value::Null
                                        } else {
                                            let bytes = std::slice::from_raw_parts(p, len);
                                            Value::Text(String::from_utf8_lossy(bytes).into_owned())
                                        }
                                    }
                                }
                            };
                            row.push(v);
                        }
                        on_row(&names, row);
                    }
                    SQLITE_DONE => break,
                    _ => {
                        return Err(Error::with(
                            kind_of(rc),
                            format!("database error: {} (in: {})", self.errmsg(), first_line(sql)),
                        ))
                    }
                }
            }
            Ok(unsafe { sqlite3_changes(self.raw) } as usize)
        })();
        // SAFETY: finalize the statement exactly once.
        unsafe {
            sqlite3_finalize(stmt);
        }
        result
    }

    /// Execute a statement with parameters; returns the number of changed rows.
    pub fn execute(&self, sql: &str, params: &[Value]) -> Result<usize> {
        self.run(sql, params, |_, _| {})
    }

    pub fn query(&self, sql: &str, params: &[Value]) -> Result<Vec<Row>> {
        let mut rows = Vec::new();
        self.run(sql, params, |_, r| rows.push(r))?;
        Ok(rows)
    }

    pub fn query_one(&self, sql: &str, params: &[Value]) -> Result<Option<Row>> {
        Ok(self.query(sql, params)?.into_iter().next())
    }

    pub fn begin(&self) -> Result<()> {
        self.exec("BEGIN IMMEDIATE;")
    }
    pub fn commit(&self) -> Result<()> {
        self.exec("COMMIT;")
    }
    /// Run `f` in one transaction (`BEGIN IMMEDIATE`): committed when `f` succeeds, rolled
    /// back when `f` fails or the commit itself fails (rulebook §15: transactions go
    /// through this helper).
    ///
    /// # Errors
    /// The error of `BEGIN`, of `f`, or of `COMMIT` (kind [`ErrorKind::Busy`] when the
    /// database stayed locked past its timeout).
    pub fn transaction<T>(&self, f: impl FnOnce(&Db) -> Result<T>) -> Result<T> {
        self.begin()?;
        let out = f(self).and_then(|v| self.commit().map(|()| v));
        if out.is_err() {
            self.rollback();
        }
        out
    }

    /// Rows read into a named type (rulebook §15: by column name, not position).
    ///
    /// # Errors
    /// A database error, or the type's own error (a missing column, an unexpected NULL).
    pub fn query_as<T: FromRow>(&self, sql: &str, params: &[Value]) -> Result<Vec<T>> {
        let mut rows = Vec::new();
        self.run(sql, params, |names, values| rows.push(NamedRow { names: names.clone(), values }))?;
        rows.iter().map(T::from_row).collect()
    }

    /// The first row read into a named type, if there is one.
    ///
    /// # Errors
    /// As [`Db::query_as`].
    pub fn query_one_as<T: FromRow>(&self, sql: &str, params: &[Value]) -> Result<Option<T>> {
        Ok(self.query_as(sql, params)?.into_iter().next())
    }

    pub fn rollback(&self) {
        // Rolling back after an error: the first error is the one reported.
        let _ = self.exec("ROLLBACK;");
    }
}

fn first_line(s: &str) -> &str {
    s.trim().lines().next().unwrap_or("")
}

pub mod backups;
mod meta;
mod schema;
pub use meta::EncoderLive;
pub use schema::{ensure_schema, ensure_schema_logged, ensure_schema_of_copy, SCHEMA_VERSION};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::schema::ensure_schema;

    fn temp_db(name: &str) -> (Db, std::path::PathBuf) {
        let dir = std::env::temp_dir().join(format!("mv-db-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.sqlite");
        let db = Db::open(&path).unwrap();
        ensure_schema(&db).unwrap();
        (db, dir)
    }

    /// The `CHECK (col IN (...))` values of one table's column in the schema.
    #[test]
    fn text_enum_round_trips_and_refuses_unknown_text() {
        use crate::encoder::queue::JobStatus;
        for s in JobStatus::ALL {
            assert_eq!(s.as_str().parse::<JobStatus>().unwrap(), *s);
        }
        let e = "paused".parse::<JobStatus>().unwrap_err();
        assert_eq!((e.kind(), e.msg()), (ErrorKind::Parse, "unknown JobStatus \"paused\""));
    }

    struct P {
        name: String,
        seq: i64,
        notes: Option<String>,
        status: crate::projects::store::ProjectStatus,
    }

    impl FromRow for P {
        fn from_row(r: &NamedRow) -> Result<P> {
            Ok(P { name: r.text("name")?, seq: r.int("seq")?, notes: r.opt_text("notes")?, status: r.parse("status")? })
        }
    }

    #[test]
    fn rows_are_read_by_column_name_and_null_is_explicit() {
        let (db, dir) = temp_db("named");
        // A table of its own: the helpers are tested apart from any owner's table.
        db.exec(
            "CREATE TABLE t(id TEXT PRIMARY KEY, name TEXT NOT NULL, status TEXT NOT NULL, notes TEXT, seq INTEGER);",
        )
        .unwrap();
        db.execute("INSERT INTO t(id,name,status,seq) VALUES ('a','Field','open',7)", &[]).unwrap();
        let p: P = db.query_one_as("SELECT seq, status, notes, name FROM t", &[]).unwrap().unwrap();
        assert_eq!(
            (p.name.as_str(), p.seq, p.notes, p.status),
            ("Field", 7, None, crate::projects::store::ProjectStatus::Open)
        );
        let e = db.query_as::<P>("SELECT name, seq, status FROM t", &[]).err().unwrap();
        assert_eq!((e.kind(), e.msg()), (ErrorKind::Parse, "database: the query has no column \"notes\""));
        let row = db.query("SELECT notes FROM t", &[]).unwrap();
        assert_eq!(row[0][0], Value::Null);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn transaction_commits_on_success_and_rolls_back_on_error() {
        let (db, dir) = temp_db("tx");
        db.exec("CREATE TABLE t(id TEXT PRIMARY KEY);").unwrap();
        let ins = |id: &str| db.execute("INSERT INTO t(id) VALUES (?1)", &[id.into()]);
        db.transaction(|_| ins("kept")).unwrap();
        let e = db.transaction(|_| ins("dropped").and_then(|_| Err::<usize, _>(Error::new("refused".into()))));
        assert_eq!(e.unwrap_err().msg(), "refused");
        let ids: Vec<String> = db.query("SELECT id FROM t", &[]).unwrap().into_iter().map(|r| r[0].s()).collect();
        assert_eq!(ids, vec!["kept".to_string()]);
        // The connection is usable again: no transaction was left open.
        db.transaction(|_| ins("again")).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn an_attached_database_is_read_only_and_a_commit_elsewhere_changes_the_data_version() {
        let (db, dir) = temp_db("attach");
        // A path with characters a URI would read as its own.
        let path = dir.join("odd ?#%.sqlite");
        let other = Db::open(&path).unwrap();
        other.exec("CREATE TABLE t(id TEXT);").unwrap();
        let before = db.data_version().unwrap();
        let copy = Db::create_unsynced(&dir.join("copy.sqlite")).unwrap();
        copy.attach_readonly(&path, "live").unwrap();
        copy.exec("CREATE TABLE c AS SELECT id FROM live.t;").unwrap();
        assert!(copy.exec("INSERT INTO live.t VALUES ('x');").unwrap_err().msg().contains("readonly"));
        assert!(copy.attach_readonly(&dir.join("none.sqlite"), "gone").is_err(), "never made");
        assert_eq!(db.data_version().unwrap(), before, "nothing was committed to it");
        Db::open(&dir.join("t.sqlite")).unwrap().exec("CREATE TABLE seen(id TEXT);").unwrap();
        assert_ne!(db.data_version().unwrap(), before);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_failed_commit_rolls_back_and_leaves_the_connection_usable() {
        // Regression (E1): a COMMIT that fails left the connection inside the transaction, so
        // serve's next BEGIN failed until it restarted. A deferred foreign-key violation makes
        // COMMIT itself fail (SQLite keeps the transaction open when it does).
        let (db, dir) = temp_db("commitfail");
        db.exec("CREATE TABLE parent(id TEXT PRIMARY KEY); CREATE TABLE child(parent_id TEXT NOT NULL REFERENCES parent(id));")
            .unwrap();
        let e = db.transaction(|db| {
            db.exec("PRAGMA defer_foreign_keys = ON;")?;
            db.execute("INSERT INTO child(parent_id) VALUES ('no-such-parent')", &[])
        });
        assert!(e.unwrap_err().msg().contains("FOREIGN KEY"), "the COMMIT failed");
        assert!(db.query("SELECT parent_id FROM child", &[]).unwrap().is_empty(), "rolled back");
        db.transaction(|db| db.exec("SELECT 1;")).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }
}
