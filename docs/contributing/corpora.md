# Check the pinned test corpora

`just corpora` checks the available corpus runners against their recorded
pass lists. It defaults to **the fixed sample** and the permanent regression
cases. It never executes third-party notebook code. The first runner,
`mathematica`, uses the same parser and migration report as `just nb-corpus`.
A notebook passes if translation succeeds and the report has no observed
blockers. This does not imply agreement with Mathematica's saved outputs;
those are a separate check.

```sh
just corpora                           # fixed sample and permanent regressions
just corpora mathematica --sample 2    # cap the fixed list; still run permanent cases
just corpora --slice                   # fixed sample plus today's UTC rotation
just corpora --slice --date 2026-12-03  # reproduce a specific rotation
just corpora --offline                 # verify cached inputs, skip cache misses
```

Use the fixed sample in routine checks, including before handing in
converter changes. The fixed list is stratified by source and subject (eight
entries for today's 24 notebooks). The additional slice moves through the
sorted remaining IDs in consecutive, date-indexed windows (four entries
for this corpus). Every ID is visited across successive days while the pin
is unchanged. As corpora grow, aim for roughly 200 entries in each tier
and about ten minutes of routine runtime. **`--full` requires an explicit
request**; do not schedule it. The runner checks inputs and translations on
one CPU slot; an outdated translator builds under the shared build lock.

## Cache and outcomes

`just corpora-fetch` fetches only manifests from the commit in
[`just/corpora.lock`](../../just/corpora.lock). For uncached manifests, set
`BELA_CORPORA_MIRROR` to a trusted raw mirror. The runner downloads only
selected inputs and verifies the manifest, notebook and licence SHA-256s
even on cache hits. The cache is the home-directory cache `.cache/bela/corpora` by default; set
`BELA_CORPORA_CACHE` to a path outside the worktree to change it. The engine
itself never fetches anything.

Each corpus prints `passed`, `newly-passing`, `regressed`, `known-failures`
and `skipped` counts. Entries absent from the pin, offline cache misses, or
unavailable upstream bytes are skips, not regressions. For an upstream
404/410, the adapter tries Software Heritage if the pointer has a pinned
`git_blob_sha1`; the retrieved bytes must match the same SHA-256. A bad
checksum is an error, not a skip. Unavailable manifests are reported as
skipped (no conclusions can be drawn for that corpus).

## Record expectations and keep regressions

The lists for each runner live in `tests/corpora/samples/<name>/`. Use
`--record` on the selection you reviewed to append new passes to `passing.txt`
and regressions to `required.txt`; commit the additions. If a daily slice
finds a regression, repeat that slice with `--date` and `--record`, or
append its reported ID to `required.txt` during triage. The case stays in the
fixed tier after it is repaired. Unknown failures link to the corpus's
tracking issue. Never remove a pass to make a run green: a recorded pass that
fails exits non-zero, even with `--record`. Normal checks do not edit lists.

To add a corpus, pin its manifest and hash, register an adapter in
[`just/corpora/suite.py`](../../just/corpora/suite.py), and add its three lists.
An adapter loads stable IDs, obtains verified inputs (or reports unavailable
ones), prepares its runner outside the CPU grant if it needs a build, and
checks one case at a time. Extend the fixed list by source and subject as the
corpus grows.

The separate FriCAS/Reduce/Fungrim mathematical comparison pipeline is
still available as `just cas-corpora fetch|convert|run|report`.
