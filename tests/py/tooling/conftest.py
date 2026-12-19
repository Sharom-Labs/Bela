"""Tooling tests exercise the slot limiter: keep them out of the real
wait-time log (`just/runtime/_slots_log.py`)."""

import pytest


@pytest.fixture(autouse=True)
def _no_slots_log(monkeypatch):
    monkeypatch.setenv("BELA_WAIT_LOG", "")
