"""Stage browser-only assets from a trusted, unchanged release wheel."""

import base64
import csv
import gzip
import hashlib
import io
import json
import shutil
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZIP_DEFLATED, ZipFile

EXAMPLE = Path(__file__).resolve().parents[3] / "examples/wasm"
EXTENSION = "sympy_bela/_sympy_bela.abi3.so"
WASM = "bela.wasm"


def _stage_assets(wheel: Path, directory: Path) -> None:
    with ZipFile(wheel) as source:
        (record,) = (
            name for name in source.namelist() if name.endswith(".dist-info/RECORD")
        )
        with source.open(EXTENSION) as lib, (directory / WASM).open("wb") as wasm:
            header = lib.read(4)
            if header != b"\0asm":
                raise ValueError("The demo needs a Pyodide wheel with a WASM extension")
            wasm.write(header)
            shutil.copyfileobj(lib, wasm)
        with (
            (directory / WASM).open("rb") as wasm,
            (directory / f"{WASM}.gz").open("wb") as compressed,
            gzip.GzipFile(
                fileobj=compressed, mode="wb", compresslevel=6, mtime=0
            ) as output,
        ):
            shutil.copyfileobj(wasm, output)
        empty_hash = (
            base64.urlsafe_b64encode(hashlib.sha256(b"").digest()).decode().rstrip("=")
        )
        record_out = io.StringIO(newline="")
        rows = csv.reader(source.read(record).decode().splitlines())
        writer = csv.writer(record_out, lineterminator="\n")
        for row in rows:
            writer.writerow(
                [EXTENSION, f"sha256={empty_hash}", 0] if row[0] == EXTENSION else row
            )
        # Keep the wheel's ABI and dependency metadata for Micropip. This copy
        # is paired with the separately served WASM, not for distribution.
        with ZipFile(directory / wheel.name, "w", ZIP_DEFLATED) as payload:
            for info in source.infolist():
                if info.filename == EXTENSION:
                    contents = b""
                elif info.filename == record:
                    contents = record_out.getvalue().encode()
                else:
                    contents = source.read(info)
                payload.writestr(info, contents)


def stage_demo(wheel: Path, destination: Path) -> None:
    assets = destination / "assets"
    assets.mkdir(parents=True, exist_ok=True)
    with wheel.open("rb") as source:
        digest = hashlib.file_digest(source, "sha256").hexdigest()
    directory = assets / digest
    if not directory.is_dir():
        with TemporaryDirectory(dir=assets) as tmp:
            staged = Path(tmp) / digest
            staged.mkdir()
            _stage_assets(wheel, staged)
            staged.rename(directory)
    for name in ("index.html", "demo.mjs", "calculator-worker.mjs", "load-bela.mjs"):
        shutil.copyfile(EXAMPLE / name, destination / name)
    prefix = f"assets/{digest}"
    (destination / "wheel.json").write_text(
        json.dumps({"wheel": f"{prefix}/{wheel.name}", "extension": f"{prefix}/{WASM}"})
        + "\n",
        encoding="utf-8",
    )
