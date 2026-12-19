"""Slot-broker tests run with the broker's defaults, not the settings of
the environment running them (CI caps grants and sets priority)."""

import pytest
import slots

# Settings CI exports for the whole gate (.gitlab/ci/gate.yml). The harness's
# own per-test variables (BELA_SLOTS, BELA_SLOTS_UNIT_PID) stay.
CI_SETTINGS = (
    "BELA_SLOTS_MAX_GRANT",
    "BELA_SLOTS_PRIORITY",
    "BELA_SLOTS_BUILD_PRIORITY",
)


@pytest.fixture(autouse=True)
def default_slot_settings(monkeypatch):
    for key in CI_SETTINGS:
        monkeypatch.delenv(key, raising=False)
    # Read once at import from BELA_SLOTS_MAX_GRANT; uncapped by default.
    monkeypatch.setattr(slots, "MAX_GRANT", 1 << 30)
