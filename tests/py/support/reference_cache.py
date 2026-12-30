"""Opt-in reference-only cache. Never stores bela results or test outcomes
(``reference_engine.only_sympy`` checks which engine computed an answer).

A reference is computed in a fresh SymPy state: SymPy's caches cleared
(cacheit memos, which also hold assumption results of cached constructors)
and its random generators, including the one that shuffles assumption-handler
prerequisites, reseeded. Earlier tests in the worker therefore cannot change
the answer. Filling the cache computes the reference twice, under two
different seeds; an answer that differs is not reproducible, so it is not
stored (any old entry is removed) and the case is recorded under
``unstable/`` and reported in the terminal summary.
"""

import ast
import functools
import hashlib
import json
import os
import platform
import sys
import tempfile
import time
from contextlib import contextmanager, nullcontext
from pathlib import Path

SCHEMA = 2
# Seeds of the two fresh states a cached reference must agree under.
SEEDS = (0, 1)
UNSTABLE = "unstable"


def digest(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True).encode()).hexdigest()


def source_digest(*modules):
    """The contents of helper modules a cached oracle computes with: put it
    in the case so editing a helper recomputes its references."""
    return [hashlib.sha256(Path(m.__file__).read_bytes()).hexdigest() for m in modules]


@contextmanager
def fresh_sympy(seed):
    """Run a SymPy reference as a fresh process seeded with ``seed`` would.

    Clears every cacheit memo and reseeds SymPy's generators (``rng`` and
    the assumption-shuffle ``_assumptions_rng``) and the stdlib's, also in
    any pristine_python child it starts; the generator states are restored
    afterwards, so test code that draws random numbers sees the same
    sequence as before."""
    import random

    import pristine_python
    from sympy.core import random as sympy_random
    from sympy.core.cache import clear_cache

    generators = [random, sympy_random.rng, sympy_random._assumptions_rng]
    states = [g.getstate() for g in generators]
    clear_cache()
    for generator in generators:
        generator.seed(seed)
    # A pristine child the reference starts seeds its generators the same.
    previous, pristine_python.REFERENCE_SEED = pristine_python.REFERENCE_SEED, seed
    try:
        yield
    finally:
        pristine_python.REFERENCE_SEED = previous
        for generator, state in zip(generators, states):
            generator.setstate(state)


def cache_directory():
    """One cache for every checkout on this machine: a new worktree starts
    with the answers the others computed. Entries are filed under everything
    they depend on (``reference_identity``) and written whole."""
    return Path(
        os.environ.get("BELA_REFERENCE_CACHE")
        or Path.home() / ".cache" / "bela" / "reference-cache"
    )


def _imported_files(source):
    """``source`` and the modules of tests/py it imports, directly or not."""
    found, todo = {}, [Path(source).resolve()]
    while todo:
        path = todo.pop()
        if path not in found:
            stat = path.stat()
            found[path], imports = _file(path, stat.st_mtime_ns, stat.st_size)
            todo.extend(imports)
    return sorted(found.values())


@functools.cache
def _file(path, _mtime, _size):
    """The digest of a file's code, without comments and layout, and the files
    of tests/py it imports. Most helpers belong to many test files."""
    roots = [path.parent, Path(__file__).parent, Path(__file__).parents[1]]
    tree = ast.parse(path.read_bytes())
    names = set()
    for node in ast.walk(tree):
        if isinstance(node, ast.Import):
            names.update(alias.name for alias in node.names)
        elif isinstance(node, ast.ImportFrom) and node.module and not node.level:
            names.add(node.module)
            names.update(f"{node.module}.{alias.name}" for alias in node.names)
    imports = []
    for name in sorted(names):
        parts = name.split(".")
        for root in roots:
            for file in (
                root.joinpath(*parts).with_suffix(".py"),
                root.joinpath(*parts, "__init__.py"),
            ):
                if file.is_file():
                    imports.append(file.resolve())
    return hashlib.sha256(ast.dump(tree).encode("utf-8", "replace")).hexdigest(), imports


# Packages SymPy computes or prints with when they are installed.
OPTIONAL = ("numpy", "scipy", "python-flint", "gmpy2", "matplotlib", "lark")


@functools.cache
def _optional_versions():
    from importlib.metadata import PackageNotFoundError, version

    found = {}
    for name in OPTIONAL:
        try:
            found[name] = version(name)
        except PackageNotFoundError:
            found[name] = None
    return found


def reference_identity(source):
    import mpmath
    import sympy

    seed = os.environ.get("PYTHONHASHSEED")
    return {
        "schema": SCHEMA,
        "python": sys.version,
        "platform": platform.platform(),
        "sympy": sympy.__version__,
        "mpmath": mpmath.__version__,
        "hash_seed": seed,
        "optional": _optional_versions(),
        "environment": {
            name: value for name, value in os.environ.items() if name.startswith("SYMPY_")
        },
        "helpers": _imported_files(source),
        "cache_code": hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),
    }


@contextmanager
def locked(path):
    """OS releases the per-entry lock even when a worker is killed."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("a+b") as f:
        if os.name == "nt":
            import msvcrt

            if f.seek(0, 2) == 0:
                f.write(b"\0")
                f.flush()
            while True:
                try:
                    f.seek(0)
                    msvcrt.locking(f.fileno(), msvcrt.LK_NBLCK, 1)
                    break
                except OSError:
                    time.sleep(0.05)
        else:
            import fcntl

            fcntl.flock(f.fileno(), fcntl.LOCK_EX)
        try:
            yield
        finally:
            if os.name == "nt":
                f.seek(0)
                msvcrt.locking(f.fileno(), msvcrt.LK_UNLCK, 1)
            else:
                fcntl.flock(f.fileno(), fcntl.LOCK_UN)


def atomic_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, temp = tempfile.mkstemp(dir=path.parent, suffix=".tmp")
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as f:
            json.dump(value, f, sort_keys=True)
        os.replace(temp, path)
    finally:
        Path(temp).unlink(missing_ok=True)


class ReferenceCache:
    def __init__(self, root, mode, identity, engine=lambda case, compute: nullcontext()):
        """``engine(case, compute)`` is a context a reference is computed in: the
        tests' cache passes ``reference_engine.only_sympy``."""
        if mode not in ("live", "cached", "refresh"):
            raise ValueError(f"unknown reference mode: {mode}")
        if mode != "live" and (
            not str(identity.get("hash_seed", "")).isdigit()
            or not 0 <= int(identity["hash_seed"]) <= 4294967295
        ):
            raise ValueError(
                "cached/refresh reference mode requires a fixed PYTHONHASHSEED "
                "at process startup; use `just test-reference`"
            )
        self.root = Path(root)
        self.mode = mode
        self.identity = identity
        self.engine = engine
        self.events = []

    def measure(self, engine, case, compute):
        start = time.perf_counter()
        try:
            return compute()
        finally:
            self.events.append(
                {"engine": engine, "case": case, "seconds": time.perf_counter() - start}
            )

    def _hit(self, path, key, case, start):
        """The valid cached value at ``path``, else None. Entries are
        written whole (atomic_json), so reading needs no lock."""
        try:
            entry = json.loads(path.read_text(encoding="utf-8"))
            if (
                entry["key"] == key
                and isinstance(entry["value"], str)
                and not entry["value"].startswith("ERR ")
                and entry["checksum"] == digest(entry["value"])
            ):
                self.events.append(
                    {
                        "engine": "cache-hit",
                        "case": case,
                        "seconds": time.perf_counter() - start,
                    }
                )
                return entry["value"]
        except (OSError, ValueError, KeyError, TypeError):
            pass
        return None

    def fresh(self, case, compute, seed=SEEDS[0]):
        def run():
            with fresh_sympy(seed), self.engine(case, compute):
                return compute()

        return self.measure("sympy", case, run)

    def _reproducible(self, path, key, case, compute):
        """The reference and whether it may be stored: computed under both
        fresh seeds when it would be. ``None`` when the two disagree."""
        value = self.fresh(case, compute)
        if not isinstance(value, str) or value.startswith("ERR "):
            return value, False
        again = self.fresh(case, compute, SEEDS[1])
        if again == value:
            return value, True
        # Not reproducible: drop any older entry for it as well.
        path.unlink(missing_ok=True)
        record = {"key": key, "case": case, "values": [value, again]}
        self.events.append({"engine": UNSTABLE, "case": case, "seconds": 0.0})
        try:
            atomic_json(self.root / UNSTABLE / path.name, record)
        except (OSError, TypeError, ValueError):
            pass
        return value, None

    def expected(self, case, compute):
        key = digest({"identity": self.identity, "case": case})
        path = self.root / f"{key}.json"
        if self.mode == "live":
            return self.fresh(case, compute)
        start = time.perf_counter()
        if (
            self.mode == "cached"
            and (hit := self._hit(path, key, case, start)) is not None
        ):
            return hit
        with locked(path.with_suffix(".lock")):
            # Another worker may have stored it while this one waited.
            if (
                self.mode == "cached"
                and (hit := self._hit(path, key, case, start)) is not None
            ):
                return hit
            # Existing tests compare exception names, but unexpected errors
            # must not become persistent expected answers.
            value, stable = self._reproducible(path, key, case, compute)
            if stable:
                atomic_json(
                    path, {"key": key, "value": value, "checksum": digest(value)}
                )
                (self.root / UNSTABLE / path.name).unlink(missing_ok=True)
            return value

    def expected_value(self, case, compute, is_error=None):
        """``expected`` for a Python literal (None, bool, number, str, and
        tuples, lists, sets and dicts of them), stored as its repr. A value
        whose repr doesn't read back as the same repr, an ``ERR ...``
        string, and a value ``is_error(value)`` calls an error (a file's
        own encoding of a SymPy exception) aren't cached, so they're
        recomputed every time."""
        uncached = []

        def encoded():
            value = compute()
            if isinstance(value, str) and value.startswith("ERR "):
                return value
            if is_error is not None and is_error(value):
                uncached.append(value)
                return "ERR file-encoded error"
            text = repr(value)
            try:
                if repr(ast.literal_eval(text)) == text:
                    return "=" + text
            except (ValueError, SyntaxError, TypeError, MemoryError, RecursionError):
                pass
            uncached.append(value)
            return "ERR uncachable value"

        text = self.expected(case, encoded)
        if uncached:
            return uncached[0]
        return ast.literal_eval(text[1:]) if text.startswith("=") else text
