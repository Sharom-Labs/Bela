import io
import os
import sys
import tarfile

import pytest

from just import downstream as runner


@pytest.mark.parametrize(("first", "second", "proof", "expected"), [
    (("passed", "passed"), None, None, "pass"),
    (("skipped", "skipped"), None, None, "skipped"),
    (("passed", "failed"), ("passed", "failed"), None, "bela_regression"),
    (("passed", "failed"), ("passed", "passed"), None, "inconclusive"),
    (("passed", "timeout"), None, None, "inconclusive"),
    (("passed", "not_collected"), None, None, "inconclusive"),
    (("failed", "passed"), ("failed", "passed"), None, "inconclusive"),
    (("failed", "passed"), ("failed", "passed"), "reviewed bound", "sympy_bug"),
])
def test_verdict(first, second, proof, expected):
    assert runner.classify(first, second, proof=proof) == expected


def test_timeout_leaves_output(tmp_path):
    log = tmp_path / "output"
    status, _ = runner.command([sys.executable, "-u", "-c", "from time import sleep; print('start'); sleep(60)"],
                               cwd=tmp_path, env=os.environ.copy(), log=log, seconds=1.0)
    assert status == "timeout"
    assert log.read_text().strip() == "start"


def test_tar_sdist(tmp_path):
    src = tmp_path / "source.tar.gz"
    with tarfile.open(src, "w:gz") as bundle:
        data = b"def test_ok(): pass\n"
        member = tarfile.TarInfo("demo-1.0/tests/test_demo.py")
        member.size = len(data)
        bundle.addfile(member, io.BytesIO(data))
    unpacked = runner.copy_project(src, tmp_path / "unpacked")
    assert unpacked.name == "demo-1.0"
    assert (unpacked / "tests/test_demo.py").read_bytes() == data


def test_tar_rejects_parent(tmp_path):
    src = tmp_path / "source.tar.gz"
    with tarfile.open(src, "w:gz") as bundle:
        bundle.addfile(tarfile.TarInfo("../escaped"))
    with pytest.raises(tarfile.FilterError):
        runner.copy_project(src, tmp_path / "unpacked")
    assert not (tmp_path / "escaped").exists()
