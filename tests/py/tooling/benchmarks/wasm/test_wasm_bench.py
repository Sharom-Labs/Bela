"""Native and Pyodide benchmark CLI and packaging checks."""

import argparse
import gzip
import importlib.util
import json
import shutil
import subprocess
import sys
from email.parser import BytesHeaderParser
from io import BytesIO
from pathlib import Path
from zipfile import ZipFile

import pytest

ROOT = Path(__file__).resolve().parents[5]
SCRIPT = ROOT / "just/benchmarks/wasm_bench.py"
SPEC = importlib.util.spec_from_file_location("wasm_bench", SCRIPT)
runner = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(runner)


def args(**overrides):
    return argparse.Namespace(
        **{
            "wheel": None,
            "pyodide_dir": None,
            "node": "node",
            "browser": None,
            "runtime_dir": None,
            "reps": 3,
            "smoke": False,
        }
        | overrides
    )


def test_native_command():
    cmd = runner.command(args(smoke=True))
    assert cmd == [
        sys.executable,
        str(SCRIPT.parent / "wasm/bench.py"),
        "--reps",
        "3",
        "--smoke",
    ]


def test_wheel_command(tmp_path):
    wheel = tmp_path / "has spaces.whl"
    wheel.touch()
    modules = tmp_path / "node_modules"
    package = modules / "pyodide/package.json"
    package.parent.mkdir(parents=True)
    package.write_text("{}")
    cmd = runner.command(args(wheel=wheel, pyodide_dir=modules, node="custom-node"))
    assert cmd[:6] == [
        sys.executable,
        str(SCRIPT.parent / "wasm/run_pyodide.py"),
        "--node",
        "custom-node",
        str(modules),
        str(wheel),
    ]
    assert cmd[-2:] == ["--reps", "3"]


def _touched(path):
    path.touch()
    return path


@pytest.mark.parametrize(
    ("options", "match"),
    [
        (lambda tmp: {"wheel": Path("missing.whl")}, "requires"),
        (lambda tmp: {"pyodide_dir": Path("modules")}, "requires"),
        (lambda tmp: {"wheel": tmp / "absent.whl", "pyodide_dir": tmp}, "not a wheel"),
        (
            lambda tmp: {"wheel": _touched(tmp / "test.whl"), "pyodide_dir": tmp},
            "not installed",
        ),
        (lambda tmp: {"browser": "all", "pyodide_dir": tmp}, "mutually exclusive"),
        (
            lambda tmp: {"browser": "all", "wheel": tmp / "sympy_bela.whl"},
            "requires --runtime-dir",
        ),
    ],
    ids=[
        "wheel_without_pyodide",
        "pyodide_without_wheel",
        "missing_wheel",
        "missing_pyodide",
        "browser_with_node_modules",
        "browser_without_runtime",
    ],
)
def test_incomplete_wheel_options(tmp_path, options, match):
    with pytest.raises(ValueError, match=match):
        runner.command(args(**options(tmp_path)))


def test_return_code(monkeypatch):
    monkeypatch.setattr(
        runner.subprocess, "run", lambda *a, **kw: argparse.Namespace(returncode=7)
    )
    assert runner.main(["--smoke"]) == 7


def test_missing_executable(monkeypatch, capsys):
    def missing(*a, **kw):
        raise FileNotFoundError("missing executable")

    monkeypatch.setattr(runner.subprocess, "run", missing)
    assert runner.main([]) == 1
    assert "missing executable" in capsys.readouterr().err


def test_invalid_repetitions():
    with pytest.raises(SystemExit) as error:
        runner.main(["--reps", "0"])
    assert error.value.code == 2


def test_smoke_matches_reference_outside_repository(tmp_path):
    import sympy as S

    x = S.Symbol("x")
    expected = [
        S.expand((x + 1) ** 3),
        S.factor(x**2 - 1),
        S.diff(S.sin(x) * x, x),
        S.integrate(S.cos(x), x),
        S.solve(x**2 - 2, x),
        S.Matrix([[1, 2], [3, 4]]).det(),
        S.simplify(S.sin(x) ** 2 + S.cos(x) ** 2),
        S.limit(S.sin(x) / x, x, 0),
        S.series(S.exp(x), x, 0, 4),
        S.N(S.pi, 30),
        S.Rational(1, 3) + S.Rational(1, 6),
        S.latex(S.Integral(x**2, x)),
    ]
    result = subprocess.run(
        [sys.executable, str(SCRIPT), "--smoke"],
        cwd=tmp_path,
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 0, result.stderr
    assert result.stdout.splitlines() == [f"smoke {value}" for value in expected]


def test_node_runner_usage():
    node = shutil.which("node")
    if node is None:
        pytest.skip("Node is optional for native runs")
    result = subprocess.run(
        [sys.executable, str(SCRIPT.parent / "wasm/run_pyodide.py")],
        capture_output=True,
        text=True,
        check=False,
    )
    assert result.returncode == 2
    assert "usage:" in result.stderr


def test_browser_command(tmp_path):
    wheel = tmp_path / "sympy_bela-0.1-cp312-abi3-pyemscripten_2026_0_wasm32.whl"
    cmd = runner.command(
        args(wheel=wheel, browser="firefox", runtime_dir=tmp_path, smoke=True)
    )
    assert cmd == [
        "uv",
        "run",
        str(SCRIPT.parent / "wasm/browser.py"),
        str(wheel.resolve()),
        "--browser",
        "firefox",
        "--runtime-dir",
        str(tmp_path.resolve()),
        "--reps",
        "3",
        "--smoke",
    ]


def test_browser_defaults_to_staged_wheel(monkeypatch, tmp_path):
    monkeypatch.setattr(runner, "TARGET", tmp_path)
    (tmp_path / "wasm-demo").mkdir()
    name = "sympy_bela-0.1-cp312-abi3-pyemscripten_2026_0_wasm32.whl"
    manifest = {"wheel": f"assets/{'a' * 64}/{name}"}
    (tmp_path / "wasm-demo/wheel.json").write_text(json.dumps(manifest))
    cmd = runner.command(args(browser="all", runtime_dir=tmp_path))
    assert cmd[3] == str((tmp_path / "wasm-dist" / name).resolve())


def test_demo_serves_wasm_without_packing_it_into_the_browser_wheel(
    tmp_path, monkeypatch
):
    monkeypatch.syspath_prepend(SCRIPT.parent / "wasm")
    from demo_server import Handler
    from demo_site import stage_demo

    extension = "sympy_bela/_sympy_bela.abi3.so"
    record = "bela-0.1.dist-info/RECORD"
    wasm = b"\0asm\x01\0\0\0"
    wheel = tmp_path / "sympy_bela-0.1-cp312-abi3-pyemscripten_2026_0_wasm32.whl"
    with ZipFile(wheel, "w") as package:
        package.writestr(extension, wasm)
        package.writestr("sympy_bela/__init__.py", "answer = 42\n")
        package.writestr(record, f"{extension},sha256=old,8\n{record},,\n")
    site = tmp_path / "site"
    stage_demo(wheel, site)
    manifest = json.loads((site / "wheel.json").read_text())
    with ZipFile(site / manifest["wheel"]) as payload, ZipFile(wheel) as original:
        assert original.read(extension) == wasm
        assert payload.read(extension) == b""
        assert payload.read("sympy_bela/__init__.py") == b"answer = 42\n"
        assert payload.read(record).splitlines()[0] == (
            b"sympy_bela/_sympy_bela.abi3.so,sha256=47DEQpj8HBSa-_TImW-5JCeuQeRkm5NMpJWZG3hSuFU,0"
        )

    def get(encoding):
        # Exercise the HTTP parser and response without opening a socket.
        request = (
            f"GET /{manifest['extension']} HTTP/1.0\r\nAccept-Encoding: {encoding}\r\n\r\n"
        ).encode()
        response = BytesIO()

        class Connection:
            def sendall(self, data):
                response.write(data)

            def makefile(self, *args):
                return BytesIO(request)

        Handler(Connection(), ("local", 0), None, directory=site)
        status, headers = response.getvalue().split(b"\r\n", 1)
        assert status == b"HTTP/1.0 200 OK"
        fields, body = headers.split(b"\r\n\r\n", 1)
        headers = BytesHeaderParser().parsebytes(fields)
        assert headers["Content-Type"] == "application/wasm"
        assert headers["Vary"] == "Accept-Encoding"
        assert "immutable" in headers["Cache-Control"]
        return headers, body

    headers, body = get("gzip")
    assert headers["Content-Encoding"] == "gzip"
    assert gzip.decompress(body) == wasm
    headers, body = get("gzip;q=0")
    assert "Content-Encoding" not in headers
    assert body == wasm
