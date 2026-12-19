"""Cache only empty doc scans; never cache ordinary Rust test execution."""

# Repository paths for directly executed tooling scripts.
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[4]))
sys.path.insert(0, str(Path(__file__).resolve().parents[4] / "just"))


import importlib.util
import json
import os
from contextlib import contextmanager, nullcontext
from types import SimpleNamespace

import pytest


@pytest.fixture
def runner(monkeypatch):
    path = Path(__file__).resolve().parents[4] / "just/testing/test_rust.py"
    monkeypatch.syspath_prepend(str(path.parent))
    spec = importlib.util.spec_from_file_location("rust_runner_cache_tests", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    # Never take real machine-wide slots inside a test.
    monkeypatch.setattr(module.slots, "build_allot", lambda *a: nullcontext((2, None)))
    return module


@pytest.fixture
def inputs(runner, tmp_path, monkeypatch):
    root = tmp_path / "workspace"
    root.mkdir()
    (root / "Cargo.toml").write_text("workspace manifest")
    (root / "Cargo.lock").write_text("locked dependencies")
    package = root / "crates" / "demo"
    package.mkdir(parents=True)
    (package / "Cargo.toml").write_text("package manifest")
    (package / "lib.rs").write_text("/// no examples\npub fn f() {}")
    dependency = tmp_path / "dependency"
    dependency.mkdir()
    (dependency / "Cargo.toml").write_text("dependency manifest")
    (dependency / "lib.rs").write_text("dependency source")
    metadata = {
        "workspace_default_members": ["demo"],
        "target_directory": str(root / "target"),
        "packages": [
            {
                "id": "demo",
                "manifest_path": str(package / "Cargo.toml"),
                "targets": [{"name": "demo", "kind": ["lib"], "doctest": True}],
            },
            {
                "id": "dependency",
                "manifest_path": str(dependency / "Cargo.toml"),
                "targets": [],
            },
        ],
    }
    toolchain = {"version": "version one"}

    def capture(self, command):
        return (
            json.dumps(metadata).encode()
            if command[1] == "metadata"
            else toolchain["version"].encode()
        )

    monkeypatch.setattr(runner.DoctestCache, "capture", capture)
    env = {"RUSTFLAGS": ""}
    return SimpleNamespace(
        root=root,
        package=package,
        dependency=dependency,
        env=env,
        metadata=metadata,
        toolchain=toolchain,
        cache=lambda: runner.DoctestCache(root, env),
    )


def test_empty_scan_roundtrip_and_corruption(inputs):
    cache = inputs.cache()
    assert cache.key and not cache.hit()
    assert cache.expected == ["demo"]
    assert cache.store(["demo"])
    assert inputs.cache().hit()
    cache.path.write_text("interrupted JSON")
    assert not inputs.cache().hit()
    cache.path.write_text("null")
    assert not inputs.cache().hit()


@pytest.mark.parametrize(
    "change",
    [
        "source",
        "new",
        "delete",
        "rename",
        "lock",
        "dependency",
        "config",
        "toolchain",
        "env",
        "features",
        *(
            f"build-env:{name}"
            for name in [
                "RUSTFLAGS",
                "RUSTDOCFLAGS",
                "CC",
                "SDKROOT",
                "CUSTOM_BUILD_INPUT",
            ]
        ),
    ],
)
def test_content_dependencies_toolchain_environment_invalidate(inputs, change):
    original = inputs.cache()
    assert original.store(["demo"])
    if change == "source":
        source = inputs.package / "lib.rs"
        stat = source.stat()
        source.write_text("/// ```\n/// assert!(true);\n/// ```")
        os.utime(source, ns=(stat.st_atime_ns, stat.st_mtime_ns))
    elif change == "new":
        (inputs.package / "new.rs").write_text("/// new docs")
    elif change == "delete":
        (inputs.package / "lib.rs").unlink()
    elif change == "rename":
        (inputs.package / "lib.rs").rename(inputs.package / "renamed.rs")
    elif change == "lock":
        (inputs.root / "Cargo.lock").write_text("new lock")
    elif change == "dependency":
        (inputs.dependency / "lib.rs").write_text("new dependency source")
    elif change == "config":
        config = inputs.root.parent / ".cargo" / "config.toml"
        config.parent.mkdir()
        config.write_text('[build]\nrustflags = ["--cfg=changed"]')
    elif change == "toolchain":
        inputs.toolchain["version"] = "version two"
    elif change == "env":
        inputs.env["RUSTDOCFLAGS"] = "--cfg changed"
    elif change == "features":
        inputs.metadata["features"] = ["changed"]
    elif change.startswith("build-env:"):
        inputs.env[change.removeprefix("build-env:")] = "changed build setting"
    assert not inputs.cache().hit()
    # Changes during a live scan must not certify the original input snapshot.
    assert not original.store(["demo"])


def test_build_outputs_timestamps_and_slot_variables_do_not_invalidate(inputs):
    cache = inputs.cache()
    assert cache.store(["demo"])
    for directory in [
        "target",
        ".git",
        ".venv",
        "__pycache__",
        ".pytest_cache",
        ".ruff_cache",
    ]:
        path = inputs.root / directory
        path.mkdir(exist_ok=True)
        (path / "generated").write_text("output")
    os.utime(inputs.package / "lib.rs", None)
    inputs.env["BELA_SLOTS_LOCAL"] = "/new/private/slots"
    assert inputs.cache().hit()


def test_nested_worktrees_and_build_caches_are_not_scanned(inputs, monkeypatch):
    cache = inputs.cache()
    assert cache.store(["demo"])
    checkout = inputs.root / ".claude" / "worktrees" / "agent"
    checkout.mkdir(parents=True)
    (checkout / ".git").write_text("gitdir: /another/worktree")
    (checkout / "huge-build-artifact").write_text("must not read")
    build = inputs.root / "bench" / "target"
    build.mkdir(parents=True)
    (build / "CACHEDIR.TAG").write_text("Signature: 8a477f597d28d172789f06886806bc55")
    (build / "huge-build-artifact").write_text("must not read")
    original = Path.open

    def guarded(path, *args, **kwargs):
        assert checkout not in path.parents and build not in path.parents
        return original(path, *args, **kwargs)

    monkeypatch.setattr(Path, "open", guarded)
    assert inputs.cache().hit()


def test_dependency_inside_nested_checkout_is_still_hashed(inputs):
    checkout = inputs.root / ".claude" / "worktrees" / "agent"
    checkout.mkdir(parents=True)
    (checkout / ".git").write_text("gitdir: /another/worktree")
    manifest = checkout / "Cargo.toml"
    manifest.write_text("dependency manifest")
    source = checkout / "lib.rs"
    source.write_text("dependency source")
    inputs.metadata["packages"][1]["manifest_path"] = str(manifest)
    assert inputs.cache().store(["demo"])
    source.write_text("changed dependency")
    assert not inputs.cache().hit()


def test_scan_budget_disables_cache_instead_of_delaying_tests(
    inputs, runner, monkeypatch
):
    clock = iter([0.0, 4.0])
    module = sys.modules[runner.DoctestCache.__module__]
    monkeypatch.setattr(module, "monotonic", lambda: next(clock))
    cache = inputs.cache()
    assert cache.key is None and not cache.hit()
    assert not cache.store(["demo"])


def test_executed_or_incomplete_doctests_are_not_cached(inputs):
    cache = inputs.cache()
    assert not cache.store([])
    assert not cache.store(["demo", "unexpected"])
    assert not cache.hit()


def test_unavailable_inputs_fail_closed(inputs, monkeypatch, runner):
    def capture(*args):
        raise OSError("missing toolchain")

    monkeypatch.setattr(runner.DoctestCache, "capture", capture)
    cache = inputs.cache()
    assert cache.key is None and not cache.hit()
    assert not cache.store(["demo"])


@pytest.mark.parametrize("mode", ["hit", "miss", "refresh", "failure", "changed"])
def test_default_runner_keeps_tests_examples_and_failures_live(
    runner, tmp_path, monkeypatch, mode
):
    calls, saved, invalidated = [], [], []

    class Cache:
        key = "original"
        examples = True

        def __init__(self, root, env):
            pass

        def hit(self):
            return mode in {"hit", "refresh", "changed"}

        def fingerprint(self):
            return "changed" if mode == "changed" else self.key

        def invalidate(self):
            invalidated.append(True)

        def store(self, empty):
            saved.append(empty.copy())
            return mode != "changed"

    @contextmanager
    def popen(command, **kwargs):
        cargo = command
        calls.append(cargo)
        docs = "--doc" in cargo or cargo == ["cargo", "test"]
        output = (
            (
                "   Doc-tests demo\nrunning 0 tests\n"
                "test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s\n"
            )
            if docs
            else ""
        )
        yield SimpleNamespace(
            pid=100 + len(calls),
            stdout=iter(output.splitlines(True)),
            wait=lambda: 7 if mode == "failure" else 0,
        )

    monkeypatch.setattr(runner, "ROOT", tmp_path)
    monkeypatch.setattr(runner, "DoctestCache", Cache)
    monkeypatch.setattr(runner.subprocess, "Popen", popen)
    monkeypatch.setattr(
        sys,
        "argv",
        ["test_rust.py", *(["--refresh-doctests"] if mode == "refresh" else [])],
    )
    with pytest.raises(SystemExit) as error:
        runner.main()
    assert error.value.code == (7 if mode == "failure" else 0)
    if mode in {"hit", "changed"}:
        assert calls[:2] == [
            ["cargo", "test", "--tests"],
            ["cargo", "build", "--profile", "test", "--examples"],
        ]
        if mode == "changed":
            assert calls[2:] == [["cargo", "test", "--doc"]]
            assert invalidated
        else:
            assert len(calls) == 2 and not saved
    else:
        assert calls == [["cargo", "test"]]
    if mode == "failure":
        assert not saved
    elif mode in {"miss", "refresh"}:
        assert saved == [["demo"]]
    if mode == "refresh":
        assert invalidated
    record = json.loads((tmp_path / "target" / "rust-test-times.json").read_text())
    assert record["commands"] == calls
    assert record["doctest_cache_hit"] is (mode == "hit")


@pytest.mark.parametrize(
    "relative",
    [
        "python/sympy_bela/example.py",
        "tests/py/test_example.py",
        "just/testing/test_python.py",
        "bench/sympy_suite.py",
    ],
)
def test_non_cargo_workspace_edits_preserve_empty_scan(inputs, relative):
    assert inputs.cache().store(["demo"])
    source = inputs.root / relative
    source.parent.mkdir(parents=True, exist_ok=True)
    source.write_text("# unrelated Python change")
    assert inputs.cache().hit()
    source.write_text("# another change")
    assert inputs.cache().hit()
    source.unlink()
    assert inputs.cache().hit()


@pytest.mark.parametrize(
    "relative",
    [
        "Cargo.toml",
        "rust-toolchain.toml",
        ".cargo/config.toml",
        "crates/demo/build.rs",
        "crates/demo/data/payload.bin",
    ],
)
def test_workspace_config_and_package_build_data_invalidate(inputs, relative):
    assert inputs.cache().store(["demo"])
    path = inputs.root / relative
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("new build input")
    assert not inputs.cache().hit()


@pytest.mark.parametrize(
    "attribute",
    [
        '#[doc = include_str!("../../guide.md")]\npub fn f() {}',
        'const DATA: &[u8] = include_bytes!(r#"../../guide.md"#);',
        '#[path = "../../guide.md"]\nmod other;',
    ],
)
def test_includes_outside_packages_are_tracked(inputs, attribute):
    guide = inputs.root / "guide.md"
    guide.write_text("no doc examples")
    (inputs.package / "lib.rs").write_text(attribute)
    assert inputs.cache().store(["demo"])
    guide.write_text("```rust\nassert!(true);\n```")
    assert not inputs.cache().hit()
    guide.unlink()
    assert inputs.cache().key is None


def test_dynamic_local_include_disables_cache(inputs):
    (inputs.package / "lib.rs").write_text(
        'include!(concat!(env!("OUT_DIR"), "/generated.rs"));'
    )
    cache = inputs.cache()
    assert cache.key is None
    assert not cache.hit()
    assert not cache.store(["demo"])


def test_cache_miss_reports_changed_inputs_without_environment_values(inputs):
    assert inputs.cache().store(["demo"])
    inputs.env["RUSTDOCFLAGS"] = "private-environment-value"
    cache = inputs.cache()
    assert not cache.hit()
    assert "environment: RUSTDOCFLAGS" in cache.miss_reason
    assert "private-environment-value" not in cache.miss_reason
    assert "private-environment-value" not in cache.path.read_text()
    del inputs.env["RUSTDOCFLAGS"]
    (inputs.package / "lib.rs").write_text("/// changed docs")
    cache = inputs.cache()
    assert not cache.hit()
    assert "lib.rs" in cache.miss_reason


@pytest.mark.parametrize(
    "name",
    [
        "AI_AGENT",
        "PI_CODING_AGENT",
        "_P9K_TTY",
        "ATUIN_HISTORY_ID",
        "ATUIN_SESSION",
        "SHLVL",
        "_",
        "TERM_SESSION_ID",
    ],
)
def test_shell_agent_history_metadata_does_not_invalidate(inputs, name):
    assert inputs.cache().store(["demo"])
    inputs.env[name] = "first session"
    assert inputs.cache().hit()
    inputs.env[name] = "another session"
    assert inputs.cache().hit()
    del inputs.env[name]
    assert inputs.cache().hit()


@pytest.mark.parametrize(
    "source",
    [
        'pub const AGENT: &str = env!("AI_AGENT");',
        'pub const AGENT: Option<&str> = option_env!("AI_AGENT");',
        'fn main() { let _ = std::env::var("AI_AGENT"); }',
    ],
)
def test_explicit_session_environment_references_are_still_inputs(inputs, source):
    (inputs.package / "lib.rs").write_text(source)
    assert inputs.cache().store(["demo"])
    inputs.env["AI_AGENT"] = "changed value"
    assert not inputs.cache().hit()


def test_old_certificate_can_drop_only_obsolete_session_components(inputs):
    cache = inputs.cache()
    assert cache.store(["demo"])
    record = json.loads(cache.path.read_text())
    record.pop("schema")  # Earlier diagnostics recorded components, not schema.
    record["key"] = "key that previously included session metadata"
    record["components"]["environment: AI_AGENT"] = "old agent hash"
    record["components"]["environment: ATUIN_SESSION"] = "old history hash"
    cache.path.write_text(json.dumps(record))
    inputs.env["AI_AGENT"] = "another session"
    assert inputs.cache().hit()
    inputs.env["RUSTDOCFLAGS"] = "--cfg changed"
    assert not inputs.cache().hit()
    inputs.env.pop("RUSTDOCFLAGS")
    (inputs.package / "lib.rs").write_text("/// new doc examples")
    assert not inputs.cache().hit()


def test_underscore_placeholder_is_not_an_environment_dependency(inputs):
    (inputs.package / "lib.rs").write_text('pub const PLACEHOLDER: &str = "_";')
    assert inputs.cache().store(["demo"])
    inputs.env["_"] = "different command"
    assert inputs.cache().hit()
    (inputs.package / "lib.rs").write_text('pub const COMMAND: &str = env!("_");')
    assert inputs.cache().store(["demo"])
    inputs.env["_"] = "another command"
    assert not inputs.cache().hit()
