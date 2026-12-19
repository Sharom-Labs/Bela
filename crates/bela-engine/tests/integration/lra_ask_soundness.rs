//! `ask` with linear facts on a real symbol never contradicts the truth
//! (T0447 F5): atoms that share a boundary, such as `x > 1` and
//! `x - 1 > 0`, made the LRA theory explain conflicts with an atom that was
//! never asserted, so DPLL learned unsound clauses.
use bela_assumptions::prelude::AskContext;
use bela_core::assume::Fact;
use bela_core::predicate::Pred;
use bela_core::{Context, Expr, Result};

fn install() {
    bela_logic::install();
    bela_assumptions::install();
}

/// The atoms over `x`.
fn atoms(c: &Context, x: &Expr) -> Result<Vec<(&'static str, Expr)>> {
    let one = c.int(1);
    let xm1 = c.sub(x, &one)?;
    let rel = |p: Pred| c.q(p, &[x.clone(), one.clone()]);
    Ok(vec![
        ("x > 1", rel(Pred::Gt)),
        ("x - 1 > 0", c.q(Pred::Positive, std::slice::from_ref(&xm1))),
        ("x < 1", rel(Pred::Lt)),
        ("x >= 1", rel(Pred::Ge)),
        ("x != 1", rel(Pred::Ne)),
    ])
}

/// The truth of the atom `name` at `x = v2 / 2`.
fn truth(name: &str, v2: i64) -> bool {
    match name {
        "x > 1" | "x - 1 > 0" => v2 > 2,
        "x < 1" => v2 < 2,
        "x >= 1" => v2 >= 2,
        "x != 1" => v2 != 2,
        _ => unreachable!("an atom of `atoms`"),
    }
}

/// `2 x` at one point of every cell of the atoms' arrangement.
const POINTS: [i64; 3] = [0, 2, 4];

#[test]
fn reported_cases() -> Result<()> {
    install();
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Real, true)])?;
    let y = c.symbol_with("y", &[(Fact::Real, true)])?;
    let (zero, one, three) = (c.int(0), c.int(1), c.int(3));
    let q = |p: Pred, a: &Expr, b: &Expr| c.q(p, &[a.clone(), b.clone()]);
    let xm1 = c.sub(&x, &one)?;
    let none: Result<Option<bool>> = Ok(None);

    // ask(Q.positive(x), Q.positive(x - 1) | Q.ne(x, 1)) was True (x = 0)
    let a = c.and_or(
        false,
        vec![
            c.q(Pred::Positive, std::slice::from_ref(&xm1)),
            q(Pred::Ne, &x, &one),
        ],
    )?;
    let p = c.q(Pred::Positive, std::slice::from_ref(&x));
    assert_eq!(c.ask(&p, &a, &[], &[]), none);

    // ask(Q.nonnegative(x - 1), Q.ge(x, 1) | Q.ge(x, 0)) was True (x = 0)
    let a = c.and_or(false, vec![q(Pred::Ge, &x, &one), q(Pred::Ge, &x, &zero)])?;
    let p = c.q(Pred::NonNegative, std::slice::from_ref(&xm1));
    assert_eq!(c.ask(&p, &a, &[], &[]), none);

    // consistent facts were called "Inconsistent assumptions"; the answer
    // is True (None would be weak but sound)
    for (lhs, rhs, strict, weak) in [
        (&x, &one, Pred::Gt, Pred::Ge),
        (&x, &y, Pred::Gt, Pred::Ge),
        (&x, &three, Pred::Lt, Pred::Le),
    ] {
        let a = c.and_or(true, vec![q(weak, lhs, rhs), q(Pred::Ne, lhs, rhs)])?;
        let r = c.ask(&q(strict, lhs, rhs), &a, &[], &[]);
        assert!(matches!(r, Ok(Some(true)) | Ok(None)), "{r:?}");
    }
    let a = c.and_or(
        true,
        vec![
            q(Pred::Ge, &x, &one),
            c.and_or(false, vec![q(Pred::Gt, &x, &one), q(Pred::Lt, &x, &one)])?,
        ],
    )?;
    let r = c.ask(&q(Pred::Gt, &x, &one), &a, &[], &[]);
    assert!(matches!(r, Ok(Some(true)) | Ok(None)), "{r:?}");
    Ok(())
}

/// Every query atom under every conjunction and disjunction of two atoms:
/// a True or False answer holds at every point satisfying the facts, and
/// satisfiable facts are never called inconsistent.
#[test]
#[ignore = "nightly: every query under every pair of linear facts"]
fn answers_agree_with_the_cells() -> Result<()> {
    install();
    let c = Context::new();
    let x = c.symbol_with("x", &[(Fact::Real, true)])?;
    let atoms = atoms(&c, &x)?;
    for (qn, qe) in &atoms {
        for (i, (n1, e1)) in atoms.iter().enumerate() {
            for (n2, e2) in &atoms[i + 1..] {
                for disj in [false, true] {
                    let holds = |v: i64| {
                        if disj {
                            truth(n1, v) || truth(n2, v)
                        } else {
                            truth(n1, v) && truth(n2, v)
                        }
                    };
                    let sat: Vec<i64> = POINTS.iter().copied().filter(|&v| holds(v)).collect();
                    if sat.is_empty() {
                        continue;
                    }
                    let a = c.and_or(!disj, vec![e1.clone(), e2.clone()])?;
                    let op = if disj { "|" } else { "&" };
                    let case = format!("ask({qn}, {n1} {op} {n2})");
                    match c.ask(qe, &a, &[], &[]) {
                        Ok(Some(b)) => {
                            assert!(sat.iter().all(|&v| truth(qn, v) == b), "{case} gave {b}")
                        }
                        Ok(None) => {}
                        Err(e) => panic!("{case} raised {e:?}"),
                    }
                }
            }
        }
    }
    Ok(())
}
