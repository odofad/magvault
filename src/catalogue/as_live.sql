-- A client's copy of the catalogue read as the live database is: views with the live tables'
-- names over the published ones, so the server's own queries work on it (PLAN.md D41). They
-- hold what Logging reads. They are temporary: the copy itself is never written.
CREATE TEMP VIEW projects AS
SELECT uuid AS id, name, kind, status, NULL AS requirements, NULL AS notes, created_at,
       NULL AS approved_at, NULL AS approved_by, NULL AS merged_into
FROM main.projects;

CREATE TEMP VIEW mags AS
SELECT uuid AS id, folder, shoot_day AS shoot_date, location, camera AS camera_profile_id, mixed_cameras,
       camera_operator, primary_project_uuid AS primary_project_id, notes, logging_complete, logging_edited,
       state AS status
FROM main.mags;

CREATE TEMP VIEW mag_projects AS
SELECT mag_uuid AS mag_id, project_uuid AS project_id, number AS mag_number, position AS added_at,
       NULL AS removed_at, position AS rowid
FROM main.mag_projects;

CREATE TEMP VIEW clips AS
SELECT c.uuid AS id, c.mag_uuid AS mag_id, c.path AS relative_path, c.number AS clip_number, c.duration_ms,
       NULLIF(c.fps, '') AS fps, NULLIF(c.recorded_fps, '') AS recorded_fps, c.width, c.height,
       c.type AS clip_type, c.size AS shot_size, c.location, c.slow_motion_set, c.description, c.rating,
       CASE p.status WHEN 'done' THEN 'ready' WHEN 'queued' THEN 'pending' WHEN 'failed' THEN 'failed'
                     ELSE 'none' END AS proxy_status, {photo}
FROM main.clips c LEFT JOIN main.proxies p ON p.clip_uuid = c.uuid AND p.kind IN ('320p', 'preview');

CREATE TEMP VIEW clip_movements AS
SELECT clip_uuid AS clip_id, position, movement FROM main.clip_movements;

CREATE TEMP VIEW clip_people AS
SELECT clip_uuid AS clip_id, position, person_id AS person FROM main.clip_people;

CREATE TEMP VIEW clip_animals AS
SELECT clip_uuid AS clip_id, position, species_id AS animal FROM main.clip_animals;

CREATE TEMP VIEW notes AS
SELECT position AS id, mag_uuid AS mag_id, NULLIF(clip_uuid, '') AS clip_id, at, by, text FROM main.notes;
