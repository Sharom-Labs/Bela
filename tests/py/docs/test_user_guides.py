"""Run Markdown examples from the user guides, without copying their code."""

import os
import re
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[3]
GUIDES = ROOT / "docs/guide"
PAGES = [
    GUIDES / "getting-started.md",
    GUIDES / "agents.md",
    ROOT / "python/README.md",
    ROOT / "docs/user/independent-calls.md",
    ROOT / "docs/user/numeric-functions.md",
]


def examples(language, pages=PAGES):
    for path in pages:
        opened = None
        for line, text in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
            if opened is None:
                fence = re.fullmatch(r" {0,3}(`{3,}|~{3,})(.*)", text)
                if fence:
                    delimiter, kind = fence.groups()
                    kind = kind.strip()
                    assert kind in {
                        "python",
                        "json",
                        "python notebook",
                        "sh",
                        "text",
                    }, (
                        path,
                        line,
                        kind,
                    )
                    opened = line
                    body = []
            elif re.fullmatch(
                rf" {{0,3}}{re.escape(delimiter)}{delimiter[0]}*\s*", text
            ):
                if kind == language:
                    yield pytest.param(
                        path, "\n".join(body) + "\n", id=f"{path.name}:{opened}"
                    )
                opened = None
            else:
                body.append(text)
        assert opened is None, (path, "unclosed code fence", opened)


@pytest.mark.parametrize("path,source", examples("python"))
def test_python_example(path, source):
    # A clean process matters for the import-hook examples.
    subprocess.run([sys.executable, "-c", source], cwd=ROOT, check=True, timeout=30)


def test_saving_page(tmp_path):
    # Its examples continue each other, and write a file.
    page = examples("python", [ROOT / "docs/user/saving.md"])
    source = "\n".join(example.values[1] for example in page)
    subprocess.run([sys.executable, "-c", source], cwd=tmp_path, check=True, timeout=30)


def test_agent_session(tmp_path):
    [transcript] = [
        example.values[1]
        for example in examples("sh")
        if example.values[0].name == "agents.md" and "<<'PY'" in example.values[1]
    ]
    source = transcript.split("<<'PY'\n", 1)[1].removesuffix("PY\n")
    proc = subprocess.run(
        [sys.executable, "-I", "-c", source],
        cwd=tmp_path,
        env={**os.environ, "PATH": ""},
        check=True,
        capture_output=True,
        text=True,
        encoding="utf-8",
        timeout=30,
    )
    [expected] = [
        example.values[1]
        for example in examples("text")
        if example.values[0].name == "agents.md"
    ]
    assert proc.stdout == expected
