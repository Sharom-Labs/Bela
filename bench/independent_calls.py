"""Time integrate_many and solve_many against the corresponding Python loops.

Run on a built checkout: python bench/independent_calls.py
Each child gets at most five seconds, including setup and result validation.
On macOS, /usr/bin/time reports retired instructions for the whole process
and Mach processor ticks measure idle capacity during each pair.
"""

import argparse
import ctypes
import json
import os
import re
import signal
import statistics
import subprocess
import sys
import time

SIZES = (1, 10, 1000)
THREAD_COUNTS = (1, 2)
OPERATIONS = ("integrate", "solve", "integrate-mixed")
TIMEOUT = 5


def child(operation, size, threads, method):
    from sympy_bela import _parallel, integrate_many, set_num_threads, solve_many
    from sympy_bela.sympy import integrate, solve, srepr, symbols

    x = symbols("x")
    if operation.startswith("integrate"):
        scalar, batch = integrate, integrate_many
        source = [(x + i) ** 5 + x**7 + i * x for i in range(1, size + 1)]
        if operation == "integrate-mixed":
            # A string needs scalar sympification; adjacent runs can still
            # use the workers.
            source[size // 2] = "sin(x**2)"
    else:
        scalar, batch = solve, solve_many
        source = [
            (x - i) * (x + i + 1) * (x - i - 1) * (x + i + 2)
            for i in range(1, size + 1)
        ]
    with set_num_threads(threads):
        scalar(x, x)  # Warm binding, not the workload.
        initial = _parallel._par_regions_run()
        start = time.perf_counter()
        result = (
            batch(source, x) if method == "batch" else [scalar(f, x) for f in source]
        )
        elapsed = time.perf_counter() - start
        regions = _parallel._par_regions_run() - initial
    print(json.dumps([elapsed, regions, list(map(srepr, result))]))


def sample(operation, size, threads, method, parallel_instructions):
    command = [
        sys.executable,
        __file__,
        "--child",
        operation,
        str(size),
        str(threads),
        method,
    ]
    instructions = sys.platform == "darwin" and (threads == 1 or parallel_instructions)
    if instructions:
        command[:0] = ["/usr/bin/time", "-l"]
    with subprocess.Popen(
        command,
        env=dict(os.environ, PYTHONHASHSEED="0", BELA_THREADS=str(threads)),
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        start_new_session=os.name == "posix",
    ) as process:
        try:
            stdout, stderr = process.communicate(timeout=TIMEOUT)
        except subprocess.TimeoutExpired:
            if os.name == "posix":
                # Kill the timed computation as well as the counter wrapper.
                try:
                    os.killpg(process.pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
            else:
                process.kill()
            process.communicate()
            return None
        if process.returncode:
            raise RuntimeError(f"{operation} {size} {threads}t {method}: {stderr}")
    count = None
    if instructions:
        match = re.search(r"(?m)^\s*(\d+)\s+instructions retired\s*$", stderr)
        if not match:
            raise RuntimeError("/usr/bin/time -l did not report instructions retired")
        count = int(match[1])
    elapsed, regions, structure = json.loads(stdout)
    return elapsed, regions, structure, count


def cpu_ticks():
    """Per-CPU ticks, in user/system/idle/nice order (macOS)."""
    if sys.platform != "darwin":
        return None
    m = ctypes.CDLL("/usr/lib/libSystem.B.dylib")
    m.mach_host_self.restype = ctypes.c_uint
    pointer = ctypes.POINTER(ctypes.c_uint)()
    processors, length = ctypes.c_uint(), ctypes.c_uint()
    if (
        m.host_processor_info(
            m.mach_host_self(),
            2,
            ctypes.byref(processors),
            ctypes.byref(pointer),
            ctypes.byref(length),
        )
        != 0
    ):
        raise RuntimeError("host_processor_info failed")
    try:
        ticks = pointer[: length.value]
    finally:
        m.vm_deallocate(
            ctypes.c_uint.in_dll(m, "mach_task_self_"),
            ctypes.cast(pointer, ctypes.c_void_p),
            ctypes.c_size_t(length.value * ctypes.sizeof(ctypes.c_uint)),
        )
    return [ticks[i : i + 4] for i in range(0, len(ticks), 4)]


def availability(before, after):
    if before is None or after is None:
        return None
    idle = []
    for base, current in zip(before, after, strict=True):
        ticks = [(b - a) % (1 << 32) for a, b in zip(base, current, strict=True)]
        idle.append(ticks[2] / sum(ticks) if sum(ticks) else 0)
    return sum(idle), sum(fraction >= 0.95 for fraction in idle)


def measure(operation, size, threads, repeats, parallel_instructions):
    samples = {"loop": [], "batch": []}
    timeouts = dict.fromkeys(samples, 0)
    loads, idle, free = [], [], []
    expected = None
    completed = attempts = 0
    # Retry a censored pair, without ever relaxing the per-child deadline.
    while completed < repeats and attempts < 2 * repeats:
        attempts += 1
        before = cpu_ticks()
        pair = {}
        order = ("loop", "batch") if attempts % 2 else ("batch", "loop")
        for method in order:
            result = sample(operation, size, threads, method, parallel_instructions)
            if result is None:
                timeouts[method] += 1
                continue
            elapsed, regions, structure, count = result
            if expected is None:
                expected = structure
            assert expected == structure, (operation, size, threads, method)
            pair[method] = (elapsed, regions, count)
        if len(pair) == len(samples):
            for method, result in pair.items():
                samples[method].append(result)
            completed += 1
        if (available := availability(before, cpu_ticks())) is not None:
            equivalent, near_idle = available
            idle.append(equivalent)
            free.append(near_idle)
        if hasattr(os, "getloadavg"):
            loads.append(os.getloadavg()[0])

    def summarize(method):
        series = samples[method]
        return {
            "ms": statistics.median(s[0] * 1000 for s in series) if series else None,
            "instructions": (
                statistics.median(s[2] for s in series)
                if series and series[0][2] is not None
                else None
            ),
            "regions": sorted({s[1] for s in series}),
            "timeouts": timeouts[method],
        }

    loop, batch = map(summarize, ("loop", "batch"))

    def ratio(a, b):
        return a / b if a is not None and b else None

    row = {
        "operation": operation,
        "size": size,
        "threads": threads,
        "pairs": completed,
        "pair_attempts": attempts,
        "loop": loop,
        "batch": batch,
        "speedup": ratio(loop["ms"], batch["ms"]),
        "instruction_ratio": ratio(loop["instructions"], batch["instructions"]),
        "load_1m": statistics.median(loads) if loads else None,
        "idle_core_equivalents": statistics.median(idle) if idle else None,
        "near_idle_cores": [min(free), max(free)] if free else None,
        "logical_cpus": os.cpu_count(),
    }
    print(json.dumps(row), flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--child", nargs=4, help=argparse.SUPPRESS)
    parser.add_argument("--repeats", type=int, default=7)
    parser.add_argument("--operation", choices=OPERATIONS)
    parser.add_argument("--size", type=int, choices=SIZES)
    parser.add_argument("--threads", type=int, choices=THREAD_COUNTS)
    parser.add_argument("--parallel-instructions", action="store_true")
    args = parser.parse_args()
    if args.child:
        operation, size, threads, method = args.child
        child(operation, int(size), int(threads), method)
        return
    if args.repeats < 1:
        parser.error("--repeats must be positive")
    operations = (args.operation,) if args.operation else OPERATIONS
    sizes = (args.size,) if args.size else SIZES
    thread_counts = (args.threads,) if args.threads else THREAD_COUNTS
    for operation in operations:
        for size in sizes:
            for threads in thread_counts:
                measure(
                    operation, size, threads, args.repeats, args.parallel_instructions
                )


if __name__ == "__main__":
    main()
