//! The encoder queue's answer for the health file (PLAN.md D34): failed encodes not tried
//! again. Part of the queue (rulebook §15: only the queue reads `encoder_jobs`).

use super::{s, JobStatus};
use crate::db::{Db, FromRow, NamedRow};
use crate::error::Result;

/// The mags (ids) with an encode that failed at or after `since` (ISO time) and was not
/// tried again: no later job of the same type for that mag is waiting, running or done.
/// For the health file (PLAN.md D34).
///
/// # Errors
/// A database error.
pub fn failed_since(db: &Db, since: &str) -> Result<Vec<String>> {
    let rows: Vec<MagRef> = db.query_as(
        "SELECT DISTINCT j.mag_id AS mag_id FROM encoder_jobs j WHERE j.status = ?1 AND j.finished_at >= ?2
         AND NOT EXISTS (SELECT 1 FROM encoder_jobs k WHERE k.mag_id = j.mag_id AND k.type = j.type
           AND k.created_at > j.created_at AND k.status IN (?3, ?4, ?5))
         ORDER BY j.mag_id",
        &[s(JobStatus::Failed), since.into(), s(JobStatus::Queued), s(JobStatus::Running), s(JobStatus::Done)],
    )?;
    Ok(rows.into_iter().map(|r| r.mag_id).collect())
}

struct MagRef {
    mag_id: String,
}

impl FromRow for MagRef {
    fn from_row(r: &NamedRow) -> Result<Self> {
        Ok(MagRef { mag_id: r.text("mag_id")? })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_encode_counts_until_a_later_job_of_its_type_is_queued() {
        let s = crate::testkit::server("queue_failed_since");
        crate::testkit::project(&s.db, "p1", "Lions", crate::projects::Kind::Real, None);
        crate::testkit::mag(&s.db, "m1", "p1", &[("C0001.MP4", b"x")]);
        let add = |id: &str, status: &str, created: &str| {
            s.db.execute(
                "INSERT INTO encoder_jobs(id, type, mag_id, profile_id, status, clips_total, output_root, requested_by,
                 created_at, finished_at) VALUES (?1, '320p', 'm1', 'p', ?2, 1, 'x', 'me', ?3, ?3)",
                &[id.into(), status.into(), created.into()],
            )
            .unwrap();
        };
        add("e1", "failed", "2026-12-18T10:00:00Z");
        assert_eq!(failed_since(&s.db, "2026-12-11T00:00:00Z").unwrap(), ["m1"]);
        assert!(failed_since(&s.db, "2026-12-19T00:00:00Z").unwrap().is_empty());
        add("e2", "queued", "2026-12-18T11:00:00Z");
        assert!(failed_since(&s.db, "2026-12-11T00:00:00Z").unwrap().is_empty());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
