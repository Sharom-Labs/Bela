"""Process-local hardware counters for the release benchmark.

Unsupported platforms report missing counters, never CPU time disguised as
instructions. These counters do not include separately executed children.
"""

import ctypes
import os
import sys
from time import perf_counter_ns


def reader():
    if sys.platform != "darwin":
        return lambda: (None, None, None, None)

    # Darwin rusage_info_v4, from the installed SDK's sys/resource.h.
    # 16-byte UUID, then 29 u64 values before lifetime peak footprint.
    fields = (ctypes.c_uint64 * 64)()
    lib = ctypes.CDLL("/usr/lib/libproc.dylib", use_errno=True)
    probe = lib.proc_pid_rusage
    probe.argtypes = (ctypes.c_int, ctypes.c_int, ctypes.c_void_p)
    probe.restype = ctypes.c_int
    pid = os.getpid()

    def read():
        if probe(pid, 4, fields) != 0:
            raise OSError(ctypes.get_errno(), "proc_pid_rusage RUSAGE_INFO_V4")
        return fields[31], fields[32], fields[30], fields[22]

    reset = getattr(lib, "proc_reset_footprint_interval", None)
    if reset is not None:
        reset.argtypes = (ctypes.c_int,)
        reset.restype = ctypes.c_int

        def window_start():
            if reset(pid) != 0:
                return None
            read()
            return fields[9]  # ri_phys_footprint

        read.window_start = window_start
        read.window_peak = lambda: fields[35]  # ri_interval_max_phys_footprint
    return read


def stamp(read, *, reset_peak=False):
    """Open a counter interval. Only leaf intervals may reset the memory peak."""
    base = None
    if reset_peak and hasattr(read, "window_start"):
        base = read.window_start()
    ins, cycles, _, background = read()
    return perf_counter_ns(), ins, cycles, background, base


def delta(before, read):
    elapsed = perf_counter_ns() - before[0]
    ins, cycles, footprint, background = read()
    instructions = None if ins is None else ins - before[1]
    cycle_delta = None if cycles is None else cycles - before[2]
    base = before[4]
    peak = (read.window_peak() or None) if base is not None else None
    return {
        "wall_ns": elapsed,
        "instructions": instructions,
        "cycles": cycle_delta,
        "peak_footprint_bytes": footprint,
        "window_base_footprint_bytes": base,
        "window_peak_footprint_bytes": peak,
        "window_peak_growth_bytes": max(0, peak - base) if peak else None,
        "background_qos_ns": None if background is None else background - before[3],
        "ipc": instructions / cycle_delta if cycle_delta and instructions else None,
    }


def window_memory(samples):
    """Peak across disjoint work windows, above the first window's baseline.

    This counts allocations live across windows, but not a peak in a gap
    between them. Missing interval data must not become a zero-byte sample.
    """
    samples = list(samples)
    bases = [sample.get("window_base_footprint_bytes") for sample in samples]
    peaks = [sample.get("window_peak_footprint_bytes") for sample in samples]
    base, peak = None, None
    if samples and None not in bases and None not in peaks:
        base, peak = bases[0], max(peaks)
    return {
        "window_base_footprint_bytes": base,
        "window_peak_footprint_bytes": peak,
        "window_peak_growth_bytes": max(0, peak - base) if peak is not None else None,
    }
