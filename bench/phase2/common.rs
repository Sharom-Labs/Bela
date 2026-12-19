// Shared by the phase-2 benches (docs/design/parallelism.md §13): the
// thread count comes from BELA_THREADS, so the same code runs on a
// tree without bela-par. Run with --ignored --nocapture --test-threads 1.
#[repr(C)]
struct RUsage {
    utime: [i64; 2],
    stime: [i64; 2],
    rest: [i64; 14],
}
unsafe extern "C" {
    fn getrusage(who: i32, usage: *mut RUsage) -> i32;
}
fn cpu() -> f64 {
    let mut r = RUsage {
        utime: [0; 2],
        stime: [0; 2],
        rest: [0; 14],
    };
    // SAFETY: getrusage fills the struct (larger than needed on
    // 64-bit macOS and Linux).
    unsafe { getrusage(0, &mut r) };
    (r.utime[0] + r.stime[0]) as f64 + (r.utime[1] + r.stime[1]) as f64 * 1e-6
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| {
        (h ^ b as u64).wrapping_mul(0x100000001b3)
    })
}
/// Best-of-`PHASE2_REPS` wall and CPU seconds of `f`, and its result's
/// hash; only the cases named in `PHASE2_CASE` (all when unset).
fn time(name: &str, f: impl Fn() -> String) {
    if std::env::var("PHASE2_CASE").is_ok_and(|c| !name.contains(&c)) {
        return;
    }
    let reps: usize = std::env::var("PHASE2_REPS")
        .ok()
        .and_then(|r| r.parse().ok())
        .unwrap_or(3);
    let (mut wall, mut cp, mut h) = (f64::INFINITY, f64::INFINITY, 0);
    for _ in 0..reps {
        let (w, c) = (std::time::Instant::now(), cpu());
        let r = f();
        wall = wall.min(w.elapsed().as_secs_f64());
        cp = cp.min(cpu() - c);
        h = hash(&r);
    }
    let t = std::env::var("BELA_THREADS").unwrap_or_default();
    println!("PHASE2 {name} threads={t} wall={wall:.4} cpu={cp:.4} hash={h:016x}");
}
#[allow(dead_code)]
struct Lcg(u64);
#[allow(dead_code)]
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn small(&mut self, m: i64) -> BigInt {
        BigInt::from(self.next() as i64 % (2 * m + 1) - m)
    }
    fn bits(&mut self, bits: u32) -> BigInt {
        let mut x = BigInt::from(0);
        for _ in 0..bits.div_ceil(31) {
            x = (x << 31) + self.next();
        }
        x - (BigInt::from(1) << (bits - 1))
    }
}
