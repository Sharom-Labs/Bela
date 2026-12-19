use super::*;

fn depth(n: u32) -> Result<u32> {
    if n == 0 {
        return Ok(0);
    }
    nested(|| depth(n - 1).map(|d| d + 1))?
}

#[test]
fn bounded() {
    assert_eq!(depth(MAX_DEPTH).unwrap(), MAX_DEPTH);
    assert!(is_recursion_error(&depth(MAX_DEPTH + 1).unwrap_err()));
    assert!(crate::take_deferred_error().is_some_and(|e| is_recursion_error(&e)));
    // The depth is restored after an error, and nothing is aborted.
    assert_eq!(depth(10).unwrap(), 10);
}

#[cfg(not(target_family = "wasm"))]
#[test]
fn small_thread_stack() {
    // Deep recursion with big frames on a 64 KiB thread doesn't overflow.
    fn big(n: u32) -> Result<u64> {
        let buf = std::hint::black_box([n as u64; 512]);
        if n == 0 {
            return Ok(buf[0]);
        }
        nested(|| big(n - 1).map(|v| v + buf[1]))?
    }
    let t = std::thread::Builder::new()
        .stack_size(64 * 1024)
        .spawn(|| big(MAX_DEPTH - 1).unwrap())
        .unwrap();
    assert!(t.join().is_ok());
}
