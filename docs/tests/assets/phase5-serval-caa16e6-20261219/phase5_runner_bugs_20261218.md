# llm_runner bug report and fixes: Phase 5 on serval, 18 Dec 2026

Written by Courage for Wium and Opus, before the run is resumed. Companion files in this folder:

- `phase5_serval_20261218_run_report.md`: the runner's own report, copied unchanged from goofy (`~/llm_runner/reports/magvault_phase5_serval_20261218_202120.md`).
- `phase5_serval_20261218_person_notes.md`: what was seen at the manual steps P04, P05, P06, P07b and P08.
- `phase5_runner_p07a_fix_20261218.diff`: the 2-line runner fix from bug 1.

The run report is kept here because `llm_runner/.gitignore` ignores `goofy/reports/`, `goofy/logs/` and `goofy/runs/`
("run output stays on goofy"). The jsonl log was not committed. Times are UTC as the runner and serval write them; SAST is UTC+2.

## Run metadata

| item | value |
|---|---|
| run | `magvault_phase5_serval_20261218_202120` on goofy |
| plan | `llm_runner/goofy/plans/magvault_phase5_serval.yaml` from odofad/database main 2cfefb4 |
| magvault commit under test | `caa16e6` (built by P01; magvault main moved to cbaab57 after the start, Wium chose to stay on caa16e6) |
| binaries | magvault `2755857d8598cff1dca1d47eac6095be5960425720cd59304c83acf93de684ce`, helper `0c7de05362e38ec7de4ecbf16881c2abc06a38360cf2111e8a7bf1278ebfa6f9` (old client binary `4f2ff7b0…`) |
| segments | 1: start 20:21:25, stopped at the first blocking FAIL (P03), 20:53:20. 2: resumed at P03 20:58:18, stopped at the first blocking FAIL (P07a), 21:15:19. 3: resumed at P07a 21:29:39, stopped at the first blocking FAIL (P08), 21:33:36 |
| result | **PASS: 9, FAIL: 1, NOT RUN: 22**. P00–P07b PASS (P03 on retry, P07a after the fix), P08 FAIL, P09–P27b NOT RUN |
| runner on goofy | stage4 runner (sha256 `4dc8f405…` before the fix, `4917514430e2665b071a0c3c626f14c456e83e1c58f7f8e83eae309276db23e6` after); `stage4.enabled: false` |

## Runner failures and quirks, segments 1–3

### 1. P07a: the public key is redacted before the check is evaluated (fixed on goofy)

- Segment 2, 21:15:02: P07a check `pub` (`from: commands[2]`, regex `^ssh-ed25519 \S+ p5-add$`) failed with value `ssh-ed25519 [REDACTED KEY] p5-add`.
- Cause: `cmdpolicy.py` (about line 613) redacts public key bodies to `[REDACTED KEY]`. In `runner.py`, `run_client` redacted each client
  command's output and then stored that redacted text in `res["cmd_outputs"]`, which `from: commands[N]` checks read. So the check
  judged the redacted line and could never match a real public key.
- Fix applied on goofy (2 lines, `run_client`), see `phase5_runner_p07a_fix_20261218.diff`:

~~~diff
@@ -1036,12 +1036,13 @@
             rc, out, dt = self.client.transport.raw(r["shell"])
+            raw_out = out                               # checks on commands[N] judge the unredacted output (a p5- public line)
             out = self.redact_text(out)
...
-            res["cmd_outputs"].append(ck.Evidence(out, rc, "client: " + c))
+            res["cmd_outputs"].append(ck.Evidence(raw_out, rc, "client: " + c))
~~~

- The log event (`client_exec`/`client_write`), `res["cmds"]` and `res["outputs"]` still get the redacted `out`.
- Backup of the unpatched file: `~/llm_runner_backup_20261218_pre_p07a_fix/runner.py` on goofy.
- Result: segment 3, P07a PASS. Offline tests on goofy: 314 passed, 25 skipped, 1 failed (the pre-existing failure in bug 9); `test_phase5_plan.py`: 7 passed.
- Side effects:
  - `runs/<run>/state.json` now keeps the unredacted client output. In this run it holds the p5-add **public** line twice
    (`ssh-ed25519 AAAA… p5-add`); the file is mode 600, owned by goofy, and holds no `PRIVATE KEY`. A private key printed by a client
    command would now be kept there unredacted as well. Opus should decide whether state.json needs its own redaction.
  - The report and log still show the redacted value: P07a's `pub` value is `ssh-ed25519 [REDACTED KEY] p5-add` even on the PASS in
    segment 3. P07b needs that public line, so it was read from the VM (`cat ~/p5-add.pub`) instead of from the report.
- **Where the fix belongs in git:** goofy's deployed runner is the stage4 runner, the same as branches `stage4_auto_plans` and
  `stage4_deploy_fixes`. `llm_runner/goofy/runner.py` on `main` (sha256 `d558aefa…`) is the older runner from before stage4. It has the
  same client-output block, but at lines 691–697 (`out = self.redact_text(out)` … `res["cmd_outputs"].append(ck.Evidence(out, rc, "client: " + c))`),
  not at line 1036. Because main's file is a different runner, the fix was **not** applied to main, and no stage4 branch was merged.
  Opus can decide whether to put the same two lines into main's older runner or to carry the fix on the stage4 branch.

### 2. P08 `gate_line` FAIL: for Opus to decide (open)

- Segment 3, 21:33:15: `gate_line` `[gate_line] run: grep -c 'p5-gen' /srv/magvault/logs/2026-12-18.log -> number={"op": ">=", "value": 2, "since_step_start": true}`
  gave `value 1, expected >= 2`. The runner stopped at this blocking FAIL.
- The other P08 checks passed: `key_file` (VM holds `SHA256:GaRsuNaj…`) and `gate_login` (`magvault-gate ok p5-gen` / `serve alive`, 21:33:09).
  The person's verdict on P08 was PASS.
- The one p5-gen line in the log is the key-add line: `2026-12-18T21:31:49Z  INFO   keys      key-add by magvault: client key p5-gen added (...)`
  (23:31:49 SAST). The gate login through the real sshd wrote no `p5-gen` line.
- **Question for Opus:** does Magvault's gate fail to log a successful gate login, or does the plan check expect a log line that
  Magvault never writes (so the check should expect 1, or look somewhere else)? Nothing was changed for this.

### 3. P03 `args`: timing race on fast clips

- Segment 1: the P03 manual step was marked done at 20:47:50. The `args` check (`ps -C ffmpeg -ww -o args`) polled 137 times until
  20:52:54 and saw only `COMMAND`. Clip `00000.MTS` had already finished (about 4 s) before polling began; `done` and `proxy` passed.
  P03 FAIL, and the run stopped.
- Workaround in segment 2: pause the encoder, requeue the job, write `P03.done`, then resume the encoder, so ffmpeg was running while
  the check polled. P03 then passed with `deinterlace_vaapi=mode=bob:rate=frame`.
- Possible fix: start the `args` polling before the manual step is released, or sample the ffmpeg command line another way.

### 4. An abort reverts the dora client VM to `golden`

- The runner stops and reverts the VM to `golden` when it aborts: 20:53:20 (P03), 21:15:19 (P07a), 21:33:36 (P08). A resume itself does not revert.
- The golden snapshot has the old `4f2ff7b0…` magvault and none of the VM-side test keys, so P01's `caa16e6` client binary and the keys
  `p5-add` and `p5-gen` are lost. After every `--resume` the client binary had to be put back on the VM by hand.
- This matters for the next resume: the VM is at golden now, and the keys in the VM are gone while serval still has p5-add and p5-gen registered.

### 5. `./run.sh done|approve` needs an interactive TTY

- Run headless (over ssh without a TTY), `./run.sh done` fails with `EOFError`. Workaround: write `approvals/<step>.done` with first line
  `DONE <step> <token>`, plus ` PASS` for person-verdict steps. Used for every human stop in this run.

### 6. P02 `queue` check prints `serve down: not running`

- 20:46:46: the informational P02 check `queue` (`magvault status`) printed `serve     serve down: not running`, while `magvault-serve`
  was active. P02 passed. It looks like `magvault status` run as the runner's user cannot see serve's state (socket or permission), but that is not confirmed.

### 7. P05 TUI copy status wording

- After the copy, the Zmag manager showed `last: 20150101_801481 → zmag-02 done`. The plan describes `copy of … to zmag-02 done`.
  The copy itself was verified (`copied to zmag-02 and verified (copy 1)`). Wording only; P05 person verdict PASS.

### 8. P05 `cargo test --lib` grows `target/`

- Running `cargo test --lib zmag::create` on serval grew `/home/magvault/magvault/target` from 158M to 869M (now 870M).
  `root_golden` Data% went from 1.34 to 6.08. Harmless on the test box, but it uses space on root_golden.

### 9. Offline test suite: pre-existing failure

- `test_stage4_auto_plans.py` fails with `No module named 'secret_scan'`. `secret_scan.py` is on the stage4 branch, not next to the
  deployed tests. The same failure happens with the unpatched runner, so the P07a fix did not cause it.

## Current state (checked 21:40–21:41 UTC, 23:40–23:41 SAST)

**serval**
- Checkout `/home/magvault/magvault` at `caa16e6`; `target` 870M.
- `magvault-serve` active.
- zmag-02 ONLINE on `wwn-0x5000c500a280b904` and `wwn-0x5000039aabb80159`, no known data errors.
- root_golden 15.00g, Data% 6.08.
- Snapshot `wildraid/magvault/db@pre-caa16e6` exists; backup in `/home/magvault/backup-20261218-precaa16e6/`.
- `magvault keys` lists serihopper, magvault-client, rafiki, **p5-add** (SHA256:Ejwn1N07…) and **p5-gen** (SHA256:GaRsuNaj…). P09 revokes the two p5 keys.
- `/home/magvault/p5-add.pub` is left on serval (public half only).

**goofy**
- `~/llm_runner/runner.py` is the patched runner (sha256 `49175144…`); backup at `~/llm_runner_backup_20261218_pre_p07a_fix/runner.py`.
- `config.yaml`: `stage4.enabled: false`.
- `~/p5_build/magvault` holds the caa16e6 binary (sha256 `2755857d…`).
- The run folder `runs/magvault_phase5_serval_20261218_202120/state.json` (mode 600) can be resumed.
- tmux sessions `phase5_serval`, `phase5_serval_seg2`, `phase5_serval_seg3` hold the dead panes of the three segments.

**dora client VM `magvault-client`**
- Shut off, at snapshot `golden`: the old `4f2ff7b0…` binary and no p5 keys.

## Resume, once Opus has looked

- Next step is P08 (or P09 if the P08 `gate_line` question is settled as a check problem): `--resume magvault_phase5_serval_20261218_202120 --from <step>`.
- Before that, the VM needs the caa16e6 client binary again, and P08's `p5-gen` key in the VM is gone (serval still has p5-gen registered).
- Not resumed; waiting for Wium and Opus.
