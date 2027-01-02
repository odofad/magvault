//! The tables as this build makes them (`CREATE … IF NOT EXISTS`); an older database is
//! brought here by the upgrade steps in `schema`.

/// The tables. `seq` is a project's place in the order (`projects::store::next_order`).
/// (Comments here, not in the SQL, keep the stored schema text the same for old and new
/// databases.)
pub(super) const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS projects (
  id              TEXT PRIMARY KEY,
  name            TEXT NOT NULL,
  season_or_year  TEXT,
  notes           TEXT,
  status          TEXT NOT NULL DEFAULT 'open' CHECK (status IN ('open','closed')),
  created_at      TEXT NOT NULL,
  updated_at      TEXT NOT NULL,
  seq             INTEGER NOT NULL DEFAULT 0,
  -- `fps=25 res=HD gop=intra`; no fps: the first mag with video sets it.
  requirements    TEXT,
  -- temp: created by ingest `n` (or an unknown project on upload); not encoded.
  -- real: created in the Project manager. Projects from schema 2 migrate as real.
  kind            TEXT NOT NULL DEFAULT 'temp' CHECK (kind IN ('temp','real','unassigned')),
  approved_at     TEXT,
  approved_by     TEXT,
  merged_into     TEXT REFERENCES projects(id),
  -- The number the next mag to join gets (schema 7, PLAN.md D3), never lowered.
  next_mag_number INTEGER NOT NULL DEFAULT 1
);

CREATE TABLE IF NOT EXISTS project_log (
  id          INTEGER PRIMARY KEY,
  project_id  TEXT NOT NULL REFERENCES projects(id),
  mag_id      TEXT,
  at          TEXT NOT NULL,
  level       TEXT NOT NULL CHECK (level IN ('INFO','WARN','ERROR')),
  message     TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS mags (
  id                TEXT PRIMARY KEY,
  folder            TEXT NOT NULL UNIQUE,
  shoot_date        TEXT NOT NULL,
  camera_profile_id TEXT,
  file_format       TEXT NOT NULL,
  gamma             TEXT NOT NULL,
  gamut             TEXT NOT NULL,
  status            TEXT NOT NULL CHECK (status IN ('ingesting','online','cold','pulling','failed')),
  logging_complete  INTEGER NOT NULL DEFAULT 0,
  size_bytes        INTEGER NOT NULL,
  file_count        INTEGER NOT NULL,
  source_label      TEXT,
  ingested_by       TEXT NOT NULL,
  ingested_at       TEXT NOT NULL,
  -- The person whose account the mag arrived under and the computer it came from (schema 20,
  -- D83); no person for a computer of several, and both empty for mags made before.
  taken_in_by       TEXT NOT NULL DEFAULT '',
  taken_in_on       TEXT NOT NULL DEFAULT '',
  notes             TEXT,
  updated_at        TEXT NOT NULL,
  -- A card of several cameras the operator accepted (schema 9): `Mixed` in its name, D2.
  mixed_cameras     INTEGER NOT NULL DEFAULT 0,
  -- The facts from ingest (schema 10, D37, D39, D40); empty for mags made before.
  location          TEXT NOT NULL DEFAULT '',
  kind              TEXT NOT NULL DEFAULT '' CHECK (kind IN ('','video','photo','mixed')),
  camera_operator   TEXT NOT NULL DEFAULT '',
  -- The project the card was shot for, chosen at ingest; a merge moves it to its target.
  primary_project_id TEXT REFERENCES projects(id),
  -- The logging changed after it was marked complete (schema 16): it wants a new sign-off.
  logging_edited    INTEGER NOT NULL DEFAULT 0
);

-- Which projects a mag is in, and its number in each (schema 7, PLAN.md D3). A link is
-- never deleted, only marked removed, so a mag that rejoins gets its old number back.
CREATE TABLE IF NOT EXISTS mag_projects (
  mag_id      TEXT NOT NULL REFERENCES mags(id),
  project_id  TEXT NOT NULL REFERENCES projects(id),
  mag_number  INTEGER NOT NULL,
  added_at    TEXT NOT NULL,
  added_by    TEXT NOT NULL,
  removed_at  TEXT,
  removed_by  TEXT,
  PRIMARY KEY (mag_id, project_id),
  UNIQUE (project_id, mag_number)
);

CREATE TABLE IF NOT EXISTS clips (
  id                TEXT PRIMARY KEY,
  mag_id            TEXT NOT NULL REFERENCES mags(id),
  relative_path     TEXT NOT NULL,
  original_filename TEXT NOT NULL,
  size              INTEGER NOT NULL,
  checksum          TEXT NOT NULL,
  duration_ms       INTEGER,
  fps               TEXT,
  -- The rate it was recorded at, when the camera says it (schema 15, D39); `fps` is the
  -- playback rate. Slow motion follows from the two until the logger corrects it.
  recorded_fps      TEXT,
  width             INTEGER,
  height            INTEGER,
  audio_streams     INTEGER,
  audio_channels    TEXT,
  proxy_status      TEXT NOT NULL DEFAULT 'none' CHECK (proxy_status IN ('none','pending','ready','failed')),
  hq_status         TEXT NOT NULL DEFAULT 'none' CHECK (hq_status IN ('none','pending','ready','failed')),
  -- Its place in the mag's manifest, from 1: never changed, never given again (D9).
  clip_number       INTEGER NOT NULL,
  -- A photo (schema 19, D30, D40): the kinds of its files (`RAW + JPEG`), when it was taken by
  -- the camera's own clock, the number of its burst's first photo, and the camera's settings.
  kind              TEXT NOT NULL DEFAULT 'video' CHECK (kind IN ('video','photo')),
  photo_files       TEXT NOT NULL DEFAULT '',
  taken_at          TEXT NOT NULL DEFAULT '',
  burst             INTEGER,
  camera_settings   TEXT NOT NULL DEFAULT '',
  -- Logging (schema 15, D39); words of `cliplog::values`, empty when not set. `location`
  -- empty: the mag's.
  clip_type         TEXT NOT NULL DEFAULT '',
  shot_size         TEXT NOT NULL DEFAULT '',
  location          TEXT NOT NULL DEFAULT '',
  description       TEXT,
  rating            INTEGER CHECK (rating BETWEEN 1 AND 5),
  slow_motion       INTEGER NOT NULL DEFAULT 0,
  slow_motion_set   TEXT NOT NULL DEFAULT 'auto' CHECK (slow_motion_set IN ('auto','yes','no')),
  created_at        TEXT NOT NULL,
  updated_at        TEXT NOT NULL,
  UNIQUE (mag_id, relative_path),
  UNIQUE (mag_id, clip_number)
);

CREATE TABLE IF NOT EXISTS files (
  mag_id         TEXT NOT NULL REFERENCES mags(id),
  relative_path  TEXT NOT NULL,
  size           INTEGER NOT NULL,
  mtime          TEXT NOT NULL,
  sha256         TEXT NOT NULL,
  role           TEXT NOT NULL CHECK (role IN ('media','sidecar','other')),
  clip_id        TEXT REFERENCES clips(id),
  PRIMARY KEY (mag_id, relative_path)
);

-- A clip's movements, people (ids on the people list) and animals (ids of the species
-- catalogue), in the order they were picked (schema 15, D39).
CREATE TABLE IF NOT EXISTS clip_movements (
  clip_id  TEXT NOT NULL REFERENCES clips(id),
  position INTEGER NOT NULL,
  movement TEXT NOT NULL,
  PRIMARY KEY (clip_id, movement)
);
CREATE TABLE IF NOT EXISTS clip_people (
  clip_id  TEXT NOT NULL REFERENCES clips(id),
  position INTEGER NOT NULL,
  person   TEXT NOT NULL,
  PRIMARY KEY (clip_id, person)
);
CREATE TABLE IF NOT EXISTS clip_animals (
  clip_id  TEXT NOT NULL REFERENCES clips(id),
  position INTEGER NOT NULL,
  animal   TEXT NOT NULL,
  PRIMARY KEY (clip_id, animal)
);

-- What an outside tool offers for a mag's logging, while its import file is there (schema 17,
-- D31). `confidence` in hundredths; NULL: the tool does not say.
CREATE TABLE IF NOT EXISTS imports (
  file    TEXT PRIMARY KEY,
  source  TEXT NOT NULL,
  mag_id  TEXT NOT NULL REFERENCES mags(id),
  created TEXT NOT NULL,
  sha256  TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS import_values (
  file       TEXT NOT NULL REFERENCES imports(file),
  clip_id    TEXT NOT NULL REFERENCES clips(id),
  animal     TEXT NOT NULL,
  confidence INTEGER,
  PRIMARY KEY (file, clip_id, animal)
);

-- A mag with an integrity problem, and what serve found when it compared its files and its
-- copies (schema 18, D66). One row a mag, kept after it is mended.
CREATE TABLE IF NOT EXISTS damage (
  mag_id    TEXT PRIMARY KEY REFERENCES mags(id) ON DELETE CASCADE,
  found_at  TEXT NOT NULL,
  step      TEXT NOT NULL CHECK (step IN ('look','looked','put','mended')),
  -- How far a look or a put is.
  percent   INTEGER NOT NULL DEFAULT 0,
  looked_at TEXT,
  -- The copy to put the files back from (a snapshot's name or a zmag's), and who asked.
  source    TEXT,
  asked_by  TEXT,
  -- How many files were put back, and when the whole mag checked out.
  put_back  INTEGER NOT NULL DEFAULT 0,
  mended_at TEXT,
  -- Why the last look or put did not work.
  error     TEXT
);
CREATE TABLE IF NOT EXISTS damage_files (
  mag_id        TEXT NOT NULL REFERENCES damage(mag_id) ON DELETE CASCADE,
  relative_path TEXT NOT NULL,
  what          TEXT NOT NULL CHECK (what IN ('differs','missing','unreadable','catalogue-wrong','list-wrong','not-from-card')),
  PRIMARY KEY (mag_id, relative_path)
);
-- `source`: a snapshot's name, or a zmag's. `good`: how many of the damaged files are good
-- there. `position`: the order the screen shows them in.
CREATE TABLE IF NOT EXISTS damage_copies (
  mag_id     TEXT NOT NULL REFERENCES damage(mag_id) ON DELETE CASCADE,
  position   INTEGER NOT NULL,
  kind       TEXT NOT NULL CHECK (kind IN ('snapshot','zmag')),
  source     TEXT NOT NULL,
  state      TEXT NOT NULL CHECK (state IN ('good','partly','bad','away')),
  good       INTEGER NOT NULL,
  -- When its files were last found right or wrong; when a snapshot was taken.
  checked_at TEXT NOT NULL,
  taken_at   TEXT NOT NULL DEFAULT '',
  PRIMARY KEY (mag_id, source)
);

-- Notes on a clip, or on the mag (`clip_id` empty): only ever added (schema 15, D41).
CREATE TABLE IF NOT EXISTS notes (
  id      INTEGER PRIMARY KEY,
  mag_id  TEXT NOT NULL REFERENCES mags(id),
  clip_id TEXT REFERENCES clips(id),
  at      TEXT NOT NULL,
  by      TEXT NOT NULL,
  text    TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS clip_field_times (
  clip_id    TEXT NOT NULL REFERENCES clips(id),
  field      TEXT NOT NULL,
  edited_at  TEXT NOT NULL,
  edited_by  TEXT NOT NULL,
  PRIMARY KEY (clip_id, field)
);

-- Events for outside scripts (schema 5, PLAN.md D29): recorded in the step's own
-- transaction, written out as files in the events folder by serve, then deleted here.
-- AUTOINCREMENT: a seq is never given out twice, even after its row is gone.
CREATE TABLE IF NOT EXISTS event_outbox (
  seq    INTEGER PRIMARY KEY AUTOINCREMENT,
  at     TEXT NOT NULL,
  event  TEXT NOT NULL,
  body   TEXT NOT NULL
);

-- Drives the root helper refused because SMART calls them failing (schema 4): shown red and
-- skipped in the Zmag manager's drive lists. Kept by serial; the kernel name moves.
CREATE TABLE IF NOT EXISTS failing_drives (
  serial   TEXT PRIMARY KEY,
  said     TEXT NOT NULL,
  seen_at  TEXT NOT NULL,
  seen_by  TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS zmags (
  id             TEXT PRIMARY KEY,
  role           TEXT NOT NULL CHECK (role IN ('primary','backup')),
  pool_guid      TEXT NOT NULL UNIQUE,
  station        TEXT NOT NULL DEFAULT 'local',
  capacity_bytes INTEGER,
  created_at     TEXT NOT NULL,
  last_seen_at   TEXT,
  notes          TEXT
);

CREATE TABLE IF NOT EXISTS placements (
  id          TEXT PRIMARY KEY,
  mag_id      TEXT NOT NULL REFERENCES mags(id),
  zmag_id     TEXT NOT NULL REFERENCES zmags(id),
  copy_number INTEGER,
  status      TEXT NOT NULL CHECK (status IN ('copying','complete','failed','suspect')),
  copied_at   TEXT,
  verified_at TEXT,
  error       TEXT,
  notes       TEXT,
  check_asked INTEGER NOT NULL DEFAULT 0,
  UNIQUE (mag_id, zmag_id)
);

CREATE TABLE IF NOT EXISTS exports (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL UNIQUE,
  project_id  TEXT REFERENCES projects(id),
  created_by  TEXT NOT NULL,
  created_at  TEXT NOT NULL,
  updated_at  TEXT NOT NULL,
  notes       TEXT,
  removed_at  TEXT
);

CREATE TABLE IF NOT EXISTS export_mags (
  export_id   TEXT NOT NULL REFERENCES exports(id),
  mag_id      TEXT NOT NULL REFERENCES mags(id),
  state       TEXT NOT NULL DEFAULT 'queued' CHECK (state IN ('queued','pulling','checking','copying','done','failed')),
  error       TEXT,
  added_at    TEXT NOT NULL,
  done_at     TEXT,
  changed     TEXT,
  hash_error  TEXT,
  check_asked INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (export_id, mag_id)
);

CREATE TABLE IF NOT EXISTS cold_pull_requests (
  id           TEXT PRIMARY KEY,
  mag_id       TEXT NOT NULL REFERENCES mags(id),
  zmag_id      TEXT REFERENCES zmags(id),
  export_id    TEXT REFERENCES exports(id),
  requested_by TEXT NOT NULL,
  status       TEXT NOT NULL CHECK (status IN ('pending','dock_needed','pulling','complete','failed','cancelled')),
  error        TEXT,
  created_at   TEXT NOT NULL,
  completed_at TEXT,
  notes        TEXT
);

CREATE TABLE IF NOT EXISTS encoder_jobs (
  id               TEXT PRIMARY KEY,
  type             TEXT NOT NULL CHECK (type IN ('320p','hq','custom')),
  mag_id           TEXT NOT NULL REFERENCES mags(id),
  profile_id       TEXT NOT NULL,
  priority         INTEGER NOT NULL DEFAULT 0,
  status           TEXT NOT NULL CHECK (status IN ('queued','running','done','failed','cancelled')),
  cancel_requested INTEGER NOT NULL DEFAULT 0,
  clips_total      INTEGER NOT NULL,
  clips_done       INTEGER NOT NULL DEFAULT 0,
  progress         INTEGER NOT NULL DEFAULT 0,
  output_root      TEXT NOT NULL,
  attempts         INTEGER NOT NULL DEFAULT 0,
  requested_by     TEXT NOT NULL,
  created_at       TEXT NOT NULL,
  started_at       TEXT,
  finished_at      TEXT,
  error            TEXT
);

CREATE TABLE IF NOT EXISTS encoder_job_clips (
  job_id  TEXT NOT NULL REFERENCES encoder_jobs(id),
  clip_id TEXT NOT NULL REFERENCES clips(id),
  status  TEXT NOT NULL DEFAULT 'queued' CHECK (status IN ('queued','running','done','failed')),
  error   TEXT,
  PRIMARY KEY (job_id, clip_id)
);

CREATE TABLE IF NOT EXISTS copy_jobs (
  id               TEXT PRIMARY KEY,
  kind             TEXT NOT NULL CHECK (kind IN ('zmag_copy','export_copy','incoming_commit')),
  mag_id           TEXT REFERENCES mags(id),
  zmag_id          TEXT REFERENCES zmags(id),
  export_id        TEXT REFERENCES exports(id),
  status           TEXT NOT NULL CHECK (status IN ('queued','running','done','failed','cancelled')),
  cancel_requested INTEGER NOT NULL DEFAULT 0,
  bytes_total      INTEGER,
  bytes_done       INTEGER NOT NULL DEFAULT 0,
  attempts         INTEGER NOT NULL DEFAULT 0,
  requested_by     TEXT NOT NULL,
  created_at       TEXT NOT NULL,
  started_at       TEXT,
  finished_at      TEXT,
  error            TEXT
);

CREATE INDEX IF NOT EXISTS clips_by_mag      ON clips(mag_id);
CREATE INDEX IF NOT EXISTS notes_by_mag     ON notes(mag_id);
CREATE INDEX IF NOT EXISTS files_by_clip     ON files(clip_id);
CREATE INDEX IF NOT EXISTS placements_by_mag ON placements(mag_id);
CREATE INDEX IF NOT EXISTS jobs_queue        ON encoder_jobs(status, priority DESC, created_at);
"#;

#[cfg(test)]
mod tests {
    use super::SCHEMA;

    #[test]
    fn every_table_and_index_is_made_only_when_missing() {
        // ensure_schema runs this text on every start: nothing in it may fail on a database
        // that has the table already.
        for what in ["CREATE TABLE ", "CREATE INDEX ", "CREATE UNIQUE INDEX "] {
            let all = SCHEMA.matches(what).count();
            let guarded = SCHEMA.matches(&format!("{what}IF NOT EXISTS ")).count();
            assert_eq!(all, guarded, "{what}");
        }
        assert!(SCHEMA.matches("CREATE TABLE ").count() > 10);
    }
}
