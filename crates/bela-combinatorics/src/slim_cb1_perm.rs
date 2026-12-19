//! CB1 permutation payload and formatting, independent of expression/runtime types.
use crate::perm::{Af, cycle::Cycle, forms, rank};
use num_bigint::BigInt;

#[derive(Clone, Debug)]
pub struct State {
    pub af: Af,
    pub cyclic: Option<Vec<Vec<usize>>>,
    pub rank: Option<BigInt>,
}
impl State {
    pub fn new(af: Af) -> Self {
        Self {
            af,
            cyclic: None,
            rank: None,
        }
    }
    pub fn cyclic(&mut self) -> Vec<Vec<usize>> {
        self.cyclic
            .get_or_insert_with(|| forms::cyclic_form(&self.af))
            .clone()
    }
    pub fn rank(&mut self) -> BigInt {
        self.rank
            .get_or_insert_with(|| rank::rank_lex(&self.af))
            .clone()
    }
}

pub fn key(af: &[usize]) -> String {
    af.iter()
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

/// SymPy's string/repr forms (cyclic or array form).
pub fn print(a: &[usize], cyclic: bool, repr: bool) -> String {
    let n = a.len();
    if cyclic {
        if n == 0 {
            return if repr {
                "Permutation()".into()
            } else {
                "()".into()
            };
        }
        let c = Cycle::from_cyclic_form(&forms::cyclic_form(a))
            .then(&[n as i64 - 1])
            .unwrap();
        let mut s = c.repr(false)["Cycle".len()..].to_string();
        let last = s.rfind('(').unwrap_or(0);
        if last != 0 && !s[last..].contains(',') {
            s = format!("{}{}", &s[last..], &s[..last]);
        }
        if repr {
            format!("Permutation{s}")
        } else {
            s.replace(',', "")
        }
    } else {
        let list = |v: &[usize]| {
            format!(
                "[{}]",
                v.iter()
                    .map(|x| x.to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        };
        let s = forms::support(a);
        if s.is_empty() {
            if n < 5 {
                return format!("Permutation({})", list(a));
            }
            return format!("Permutation([], size={n})");
        }
        let trim = format!("{}, size={n}", list(&a[..s[s.len() - 1] + 1]));
        let full = list(a);
        let used = if trim.len() < full.len() { trim } else { full };
        format!("Permutation({used})")
    }
}
