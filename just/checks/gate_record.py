# /// script
# requires-python = ">=3.12"
# ///
"""Worktree-local gate journal and child-runner result protocol (stdlib only)."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import hashlib
import json
import os
import subprocess
import uuid

SCHEMA = 1
ENV = "BELA_GATE_RUN_DIR"


def atomic_json(path, value):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(f".{path.name}.{uuid.uuid4().hex}.tmp")
    temporary.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")
    temporary.replace(path)


def git(root, *args):
    return subprocess.check_output(["git", *args], cwd=root).decode("utf-8").strip()


def changed_files(root, head):
    """Include committed, staged, unstaged, deleted and untracked paths."""
    files = set()
    for args in (
        ("diff", "--no-renames", "--name-only", "-z", head, "HEAD"),
        ("diff", "--no-renames", "--name-only", "-z", "HEAD"),
        ("ls-files", "--others", "--exclude-standard", "-z"),
    ):
        output = subprocess.check_output(["git", *args], cwd=root)
        files.update(p.decode("utf-8") for p in output.split(b"\0") if p)
    return sorted(files)


def snapshot(root):
    head = git(root, "rev-parse", "HEAD")
    # A Git tree identifies the commit; the content hash also identifies dirty
    # tracked/untracked inputs without changing the user's index (git write-tree).
    digest = hashlib.sha256()
    names = subprocess.check_output(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        cwd=root,
    )
    for name in sorted(set(names.split(b"\0")) - {b""}):
        path = root / os.fsdecode(name)
        digest.update(name + b"\0")
        if path.exists() or path.is_symlink():
            digest.update(str(path.lstat().st_mode).encode() + b"\0")
        if path.is_symlink():
            digest.update(os.fsencode(os.readlink(path)))
        elif path.is_file():
            with path.open("rb") as stream:
                digest.update(hashlib.file_digest(stream, "sha256").digest())
        else:
            digest.update(b"<deleted>")
    return {
        "schema": SCHEMA,
        "worktree": str(root.resolve()),
        "head": head,
        "tree_hash": git(root, "rev-parse", "HEAD^{tree}"),
        "worktree_hash": digest.hexdigest(),
        "dirty_files": changed_files(root, head),
        "failed_python": [],
        "failed_rust": [],
        "other_failed_stages": [],
        "full_gate_required": True,
    }


def publish(stage, failures, code):
    if directory := os.environ.get(ENV):
        atomic_json(
            Path(directory) / f"{stage}.json", {"failures": failures, "code": code}
        )


def read_stage(directory, stage, code):
    path = Path(directory) / f"{stage}.json"
    if path.exists():
        try:
            result = json.loads(path.read_text(encoding="utf-8"))
            if not isinstance(result.get("failures"), list):
                return [], bool(code)
        except (OSError, ValueError, AttributeError):
            return [], bool(code)
        # A successful subprocess cannot leave stale failures in the journal.
        if not code:
            return [], False
        return result["failures"], not bool(result["failures"])
    return [], bool(code)


def result_path(root):
    # Never use CARGO_TARGET_DIR: another worktree may share that environment.
    return root / "target" / "test-gate.json"
