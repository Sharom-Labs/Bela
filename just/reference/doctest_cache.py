"""Conservative cache of *empty* default-workspace doctest scans.

Never cache executed examples: those can depend on runtime state. Explicit
Cargo selections bypass this cache. A hit still compiles/runs ordinary tests
and builds examples, matching Cargo's default compile-only example checks.
"""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "just"))


import hashlib
import json
import os
import re
import subprocess
import tempfile
from time import monotonic

SCHEMA = 2
IGNORED_DIRS = {".git", ".venv", "__pycache__", ".pytest_cache", ".ruff_cache"}
SESSION_ENV = {
    "AI_AGENT",
    "PI_CODING_AGENT",
    "SHLVL",
    "_",
    "PS1",
    "PS2",
    "PROMPT",
    "RPROMPT",
    "TERM",
    "TERM_PROGRAM",
    "TERM_PROGRAM_VERSION",
    "TERM_SESSION_ID",
    "COLORTERM",
    "COLORFGBG",
    "COLUMNS",
    "LINES",
    "ITERM_SESSION_ID",
    "WT_SESSION",
    "WINDOWID",
    "XTERM_VERSION",
    "LC_TERMINAL",
    "LC_TERMINAL_VERSION",
}


def session_variable(name):
    return name in SESSION_ENV or name.startswith(("ATUIN_", "_P9K_"))


def rust_includes(path):
    """Follow literal include/doc/path attributes outside package boundaries.

    Dynamic includes in local Rust code disable caching rather than silently
    dropping inputs. Cargo registry packages remain conservatively hashed in
    full, including their macro definitions and bundled documentation.
    """
    text = path.read_text(encoding="utf-8")
    literal = re.compile(
        r'(?:r(?P<hashes>#{0,16})"(?P<raw>.*?)"(?P=hashes)|(?P<quoted>"(?:\\.|[^"\\])*"))\s*[,)]',
        re.DOTALL,
    )
    for match in re.finditer(r"\binclude(?:_str|_bytes)?\s*!\s*\(\s*", text):
        value = literal.match(text, match.end())
        if value is None:
            raise ValueError(f"dynamic Rust include: {path}")
        name = value["raw"] if value["quoted"] is None else json.loads(value["quoted"])
        yield path.parent / name
    for match in re.finditer(r'#\s*\[\s*path\s*=\s*("(?:\\.|[^"\\])*")\s*\]', text):
        yield path.parent / json.loads(match[1])


class DoctestCache:
    def __init__(self, root, env):
        self.root = root
        self.env = env
        self.path = root / "target" / "empty-doctests-v1.json"
        self.examples = False
        self.expected = []
        self.components = {}
        self.unavailable_reason = None
        self.miss_reason = "no successful empty scan recorded"
        self.key = self.fingerprint()

    def capture(self, command):
        return subprocess.check_output(
            command,
            cwd=self.root,
            env=self.env,
            stderr=subprocess.DEVNULL,
            timeout=max(0.01, self.deadline - monotonic()),
        )

    def fingerprint(self):
        """Hash contents, not mtimes; unavailable inputs disable caching."""
        self.deadline = monotonic() + 3.0
        self.components = {}
        self.referenced_environment = set()
        self.unavailable_reason = None
        try:
            metadata = json.loads(
                self.capture(
                    [
                        "cargo",
                        "metadata",
                        "--format-version",
                        "1",
                        "--locked",
                        "--offline",
                    ]
                )
            )
            defaults = set(metadata["workspace_default_members"])
            targets = [
                t
                for p in metadata["packages"]
                if p["id"] in defaults
                for t in p["targets"]
            ]
            self.expected = sorted(t["name"] for t in targets if t["doctest"])
            self.examples = any("example" in t["kind"] for t in targets)
            digest = hashlib.sha256()

            def add(value, label=None):
                digest.update(len(value).to_bytes(8, "big"))
                digest.update(value)
                if label is not None:
                    self.components[label] = hashlib.sha256(value).hexdigest()

            add(str(SCHEMA).encode())
            add(json.dumps(metadata, sort_keys=True).encode(), "Cargo metadata")
            add(str(os.cpu_count()).encode(), "CPU count")
            for program in (
                "cargo",
                self.env.get("RUSTC", "rustc"),
                self.env.get("RUSTDOC", "rustdoc"),
            ):
                add(
                    self.capture([program, "--version", "--verbose"]),
                    f"toolchain: {program}",
                )
            # Package trees include Rust/native sources, build scripts and data.
            # The workspace's Python, benchmark and runner trees are not Cargo
            # inputs unless a Rust include explicitly references them.
            roots = {Path(p["manifest_path"]).parent for p in metadata["packages"]}
            local_roots = {
                Path(p["manifest_path"]).parent.resolve()
                for p in metadata["packages"]
                if p.get("source") is None
            }
            # Visit declared dependencies separately even if they live inside
            # a nested checkout. Deduplicate files rather than dropping roots.
            seen = set()
            excluded = {Path(metadata["target_directory"]), self.root / "target"}

            def unreadable(error):
                raise error

            def add_file(path):
                path = path.resolve()
                if path in seen:
                    return
                seen.add(path)
                if not path.is_file():
                    raise OSError(f"missing doctest input: {path}")
                add(str(path).encode())
                size = path.stat().st_size
                digest.update(size.to_bytes(8, "big"))
                actual = 0
                file_digest = hashlib.sha256()
                with path.open("rb") as source:
                    while True:
                        if monotonic() > self.deadline:
                            raise TimeoutError("doctest fingerprint budget")
                        chunk = source.read(1024 * 1024)
                        if not chunk:
                            break
                        actual += len(chunk)
                        digest.update(chunk)
                        file_digest.update(chunk)
                self.components[f"file: {path}"] = file_digest.hexdigest()
                if actual != size:
                    raise OSError(f"doctest input changed while reading: {path}")
                if path.suffix in {".rs", ".c", ".cpp", ".h", ".hpp"}:
                    # Include names used by env!/option_env!, build-script env
                    # lookups and native getenv calls. Looking at all literal
                    # names is deliberately broader than just those APIs.
                    text = path.read_text(encoding="utf-8")
                    self.referenced_environment.update(
                        name
                        for name in re.findall(r'"([A-Z_][A-Z_0-9]*)"', text)
                        if name != "_"
                    )
                    # "_" is ubiquitous as a placeholder, not an environment
                    # reference. Retain it only for actual environment APIs.
                    if re.search(
                        r'\b(?:env|option_env)\s*!\s*\(\s*"_"|\b(?:var|var_os|getenv)\s*\(\s*"_"',
                        text,
                    ):
                        self.referenced_environment.add("_")
                if path.suffix == ".rs" and any(
                    path.is_relative_to(r) for r in local_roots
                ):
                    for included in rust_includes(path):
                        add_file(included)

            for name in (
                "Cargo.toml",
                "Cargo.lock",
                "rust-toolchain",
                "rust-toolchain.toml",
            ):
                path = self.root / name
                add(name.encode())
                if path.exists():
                    add_file(path)
                else:
                    add(b"missing")
            for root in sorted(roots):
                if not root.is_dir():
                    return None
                for directory, dirs, files in os.walk(root, onerror=unreadable):
                    if monotonic() > self.deadline:
                        return None
                    base = Path(directory)
                    dirs[:] = sorted(
                        d
                        for d in dirs
                        if d not in IGNORED_DIRS
                        and base / d not in excluded
                        and not (base / d / ".git").exists()
                        and not (base / d / "CACHEDIR.TAG").is_file()
                    )
                    if any((base / d).is_symlink() for d in dirs):
                        return None  # os.walk would silently omit linked sources.
                    for name in sorted(files):
                        if name.endswith((".pyc", ".pyo")):
                            continue
                        add_file(base / name)
            # Cargo can read configuration outside the workspace as well.
            cargo_home = Path(self.env.get("CARGO_HOME", Path.home() / ".cargo"))
            configs = {cargo_home / name for name in ("config", "config.toml")}
            configs.update(
                parent / ".cargo" / name
                for parent in (self.root, *self.root.parents)
                for name in ("config", "config.toml")
            )
            for path in sorted(configs):
                add(str(path).encode())
                add(
                    path.read_bytes() if path.exists() else b"missing",
                    f"config: {path}",
                )
            # Preserve arbitrary build variables by default. Only known shell,
            # terminal and agent session metadata is omitted, unless source
            # explicitly references it. In particular Rust/Cargo/SDK/compiler
            # settings and unknown custom build variables remain inputs.
            environment = {
                k: v
                for k, v in self.env.items()
                if not k.startswith("BELA_SLOTS")
                and (not session_variable(k) or k in self.referenced_environment)
            }
            add(json.dumps(environment, sort_keys=True).encode())
            for k, v in environment.items():
                self.components[f"environment: {k}"] = hashlib.sha256(
                    v.encode()
                ).hexdigest()
            return digest.hexdigest()
        except (
            OSError,
            ValueError,
            KeyError,
            subprocess.CalledProcessError,
            subprocess.TimeoutExpired,
        ) as error:
            self.unavailable_reason = str(error) or type(error).__name__
            return None

    def hit(self):
        try:
            record = json.loads(self.path.read_text(encoding="utf-8"))
            if self.key is None:
                self.miss_reason = f"fingerprint unavailable: {self.unavailable_reason or 'scan budget/input check'}"
                return False
            if record["key"] == self.key and record["empty_harnesses"] == self.expected:
                return True
            previous = record.get("components", {})
            # Reuse an existing empty-scan certificate when its only obsolete
            # inputs are the session variables formerly hashed by this runner.
            # No rescan is needed: all real inputs must still match exactly.
            normalized_previous = {
                k: v
                for k, v in previous.items()
                if not (
                    k.startswith("environment: ")
                    and session_variable(k.removeprefix("environment: "))
                    and k.removeprefix("environment: ")
                    not in self.referenced_environment
                )
            }
            if (
                previous
                and record.get("schema", 2) == SCHEMA
                and normalized_previous == self.components
                and record["empty_harnesses"] == self.expected
            ):
                return True
            changed = sorted(
                k
                for k in normalized_previous.keys() | self.components.keys()
                if normalized_previous.get(k) != self.components.get(k)
            )
            self.miss_reason = (
                "; ".join(changed[:3])
                + (f" (+{len(changed) - 3} more)" if len(changed) > 3 else "")
                if previous and changed
                else "inputs changed since last scan (old cache has no breakdown)"
            )
            return False
        except (OSError, ValueError, KeyError, TypeError):
            return False

    def invalidate(self):
        self.path.unlink(missing_ok=True)

    def store(self, empty_harnesses):
        if (
            self.key is None
            or sorted(empty_harnesses) != self.expected
            or self.fingerprint() != self.key
        ):
            return False
        self.path.parent.mkdir(parents=True, exist_ok=True)
        # Atomic replacement keeps simultaneous invocations and interruptions safe.
        with tempfile.NamedTemporaryFile(
            mode="w", encoding="utf-8", dir=self.path.parent, delete=False
        ) as file:
            temporary = Path(file.name)
            json.dump(
                {
                    "key": self.key,
                    "schema": SCHEMA,
                    "empty_harnesses": self.expected,
                    "components": self.components,
                },
                file,
            )
        try:
            temporary.replace(self.path)
        finally:
            temporary.unlink(missing_ok=True)
        return True
