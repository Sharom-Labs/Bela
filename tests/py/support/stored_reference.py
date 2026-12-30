"""Reviewed SymPy answers keyed by the call, not the caller's test file."""

import gzip
import hashlib
import json
import os
import platform
import shlex
import tempfile
import zlib
from contextlib import nullcontext
from importlib.metadata import version
from pathlib import Path

from reference_cache import fresh_sympy, locked

SCHEMA_VERSION = 1
MAX_PLAIN_BYTES = 256 * 1024


class StoredReferenceError(AssertionError):
    """An entry is missing, invalid, or from a different oracle version."""


def encode(value):
    return json.dumps(value, allow_nan=False, ensure_ascii=False, sort_keys=True)


def call_key(expression: str, inputs: dict) -> tuple[str, dict]:
    # Use JSON on both sides so tuple/list spellings of JSON arrays agree.
    # The expression must describe the actual reference calculation, and its
    # inputs must include everything that affects the answer.
    call = {"expression": expression, "inputs": inputs}
    if (
        not isinstance(expression, str)
        or not expression.strip()
        or not isinstance(inputs, dict)
    ):
        raise ValueError(
            "a reference needs a nonempty expression and named JSON inputs"
        )
    serialized = encode(call)
    return hashlib.sha256(serialized.encode("utf-8")).hexdigest(), json.loads(
        serialized
    )


class StoredReferences:
    def __init__(self, directory, mode: str, refresh_dir: Path, engine=lambda case, compute: nullcontext()):
        """``engine(expression, compute)`` is a context an answer is computed in: the
        tests' store passes ``reference_engine.only_sympy``."""
        self.directory = directory
        self.mode = mode
        self.refresh_dir = refresh_dir
        self.engine = engine
        # Metadata lookup does not import either oracle package.
        self.versions = {package: version(package) for package in ("sympy", "mpmath")}

    def fail(self, path, expression, test, reason):
        raise StoredReferenceError(
            f"{reason}: {expression!r} ({path})\n"
            "To regenerate and review this answer, run:\n"
            f"  uv run --no-sync python just/testing/test_python.py --reference-mode=refresh {shlex.quote(test)} -n 0"
        )

    def read(self, path, call, test):
        try:
            try:
                data = json.loads(path.read_text(encoding="utf-8"))
            except FileNotFoundError:
                packed = path.with_suffix(".json.gz")
                with gzip.open(packed, "rt", encoding="utf-8") as stream:
                    data = json.load(stream)
                path = packed
            if (
                not isinstance(data, dict)
                or data.get("schema_version") != SCHEMA_VERSION
                or data.get("call") != call
            ):
                raise ValueError("entry does not match the requested call")
            metadata = data["reference"]
            if not isinstance(metadata, dict) or any(
                metadata.get(name) != value for name, value in self.versions.items()
            ):
                raise ValueError(
                    f"expected SymPy {self.versions['sympy']} and mpmath {self.versions['mpmath']}"
                )
            if not isinstance(metadata["hash_seed"], int) or not all(
                isinstance(metadata[name], str) and metadata[name]
                for name in ("python", "platform")
            ):
                raise ValueError("invalid reference provenance")
            return data["answer"]
        except FileNotFoundError:
            self.fail(path, call["expression"], test, "Missing stored SymPy reference")
        except (KeyError, OSError, ValueError, EOFError, zlib.error) as error:
            self.fail(
                path,
                call["expression"],
                test,
                f"Invalid stored SymPy reference ({error})",
            )

    def expected(self, expression, inputs, compute=None, *, test):
        if compute is not None and not callable(compute):
            raise TypeError("pass a lazy SymPy refresh callback, not a computed answer")
        key, call = call_key(expression, inputs)
        path = self.directory / key[:2] / f"{key}.json"
        if self.mode != "refresh":
            # Even a legacy --reference-mode=live run cannot recompute a
            # stored answer. Only an explicit refresh may use the callback.
            return self.read(path, call, test)
        marker = self.refresh_dir / f"{key}.done"
        with locked(marker.with_suffix(".lock")):
            if marker.is_file():
                return self.read(path, call, test)
            if compute is None:
                self.fail(path, expression, test, "No SymPy refresh callback")
            seed = os.getenv("PYTHONHASHSEED", "")
            if not seed.isascii() or not seed.isdecimal() or int(seed) > 0xFFFFFFFF:
                self.fail(
                    path,
                    expression,
                    test,
                    "A fixed PYTHONHASHSEED is required for refresh",
                )
            with fresh_sympy(int(seed)), self.engine(expression, compute):
                answer = json.loads(encode(compute()))
            row = {
                "schema_version": SCHEMA_VERSION,
                "call": call,
                "reference": {
                    **self.versions,
                    "hash_seed": int(seed),
                    "python": platform.python_version(),
                    "platform": platform.platform(),
                },
                "answer": answer,
            }
            write_entry(path, row)
            marker.touch()
            return answer


def write_entry(path, row):
    path.parent.mkdir(parents=True, exist_ok=True)
    payload = (
        json.dumps(row, indent=2, sort_keys=True, ensure_ascii=False, allow_nan=False)
        + "\n"
    ).encode("utf-8")
    packed = path.with_suffix(".json.gz")
    compressed = len(payload) > MAX_PLAIN_BYTES
    dest, alternate = (packed, path) if compressed else (path, packed)
    fd, name = tempfile.mkstemp(dir=path.parent, suffix=".tmp")
    temp = Path(name)
    try:
        with os.fdopen(fd, "wb") as file:
            if compressed:
                with gzip.GzipFile(
                    filename="", mode="wb", fileobj=file, mtime=0
                ) as stream:
                    stream.write(payload)
            else:
                file.write(payload)
        temp.replace(dest)
        alternate.unlink(missing_ok=True)
    finally:
        temp.unlink(missing_ok=True)
