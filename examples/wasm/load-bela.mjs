// The browser-only wheel has an empty file here so CPython can locate the
// extension. Emscripten resolves its exports from the preloaded library map.
const EXTENSION = "sympy_bela/_sympy_bela.abi3.so";

export async function load_bela(wheel, runtime = "./runtime/", extension) {
  const base = globalThis.document?.baseURI ?? location.href;
  const indexURL = new URL(runtime, base);
  if (!indexURL.pathname.endsWith("/")) indexURL.pathname += "/";
  const wheelURL = new URL(wheel, base);
  if (indexURL.origin !== location.origin || wheelURL.origin !== location.origin) {
    throw new Error("Use the local Pyodide runtime and wheel staged beside this page.");
  }
  const extensionURL = extension ? new URL(extension, base) : null;
  if (extensionURL && extensionURL.origin !== location.origin) {
    throw new Error("Use the local extension WASM staged beside this page.");
  }
  const start = performance.now();
  const compiled = extensionURL && WebAssembly.compileStreaming(
    fetch(extensionURL, {redirect: "error"}).then(response => {
      if (!response.ok) throw new Error(`Could not fetch extension WASM: ${response.status}`);
      if (response.headers.get("Content-Type") !== "application/wasm") {
        throw new Error("Serve the extension WASM as application/wasm.");
      }
      return response;
    }),
  );
  // Keep the small wheel's fetch overlapped too. Pass the fetched bytes to
  // Micropip rather than relying on a document preload inside a worker.
  const payload = extensionURL && fetch(wheelURL, {redirect: "error"}).then(response => {
    if (!response.ok) throw new Error(`Could not fetch the demo wheel: ${response.status}`);
    return response.arrayBuffer();
  });
  const runtimeReady = (async () => {
    const {loadPyodide} = await import(new URL("pyodide.mjs", indexURL).href);
    const py = await loadPyodide({indexURL: indexURL.href});
    if (py.version !== "314.0.8") throw new Error(`Unexpected Pyodide ${py.version}`);
    const boot = performance.now();
    await py.loadPackage(["micropip", "mpmath"]);
    return {py, boot};
  })();
  const [{py, boot}, module, buffer] = await Promise.all([runtimeReady, compiled, payload]);
  if (module) {
    // A side module needs Pyodide's memory, table, symbols, and relocations.
    // Use the linker exported by the pinned runtime, not instantiateStreaming.
    const linker = py._module;
    if (!linker?.preloadedWasm || typeof linker.loadWebAssemblyModule !== "function") {
      throw new Error("The pinned Pyodide runtime is missing its dynamic linker.");
    }
    const path = `${py._api.sitePackages}/${EXTENSION}`;
    linker.preloadedWasm[path] = await linker.loadWebAssemblyModule(
      module, {loadAsync: true, nodelete: true}, path, {},
    );
  }
  const path = buffer && `/tmp/${wheelURL.pathname.split("/").at(-1)}`;
  if (path) py.FS.writeFile(path, new Uint8Array(buffer));
  py.globals.set("bela_wheel_url", path ? `emfs:${path}` : wheelURL.href);
  try {
    // Use the installed, lockfile-pinned mpmath and still validate the wheel's
    // dependency markers. Do not consult a package index if a dependency is missing.
    await py.runPythonAsync("import micropip; await micropip.install(bela_wheel_url, index_urls=[])");
  } finally {
    if (path) py.FS.unlink(path);
  }
  const installed = performance.now();
  return {py, bootMs: boot - start, installMs: installed - boot};
}
