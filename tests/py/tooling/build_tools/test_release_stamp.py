import tarfile
from io import BytesIO

import pytest

from just.release_build import STAMP, stamp_sdist

REVISION = "1234567890abcdef" * 2 + "12345678"


def test_sdist_passes_revision_to_the_python_package(tmp_path):
    original = tmp_path / "original.tar.gz"
    with tarfile.open(original, "w:gz") as archive:
        archive.addfile(tarfile.TarInfo("bela-0.1.0/pyproject.toml"))
    stamped = tmp_path / "stamped.tar.gz"
    stamp_sdist(original, stamped, REVISION, epoch=42)
    with tarfile.open(stamped) as archive:
        stamp = archive.extractfile(f"bela-0.1.0/{STAMP.as_posix()}")
        assert stamp.read() == (REVISION + "\n").encode("ascii")


def test_incomplete_release_source_cannot_produce_a_stamped_sdist(tmp_path):
    original = tmp_path / "original.tar.gz"
    with tarfile.open(original, "w:gz") as archive:
        archive.addfile(tarfile.TarInfo("bela-0.1.0/pyproject.toml"))
    stamped = tmp_path / "stamped.tar.gz"
    with pytest.raises(ValueError, match="missing the Python package"):
        stamp_sdist(original, stamped, REVISION, epoch=42, dialect_only=True)
    assert not stamped.exists()


@pytest.mark.parametrize("native_module", [False, True])
def test_release_sdist_requires_an_already_cut_package(tmp_path, native_module):
    original = tmp_path / "original.tar.gz"
    root = "bela-0.1.0"
    module = f"{root}/python/sympy_bela"
    initializer = f"{module}/__init__.py"
    contents = b"from ._sympy_alias import install_as_sympy\n"
    with tarfile.open(original, "w:gz") as archive:
        member = tarfile.TarInfo(initializer)
        member.size = len(contents)
        archive.addfile(member, BytesIO(contents))
        if native_module:
            archive.addfile(tarfile.TarInfo(f"{module}/engine.py"))
    stamped = tmp_path / "stamped.tar.gz"
    if native_module:
        with pytest.raises(ValueError, match="native Python module engine"):
            stamp_sdist(original, stamped, REVISION, epoch=42, dialect_only=True)
        assert not stamped.exists()
    else:
        stamp_sdist(original, stamped, REVISION, epoch=42, dialect_only=True)
        with tarfile.open(stamped) as archive:
            assert archive.extractfile(initializer).read() == contents
            assert archive.extractfile(f"{root}/{STAMP.as_posix()}").read() == (
                REVISION + "\n"
            ).encode("ascii")


def test_wheel_privacy_check_checks_compiled_contents_and_record(tmp_path):
    import zipfile

    from just.artifact_privacy import strip_maturin_sbom, verify_artifact

    wheel = tmp_path / "bela.whl"
    sbom = "bela.dist-info/sboms/deps.cyclonedx.json"
    record = "bela.dist-info/RECORD"
    extension = "sympy_bela/_sympy_bela.so"
    private = b"/" + b"Users/fixture-user/project"

    def write(compiled):
        with zipfile.ZipFile(wheel, "w", compression=zipfile.ZIP_DEFLATED) as archive:
            archive.writestr(sbom, private)
            archive.writestr(extension, compiled)
            archive.writestr(
                record,
                f"{extension},sha256=fixture,11\n{sbom},sha256=fixture,27\n{record},,\n",
            )

    write(b"\0build/bela")
    with pytest.raises(ValueError, match="deps.cyclonedx.json"):
        verify_artifact(wheel, username="fixture-user")
    strip_maturin_sbom(wheel)
    verify_artifact(wheel, username="fixture-user")
    with zipfile.ZipFile(wheel) as archive:
        assert archive.read(record).decode().splitlines() == [
            f"{extension},sha256=fixture,11",
            f"{record},,",
        ]
        assert archive.read(extension) == b"\0build/bela"

    write(b"prefix\0" + private + b"\0suffix")
    strip_maturin_sbom(wheel)
    with pytest.raises(ValueError, match="_sympy_bela.so"):
        verify_artifact(wheel, username="fixture-user")


@pytest.mark.parametrize(
    "prefix, allowed",
    [(b"https://example.invalid", True), (b"file://", False), (b"", False)],
)
def test_artifact_privacy_distinguishes_public_urls_from_local_paths(
    tmp_path, prefix, allowed
):
    from just.artifact_privacy import verify_artifact

    payload = prefix + b"/" + b"Users/fictional/downloads/example.html"
    artifact = tmp_path / "bela.tar.gz"
    with tarfile.open(artifact, "w:gz") as archive:
        member = tarfile.TarInfo("bela/manual.txt")
        member.size = len(payload)
        archive.addfile(member, BytesIO(payload))
    if allowed:
        verify_artifact(artifact, home=tmp_path, username="unrelated-user")
    else:
        with pytest.raises(ValueError, match="bela/manual.txt"):
            verify_artifact(artifact, home=tmp_path, username="unrelated-user")
