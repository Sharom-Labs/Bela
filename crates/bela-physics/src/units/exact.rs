//! Host-free scalar quantity conversion. Names and scales are pinned, not
//! synthesized by asking the Python quantity mapper at runtime.
use num_rational::BigRational as Q;
use num_traits::{One, Zero};
use std::{collections::BTreeMap, sync::OnceLock};

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Syntax,
    UnsupportedSystem,
    UnsupportedUnit,
    DimensionMismatch,
    AffineCompound,
    Budget,
}

type Dimensions = BTreeMap<&'static str, Q>;
#[derive(Clone)]
struct Unit {
    dim: Dimensions,
    scale: Q,
    offset: Q,
}
fn q(n: i64, d: i64) -> Q {
    Q::new(n.into(), d.into())
}
fn catalogue() -> &'static BTreeMap<(&'static str, &'static str), Unit> {
    static TABLE: OnceLock<BTreeMap<(&str, &str), Unit>> = OnceLock::new();
    TABLE.get_or_init(|| {
        include_str!("../../data/units/standard.tsv")
            .lines()
            .map(|line| {
                let cols: Vec<_> = line.split('\t').collect();
                let [system, name, scale, dim] = cols[..] else {
                    unreachable!()
                };
                (
                    (system, name),
                    Unit {
                        scale: scale.parse().expect("pinned rational"),
                        offset: Q::zero(),
                        dim: dim
                            .split(',')
                            .filter_map(|d| d.split_once(':'))
                            .map(|(k, v)| (k, v.parse().expect("pinned exponent")))
                            .collect(),
                    },
                )
            })
            .collect()
    })
}

fn atom(system: &str, name: &str) -> Result<Unit, Error> {
    if name == "1" {
        return Ok(Unit {
            dim: Dimensions::new(),
            scale: Q::one(),
            offset: Q::zero(),
        });
    }
    if system == "SI" && matches!(name, "degC" | "degF") {
        return Ok(Unit {
            dim: BTreeMap::from([("temperature", Q::one())]),
            scale: if name == "degC" { Q::one() } else { q(5, 9) },
            offset: if name == "degC" {
                q(27315, 100)
            } else {
                q(45967, 180)
            },
        });
    }
    let natural = system == "Natural system";
    let system = if natural { "SI" } else { system };
    let find = |name| {
        catalogue().get(&(system, name)).filter(|u| {
            !natural
                || u.dim
                    .keys()
                    .all(|d| matches!(*d, "length" | "mass" | "time"))
        })
    };
    if let Some(u) = find(name) {
        return Ok(u.clone());
    }
    const PREFIX: &[(&str, i32)] = &[
        ("da", 1),
        ("Q", 30),
        ("R", 27),
        ("Y", 24),
        ("Z", 21),
        ("E", 18),
        ("P", 15),
        ("T", 12),
        ("G", 9),
        ("M", 6),
        ("k", 3),
        ("h", 2),
        ("d", -1),
        ("c", -2),
        ("m", -3),
        ("µ", -6),
        ("μ", -6),
        ("u", -6),
        ("n", -9),
        ("p", -12),
        ("f", -15),
        ("a", -18),
        ("z", -21),
        ("y", -24),
        ("r", -27),
        ("q", -30),
    ];
    const BASE: &[&str] = &[
        "m", "g", "s", "A", "K", "mol", "cd", "rad", "sr", "Hz", "N", "Pa", "J", "W", "C", "V",
        "F", "ohm", "S", "Wb", "T", "H", "lm", "lx", "Bq", "Gy", "Sv", "kat", "L", "l", "eV",
        "bit", "byte", "erg", "dyn", "G",
    ];
    for (prefix, power) in PREFIX {
        if let Some(base) = name.strip_prefix(prefix).filter(|x| BASE.contains(x))
            && let Some(u) = find(base)
        {
            let mut u = u.clone();
            u.scale *= q(10, 1).pow(*power);
            return Ok(u);
        }
    }
    for (prefix, power) in [
        ("Ki", 10),
        ("Mi", 20),
        ("Gi", 30),
        ("Ti", 40),
        ("Pi", 50),
        ("Ei", 60),
    ] {
        if let Some(base) = name
            .strip_prefix(prefix)
            .filter(|x| matches!(*x, "bit" | "byte"))
            && let Some(u) = find(base)
        {
            let mut u = u.clone();
            u.scale *= q(2, 1).pow(power);
            return Ok(u);
        }
    }
    Err(Error::UnsupportedUnit)
}

struct Parser<'a> {
    text: &'a str,
    system: &'a str,
    fuel: u8,
}
impl Parser<'_> {
    fn take(&mut self, prefix: &str) -> bool {
        self.text = self.text.trim_start();
        if let Some(rest) = self.text.strip_prefix(prefix) {
            self.text = rest;
            true
        } else {
            false
        }
    }
    fn expr(&mut self, depth: u8) -> Result<Unit, Error> {
        let mut lhs = self.factor(depth)?;
        loop {
            let sign = if self.take("*") {
                1
            } else if self.take("/") {
                -1
            } else {
                return Ok(lhs);
            };
            let rhs = self.factor(depth)?;
            if !lhs.offset.is_zero() || !rhs.offset.is_zero() {
                return Err(Error::AffineCompound);
            }
            for (k, v) in rhs.dim {
                *lhs.dim.entry(k).or_default() += v * q(sign, 1);
            }
            lhs.dim.retain(|_, v| !v.is_zero());
            lhs.scale *= rhs.scale.pow(sign as i32);
            if lhs.scale.numer().bits().max(lhs.scale.denom().bits()) > 4096 {
                return Err(Error::Budget);
            }
        }
    }
    fn factor(&mut self, depth: u8) -> Result<Unit, Error> {
        self.fuel = self.fuel.checked_sub(1).ok_or(Error::Budget)?;
        if depth > 6 {
            return Err(Error::Budget);
        }
        let mut u = if self.take("(") {
            let u = self.expr(depth + 1)?;
            if !self.take(")") {
                return Err(Error::Syntax);
            }
            u
        } else {
            let n = self
                .text
                .find(|c: char| c.is_whitespace() || "*/^()".contains(c))
                .unwrap_or(self.text.len());
            if n == 0 {
                return Err(Error::Syntax);
            }
            let (name, rest) = self.text.split_at(n);
            self.text = rest;
            atom(self.system, name)?
        };
        if self.take("**") || self.take("^") {
            let negative = self.take("-");
            let count = self.text.bytes().take_while(u8::is_ascii_digit).count();
            let mut n = self.text[..count]
                .parse::<i32>()
                .map_err(|_| Error::Syntax)?;
            self.text = &self.text[count..];
            if n > 12 {
                return Err(Error::Budget);
            }
            if negative {
                n = -n;
            }
            if !u.offset.is_zero() {
                return Err(Error::AffineCompound);
            }
            if u.scale.numer().bits().max(u.scale.denom().bits()) * u64::from(n.unsigned_abs())
                > 4096
            {
                return Err(Error::Budget);
            }
            for v in u.dim.values_mut() {
                *v *= q(n.into(), 1);
            }
            u.dim.retain(|_, v| !v.is_zero());
            u.scale = u.scale.pow(n);
        }
        if u.scale.numer().bits().max(u.scale.denom().bits()) > 4096 {
            return Err(Error::Budget);
        }
        Ok(u)
    }
}
fn parse(system: &str, text: &str) -> Result<Unit, Error> {
    let system = match system {
        "SI" | "MKS" | "MKSA" | "cgs_gauss" | "Natural system" => system,
        "natural" => "Natural system",
        _ => return Err(Error::UnsupportedSystem),
    };
    if text.len() > 192 {
        return Err(Error::Budget);
    }
    let mut p = Parser {
        text,
        system,
        fuel: 24,
    };
    let u = p.expr(0)?;
    if !p.text.trim().is_empty() {
        return Err(Error::Syntax);
    }
    Ok(u)
}

/// Convert a rational magnitude between explicitly named standard units.
pub fn convert_to(value: &Q, source: &str, target: &str, system: &str) -> Result<Q, Error> {
    let a = parse(system, source)?;
    let b = parse(system, target)?;
    if a.dim != b.dim {
        return Err(Error::DimensionMismatch);
    }
    Ok((value * a.scale + a.offset - b.offset) / b.scale)
}

/// Recompute dimension vectors and physical quantities independently of the
/// producer. Cross-check equality in the pinned system, not the output text.
pub fn check_conversion(
    value: &Q,
    source: &str,
    target: &str,
    system: &str,
    claim: &Q,
) -> Result<bool, Error> {
    let a = parse(system, source)?;
    let b = parse(system, target)?;
    if a.dim != b.dim {
        return Err(Error::DimensionMismatch);
    }
    Ok(claim * &b.scale + b.offset == value * &a.scale + a.offset)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unit_conversion_mutations() {
        let cases = [
            ("SI", "km/h", "m/s", q(5, 18)),
            ("SI", "cm^2", "m^2", q(1, 10000)),
            ("MKS", "N", "g*m/s^2", q(1000, 1)),
            ("MKSA", "A*s", "C", q(1, 1)),
            ("cgs_gauss", "T", "gauss", q(10000, 1)),
            ("natural", "eV", "meV", q(1000, 1)),
            ("SI", "μm", "m", q(1, 1000000)),
        ];
        for (system, from, to, factor) in cases {
            for n in 1..=16 {
                let value = q(n, 1);
                let expected = &value * &factor;
                assert_eq!(
                    convert_to(&value, from, to, system).unwrap(),
                    expected,
                    "{system}:{from}:{to}"
                );
                assert_eq!(
                    check_conversion(&value, from, to, system, &expected),
                    Ok(true)
                );
                assert_eq!(
                    check_conversion(&value, from, to, system, &(&expected + Q::one())),
                    Ok(false)
                );
                assert_eq!(
                    check_conversion(&value, from, to, system, &(-expected)),
                    Ok(false)
                );
                assert!(check_conversion(&value, from, "s^11", system, &Q::zero()).is_err());
            }
        }
        assert_eq!(convert_to(&q(68, 1), "degF", "degC", "SI"), Ok(q(20, 1)));
        assert_eq!(
            check_conversion(&q(68, 1), "degF", "degC", "SI", &q(340, 9)),
            Ok(false)
        );
        assert_eq!(
            convert_to(&Q::one(), "degF/m", "K/m", "SI"),
            Err(Error::AffineCompound)
        );
        let e: Q = "801088317/5000000000000000000000000000".parse().unwrap();
        assert_eq!(convert_to(&Q::one(), "eV", "J", "SI"), Ok(e));
        assert!(convert_to(&Q::one(), "gravitational_constant", "m^3/kg/s^2", "SI").is_err());
    }

    #[test]
    fn gaussian_potential_and_conductance_are_coherent() {
        let sys = "cgs_gauss";
        let one = Q::one();
        assert_eq!(
            convert_to(&one, "statvolt", "J/C", sys),
            Ok(q(149896229, 500000))
        );
        assert_eq!(convert_to(&one, "V", "J/C", sys), Ok(one.clone()));
        assert_eq!(
            check_conversion(&one, "V", "gauss", sys, &one),
            Err(Error::DimensionMismatch)
        );
        assert_eq!(convert_to(&one, "S", "1/ohm", sys), Ok(one));
    }
}
