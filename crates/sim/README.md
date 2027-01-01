# homefellow-sim

Several `Device`s and one real mailbox (`homefellow-mailbox` over memory storage) in one process, for tests and
later the harness. Each device has its own clock (the world's time plus an offset), secure storage that lasts
across restarts, and a `Wire` to the mailbox that can drop, hold back, repeat or lose requests, block paths, cut
the line after a number of requests, fake receipts, or rewrite what the mailbox hands back (a mailbox that
misbehaves). The mailbox has a clock of its own.

`cargo test --locked -p homefellow-sim` exercises the simulator without a model.
Network tests use loopback. The full histories can take several minutes.
`scripts/test.sh full` includes them. The default quick check omits them.

| Test file (`tests/all/`) | What it shows |
|---|---|
| `app.rs` | What the app calls: the invite's text, the mailbox address kept (and not moved by a refused start, join or recovery), save tokens, a local write with a save, the person with the device, raising the rules on an open device. |
| `run.rs` | The thirteen household steps in order, devices compared after each; again on a rough line with every device restarted between steps, ending the same. `HOMEFELLOW_ROUGH_RUNS=<n>` runs more seeds. |
| `refusals.rs` | Each refusal met when sending, handled. |
| `removal.rs` | An offline device's change under the new key; the removed device reads nothing after and is believed by no one; two adults removing at once; a child's device; a phone removing itself. |
| `misbehave.rs` | An invented join, a replayed bundle, withheld bundles, a reordering, a bundle from before its device joined. |
| `devices.rs` | A restored phone, a phone that lost its newest save, collecting cut off after every item, lost answers to start/invite/join, and no secret in any file or log. |
| `random.rs` | Seeded random histories with a join and a removal. `HOMEFELLOW_SYNC_RANDOM_RUNS=<n>`, `HOMEFELLOW_SEED=<n>`. |
| `properties.rs` | Concurrent grocery adds, lost replies, retries and Undo. Proptest shortens a failing sequence for replay. |
| `http.rs` | Two devices over the HTTP client and server on 127.0.0.1 (one with the file key store, `simulator-file-keys`). |
| `interrupt.rs` | From the review: secure storage failing at each write, and every request cut after each count, during join, removal and recovery. |
| `recovery.rs` | Finishing a recovery stopped at each step; abandoning a refused one, then recovering or joining; from the second review, a refused attempt then an honest mailbox, the real recovery change rooted under the mailbox's own start, and two things accepted because numbering isn't signed. |
| `evil_recovery.rs` | From the review: a mailbox that makes up a history for a recovering device is refused with a typed event, and nothing is sealed under its key. |

## Replaying grocery actions

Sam adds Pears and Jo adds Milk while each phone is offline. The mailbox
accepts Sam’s bundle but its reply is lost. After each generated sequence the
test syncs both phones and compares each to the expected items and authors.
That catches a wrong answer shared by both phones. Only the author’s Undo
can remove an item. Retrying Add must return the original receipt without
bringing back an undone item.

The usual test runs eight distinct sequences from a fixed seed. Use a
larger budget locally for deeper exploration, or replay the single sequence
printed on failure. Set only one of these two variables at a time.

```sh
HF_GROCERY_CASES=2048 cargo test --locked -p homefellow-sim --test all properties::grocery_retries -- --exact
HF_GROCERY_TRACE=SXusAr cargo test --locked -p homefellow-sim --test all properties::grocery_retries -- --exact
```

Lowercase actions run on Sam’s phone, uppercase on Jo’s. Use `s` to sync,
`r` to restart, `a` to retry Add, `u` to Undo the author’s own add and `x` to
try to Undo the other person’s add. Proptest removes actions while retaining
the same failing rule. The empty sequence still runs the offline adds, lost
reply and final sync. This test runs separately from the 620 histories below.

## Replaying random histories

The four review cases exercise 150 steps per seed. Q1 uses three devices.
Q2 starts with five by default and supports one through five. Each row
uses a distinct filter in the `all` test binary.

| Filter | First seed | Last seed | Cases |
|---|---:|---:|---:|
| `review_q1::p10_` | 5000 | 5199 | 200 |
| `review_q2::p_plain_` | 70000 | 70059 | 60 |
| `review_q2::p_members_` | 80000 | 80059 | 60 |
| `review_q2::p_a_misbehaving_` | 90000 | 90299 | 300 |

Use the replay command printed with a failure. To replay just seed 5073 locally, run

```sh
FROM=5073 RUNS=1 STEPS=150 DEVICES=3 HF_HISTORY_PARTS=1 \
  cargo test --locked -p homefellow-sim --test all review_q1::p10_ -- --nocapture
```

`FROM` is inclusive and `RUNS` is a positive count. `STEPS` must be positive.
`HF_HISTORY_PARTS` splits each selected case into contiguous ranges, one
thread per range, at most 16 and never more than the number of seeds.
Direct Cargo runs default to one. CI checks all 620 seeds in two groups.
The 300-seed mailbox case uses four threads on PRs and main pushes and
two on other events. The other group runs three cases with two threads
each. On hosts with at least 16 logical CPUs, `scripts/test.sh full`
starts the four histories in separate processes alongside the other tests.
It assigns 4, 3, 3 and 6 workers in the order above. Smaller hosts use
two per case. `--require-all` verifies every range and seed in either layout.
To verify the same receipts locally, use a fresh empty directory.

```sh
export HF_HISTORY_RECEIPTS="$(mktemp -d)"
HF_HISTORY_PARTS=2 cargo test --locked -p homefellow-sim --test all
python3 -IB scripts/contracts/histories.py "$HF_HISTORY_RECEIPTS"
unset HF_HISTORY_RECEIPTS
```

## The queue

By default every request goes to the real mailbox (`homefellow-mailbox`'s `MailboxService`, which is itself the
queue), and `Sim::queue`'s methods for looking and steering (`set_settings`, `prune`, `held_after`, `position`,
`wanted_count`, `answers_left`, `drop_file`, `files_wanted`, `set_knows_queue`) read and steer it.
`HOMEFELLOW_SIM_MAILBOX=stand-in` runs the same tests against the stand-in instead:
`Sim::queue` (`src/queue.rs`) then stands in front of the real mailbox for the queue's requests (formats sections 14 to
17) until the mailbox itself has them: how far each device has stored, dropping what everyone holds after a grace
or past a limit (`set_settings`; off by default), `too_far_behind`, reading who belongs alone, copies with an invite
and on request, and files wanted. `set_knows_queue(false)` makes it an older mailbox. What it assumes is listed at
the top of the file. `tests/all/copies.rs` runs every way a copy travels through it.
