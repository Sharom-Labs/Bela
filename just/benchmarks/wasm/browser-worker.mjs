import {load_bela} from "./load-bela.mjs";

async function run_bela(smoke, reps) {
  const {wheel, indexURL, extension} = await (await fetch("./wheel.json")).json();
  const {py, bootMs, installMs} = await load_bela(wheel, indexURL, extension);
  for (const name of smoke ? ["bench", "checks"] : ["bench"]) {
    const response = await fetch(`./${name}.py`);
    if (!response.ok) throw new Error(`Could not load ${name}.py: ${response.status}`);
    py.FS.writeFile(`/tmp/${name}.py`, await response.text());
  }
  py.runPython('import sys; sys.path.insert(0, "/tmp"); import bench');
  if (!smoke) {
    py.globals.set("reps", reps);
    return `cold_boot_s ${(bootMs / 1000).toFixed(3)}\ncold_install_s ${(installMs / 1000).toFixed(3)}\n` +
      py.runPython("bench.run(reps)");
  }
  if (extension) {
    const size = py.runPython(`
from importlib.util import find_spec
from os import stat
stat(find_spec("sympy_bela._sympy_bela").origin).st_size
`);
    if (size !== 0) throw new Error(`Streamed extension unexpectedly occupies ${size} filesystem bytes`);
  }
  return py.runPython(`
import checks
checks.check_smoke(bench.case_smoke())
checks.check_stats()
checks.check_recursion()
checks.check_mpmath()
checks.check_full_simplify()
"12 symbolic results + stats, recoverable recursion, mpmath and FullSimplify checks passed"
`);
}

self.addEventListener("message", async ({data: [smoke, reps]}) => {
  try {
    self.postMessage({result: await run_bela(smoke, reps)});
  } catch (error) {
    self.postMessage({error: error.stack ?? error.message});
  }
}, {once: true});
