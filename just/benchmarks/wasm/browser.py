# /// script
# requires-python = ">=3.12"
# dependencies = ["playwright==1.65.2", "selenium>=4,<5; sys_platform == 'darwin'"]
# ///
"""Serve an existing wheel on loopback and check it in real browsers."""

from __future__ import annotations

import argparse
import sys
from contextlib import contextmanager
from functools import partial
from http.server import ThreadingHTTPServer
from pathlib import Path
from shutil import copyfile, copytree
from tempfile import TemporaryDirectory
from threading import Thread

from demo_server import Handler
from demo_site import stage_demo
from playwright.sync_api import expect, sync_playwright

HERE = Path(__file__).resolve().parent
TIMEOUT = 120  # seconds, including cold runtime and package downloads


@contextmanager
def serve(directory):
    with ThreadingHTTPServer(
        ("127.0.0.1", 0), partial(Handler, directory=directory)
    ) as server:
        thread = Thread(target=server.serve_forever, daemon=True)
        thread.start()
        try:
            yield f"http://127.0.0.1:{server.server_port}"
        finally:
            server.shutdown()
            thread.join()


def test_demo(page, url):
    page.goto(url + "/")
    calculate = page.get_by_role("button", name="Calculate")
    expect(calculate).to_be_enabled(timeout=TIMEOUT * 1000)
    field = page.get_by_label("Expression")
    operation = page.get_by_label("Operation")
    result = page.locator("#result")
    latex = page.locator("#latex")

    cases = (
        ("diff", "x**2 - 1", "2*x", "2 x"),
        ("integrate", "x", "x**2/2", r"\frac{x^{2}}{2}"),
        ("simplify", "sin(x)**2 + cos(x)**2", "1", "1"),
        ("solve", "x - 3", "[3]", r"\left[ 3\right]"),
    )
    for action, source, plain, tex in cases:
        field.fill(source)
        operation.select_option(action)
        calculate.click()
        expect(result).to_have_text(plain)
        expect(latex).to_have_text(tex)

    field.fill("x.real")
    calculate.click()
    expect(result).to_contain_text("Could not calculate:")
    expect(latex).to_be_empty()


def run_playwright(browser_type, url, smoke, reps):
    with browser_type.launch() as browser:
        # Use a clean profile and page for cold load. Keep Python and the
        # engine resident for all operation timings.
        page = browser.new_page()
        page.goto(url + "/smoke.html")
        expect(page.locator("html")).to_have_attribute("data-smoke-ready", "true")
        result = page.evaluate(
            "([smoke, reps]) => run_bela(smoke, reps)", [smoke, reps]
        )
        if smoke:
            test_demo(page, url)
            result += "; demo differentiated, integrated, simplified and solved typed expressions"
        print(f"{browser_type.name} {browser.version}: {result}", flush=True)


def run_safari(url, smoke, reps, required):
    # Playwright WebKit is not Safari. Where Apple SafariDriver is available
    # and enabled, run the core (normally GUI) Safari smoke with WebDriver.
    if sys.platform == "darwin" and Path("/usr/bin/safaridriver").is_file():
        from selenium import webdriver
        from selenium.common.exceptions import SessionNotCreatedException

        try:
            browser = webdriver.Safari()
        except SessionNotCreatedException:
            if required:
                raise
        else:
            with browser:
                browser.set_script_timeout(TIMEOUT)
                browser.get(url + "/smoke.html")
                result = browser.execute_async_script(
                    """
                    const [smoke, reps, done] = arguments;
                    run_bela(smoke, reps).then(
                        output => done({ output }), error => done({ error: String(error) })
                    );
                    """,
                    smoke,
                    reps,
                )
                if "error" in result:
                    raise RuntimeError(result["error"])
                print(
                    f"Safari {browser.capabilities['browserVersion']}: {result['output']}"
                )
            return
    if required:
        raise RuntimeError("Safari requires macOS with SafariDriver enabled")
    print("Safari: skipped (SafariDriver not available or not enabled)", flush=True)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("wheel", type=Path)
    parser.add_argument(
        "--browser",
        choices=["all", "chromium", "firefox", "safari"],
        default="all",
    )
    parser.add_argument("--smoke", action="store_true")
    parser.add_argument("--reps", type=int, default=3)
    parser.add_argument(
        "--runtime-dir",
        type=Path,
        required=True,
        help="serve an unpacked local Pyodide distribution",
    )
    args = parser.parse_args(argv)
    if args.reps < 1:
        parser.error("--reps must be positive")
    if not args.wheel.is_file() or not args.wheel.name.endswith(
        "-pyemscripten_2026_0_wasm32.whl"
    ):
        parser.error("expected an existing, trusted pyemscripten_2026_0 wheel")
    if not (args.runtime_dir / "pyodide.mjs").is_file():
        parser.error("--runtime-dir must contain pyodide.mjs and its runtime assets")
    with TemporaryDirectory() as temp:
        root = Path(temp)
        stage_demo(args.wheel, root)
        copytree(args.runtime_dir, root / "runtime")
        (root / "smoke.html").write_text(
            '<meta charset="utf-8"><script type="module" src="./browser.mjs"></script>',
            encoding="utf-8",
        )
        for name in ("browser.mjs", "browser-worker.mjs", "bench.py", "checks.py"):
            copyfile(HERE / name, root / name)
        with serve(root) as url:
            if args.browser != "safari":
                names = (
                    ("chromium", "firefox")
                    if args.browser == "all"
                    else (args.browser,)
                )
                with sync_playwright() as playwright:
                    for name in names:
                        run_playwright(
                            getattr(playwright, name), url, args.smoke, args.reps
                        )
            if args.browser in ("all", "safari"):
                run_safari(
                    url, args.smoke, args.reps, required=args.browser == "safari"
                )


if __name__ == "__main__":
    main()
