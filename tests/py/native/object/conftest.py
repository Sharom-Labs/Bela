"""Fixtures for tests that exercise collection of newly allocated objects."""

import gc

import pytest


@pytest.fixture
def collect_young():
    """Keep this test's new objects in generation zero until it collects them."""
    enabled = gc.isenabled()
    gc.disable()
    try:
        yield lambda: gc.collect(0)
    finally:
        if enabled:
            gc.enable()
