"""Serve the staged demo on loopback with cacheable, compressed WASM."""

from __future__ import annotations

import argparse
import re
from functools import partial
from http import HTTPStatus
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from urllib.parse import urlsplit

_ASSET = re.compile(r"/assets/[0-9a-f]{64}/[^/]+\Z")


class Handler(SimpleHTTPRequestHandler):
    """Keep the same URL and MIME type for raw and gzip-encoded WASM."""

    def _accepts_gzip(self) -> bool:
        encodings = {}
        for entry in self.headers.get("Accept-Encoding", "").split(","):
            name, _, params = entry.partition(";")
            quality = params.strip().removeprefix("q=") if params else "1"
            try:
                encodings[name.strip().lower()] = float(quality)
            except ValueError:
                continue
        return encodings.get("gzip", encodings.get("*", 0)) > 0

    def send_head(self):
        path = urlsplit(self.path).path
        self._asset = bool(_ASSET.fullmatch(path))
        self._wasm = self._asset and path.endswith(".wasm")
        self._gzip = (
            self._wasm
            and self._accepts_gzip()
            and Path(super().translate_path(self.path) + ".gz").is_file()
        )
        return super().send_head()

    def translate_path(self, path):
        local = super().translate_path(path)
        return local + ".gz" if self._gzip else local

    def guess_type(self, path):
        return "application/wasm" if self._wasm else super().guess_type(path)

    def send_response(self, code, message=None):
        super().send_response(code, message)
        if code in (HTTPStatus.OK, HTTPStatus.NOT_MODIFIED):
            if self._asset:
                self.send_header("Cache-Control", "public, max-age=31536000, immutable")
            elif urlsplit(self.path).path == "/wheel.json":
                self.send_header("Cache-Control", "no-cache")
            if self._wasm:
                self.send_header("Vary", "Accept-Encoding")
                if self._gzip:
                    self.send_header("Content-Encoding", "gzip")

    def end_headers(self):
        self.send_header(
            "Content-Security-Policy",
            "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; worker-src 'self'; style-src 'unsafe-inline'; connect-src 'self'; base-uri 'none'",
        )
        super().end_headers()

    def log_message(self, *args):
        pass


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--directory", type=Path, default=Path("target/wasm-demo"))
    parser.add_argument("--port", type=int, default=8765)
    args = parser.parse_args()
    if not (args.directory / "wheel.json").is_file():
        parser.error("run just wasm-wheel to stage the demo first")
    with ThreadingHTTPServer(
        ("127.0.0.1", args.port), partial(Handler, directory=args.directory)
    ) as server:
        print(
            f"Serving {args.directory} on http://127.0.0.1:{server.server_port}/",
            flush=True,
        )
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass


if __name__ == "__main__":
    main()
