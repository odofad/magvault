-- Fills the general catalogue (`main`) from the live database (`live`) and what the files
-- say (`temp`, see build.rs), in one read transaction. Every insert is in key order, so the
-- same content gives the same file. A mag still arriving, or one that failed, is left out
-- with all it has; so is a project merged into another.
BEGIN;
INSERT INTO projects
SELECT id, name, kind, status, COALESCE(season_or_year, ''), created_at
FROM live.projects WHERE merged_into IS NULL ORDER BY id;

INSERT INTO mags
SELECT m.id, m.folder, COALESCE(p.name, f.name, ''), m.shoot_date, m.location, COALESCE(m.camera_profile_id, ''),
       m.kind, m.file_format, m.gamma, m.gamut,
       CASE WHEN m.status = 'cold' AND EXISTS
              (SELECT 1 FROM live.cold_pull_requests c WHERE c.mag_id = m.id AND c.status = 'pulling') THEN 'pulling'
            WHEN m.status = 'cold' AND h.folder IS NOT NULL THEN 'hot_and_cold' ELSE m.status END,
       m.size_bytes, m.file_count, m.logging_complete, m.ingested_at, COALESCE(m.primary_project_id, ''), '',
       m.logging_edited, m.mixed_cameras, COALESCE(m.notes, '')
FROM live.mags m
LEFT JOIN temp.names p ON p.mag = m.id AND p.project = m.primary_project_id
LEFT JOIN temp.names f ON f.mag = m.id AND f.first = 1
LEFT JOIN temp.here h ON h.folder = m.folder
WHERE m.status IN ('online', 'cold', 'pulling') ORDER BY m.id;

INSERT INTO mag_projects
SELECT l.mag_id, l.project_id, l.mag_number, COALESCE(n.name, ''),
       ROW_NUMBER() OVER (PARTITION BY l.mag_id ORDER BY l.added_at, l.rowid)
FROM live.mag_projects l
JOIN mags m ON m.uuid = l.mag_id
LEFT JOIN temp.names n ON n.mag = l.mag_id AND n.project = l.project_id
WHERE l.removed_at IS NULL ORDER BY l.mag_id, l.project_id;

INSERT INTO files
SELECT f.mag_id, f.relative_path, f.size, f.sha256, f.role, COALESCE(f.clip_id, '')
FROM live.files f JOIN mags m ON m.uuid = f.mag_id ORDER BY f.mag_id, f.relative_path;

INSERT INTO clips
SELECT c.id, c.mag_id, c.relative_path, c.kind, c.duration_ms, COALESCE(c.fps, ''), c.width, c.height,
       COALESCE(c.audio_channels, ''), COALESCE(c.description, ''), c.rating, c.slow_motion,
       c.clip_number, COALESCE(n.name, ''), c.clip_type, c.shot_size, c.location,
       COALESCE((SELECT GROUP_CONCAT(text, char(10)) FROM
                  (SELECT text FROM live.notes x WHERE x.clip_id = c.id ORDER BY x.id)), ''),
       c.slow_motion_set, COALESCE(c.recorded_fps, ''), c.photo_files, c.taken_at, c.burst, c.camera_settings
FROM live.clips c JOIN mags m ON m.uuid = c.mag_id LEFT JOIN temp.clip_names n ON n.clip = c.id ORDER BY c.id;

INSERT INTO clip_movements SELECT x.clip_id, x.position, x.movement
FROM live.clip_movements x JOIN clips c ON c.uuid = x.clip_id ORDER BY x.clip_id, x.position;

INSERT INTO clip_animals SELECT x.clip_id, x.position, x.animal
FROM live.clip_animals x JOIN clips c ON c.uuid = x.clip_id ORDER BY x.clip_id, x.position;

INSERT INTO project_species SELECT l.project_uuid, a.species_id, COUNT(*)
FROM clip_animals a JOIN clips c ON c.uuid = a.clip_uuid JOIN mag_projects l ON l.mag_uuid = c.mag_uuid
GROUP BY l.project_uuid, a.species_id ORDER BY l.project_uuid, a.species_id;

INSERT INTO proxies
SELECT c.id, CASE c.kind WHEN 'photo' THEN 'preview' ELSE '320p' END, COALESCE(x.path, ''),
       CASE c.proxy_status WHEN 'ready' THEN CASE WHEN x.path IS NULL THEN 'missing' ELSE 'done' END
                           WHEN 'pending' THEN 'queued' WHEN 'failed' THEN 'failed' ELSE 'missing' END
FROM live.clips c JOIN mags m ON m.uuid = c.mag_id
LEFT JOIN temp.proxy_files x ON x.clip = c.id ORDER BY c.id;

INSERT INTO copies
SELECT p.mag_id, p.zmag_id, z.role, p.status, COALESCE(p.verified_at, '')
FROM live.placements p JOIN live.zmags z ON z.id = p.zmag_id JOIN mags m ON m.uuid = p.mag_id
ORDER BY p.mag_id, p.zmag_id;

INSERT INTO exports
SELECT e.name, x.mag_id, x.state
FROM live.export_mags x JOIN live.exports e ON e.id = x.export_id JOIN mags m ON m.uuid = x.mag_id
ORDER BY e.name, x.mag_id;

INSERT INTO locations SELECT name, retired FROM temp.places ORDER BY name;
COMMIT;
