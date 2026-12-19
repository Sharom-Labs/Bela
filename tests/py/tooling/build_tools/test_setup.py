"""Setup checks the selected Python before acquiring build resources."""

from just.build_tools import setup


def test_apple_silicon_detected_even_under_translation(monkeypatch):
    monkeypatch.setattr(setup.sys, "platform", "darwin")

    def sysctl(command, **kwargs):
        assert command == ["/usr/sbin/sysctl", "-n", "hw.optional.arm64"]
        return setup.subprocess.CompletedProcess(command, 0, stdout="1\n")

    monkeypatch.setattr(setup.subprocess, "run", sysctl)
    assert setup.apple_silicon()


def test_native_selection_is_used_for_locked_sync(monkeypatch):
    monkeypatch.setattr(setup, "apple_silicon", lambda: True)
    monkeypatch.setenv("UV_PYTHON", "/arm/bin/python3")
    calls = []

    def output(command, **kwargs):
        calls.append(command)
        return "/arm/bin/python3\n" if command[0] == "uv" else "arm64 3 14\n"

    monkeypatch.setattr(setup.subprocess, "check_output", output)
    monkeypatch.setattr(
        setup.subprocess, "call", lambda command: calls.append(command) or 0
    )
    assert setup.main() == 0
    assert calls[0] == ["uv", "python", "find", "--resolve-links", "/arm/bin/python3"]
    assert calls[1][:2] == ["/arm/bin/python3", "-I"]
    assert calls[2][2:] == [
        "--build",
        "--",
        "uv",
        "sync",
        "--python",
        "/arm/bin/python3",
    ]


def test_intel_selection_refused_before_build(monkeypatch, capsys):
    monkeypatch.setattr(setup, "apple_silicon", lambda: True)
    monkeypatch.setattr(
        setup.subprocess,
        "check_output",
        lambda command, **kwargs: (
            "/intel/bin/python3\n" if command[0] == "uv" else "x86_64 3 14\n"
        ),
    )

    def unexpected_build(*args):
        raise AssertionError("setup must refuse before building")

    monkeypatch.setattr(setup.subprocess, "call", unexpected_build)
    assert setup.main() == 1
    diagnostic = capsys.readouterr().err
    assert "x86_64" in diagnostic and "UV_PYTHON=" in diagnostic


def test_other_hosts_use_original_uv_selection(monkeypatch):
    monkeypatch.setattr(setup, "apple_silicon", lambda: False)
    assert setup.sync_command() == ["uv", "sync"]


def test_older_uv_without_resolve_links_falls_back(monkeypatch):
    monkeypatch.setattr(setup, "apple_silicon", lambda: True)
    monkeypatch.delenv("UV_PYTHON", raising=False)
    monkeypatch.setattr(setup.os.path, "realpath", lambda p: "/real/python3.14")
    calls = []

    def output(command, **kwargs):
        calls.append(command)
        if "--resolve-links" in command:
            raise setup.subprocess.CalledProcessError(2, command)
        return "/link/python3\n" if command[0] == "uv" else "arm64 3 14\n"

    monkeypatch.setattr(setup.subprocess, "check_output", output)
    monkeypatch.setattr(
        setup.subprocess, "call", lambda command: calls.append(command) or 0
    )
    assert setup.main() == 0
    assert calls[1] == ["uv", "python", "find"]
    assert calls[2][:2] == ["/real/python3.14", "-I"]
    assert calls[3][-2:] == ["--python", "/real/python3.14"]
