# /// script
# requires-python = ">=3.12"
# ///
"""Run a script in Node/Pyodide using an existing, trusted wheel."""

import argparse
import subprocess
import sys

NODE_SOURCE = r"""
// Load an bela Pyodide wheel in node and run a script (docs/notes/wasm-feasibility.md).
// usage: node run_pyodide.mjs <pyodide-node-modules-dir> <wheel> <script.py> [args...]
// The script runs as __main__ with sys.argv = [script, args...].
import { readFileSync } from "node:fs";
import { basename, resolve } from "node:path";
import { createRequire } from "node:module";

const [pyodideDir, wheel, script, ...args] = process.argv.slice(2);
if (!pyodideDir || !wheel || !script) {
  console.error("usage: run_pyodide.mjs <node_modules> <wheel> <script.py> [args...]");
  process.exit(2);
}
const require = createRequire(resolve(pyodideDir, "__bela_runner__.cjs"));
// Missing packages must fail rather than falling back to a remote index.
globalThis.fetch = async () => { throw new Error("Pyodide needs local runtime packages"); };
const { loadPyodide } = require("pyodide");

let t = performance.now();
const py = await loadPyodide();
console.log(`pyodide_boot_s ${((performance.now() - t) / 1000).toFixed(3)}`);
t = performance.now();
await py.loadPackage("micropip");
// Use the pinned distribution version without consulting a package index.
await py.loadPackage("mpmath");
const whl = "/tmp/" + basename(wheel);
py.FS.writeFile(whl, readFileSync(wheel));
py.globals.set("wheel_path", "emfs:" + whl);
await py.runPythonAsync("import micropip; await micropip.install(wheel_path, index_urls=[])");
console.log(`install_s ${((performance.now() - t) / 1000).toFixed(3)}`);
const name = "/tmp/" + basename(script);
py.FS.writeFile(name, readFileSync(script, "utf8"));
py.globals.set("script_argv", py.toPy([name, ...args]));
py.runPython(`
import runpy, sys
sys.argv = list(script_argv)
sys.path.insert(0, "/tmp")
runpy.run_path(sys.argv[0], run_name="__main__")
`);
"""


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--node", default="node")
    parser.add_argument("pyodide_dir")
    parser.add_argument("wheel")
    parser.add_argument("script")
    parser.add_argument("args", nargs=argparse.REMAINDER)
    args = parser.parse_args(argv)
    command = [
        args.node,
        "--input-type=module",
        "-",
        args.pyodide_dir,
        args.wheel,
        args.script,
        *args.args,
    ]
    try:
        return subprocess.run(
            command,
            input=NODE_SOURCE,
            text=True,
            check=False,
            encoding="utf-8",
        ).returncode
    except OSError as error:
        print(f"run-pyodide: {error}", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
