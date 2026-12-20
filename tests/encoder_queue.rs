//! The encoder queue: admin requests as serve applies them, and the transitions the worker
//! makes (PLAN.md "Encoder"; rulebook §7, Wave 4). Encoding itself is in the e2e.

// Setup helpers stop the test where a step fails (clippy.toml allows unwrap in #[test] fns).
#![allow(clippy::unwrap_used)]

mod common;

use common::*;
use magvault::encoder::queue::{self, JobStatus, JobType};
use magvault::projects::Kind;
use magvault::projects::RequestAction as A;

/// An install with a real project holding a mag of two clips, and a temp project holding one.
fn install(name: &str) -> Server {
    let s = server(name);
    project(&s, &uuid(1), "Night", Kind::Real, Some(25));
    project(&s, &uuid(2), "B cam", Kind::Temp, Some(25));
    mag(&s, &uuid(11), &uuid(1), &[("A/C1.MP4", b"one"), ("A/C2.MP4", b"two"), ("A/C1.XML", b"<x/>")]);
    mag(&s, &uuid(12), &uuid(2), &[("A/C1.MP4", b"one")]);
    s
}

fn job_new(s: &Server, mag: &str, profile: &str, files: &[&str]) -> magvault::projects::Outcome {
    apply(
        s,
        &request(A::JobNew, |r| {
            r.encoder_mut().mag = mag.into();
            r.encoder_mut().profile = profile.into();
            r.encoder_mut().files = files.iter().map(|f| f.to_string()).collect();
        }),
    )
}

fn on_job(action: A, job: &str) -> magvault::projects::Request {
    request(action, |r| r.encoder_mut().job = job.into())
}

fn status(s: &Server, job: &str) -> JobStatus {
    queue::job_ref(&s.db, job).unwrap().status
}

/// A 320p job for the real project's mag, as ingest or a merge queues it.
fn proxy_job(s: &Server) -> String {
    proxy_job_at(s, NOW)
}

fn proxy_job_at(s: &Server, now: &str) -> String {
    let clips: Vec<String> =
        magvault::mag::store::clips_of(&s.db, &uuid(11)).unwrap().into_iter().map(|c| c.id).collect();
    queue::create_proxy_job(&s.db, &uuid(11), &folder(&uuid(11)), "default-320p", "op", now, &clips).unwrap()
}

#[test]
fn a_new_job_encodes_the_chosen_clips_of_a_real_projects_mag_into_custom_encode() {
    let s = install("eq-new");
    let o = job_new(&s, &folder(&uuid(11)), "hevc-hq", &["A/C2.MP4"]);
    assert!(o.ok(), "{o:?}");
    let j = queue::jobs(&s.db, 10).unwrap().pop().unwrap();
    assert_eq!((j.kind, j.status, j.clips_total), (JobType::Custom, JobStatus::Queued, 1));
    assert_eq!(j.output_root, format!("custom_encode/{}/hevc-hq", folder(&uuid(11))));
    assert!(job_new(&s, &uuid(11), "hevc-hq", &[]).ok(), "the whole mag, named by UUID");
    assert_eq!(queue::jobs(&s.db, 10).unwrap().iter().map(|j| j.clips_total).max(), Some(2));
}

#[test]
fn a_new_job_is_refused_for_a_temp_projects_mag_an_unknown_profile_mag_or_clip() {
    // Hardware test of 5d6f535: temp-project mags were offered for ad-hoc jobs.
    let s = install("eq-new-refused");
    for (mag, profile, files) in [
        (folder(&uuid(12)), "hevc-hq", vec![]),
        (folder(&uuid(11)), "no-such-profile", vec![]),
        (folder(&uuid(11)), "hevc-hq", vec!["A/C1.XML"]),
        (folder(&uuid(99)), "hevc-hq", vec![]),
    ] {
        let o = job_new(&s, &mag, profile, &files);
        assert!(!o.ok(), "{mag} {profile} {files:?}: {o:?}");
    }
    assert!(queue::jobs(&s.db, 10).unwrap().is_empty(), "no job queued");
    assert_eq!(log_lines(&s, "WARN", "encoder").len(), 4, "each refusal is logged");
}

#[test]
fn pause_and_resume_refuse_a_change_that_changes_nothing() {
    let s = install("eq-pause");
    assert!(!apply(&s, &request(A::EncoderResume, |_| ())).ok(), "not paused");
    assert!(apply(&s, &request(A::EncoderPause, |_| ())).ok());
    assert!(!apply(&s, &request(A::EncoderPause, |_| ())).ok(), "already paused");
    assert!(magvault::encoder::paused(&s.db).unwrap());
    assert!(apply(&s, &request(A::EncoderResume, |_| ())).ok());
    assert!(!magvault::encoder::paused(&s.db).unwrap());
}

#[test]
fn a_queued_job_is_cancelled_at_once_and_a_running_one_is_asked_to_stop() {
    let s = install("eq-cancel");
    let queued = proxy_job(&s);
    assert!(apply(&s, &on_job(A::JobCancel, &queued)).ok());
    assert_eq!(status(&s, &queued), JobStatus::Cancelled);
    assert!(!apply(&s, &on_job(A::JobCancel, &queued)).ok(), "a cancelled job is not cancelled again");
    let running = proxy_job(&s);
    queue::mark_running(&s.db, &running, NOW, 0, 0, "default-320p").unwrap();
    assert!(apply(&s, &on_job(A::JobCancel, &running)).ok());
    assert_eq!(status(&s, &running), JobStatus::Running, "the worker stops it");
    assert!(queue::cancel_requested(&s.db, &running).unwrap());
}

#[test]
fn retry_is_for_failed_or_cancelled_jobs_and_requeue_for_finished_ones() {
    let s = install("eq-retry");
    let job = proxy_job(&s);
    assert!(!apply(&s, &on_job(A::JobRetry, &job)).ok(), "a queued job");
    assert!(!apply(&s, &on_job(A::JobRequeue, &job)).ok(), "a queued job");
    queue::mark_running(&s.db, &job, NOW, 0, 0, "default-320p").unwrap();
    queue::mark_failed(&s.db, &job, Some(1), NOW, "ffmpeg exited 1").unwrap();
    assert!(apply(&s, &on_job(A::JobRetry, &job)).ok());
    assert_eq!(status(&s, &job), JobStatus::Queued);
    queue::mark_running(&s.db, &job, NOW, 1, 50, "default-320p").unwrap();
    queue::mark_done(&s.db, &job, 2, NOW).unwrap();
    assert!(!apply(&s, &on_job(A::JobRetry, &job)).ok(), "a done job is re-queued, not retried");
    assert!(apply(&s, &on_job(A::JobRequeue, &job)).ok());
    let j = queue::jobs(&s.db, 10).unwrap().into_iter().find(|j| j.id == job).unwrap();
    assert_eq!((j.status, j.clips_done), (JobStatus::Queued, 0), "every clip is encoded again");
    assert!(!apply(&s, &on_job(A::JobRetry, &uuid(98))).ok(), "an unknown job");
}

#[test]
fn priority_orders_the_waiting_jobs_within_its_bounds() {
    let s = install("eq-priority");
    let (older, newer) = (proxy_job_at(&s, "2026-12-01T10:00:00Z"), proxy_job_at(&s, "2026-12-01T10:05:00Z"));
    assert_eq!(queue::next_queued(&s.db).unwrap(), Some(older.clone()), "oldest first at equal priority");
    let set = |job: &str, p: i64| {
        apply(&s, &request(A::JobPriority, |r| (r.encoder_mut().job, r.encoder_mut().priority) = (job.into(), Some(p))))
    };
    assert!(set(&newer, 5).ok());
    assert_eq!(queue::next_queued(&s.db).unwrap(), Some(newer.clone()), "higher priority first");
    assert!(!set(&older, 10).ok() && !set(&older, -10).ok(), "between -9 and 9");
    assert!(!apply(&s, &on_job(A::JobPriority, &older)).ok(), "a priority is needed");
    queue::mark_running(&s.db, &newer, NOW, 0, 0, "default-320p").unwrap();
    queue::mark_done(&s.db, &newer, 2, NOW).unwrap();
    assert!(!set(&newer, 1).ok(), "a finished job has no place in the queue");
}

#[test]
fn a_job_left_running_by_a_stopped_serve_is_queued_again_at_the_next_start() {
    let s = install("eq-restart");
    let job = proxy_job(&s);
    queue::mark_running(&s.db, &job, NOW, 1, 40, "default-320p").unwrap();
    assert_eq!(queue::requeue_interrupted(&s.db).unwrap(), 1);
    assert_eq!(status(&s, &job), JobStatus::Queued);
    assert_eq!(queue::requeue_interrupted(&s.db).unwrap(), 0, "nothing else was running");
}

#[test]
fn a_job_names_the_profile_it_last_ran_with() {
    // Wave 2 item A (slice 4 report): a 320p job done on the GPU still named the CPU profile.
    let s = install("eq-profile");
    let job = proxy_job(&s);
    let profile = |s: &Server| queue::jobs(&s.db, 10).unwrap().into_iter().find(|j| j.id == job).unwrap().profile;
    assert_eq!(profile(&s), "default-320p", "the requested profile until it runs");
    queue::mark_running(&s.db, &job, NOW, 0, 0, "default-320p-gpu").unwrap();
    assert_eq!(profile(&s), "default-320p-gpu");
    queue::set_profile(&s.db, &job, "default-320p").unwrap();
    queue::mark_done(&s.db, &job, 2, NOW).unwrap();
    assert_eq!(profile(&s), "default-320p", "after a GPU failure: the CPU profile it finished on");
}
