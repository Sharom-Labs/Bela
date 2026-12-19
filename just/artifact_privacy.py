"""Prevent machine-specific paths from escaping in release archives."""

import csv
import getpass
import io
import os
import re
import shlex
import tarfile
import zipfile
from pathlib import Path
from tempfile import TemporaryDirectory

LEGACY_WORKTREE = "sym" + "rs-agents"
LOCAL_PATH = re.compile(
    # A release may document a website whose URL path starts with .
    # A standalone path or file URI of that shape is a local path instead.
    rb"(?:(?<![\w./-])(?:file://)?/(?:Users|home|(?:private/)?var/folders|Volumes)/|"
    rb"[a-z]:[\\/]Users[\\/])[\w.-]+",
    re.IGNORECASE,
)


def remapped_environment(env, *trees):
    """Preserve caller flags and give rustc unambiguous paths even with spaces."""
    env = env.copy()
    encoded = env.pop("CARGO_ENCODED_RUSTFLAGS", None)
    flags = encoded.split("\x1f") if encoded else shlex.split(env.pop("RUSTFLAGS", ""))
    env.pop("RUSTFLAGS", None)
    home = Path.home()
    mappings = [(home, "/build/home")]
    mappings.extend((tree, f"/build/bela/{i}") for i, tree in enumerate(trees))
    for variable, default in (("CARGO_HOME", ".cargo"), ("RUSTUP_HOME", ".rustup")):
        mappings.append(
            (Path(env.get(variable, home / default)), f"/build/{variable.lower()}")
        )
    # rustc uses the last match; list nested paths after their parents.
    prefixes = {}
    for source, dest in mappings:
        for prefix in (source.absolute(), source.resolve()):
            prefixes[str(prefix)] = dest
    for source in sorted(prefixes, key=len):
        flags.append(f"--remap-path-prefix={source}={prefixes[source]}")
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
    return env


def strip_maturin_sbom(wheel):
    """Remove path-bearing generated CycloneDX reports, including RECORD rows."""
    record_suffix = ".dist-info/RECORD"
    with TemporaryDirectory(dir=wheel.parent) as scratch:
        cleaned = Path(scratch) / wheel.name
        with zipfile.ZipFile(wheel) as source:
            omitted = {
                name
                for name in source.namelist()
                if ".dist-info/sboms/" in name and name.endswith(".cyclonedx.json")
            }
            if not omitted:
                return
            (record,) = [
                name for name in source.namelist() if name.endswith(record_suffix)
            ]
            if any(
                name in source.namelist() for name in (record + ".jws", record + ".p7s")
            ):
                raise ValueError("clean the generated SBOM before signing the wheel")
            ledger = io.StringIO(newline="")
            csv.writer(ledger, lineterminator="\n").writerows(
                row
                for row in csv.reader(
                    io.StringIO(source.read(record).decode(), newline="")
                )
                if row[0] not in omitted
            )
            with zipfile.ZipFile(cleaned, "w") as target:
                for entry in source.infolist():
                    if entry.filename not in omitted:
                        data = (
                            ledger.getvalue().encode()
                            if entry.filename == record
                            else source.read(entry)
                        )
                        # Repacking via ZipInfo uses a member-level compression
                        # setting; keep sanitized release binaries compact.
                        target.writestr(entry, data, compresslevel=9)
        cleaned.replace(wheel)


def archive_members(artifact):
    if artifact.name.endswith(".whl"):
        with zipfile.ZipFile(artifact) as archive:
            for entry in archive.infolist():
                yield entry.filename, archive.read(entry)
    elif artifact.name.endswith(".tar.gz"):
        with tarfile.open(artifact, "r:gz") as archive:
            for entry in archive:
                if entry.isfile():
                    with archive.extractfile(entry) as payload:
                        yield entry.name, payload.read()
                else:
                    yield entry.name, os.fsencode(entry.linkname)
    else:
        raise ValueError(f"unsupported release file: {artifact.name}")


def verify_artifact(artifact, *, home=None, username=None):
    """Fail closed; identify the archive member, not the private content."""
    home = Path.home() if home is None else home
    username = getpass.getuser() if username is None else username
    user = re.compile(
        rb"(?<![\w.-])" + re.escape(os.fsencode(username)) + rb"(?![\w.-])"
    )
    path = os.fsencode(home)

    def private(value):
        for data in (value, value.replace(b"\\\\", b"\\")):
            if (
                LOCAL_PATH.search(data)
                or path in data
                or user.search(data)
                or LEGACY_WORKTREE.encode() in data
            ):
                return True
        # Native Windows binaries may hold path literals as wide strings.
        return any(
            text in value
            for text in (
                str(home).encode("utf-16-le"),
                LEGACY_WORKTREE.encode("utf-16-le"),
            )
        )

    hits = [
        name
        for name, data in archive_members(artifact)
        if private(os.fsencode(name)) or private(data)
    ]
    if hits:
        raise ValueError(
            f"{artifact.name} exposes build identity in: {', '.join(hits)}"
        )
