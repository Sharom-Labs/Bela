"""Opt-in diagnostics for upstream children; never changes test outcomes."""

import cProfile
import json
import os
import pstats
import time
from pathlib import Path


class FileProfile:
    def __init__(self, directory, file, run, python=False):
        self.directory = Path(directory)
        self.file = file
        self.run = run
        self.profile = cProfile.Profile() if python else None
        self.intervals = []

    def __call__(self, fn, framework):
        start, cpu = time.time(), time.process_time()
        if self.profile is not None:
            self.profile.enable()
        try:
            return self.run(fn, framework)
        finally:
            if self.profile is not None:
                self.profile.disable()
            self.intervals.append(
                {
                    "name": fn.__name__,
                    "start": start,
                    "end": time.time(),
                    "cpu": time.process_time() - cpu,
                }
            )

    def finish(self):
        self.directory.mkdir(parents=True, exist_ok=True)
        rows = []
        if self.profile is not None:
            stats = pstats.Stats(self.profile)
            rows = [[*key, *value[:4]] for key, value in stats.stats.items()]
        (self.directory / f"{os.getpid()}.json").write_text(
            json.dumps(
                {
                    "pid": os.getpid(),
                    "file": self.file,
                    "intervals": self.intervals,
                    "stats": rows,
                }
            ),
            encoding="utf-8",
            newline="\n",
        )
