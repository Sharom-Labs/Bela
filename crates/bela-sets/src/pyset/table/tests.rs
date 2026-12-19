use super::{PySet, int_hash};

fn ints(s: &PySet<i64>) -> Vec<i64> {
    s.iter().copied().collect()
}

fn of(v: &[i64]) -> PySet<i64> {
    PySet::from_items(v.iter().map(|&x| (x, int_hash(x))))
}

/// Replays a line-per-operation script on a real CPython set and
/// returns its iteration order after each line; `None` when no
/// CPython 3.14+ is on `PATH` (`BELA_TEST_PYTHON` overrides).
fn cpython_orders(script: &str) -> Option<Vec<String>> {
    use std::io::Write as _;
    const DRIVER: &str = r#"
import sys
if sys.version_info[:2] < (3, 14):
    sys.exit(3)
s = set()
out = []
for line in sys.stdin:
    op, *a = line.split()
    a = [int(x) for x in a]
    if op == 'a': s.add(a[0])
    elif op == 'd': s.discard(a[0])
    elif op == 'p': s.pop()
    elif op == 'm': s |= set(a)
    elif op == 'x': s -= set(a)
    elif op == 'c': s = s.copy()
    elif op == 'i': s = s & set(a)
    elif op == 'f': s = s - set(a)
    elif op == 'u': s = s | set(a)
    out.append(' '.join(map(str, s)))
print('\n'.join(out))
"#;
    let candidates: Vec<String> = match std::env::var("BELA_TEST_PYTHON") {
        Ok(p) => vec![p],
        Err(_) => vec!["python3".into(), "python".into()],
    };
    for exe in candidates {
        let Ok(mut child) = std::process::Command::new(&exe)
            .args(["-I", "-c", DRIVER])
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
        else {
            continue;
        };
        child
            .stdin
            .take()
            .expect("stdin")
            .write_all(script.as_bytes())
            .expect("write");
        let out = child.wait_with_output().expect("python");
        if !out.status.success() {
            continue;
        }
        let text = String::from_utf8(out.stdout).expect("utf-8");
        return Some(text.lines().map(str::to_string).collect());
    }
    None
}

#[test]
fn random_histories_match_cpython() {
    crate::test_support::install_subsystems();
    let mut state = 0x2545_f491_4f6c_dd1du64;
    let mut next = move |n: u64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) % n
    };
    let key = |r: u64| -> i64 {
        if r % 3 == 0 {
            (r as i64 % 8) * 32
        } else {
            r as i64
        }
    };
    let mut script = String::new();
    let mut expect = Vec::new();
    let mut s: PySet<i64> = PySet::new();
    for step in 0..4000 {
        let range = [16, 64, 300][(step / 400) % 3];
        let line = match next(20) {
            0..=7 => {
                let k = key(next(range));
                s.add(k, int_hash(k));
                format!("a {k}")
            }
            8..=13 => {
                let k = key(next(range));
                s.discard(&k, int_hash(k));
                format!("d {k}")
            }
            14..=17 => {
                let n = next(12) as usize;
                let ks: Vec<i64> = (0..n).map(|_| key(next(range))).collect();
                let o = of(&ks);
                let op = if next(2) == 0 { "m" } else { "u" };
                if op == "m" {
                    s.merge(&o);
                } else {
                    s = s.union(&o);
                }
                let ks: Vec<String> = ks.iter().map(i64::to_string).collect();
                format!("{op} {}", ks.join(" "))
            }
            _ => {
                s = s.copy();
                "c".to_string()
            }
        };
        script.push_str(&line);
        script.push('\n');
        let order: Vec<String> = s.iter().map(i64::to_string).collect();
        expect.push((line, order.join(" ")));
    }
    let Some(got) = cpython_orders(&script) else {
        eprintln!("skipped: no CPython 3.14+ on PATH");
        return;
    };
    assert_eq!(got.len(), expect.len());
    for (i, ((line, want), have)) in expect.iter().zip(&got).enumerate() {
        assert_eq!(want, have, "after step {i} ({line})");
    }
}

#[test]
fn matches_cpython() {
    crate::test_support::install_subsystems();
    // Orders printed by CPython 3.14.
    assert_eq!(ints(&of(&[3, 1, 2])), vec![1, 2, 3]);
    assert_eq!(ints(&of(&[8, 1])), vec![8, 1]);
    assert_eq!(ints(&of(&[-1, -2])), vec![-1, -2]);
    // s = {1, 9}; s.discard(1); s.add(17) -> the dummy is refilled.
    let mut s = of(&[1, 9]);
    s.discard(&1, 1);
    s.add(17, 17);
    assert_eq!(ints(&s), vec![17, 9]);
    // The last dummy on the probe path is refilled (a 32-slot table).
    let mut s = of(&(100..110).collect::<Vec<_>>());
    s.merge(&of(&[1, 2]));
    for k in 100..110 {
        s.discard(&k, k as u64);
    }
    s.discard(&1, 1);
    s.discard(&2, 2);
    s.add(33, 33);
    s.add(1, 1);
    assert_eq!(ints(&s), vec![1, 33]);
    // hash(frozenset()) and hash(frozenset({1, 2})).
    assert_eq!(of(&[]).frozenset_hash(), 133146708735736);
    assert_eq!(
        of(&[1, 2]).frozenset_hash(),
        (-1826646154956904602i64) as u64
    );
}
