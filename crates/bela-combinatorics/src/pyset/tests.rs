use super::{IntSet, PySet, int_hash};

/// Replays a line-per-operation script on a real CPython set and
/// returns its iteration order after each line; `None` when no
/// CPython 3.14+ is on `PATH` (`BELA_TEST_PYTHON` overrides).
pub(crate) fn cpython_orders(script: &str) -> Option<Vec<String>> {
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

fn of(keys: &[i64]) -> PySet<i64> {
    PySet::from_keys(keys.iter().map(|&k| (int_hash(k), k)))
}

#[test]
fn refills_the_last_dummy() {
    // s = set(range(100, 110)) | {1, 2}; discard all; add(33); add(1)
    let mut s = of(&(100..110).collect::<Vec<_>>());
    s.merge(&of(&[1, 2]));
    for k in (100..110).chain([1, 2]) {
        s.discard(int_hash(k), &k);
    }
    s.add(33, 33);
    s.add(1, 1);
    assert_eq!(s.iter().copied().collect::<Vec<_>>(), vec![1, 33]);
}

#[test]
fn random_histories_match_cpython() {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move |n: u64| {
        state = state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (state >> 33) % n
    };
    let mut script = String::new();
    let mut expect = Vec::new();
    for round in 0..12 {
        let mut s: PySet<i64> = PySet::new();
        script.push_str("c\n");
        // Reset: `s - s` through difference, then a clean copy.
        let keys_range = [16, 64, 300][round % 3];
        for _ in 0..400 {
            let key = |r: u64| -> i64 {
                // Collide on the low bits as well as spread out.
                if r % 3 == 0 {
                    (r as i64 % 8) * 32
                } else {
                    r as i64
                }
            };
            let line = match next(20) {
                0..=7 => {
                    let k = key(next(keys_range));
                    s.add(int_hash(k), k);
                    format!("a {k}")
                }
                8..=13 => {
                    let k = key(next(keys_range));
                    s.discard(int_hash(k), &k);
                    format!("d {k}")
                }
                14 if !s.is_empty() => {
                    s.pop();
                    "p".to_string()
                }
                15..=18 => {
                    let n = next(12) as usize;
                    let ks: Vec<i64> = (0..n).map(|_| key(next(keys_range))).collect();
                    let o = of(&ks);
                    let op = ["m", "x", "i", "f"][next(4) as usize];
                    match op {
                        "m" => s.merge(&o),
                        "x" => s.difference_update(&o),
                        "i" => s = s.intersection(&o),
                        _ => s = s.difference(&o),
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
        // Empty the set for the next round.
        let all: Vec<String> = s.iter().map(i64::to_string).collect();
        let line = format!("f {}", all.join(" "));
        s = s.difference(&s.clone());
        script.push_str(&line);
        script.push('\n');
        expect.push((line, String::new()));
    }
    let Some(got) = cpython_orders(&script) else {
        eprintln!("skipped: no CPython 3.14+ on PATH");
        return;
    };
    // The leading `c` of each round is not in `expect`.
    let got: Vec<&String> = got
        .iter()
        .enumerate()
        .filter(|(i, _)| i % 402 != 0)
        .map(|(_, g)| g)
        .collect();
    assert_eq!(got.len(), expect.len());
    for (i, ((line, want), have)) in expect.iter().zip(got).enumerate() {
        assert_eq!(want, have, "after step {i} ({line})");
    }
}

fn dict_set(keys: &[usize]) -> IntSet {
    IntSet::from_dict_keys(keys.iter().map(|&k| (k as i64, k)))
}

#[test]
fn dict_keys_and_intersections_match_cpython() {
    // Orders printed by CPython 3.14.
    let mut s = IntSet::from_ints([3, 11, 19, 2, 27]);
    s.remove_int(11);
    s.add_int(35);
    assert_eq!(s.to_vec(), vec![2, 3, 35, 19, 27]);
    let d = dict_set(&[1, 9, 17, 25, 33, 2]);
    assert_eq!(d.to_vec(), vec![1, 17, 33, 2, 9, 25]);
    assert_eq!(s.intersection(&d).to_vec(), vec![2]);
    let d = dict_set(&[35, 27, 3, 19, 1, 2, 9]);
    assert_eq!(d.to_vec(), vec![1, 2, 35, 3, 19, 9, 27]);
    assert_eq!(s.intersection(&d).to_vec(), vec![2, 35, 3, 19, 27]);
    assert_eq!(d.intersection(&s).to_vec(), vec![2, 35, 3, 19, 27]);
    let a = IntSet::from_ints([1, 9, 17, 25]);
    let b = dict_set(&[25, 17, 9, 1]);
    assert_eq!(a.to_vec(), vec![1, 25, 9, 17]);
    assert_eq!(b.to_vec(), vec![25, 1, 17, 9]);
    assert_eq!(a.intersection(&b).to_vec(), vec![25, 9, 1, 17]);
    assert_eq!(b.intersection(&a).to_vec(), vec![1, 17, 25, 9]);
    let t = IntSet::from_ints([8, 0, 16]);
    assert_eq!(
        t.intersection(&dict_set(&(0..20).collect::<Vec<_>>()))
            .to_vec(),
        vec![8, 0, 16]
    );
    assert_eq!(dict_set(&[16, 0, 8, 24]).to_vec(), vec![16, 0, 8, 24]);
}
