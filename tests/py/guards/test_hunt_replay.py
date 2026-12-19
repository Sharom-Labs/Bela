"""Standing independent certificates for the historical wrong-answer hunts."""

import pytest

from just.fuzzing.hunt_guard.pins import append_pin, read_blocks, verify_family
from just.fuzzing.hunt_guard.replay import (
    ADAPTERS,
    DATA,
    corpus,
    gate_batches,
    replay,
    replay_batch,
    report,
)

GATE_BATCHES = 16


@pytest.fixture(scope="module")
def hunt_batches():
    return gate_batches(GATE_BATCHES)


@pytest.mark.slow
def test_hunt_batches_partition_the_gate(hunt_batches):
    expected = sorted(row["id"] for row in corpus("gate"))
    assert all(hunt_batches)
    assert (
        sorted(row["id"] for batch in hunt_batches for group in batch for row in group)
        == expected
    )


def test_hunt_corpus_is_append_only():
    files = {p.stem: p for p in DATA.glob("*.jsonl")}
    pins = {p.stem: p for p in (DATA / "prefixes").glob("*.json")}
    batches = {p.name for p in (DATA / "prefixes").iterdir() if p.is_dir()}
    adapters = ADAPTERS.glob("[a-z]*.py")
    assert pins.keys() == files.keys() == {path.stem for path in adapters}
    assert batches <= files.keys()
    for family in files:
        verify_family(family)
    assert {r["family"] for r in corpus("gate")} == files.keys()


def _rows(*names):
    return b"".join(b'{"id":"%s"}\n' % name.encode() for name in names)


def test_hunt_pin_appends_without_replacing_old_certificates(tmp_path):
    pins = tmp_path / "prefixes" / "example.json"
    pins.parent.mkdir()
    corpus = tmp_path / "example.jsonl"
    corpus.write_bytes(_rows("a"))
    append_pin("example", data=tmp_path)
    initial = pins.read_bytes()
    with pytest.raises(FileExistsError):
        append_pin("example", data=tmp_path)
    with pytest.raises(ValueError, match="no new rows"):
        append_pin("example", "next", data=tmp_path)
    corpus.write_bytes(_rows("a", "b"))
    with pytest.raises(ValueError, match="unpinned rows"):
        verify_family("example", data=tmp_path)
    append_pin("example", "next", data=tmp_path)
    verify_family("example", data=tmp_path)
    assert pins.read_bytes() == initial
    assert read_blocks("example", data=tmp_path).keys() == {"next"}
    with pytest.raises(ValueError, match="prefix already exists"):
        append_pin("example", "next", data=tmp_path)
    corpus.write_bytes(_rows("A", "b", "c"))
    with pytest.raises(ValueError, match="invalid frozen corpus prefix"):
        append_pin("example", "bad", data=tmp_path)
    assert read_blocks("example", data=tmp_path).keys() == {"next"}


def _branch(tmp_path, name, base, rows, batch):
    data = tmp_path / name
    (data / "prefixes").mkdir(parents=True)
    (data / "example.jsonl").write_bytes(base)
    append_pin("example", data=data)
    (data / "example.jsonl").write_bytes(base + rows)
    append_pin("example", batch, data=data)
    return data


@pytest.mark.parametrize("ours", ["left", "right"])
def test_hunt_parallel_appends_merge_as_disjoint_blocks(tmp_path, ours):
    # Two branches append and pin from one base. A union merge keeps both
    # blocks, in either order, and both pin files stay valid.
    base = _rows("a", "b")
    branches = {
        "left": _branch(tmp_path, "left", base, _rows("l1", "l2"), "left"),
        "right": _branch(tmp_path, "right", base, _rows("r1"), "right"),
    }
    merged = branches.pop(ours)
    (theirs,) = branches.values()
    for pin in (theirs / "prefixes/example").glob("*.json"):
        pin.replace(merged / "prefixes/example" / pin.name)
    corpus = merged / "example.jsonl"
    extra = (theirs / "example.jsonl").read_bytes()[len(base) :]
    corpus.write_bytes(corpus.read_bytes() + extra)
    verify_family("example", data=merged)
    payload = corpus.read_bytes()
    for broken in (
        payload.replace(b"l1", b"l3"),  # a rewritten row
        payload.replace(_rows("r1"), b""),  # a removed row
        payload + _rows("x"),  # an unpinned row
    ):
        corpus.write_bytes(broken)
        with pytest.raises(ValueError, match="invalid frozen corpus|unpinned"):
            verify_family("example", data=merged)
    corpus.write_bytes(payload)
    (merged / "prefixes/example/left.json").unlink()
    with pytest.raises(ValueError, match="unpinned rows"):
        verify_family("example", data=merged)


def test_hunt_pin_after_merging_unpinned_rows(tmp_path):
    # A branch that merged main before pinning has its rows between blocks.
    base = _rows("a")
    data = _branch(tmp_path, "main", base, _rows("m"), "main")
    (data / "example.jsonl").write_bytes(base + _rows("mine") + _rows("m"))
    append_pin("example", "mine", data=data)
    verify_family("example", data=data)
    (data / "example.jsonl").write_bytes(base + _rows("m", "mine"))
    verify_family("example", data=data)  # whole blocks may trade places
    (data / "example.jsonl").write_bytes(base + _rows("m", "mime"))
    with pytest.raises(ValueError, match="invalid frozen corpus block: mine"):
        verify_family("example", data=data)


@pytest.mark.slow
# A batch has a 285 s first-pass budget and bounded fresh retries. The outer
# watchdog must not cut off those retries at the ordinary 300 s test limit.
@pytest.mark.timeout(3600)
@pytest.mark.parametrize(
    "batch", range(GATE_BATCHES), ids=lambda i: f"bela-independent-{i:02}"
)
def test_hunt_gate(batch, hunt_batches):
    # Each scheduled batch holds one slot and runs one adapter at a time.
    count, elapsed, failures = replay_batch(hunt_batches[batch])
    assert not failures, (
        f"{len(failures)} / {count} rows failed in {elapsed:.1f}s\n{report(failures)}"
    )


def test_hunt_retries_only_missing_observations_at_batch_end(monkeypatch):
    from just.fuzzing.hunt_guard import replay as hunt

    def row(name, family, status):
        return {
            "id": name,
            "family": family,
            "backend": "strict" if family == "strict_parity" else "native",
            "case": {"name": name},
            "status": status,
            "certificate": "fixture",
        }

    missing = {
        "status": "parity-mismatch",
        "reference": ["timeout"],
        "strict": ["skipped"],
    }
    mismatch = {
        "status": "parity-mismatch",
        "reference": ["ok", "1"],
        "strict": ["ok", "2"],
    }
    native_timeout = {
        "status": "checker-unavailable",
        "value": ["timeout"],
        "detail": ["skipped"],
    }
    good = {"status": "proven-by-exact-check"}
    first = [
        row("wrong", "strict_parity", "matches-pinned-reference"),
        row("persistent", "strict_parity", "matches-pinned-reference"),
    ]
    last = [
        row("recovered", "adversarial", "proven-by-exact-check"),
        row("control", "adversarial", "proven-by-exact-check"),
    ]
    now, observed, owners = 0, [], {}

    class ScriptedWorker:
        def __init__(self, _family, _backend, startup):
            self.startup = startup

        def replay(self, item, deadline):
            nonlocal now
            name = item["id"]
            if name in owners:
                assert self is not owners[name]
                assert "control" in observed  # the ordinary batch finished first
                assert self.startup == hunt.STARTUP_SECONDS
                assert deadline - now == hunt.ROW_SECONDS
                return missing if name == "persistent" else good
            owners[name] = self
            observed.append(name)
            if name == "control":
                now = 300  # past the first-pass deadline; the retry still gets a full budget
            return {
                "wrong": mismatch,
                "persistent": missing,
                "recovered": native_timeout,
                "control": good,
            }[name]

        def close(self):
            pass

    monkeypatch.setattr(hunt, "Worker", ScriptedWorker)
    monkeypatch.setattr(hunt, "monotonic", lambda: now)
    count, _, failures = hunt.replay_batch([first, last])
    assert count == 4
    assert [(item["id"], got["status"]) for item, got in failures] == [
        ("wrong", "parity-mismatch"),
        ("persistent", "timeout"),
    ]
    diagnostic = hunt.report(failures)
    assert "persistent (timeout after retry)" in diagnostic
    assert '"status": "parity-mismatch"' in diagnostic


def test_hunt_replays_large_set_partition():
    count, _, failures = replay("full", row_id="c1a861b3c9c9a9a47924")
    assert count == 1
    assert not failures, report(failures)


def test_hunt_certifies_held_laurent_ode_on_regular_cells():
    count, _, failures = replay("full", row_id="08b3096a84a20cc85170")
    assert count == 1
    assert not failures, report(failures)


def test_hunt_rechecks_corrected_domain_certificate():
    from just.fuzzing.hunt_guard.replay import accepted

    (row,) = corpus("full", row_id="e811fe6e410c1d5fa87e")
    assert row["status"] == "proven-by-exact-check"  # immutable historical result
    count, _, failures = replay("full", row_id=row["id"])
    assert count == 1
    assert not failures, report(failures)
    assert not accepted(
        row, {"status": "outside-domain", "detail": {"reason": "wrong scope"}}
    )
