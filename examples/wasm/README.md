# Run sympy-Bela in a browser

To build locally, provision Pyodide's 314.0.8 cross-build environment, including its Emscripten SDK, and make `pyodide`, `maturin`, `emcc`, and Rust available on `PATH`. Install Rust's `wasm32-unknown-emscripten` target and point `PYODIDE_XBUILDENV_PATH` at the directory containing the provisioned `xbuildenv`. The build does not download tools or packages.

Run `just wasm-wheel`. It builds the standalone wheel in `target/wasm-dist/` and stages this static site in `target/wasm-demo/`. The site has a smaller, browser-only wheel and the extension as a separate WASM asset; don't install that smaller wheel on its own. Copy the trusted Pyodide 314.0.8 distribution, including `micropip`, the bundled mpmath 1.4.1 wheel, and their dependencies, into `target/wasm-demo/runtime/` before serving it:

```sh
just wasm-serve
```

Open <http://127.0.0.1:8765/> and enter an expression in `x`, such as `x**2 - 1`. Choose Differentiate, Integrate, Simplify, or Solve to see the result and its LaTeX source. Use `*` for multiplication and `**` for powers; Solve sets the expression equal to zero. You can use `pi`, `E`, and functions such as `sin(x)` and `sqrt(x)`.

All runtime requests stay on the same server. Python and Bela run in a browser worker, with no CDN or package-index fallback. If you set a Content Security Policy, allow same-origin workers (`worker-src 'self'`) and WASM compilation (`script-src 'self' 'wasm-unsafe-eval'`). To host it, upload `target/wasm-demo/` as static files; no hosted build is needed. Serve the extension URL as `application/wasm` so the browser can compile it while Pyodide boots. Enable gzip transfer, or serve the staged `.wasm.gz` for the same URL with `Content-Encoding: gzip` and `Vary: Accept-Encoding`. Give the content-addressed files under `assets/` a long cache lifetime (for example `Cache-Control: public, max-age=31536000, immutable`) so browsers can reuse the response and any compiled code they cache. Have clients revalidate `wheel.json` on each visit to discover new assets. `just wasm-serve` configures these headers for local use.

For the browser smoke suite run `just wasm-test --runtime-dir target/wasm-demo/runtime`.
