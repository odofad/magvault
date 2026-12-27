-- The published catalogue, schema magvault-catalogue/1 (docs/formats.md). Within /1 a table
-- or a column may be added; nothing is removed, renamed or given another meaning.
CREATE TABLE meta (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
) WITHOUT ROWID;
CREATE TABLE projects (
  uuid       TEXT PRIMARY KEY,
  name       TEXT NOT NULL,
  kind       TEXT NOT NULL,
  status     TEXT NOT NULL,
  season     TEXT NOT NULL,
  created_at TEXT NOT NULL
) WITHOUT ROWID;
CREATE TABLE mags (
  uuid                 TEXT PRIMARY KEY,
  folder               TEXT NOT NULL UNIQUE,
  display_name         TEXT NOT NULL,
  shoot_day            TEXT NOT NULL,
  location             TEXT NOT NULL,
  camera               TEXT NOT NULL,
  kind                 TEXT NOT NULL,
  file_format          TEXT NOT NULL,
  gamma                TEXT NOT NULL,
  gamut                TEXT NOT NULL,
  state                TEXT NOT NULL,
  size_bytes           INTEGER NOT NULL,
  file_count           INTEGER NOT NULL,
  logging_complete     INTEGER NOT NULL,
  ingested_at          TEXT NOT NULL,
  primary_project_uuid TEXT NOT NULL,
  camera_operator      TEXT NOT NULL,
  logging_edited       INTEGER NOT NULL,
  mixed_cameras        INTEGER NOT NULL,
  notes                TEXT NOT NULL
) WITHOUT ROWID;
CREATE TABLE mag_projects (
  mag_uuid     TEXT NOT NULL,
  project_uuid TEXT NOT NULL,
  number       INTEGER NOT NULL,
  display_name TEXT NOT NULL,
  position     INTEGER NOT NULL,
  PRIMARY KEY (mag_uuid, project_uuid)
) WITHOUT ROWID;
CREATE TABLE files (
  mag_uuid  TEXT NOT NULL,
  path      TEXT NOT NULL,
  size      INTEGER NOT NULL,
  sha256    TEXT NOT NULL,
  role      TEXT NOT NULL,
  clip_uuid TEXT NOT NULL,
  PRIMARY KEY (mag_uuid, path)
) WITHOUT ROWID;
CREATE TABLE clips (
  uuid           TEXT PRIMARY KEY,
  mag_uuid       TEXT NOT NULL,
  path           TEXT NOT NULL,
  kind           TEXT NOT NULL,
  duration_ms    INTEGER,
  fps            TEXT NOT NULL,
  width          INTEGER,
  height         INTEGER,
  audio_channels TEXT NOT NULL,
  description    TEXT NOT NULL,
  rating         INTEGER,
  slow_motion    INTEGER NOT NULL,
  number          INTEGER NOT NULL,
  name            TEXT NOT NULL,
  type            TEXT NOT NULL,
  size            TEXT NOT NULL,
  location        TEXT NOT NULL,
  notes           TEXT NOT NULL,
  slow_motion_set TEXT NOT NULL,
  recorded_fps    TEXT NOT NULL,
  files           TEXT NOT NULL,
  taken_at        TEXT NOT NULL,
  burst           INTEGER,
  camera_settings TEXT NOT NULL
) WITHOUT ROWID;
CREATE TABLE clip_movements (
  clip_uuid TEXT NOT NULL,
  position  INTEGER NOT NULL,
  movement  TEXT NOT NULL,
  PRIMARY KEY (clip_uuid, position)
) WITHOUT ROWID;
CREATE TABLE clip_animals (
  clip_uuid  TEXT NOT NULL,
  position   INTEGER NOT NULL,
  species_id TEXT NOT NULL,
  PRIMARY KEY (clip_uuid, position)
) WITHOUT ROWID;
CREATE TABLE species (
  id          TEXT PRIMARY KEY,
  name        TEXT NOT NULL,
  scientific  TEXT NOT NULL,
  other_names TEXT NOT NULL,
  other_ids   TEXT NOT NULL,
  retired     INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE project_species (
  project_uuid TEXT NOT NULL,
  species_id   TEXT NOT NULL,
  clips        INTEGER NOT NULL,
  PRIMARY KEY (project_uuid, species_id)
) WITHOUT ROWID;
CREATE TABLE logging_values (
  field    TEXT NOT NULL,
  value    TEXT NOT NULL,
  label    TEXT NOT NULL,
  key      TEXT NOT NULL,
  position INTEGER NOT NULL,
  PRIMARY KEY (field, value)
) WITHOUT ROWID;
CREATE TABLE proxies (
  clip_uuid TEXT NOT NULL,
  kind      TEXT NOT NULL,
  path      TEXT NOT NULL,
  status    TEXT NOT NULL,
  PRIMARY KEY (clip_uuid, kind)
) WITHOUT ROWID;
CREATE TABLE copies (
  mag_uuid    TEXT NOT NULL,
  zmag        TEXT NOT NULL,
  role        TEXT NOT NULL,
  status      TEXT NOT NULL,
  verified_at TEXT NOT NULL,
  PRIMARY KEY (mag_uuid, zmag)
) WITHOUT ROWID;
CREATE TABLE exports (
  name     TEXT NOT NULL,
  mag_uuid TEXT NOT NULL,
  state    TEXT NOT NULL,
  PRIMARY KEY (name, mag_uuid)
) WITHOUT ROWID;
CREATE TABLE locations (
  name    TEXT PRIMARY KEY,
  retired INTEGER NOT NULL
) WITHOUT ROWID;
