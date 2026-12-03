# Ignored results (`let _ =`): inventory

Rework wave 0 (docs/compliance-rework-plan.md). Rulebook §15 / §4: `let _ =` only for best-effort
cleanup, with a comment, and never on database state writes. Generated at `4212e84` from
`tests/compliance.sh --list ignored_results`, then sorted by what is ignored:

- **state**: a write whose failure leaves the system wrong (database, lists, exports, folders
  that must exist). These get handled or logged: database writes in wave 3, the rest in wave 5.
- **cleanup**: best effort after the real work (removing temp files, killing or reaping a
  child, closing the terminal, rollback, durability syncs). They stay, each with a short
  comment saying why ignoring is safe (wave 7 adds the missing comments).
- **by design**: setting a value that may already be set. They stay, with a comment.

## state (43)

| Where | Code |
|---|---|
| `src/client.rs:376` | `let _ = std::fs::OpenOptions::new()` |
| `src/client.rs:409` | `let _ = std::fs::write(&path, format!("{}{newer}", std::fs::read_to_string(&sending).unwrap_or_default()));` |
| `src/client.rs:517` | `let _ = atomic_write(&cameras_cache(cc), text.as_bytes());` |
| `src/client.rs:545` | `let _ = atomic_write(&req_cache_path(cc), text.as_bytes());` |
| `src/client.rs:563` | `let _ = atomic_write(&path, if p { b"producer\n" } else { b"operator\n" });` |
| `src/client.rs:582` | `let _ = atomic_write(&cache_path(cc), text.as_bytes());` |
| `src/client_ingest.rs:479` | `let _ = std::fs::rename(&mt, &sm.dir);` |
| `src/client_ingest.rs:483` | `let _ = std::fs::rename(&mt, &sm.dir);` |
| `src/client_ingest.rs:484` | `let _ = std::fs::rename(&stt, &ss.dir);` |
| `src/encoder.rs:182` | `let _ = db.execute(` |
| `src/encoder.rs:372` | `let _ = db.execute("UPDATE encoder_job_clips SET status = 'queued' WHERE status = 'running'", &[]);` |
| `src/encoder.rs:452` | `let _ = db.execute(` |
| `src/encoder.rs:595` | `let _ = db.execute(` |
| `src/encoder.rs:652` | `let _ = db.execute(` |
| `src/encoder.rs:674` | `let _ = db.execute(` |
| `src/encoder.rs:699` | `let _ = db.execute(` |
| `src/encoder.rs:742` | `let _ = db.execute(` |
| `src/encoder.rs:747` | `let _ = db.execute(` |
| `src/encoder.rs:752` | `let _ = db.execute(` |
| `src/encoder.rs:758` | `let _ = db.execute(` |
| `src/encoder.rs:763` | `let _ = db.execute(` |
| `src/encoder.rs:772` | `let _ = db.execute(` |
| `src/encoder.rs:776` | `let _ = db.execute(` |
| `src/encoder.rs:787` | `let _ = db.execute(` |
| `src/encoder.rs:791` | `let _ = db.execute(` |
| `src/encoder.rs:806` | `let _ = db.execute(` |
| `src/encoder.rs:820` | `let _ = db.execute(` |
| `src/ingest.rs:418` | `let _ = db.execute(` |
| `src/ingest.rs:964` | `let _ = std::fs::rename(final_dir, staging);` |
| `src/projects.rs:303` | `let _ = atomic_write(&results.join(format!("{stem}.result")), render_outcome(&outcome).as_bytes());` |
| `src/projects.rs:848` | `let _ = std::fs::create_dir_all(&dir);` |
| `src/pullback.rs:50` | `let _ = atomic_write(&path, text.as_bytes());` |
| `src/serve.rs:82` | `let _ = write_readable(p, &line);` |
| `src/serve.rs:107` | `let _ = write_readable(p, &format!("stopped {}\n", time::now_secs()));` |
| `src/serve.rs:329` | `let _ = mkdir_mode(&rdir, 0o2750);` |
| `src/serve.rs:330` | `let _ = write_readable(&result_path, "verifying\n");` |
| `src/serve.rs:335` | `let _ = crate::projects::export_assignments(db, results);` |
| `src/serve.rs:336` | `let _ = write_readable(&result_path, "committed\n");` |
| `src/serve.rs:347` | `let _ = write_readable(&result_path, &format!("error: {}\n", esc(&first)));` |
| `src/staging.rs:257` | `let _ = save_dumps(cc, &v);` |
| `src/staging.rs:269` | `let _ = save_dumps(cc, &v);` |
| `src/staging.rs:278` | `let _ = save_dumps(cc, &v);` |
| `src/temps.rs:170` | `let _ = save(cc, &local);` |

## cleanup (55)

| Where | Code |
|---|---|
| `src/camera_meta.rs:173` | `let _ = f.take(max).read_to_end(&mut v);` |
| `src/camera_meta.rs:183` | `let _ = (&mut f).take(n).read_to_end(&mut v);` |
| `src/camera_meta.rs:185` | `let _ = f.take(n).read_to_end(&mut v);` |
| `src/client.rs:106` | `let _ = stdin.write_all(text.as_bytes());` |
| `src/client.rs:405` | `let _ = std::fs::remove_file(&sending);` |
| `src/client.rs:410` | `let _ = std::fs::remove_file(&sending);` |
| `src/db.rs:299` | `let _ = self.exec("ROLLBACK;");` |
| `src/encoder.rs:337` | `let _ = h.join();` |
| `src/encoder.rs:483` | `let _ = child.kill();` |
| `src/encoder.rs:512` | `let _ = std::io::Read::read_to_string(&mut BufReader::new(stderr), &mut s);` |
| `src/encoder.rs:523` | `let _ = tx.send((us as f64 / 1000.0 / d as f64).clamp(0.0, 1.0));` |
| `src/encoder.rs:548` | `let _ = out_thread.join();` |
| `src/encoder.rs:551` | `let _ = std::fs::remove_file(out_tmp);` |
| `src/encoder.rs:561` | `let _ = child.wait();` |
| `src/encoder.rs:562` | `let _ = out_thread.join();` |
| `src/encoder.rs:563` | `let _ = err_thread.join();` |
| `src/encoder.rs:565` | `let _ = std::fs::remove_file(out_tmp);` |
| `src/fieldset.rs:700` | `let _ = stdin.write_all(pw.as_bytes());` |
| `src/fieldset.rs:701` | `let _ = stdin.write_all(b"\n");` |
| `src/gate.rs:130` | `let _ = std::fs::set_permissions(&mine, std::fs::Permissions::from_mode(0o2770));` |
| `src/ingest.rs:638` | `let _ = t.join();` |
| `src/ingest.rs:666` | `let _ = so.write_all(&buf[..n]);` |
| `src/ingest.rs:667` | `let _ = so.flush();` |
| `src/ingest.rs:1147` | `let _ = std::fs::remove_dir_all(&self.dir);` |
| `src/ingest.rs:1149` | `let _ = std::fs::remove_file(&self.list);` |
| `src/ingest.rs:1150` | `let _ = std::fs::remove_file(&self.lock_path);` |
| `src/ingest.rs:1151` | `let _ = self.lock.unlock();` |
| `src/interrupt.rs:54` | `let _ = child.kill();` |
| `src/interrupt.rs:55` | `let _ = child.wait();` |
| `src/out.rs:34` | `let _ = tx.send(m);` |
| `src/projects.rs:199` | `let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o660));` |
| `src/projects.rs:307` | `let _ = std::fs::set_permissions(results.join(format!("{stem}.result")), p);` |
| `src/projects.rs:310` | `let _ = std::fs::remove_file(&path);` |
| `src/projects.rs:791` | `let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640));` |
| `src/projects.rs:851` | `let _ = std::fs::set_permissions(&out, std::fs::Permissions::from_mode(0o640));` |
| `src/projects.rs:854` | `let _ = std::fs::remove_file(&path);` |
| `src/projects.rs:904` | `let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o640));` |
| `src/reconcile.rs:275` | `let _ = std::fs::remove_file(e.path());` |
| `src/reconcile.rs:281` | `let _ = lock.unlock();` |
| `src/serve.rs:47` | `let _ = std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode));` |
| `src/serve.rs:55` | `let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o640));` |
| `src/serve.rs:104` | `let _ = t.join();` |
| `src/serve.rs:154` | `let _ = std::fs::remove_file(&reading);` |
| `src/serve.rs:342` | `let _ = std::fs::remove_file(&result_path);` |
| `src/serve.rs:352` | `let _ = std::fs::remove_dir_all(&dir);` |
| `src/serve.rs:356` | `let _ = std::fs::remove_file(&marker);` |
| `src/serve.rs:366` | `let _ = std::fs::remove_dir_all(dir);` |
| `src/sync.rs:48` | `let _ = std::fs::remove_file(&list);` |
| `src/temps.rs:153` | `let _ = std::fs::remove_file(old);` |
| `src/temps.rs:154` | `let _ = std::fs::remove_file(cc.dir.join("requirements.local"));` |
| `src/textfile.rs:85` | `let _ = d.sync_all();` |
| `src/tui/mod.rs:48` | `let _ = tx.send(Bg::Snapshot(data::gather(&cc, &roots)));` |
| `src/tui/mod.rs:56` | `let _ = tx.send(Bg::Preview(path, r));` |
| `src/tui/mod.rs:74` | `let _ = tx.send(Bg::Done(r, if ok { prepared } else { None }));` |
| `src/tui/mod.rs:167` | `let _ = tx.send(Bg::JobCard(label, r));` |

## by design (2)

| Where | Code |
|---|---|
| `src/encoder.rs:70` | `let _ = FFMPEG_CONF.set(PathBuf::from(p));` |
| `src/probe.rs:226` | `let _ = FFPROBE_CONF.set(PathBuf::from(p));` |
