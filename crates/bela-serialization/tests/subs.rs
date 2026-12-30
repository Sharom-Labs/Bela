//! `Subs`: what differentiation makes comes back, and none starts a long
//! computation.

use std::time::{Duration, Instant};

use bela_core::function::FunctionHead;
use bela_core::{Compound, Context, Expr, Func, Node};
use bela_serialization::{Error, Value, Values, read, write};

fn single(e: &Expr) -> Values {
    Values::Single(Value::Expr(e.clone()))
}

fn compound(c: &Context, class: Compound, args: Vec<Expr>) -> Expr {
    c.intern(Node::Compound(class, args.into()))
}

fn subs(c: &Context, body: &Expr, variables: Vec<Expr>, points: Vec<Expr>) -> Expr {
    let variables = compound(c, Compound::Tuple, variables);
    let points = compound(c, Compound::Tuple, points);
    compound(c, Compound::Subs, vec![body.clone(), variables, points])
}

fn undefined(c: &Context, name: &str, args: &[Expr]) -> Expr {
    let head = FunctionHead::undefined_with_nargs(name, &[], None).unwrap();
    c.apply_unevaluated(&head, args).unwrap()
}

fn has_subs(e: &Expr) -> bool {
    let is = |e: &Expr| matches!(e.node(), Node::Compound(Compound::Subs, _));
    let mut seen = std::collections::HashSet::new();
    let mut stack = vec![e.clone()];
    while let Some(e) = stack.pop() {
        if is(&e) {
            return true;
        }
        if seen.insert(e.id()) {
            stack.extend(e.args().iter().cloned());
        }
    }
    false
}

/// `None` if it comes back as the same object.
fn trouble(c: &Context, e: &Expr) -> Option<String> {
    match write(&single(e)).map(|file| read(c, &file)) {
        Ok(Ok(Values::Single(Value::Expr(again)))) if again.id() == e.id() => None,
        Ok(Ok(_)) => Some("another expression".into()),
        Ok(Err(error)) | Err(error) => Some(error.to_string()),
    }
}

/// Higher derivatives, and those of our own functions, need more of the
/// engine: the tests in Python have them.
#[test]
fn derivatives_of_undefined_functions_come_back() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    // The derivative by a symbol or an applied function needs no Subs.
    let twice = |e: Expr| c.mul([c.int(2), e]).unwrap();
    let g = twice(undefined(&c, "g", std::slice::from_ref(&x)));
    let h = twice(undefined(&c, "h", &[x.clone(), y.clone()]));
    let inside = twice(undefined(&c, "g", std::slice::from_ref(&h)));
    let held = c
        .add_unevaluated(vec![c.int(2), c.int(3), y.clone()])
        .unwrap();
    for args in [vec![g.clone()], vec![h, x.clone(), held], vec![inside, y]] {
        let e = c.diff1(&undefined(&c, "f", &args), &x).unwrap();
        assert!(has_subs(&e));
        assert_eq!(trouble(&c, &e), None, "{e}");
    }
}

/// Expressions of any kind that hold what they could evaluate.
struct Held<'a> {
    c: &'a Context,
    random: u64,
}

impl Held<'_> {
    fn below(&mut self, n: usize) -> usize {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        (self.random >> 8) as usize % n
    }

    fn leaf(&mut self) -> Expr {
        let c = self.c;
        let numbers = [0, 1, -1, 2, 3, 7, 60, 100, 1000, 30_000, 1_000_000_007];
        match self.below(10) {
            0..=3 => c.symbol(["x", "y", "_0", "n"][self.below(4)]),
            4 => c
                .rational(self.below(2000) as i64 - 1000, 1 + self.below(50) as i64)
                .unwrap(),
            5 => c.special(
                [bela_core::Special::ImaginaryUnit, bela_core::Special::Pi][self.below(2)],
            ),
            6 => c.special(bela_core::Special::E),
            7 => undefined(c, "f", &[c.symbol("x")]),
            _ => c.int(numbers[self.below(numbers.len())]),
        }
    }

    fn expression(&mut self, depth: usize) -> Expr {
        if depth == 0 {
            return self.leaf();
        }
        let below = |held: &mut Self| {
            let depth = held.below(depth);
            held.expression(depth)
        };
        let c = self.c;
        match self.below(8) {
            0 | 1 => {
                let args: Vec<Expr> = (0..2 + self.below(4)).map(|_| below(self)).collect();
                c.add_unevaluated(args).unwrap()
            }
            2 | 3 => {
                let args: Vec<Expr> = (0..2 + self.below(4)).map(|_| below(self)).collect();
                c.mul_unevaluated(args).unwrap()
            }
            4 | 5 => {
                let (base, exponent) = (below(self), below(self));
                c.intern(Node::Pow([base, exponent]))
            }
            6 => {
                let f = Func::ALL[self.below(Func::ALL.len())];
                let count = f.nargs().and_then(|n| n.first()).copied().unwrap_or(2);
                let args: Vec<Expr> = (0..count).map(|_| below(self)).collect();
                c.intern(Node::Func(f, args.into()))
            }
            _ => {
                let body = below(self);
                let point = below(self);
                match write(&single(&body)) {
                    Ok(_) if self.below(2) == 0 => {
                        // Made by the reader, which refuses the large ones.
                        let e = file_of(c, &body, "y", &point).map(|file| read(c, &file));
                        match e {
                            Some(Ok(Values::Single(Value::Expr(e)))) => e,
                            _ => body,
                        }
                    }
                    _ => body,
                }
            }
        }
    }
}

/// The file of `Subs(body, variable, point)`, without making it here.
fn file_of(c: &Context, body: &Expr, variable: &str, point: &Expr) -> Option<Vec<u8>> {
    // A Subs of a tuple around them would be safe: write the parts in a
    // Limit, which has the same shape but for the tuples, and rename it.
    let tuple = |e: &Expr| compound(c, Compound::Tuple, vec![e.clone()]);
    let parts = [body.clone(), tuple(&c.symbol(variable)), tuple(point)];
    let file = write(&single(&compound(c, Compound::ITE, parts.to_vec()))).ok()?;
    Some(renamed(&file, "ITE", "Subs"))
}

/// The file with another class name, and the checksum that goes with it.
fn renamed(file: &[u8], old: &str, new: &str) -> Vec<u8> {
    let mut old_name = vec![old.len() as u8];
    old_name.extend(old.as_bytes());
    let mut new_name = vec![new.len() as u8];
    new_name.extend(new.as_bytes());
    let i = file
        .windows(old_name.len())
        .position(|w| w == old_name)
        .unwrap();
    let end = file.len() - 4;
    let mut out = [&file[..i], &new_name, &file[i + old_name.len()..end]].concat();
    let mut crc = u32::MAX;
    for byte in &out {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xedb8_8320 & (crc & 1).wrapping_neg());
        }
    }
    out.extend((!crc).to_le_bytes());
    out
}

#[test]
fn a_large_evaluation_is_refused() {
    let c = Context::new();
    let (x, y) = (c.symbol("x"), c.symbol("y"));
    let hidden = c
        .add_unevaluated(vec![c.int(2), x.clone(), c.mul([c.int(-1), y]).unwrap()])
        .unwrap();
    let pow = |a: &Expr, b: &Expr| c.intern(Node::Pow([a.clone(), b.clone()]));
    let n = c.int(100_000);
    let once = pow(&hidden, &n);
    let cases = [
        pow(&once, &n),
        c.mul_unevaluated(vec![
            pow(&c.int(3), &pow(&c.int(10), &c.int(12))),
            x.clone(),
        ])
        .unwrap(),
        c.intern(Node::Func(
            Func::Factorial,
            [
                c.mul_unevaluated(vec![hidden.clone(), n.clone(), n.clone()])
                    .unwrap(),
            ]
            .into(),
        )),
        c.intern(Node::Func(
            Func::ChebyshevT,
            [c.int(1_000_000), x.clone()].into(),
        )),
        c.intern(Node::Func(Func::Re, [pow(&hidden, &n)].into())),
        compound(
            &c,
            Compound::Derivative,
            vec![
                undefined(&c, "f", std::slice::from_ref(&x)),
                compound(&c, Compound::Tuple, vec![x.clone(), pow(&once, &n)]),
            ],
        ),
    ];
    for body in &cases {
        let file = file_of(&c, body, "x", &c.zero()).unwrap();
        let error = read(&c, &file).unwrap_err();
        assert!(matches!(error, Error::TooNew { .. }), "{error}");
        assert!(error.to_string().contains("a Subs with a held expression"));
    }
    // What doesn't contain the variable, or isn't looked at, may be anything.
    let huge = pow(&c.int(3), &pow(&c.int(10), &c.int(12)));
    let f = undefined(&c, "f", &[x.clone(), huge]);
    let e = subs(&c, &f, vec![x], vec![c.zero()]);
    assert_eq!(trouble(&c, &e), None);
}

/// The engine computes constants, for their signs and their order in sums.
#[test]
fn a_constant_that_can_take_long_is_refused() {
    let c = Context::new();
    let x = c.symbol("x");
    let constant = |f: Func, args: &[i64]| {
        let args: Vec<Expr> = args.iter().map(|n| c.int(*n)).collect();
        c.intern(Node::Func(f, args.into()))
    };
    let sum = |e: Expr| c.intern(Node::Add([x.clone(), e].into()));
    let reads = |body: &Expr, point: &Expr| read(&c, &file_of(&c, body, "x", point).unwrap());
    let f = undefined(&c, "f", std::slice::from_ref(&x));
    for slow in [
        constant(Func::Besselk, &[100, -1]),
        constant(Func::Andre, &[30_000]),
        constant(Func::Jacobi, &[1, 2, 3, 4]),
    ] {
        for (body, point) in [(&f, &sum(slow.clone())), (&sum(slow.clone()), &c.zero())] {
            let error = reads(body, point).unwrap_err();
            assert!(matches!(error, Error::TooNew { .. }), "{error}");
        }
    }
    for quick in [
        constant(Func::Zeta, &[3]),
        constant(Func::Besselj, &[0, 1]),
        constant(Func::Sin, &[1]),
    ] {
        for (body, point) in [(&f, &sum(quick.clone())), (&sum(quick.clone()), &c.zero())] {
            // Without the crate that computes it, a constant is an error.
            let refused = matches!(reads(body, point), Err(Error::TooNew { .. }));
            assert!(!refused, "{quick}");
        }
    }
}

/// As in the engine's own `Subs`, but of any held expression.
#[test]
fn what_is_accepted_is_made_fast() {
    // Unoptimized code is slow, and other work may stop this test for a while.
    let allowed = Duration::from_millis(if cfg!(debug_assertions) { 2_000 } else { 200 });
    let count = std::env::var("SUBS_FUZZ").map_or(3_000, |n| n.parse().unwrap());
    let c = Context::new();
    let seed = 0x9e37_79b9_7f4a_7c15;
    let mut held = Held {
        c: &c,
        random: seed,
    };
    let (mut accepted, mut slow) = (0, Vec::new());
    for i in 0..count {
        let body = held.expression(1 + i % 5);
        let point = held.expression(i % 3);
        let Some(file) = file_of(&c, &body, "x", &point) else {
            continue;
        };
        let start = Instant::now();
        let ok = read(&c, &file).is_ok();
        let time = start.elapsed();
        accepted += usize::from(ok);
        if time > allowed {
            slow.push(format!("{time:?} {ok}: Subs({body}, x, {point})"));
        }
    }
    assert!(slow.is_empty(), "{}", slow.join("\n"));
    assert!(accepted > count / 10, "{accepted} of {count}");
}
