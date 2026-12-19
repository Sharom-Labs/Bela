const form = document.querySelector("#calculator");
const status = document.querySelector("#status");
const result = document.querySelector("#result");
const latex = document.querySelector("#latex");
const calculate = document.querySelector("#calculate");

const start = performance.now();
function failed(message) {
  status.textContent = `Could not ${calculate.disabled ? "start bela" : "calculate"}: ${message}`;
}
try {
  const manifest = fetch("./wheel.json").then(response => {
    if (!response.ok) throw new Error("Missing wheel.json; stage this demo with just wasm-wheel.");
    return response.json();
  });
  // Chromium limits synchronous instantiation of large side modules on the
  // main thread, even when they were compiled asynchronously. Keep Pyodide
  // and its linker together in a worker; only strings cross the boundary.
  const worker = new Worker(new URL("./calculator-worker.mjs", import.meta.url), {type: "module"});
  worker.addEventListener("error", event => failed(event.message));
  worker.addEventListener("message", ({data}) => {
    if (data.error) {
      failed(data.error);
    } else if (data.ready) {
      calculate.disabled = false;
      status.textContent = `Ready — running entirely in this browser (loaded in ${(performance.now() - start).toFixed(0)} ms).`;
      form.requestSubmit();
    } else {
      [result.textContent, latex.textContent] = data.value;
    }
  });
  form.addEventListener("submit", event => {
    event.preventDefault();
    if (!calculate.disabled) {
      worker.postMessage({
        text: form.elements.namedItem("expression").value,
        action: form.elements.namedItem("operation").value,
      });
    }
  });
  worker.postMessage(await manifest);
} catch (error) {
  failed(error.message);
}
