"""Benchmark memory peaks belong to the measured work, not earlier work."""

import mmap
import sys

import pytest

from just.benchmarks.speed_counters import delta, reader, stamp


@pytest.mark.skipif(
    sys.platform != "darwin", reason="interval footprints use Darwin rusage"
)
def test_interval_peak_does_not_inherit_a_previous_high_water_mark():
    read = reader()
    if not hasattr(read, "window_start"):
        pytest.skip("libproc does not support resetting interval footprints")
    before = stamp(read, reset_peak=True)
    size = 16 << 20
    with mmap.mmap(-1, size) as allocation:
        for offset in range(0, size, mmap.PAGESIZE):
            allocation[offset] = 1
    # The peak includes memory released before the end of the work.
    high = delta(before, read)
    assert high["window_peak_growth_bytes"] >= size // 2

    before = stamp(read, reset_peak=True)
    low = delta(before, read)
    assert low["window_peak_growth_bytes"] < size // 4
    assert low["peak_footprint_bytes"] >= high["peak_footprint_bytes"]
