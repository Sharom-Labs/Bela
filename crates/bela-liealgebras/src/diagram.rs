//! Dynkin and Coxeter diagrams, as SymPy draws them in ASCII.

use super::cartan_type::{CartanType, Series};

/// `"0---0---...---0"` with `count` nodes.
fn chain(count: i64) -> String {
    vec!["0"; count.max(0) as usize].join("---")
}

/// The labels `"a   a+1   ...   b"`.
fn labels(from: i64, to: i64) -> String {
    (from..=to)
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join("   ")
}

impl CartanType {
    /// `dynkin_diagram()`.
    pub fn dynkin_diagram(&self) -> String {
        let n = self.n;
        match self.series {
            Series::A => format!("{}\n{}", chain(n), labels(1, n)),
            Series::B => format!("{}=>=0\n{}", chain(n - 1), labels(1, n)),
            Series::C => format!("{}=<=0\n{}", chain(n - 1), labels(1, n)),
            Series::D => {
                let pad = " ".repeat(4 * (n - 3) as usize);
                format!(
                    "{pad}{}\n{pad}0\n{pad}|\n{pad}|\n{}\n{}   {n}",
                    n - 1,
                    chain(n - 1),
                    labels(1, n - 2)
                )
            }
            Series::E => {
                let pad = " ".repeat(8);
                format!(
                    "{pad}2\n{pad}0\n{pad}|\n{pad}|\n{}\n1   {}",
                    chain(n - 1),
                    labels(3, n)
                )
            }
            Series::F => format!("0---0=>=0---0\n{}", labels(1, 4)),
            Series::G => "0≡<≡0\n1   2".to_string(),
        }
    }

    /// The Weyl group's `coxeter_diagram()`: the Dynkin diagram without
    /// arrows.
    pub fn coxeter_diagram(&self) -> String {
        let n = self.n;
        match self.series {
            Series::A | Series::D | Series::E => self.dynkin_diagram(),
            Series::B | Series::C => format!("{}===0\n{}", chain(n - 1), labels(1, n)),
            Series::F => format!("0---0===0---0\n{}", labels(1, 4)),
            Series::G => "0≡≡≡0\n1   2".to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diagrams() {
        let d = CartanType::new(Series::D, 4).unwrap();
        assert_eq!(
            d.dynkin_diagram(),
            "    3\n    0\n    |\n    |\n0---0---0\n1   2   4"
        );
        let b = CartanType::new(Series::B, 3).unwrap();
        assert_eq!(b.dynkin_diagram(), "0---0=>=0\n1   2   3");
        assert_eq!(b.coxeter_diagram(), "0---0===0\n1   2   3");
        let e = CartanType::new(Series::E, 6).unwrap();
        assert_eq!(
            e.dynkin_diagram(),
            "        2\n        0\n        |\n        |\n0---0---0---0---0\n1   3   4   5   6"
        );
    }
}
