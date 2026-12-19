window.run_bela = (smoke, reps) => new Promise((resolve, reject) => {
  const worker = new Worker(new URL("./browser-worker.mjs", import.meta.url), {type: "module"});
  worker.addEventListener("message", ({data}) => {
    worker.terminate();
    if (data.error) reject(new Error(data.error));
    else resolve(data.result);
  }, {once: true});
  worker.addEventListener("error", error => {
    worker.terminate();
    reject(new Error(error.message));
  }, {once: true});
  worker.postMessage([smoke, reps]);
});

document.documentElement.dataset.smokeReady = "true";
