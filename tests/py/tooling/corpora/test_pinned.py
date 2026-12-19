"""Manifests are content-checked on fetch and on every offline read."""

import pytest

from just.corpora import pinned


def test_cache_must_be_outside_worktree(monkeypatch):
    monkeypatch.setenv("BELA_CORPORA_CACHE", str(pinned.ROOT / "target"))
    with pytest.raises(ValueError, match="outside the bela worktree"):
        pinned.cache_dir()


@pytest.mark.parametrize("path", ["../elsewhere", "/absolute", r"C:\\outside"])
def test_unsafe_manifest_paths_rejected(path):
    with pytest.raises(ValueError, match="invalid corpus path"):
        pinned.safe_path(path)
