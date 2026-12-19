//! The formula collection of `hyperexpand` (`add_formulae` of
//! `sympy/simplify/hyperexpand.py`): each `pFq` with a closed form, as a
//! basis `B`, a coefficient row `C` and the matrix `M` of `z*d/dz B = M*B`.
//!
//! Ported from SymPy 1.14, Copyright (c) SymPy Development Team,
//! BSD-3-Clause.
#[allow(unused_imports)]
use crate::prelude::*;

use crate::error::Result;
use crate::expr::{Expr, Func, Special};

use super::{Coll, Formula, HyperFn, Mat, Rep};
use crate::traverse::post_order;

/// `Context` methods of this module (an extension trait: inherent
/// methods cannot be added to the kernel's type from this crate).
pub trait HyperexpandFormulaeContextInternal {
    /// `add_formulae`: the collection, in SymPy's order.
    fn hx_collection(&self) -> Result<Coll>;
}

impl HyperexpandFormulaeContextInternal for crate::Context {
    fn hx_collection(&self) -> Result<Coll> {
        let a = self.dummy(Some("a"), &[], None)?;
        let b = self.dummy(Some("b"), &[], None)?;
        let c = self.dummy(Some("c"), &[], None)?;
        let z = self.dummy(Some("z"), &[], None)?;
        let syms = [a.clone(), b.clone(), c.clone()];
        let half = self.half();
        let one = self.one();
        let int = |v: i64| self.int(v);
        let rat = |p: i64, q: i64| self.div_(&self.int(p), &self.int(q));
        let mut fs: Vec<Formula> = Vec::new();
        let used = |f: &HyperFn| -> Vec<Expr> {
            syms.iter()
                .filter(|s| {
                    f.ap.iter()
                        .chain(&f.bq)
                        .any(|p| post_order(std::slice::from_ref(p)).contains(s))
                })
                .cloned()
                .collect()
        };
        let one_minus_z = self.sub_(&one, &z);
        let z_minus_1 = self.sub_(&z, &one);
        let add = |fs: &mut Vec<Formula>,
                   ap: Vec<Expr>,
                   bq: Vec<Expr>,
                   res: Option<Expr>|
         -> Result<()> {
            let func = self.hx_fn(ap, bq);
            let bcm = match res {
                Some(r) => Some(self.hx_basis(&func, &z, &r)?),
                None => None,
            };
            let symbols = used(&func);
            fs.push(Formula { func, symbols, bcm });
            Ok(())
        };
        let addb = |fs: &mut Vec<Formula>,
                    ap: Vec<Expr>,
                    bq: Vec<Expr>,
                    bcm: Option<(Vec<Expr>, Vec<Expr>, Mat)>| {
            let func = self.hx_fn(ap, bq);
            let symbols = used(&func);
            fs.push(Formula { func, symbols, bcm });
        };
        let div = |p: &Expr, q: &Expr| self.div_(p, q);
        let mul = |v: Vec<Expr>| self.mul_(v);
        // Shared pieces of the non-elementary formulas.
        let pi = self.special(Special::Pi);
        let iu = self.imaginary_unit();
        let pw = |b: &Expr, e: &Expr| self.pow_(b, e);
        let f1 = |f: Func, e: Expr| self.func_(f, vec![e]);
        let f2 = |f: Func, a: Expr, e: Expr| self.func_(f, vec![a, e]);
        let gm = |e: Expr| self.func_(Func::Gamma, vec![e]);
        let sub = |p: &Expr, q: &Expr| self.sub_(p, q);
        let plus = |p: &Expr, q: &Expr| self.add_(vec![p.clone(), q.clone()]);
        let zero = self.zero();
        let sqz = pw(&z, &half);
        let two_sqz = mul(vec![int(2), sqz.clone()]);
        let root4 = pw(&z, &rat(1, 4));
        let sqrt_pi = pw(&pi, &half);
        let mz = mul(vec![f1(Func::PolarLift, int(-1)), z.clone()]);
        let euler = self.special(Special::EulerGamma);
        // `Matrix([...]) * s`
        let scale = |s: &Expr, v: Vec<Expr>| -> Vec<Expr> {
            v.into_iter().map(|e| mul(vec![e, s.clone()])).collect()
        };
        // 0F0
        add(
            &mut fs,
            vec![],
            vec![],
            Some(self.func_(Func::Exp, vec![z.clone()])),
        )?;
        // 1F0
        add(
            &mut fs,
            vec![a.clone()],
            vec![],
            Some(self.hx_rep(Rep::Power1, vec![self.neg_(&a), z.clone()])?),
        )?;
        // 2F1
        {
            let a_h = self.sub_(&a, &half);
            let h_a = self.sub_(&half, &a);
            let bb = vec![
                self.hx_rep(Rep::Power2, vec![a.clone(), z.clone()])?,
                div(
                    &self.hx_rep(
                        Rep::Power2,
                        vec![self.add_(vec![a.clone(), half.clone()]), z.clone()],
                    )?,
                    &int(2),
                ),
            ];
            let m = vec![
                vec![
                    div(&mul(vec![a_h.clone(), z.clone()]), &one_minus_z),
                    div(&mul(vec![h_a.clone(), z.clone()]), &one_minus_z),
                ],
                vec![
                    div(&a, &one_minus_z),
                    div(&mul(vec![a.clone(), self.sub_(&z, &int(2))]), &one_minus_z),
                ],
            ];
            addb(
                &mut fs,
                vec![a.clone(), self.sub_(&a, &half)],
                vec![mul(vec![int(2), a.clone()])],
                Some((bb, vec![one.clone(), self.zero()], m)),
            );
        }
        addb(
            &mut fs,
            vec![one.clone(), one.clone()],
            vec![int(2)],
            Some((
                vec![self.hx_rep(Rep::Log1, vec![z.clone()])?, one.clone()],
                vec![div(&int(-1), &z), self.zero()],
                vec![
                    vec![self.zero(), div(&z, &z_minus_1)],
                    vec![self.zero(), self.zero()],
                ],
            )),
        );
        addb(
            &mut fs,
            vec![half.clone(), one.clone()],
            vec![rat(3, 2)],
            Some((
                vec![self.hx_rep(Rep::Atanh, vec![z.clone()])?, one.clone()],
                vec![one.clone(), self.zero()],
                vec![
                    vec![rat(-1, 2), div(&div(&one, &one_minus_z), &int(2))],
                    vec![self.zero(), self.zero()],
                ],
            )),
        );
        addb(
            &mut fs,
            vec![half.clone(), half.clone()],
            vec![rat(3, 2)],
            Some((
                vec![
                    self.hx_rep(Rep::Asin1, vec![z.clone()])?,
                    self.hx_rep(Rep::Power1, vec![rat(-1, 2), z.clone()])?,
                ],
                vec![one.clone(), self.zero()],
                vec![
                    vec![rat(-1, 2), half.clone()],
                    vec![self.zero(), div(&div(&z, &one_minus_z), &int(2))],
                ],
            )),
        );
        {
            let m2a1 = self.sub_(&mul(vec![int(-2), a.clone()]), &one);
            let t = div(
                &div(&mul(vec![z.clone(), m2a1.clone()]), &int(2)),
                &one_minus_z,
            );
            let t2 = self.sub_(&half, &div(&mul(vec![z.clone(), m2a1]), &one_minus_z));
            addb(
                &mut fs,
                vec![a.clone(), self.add_(vec![half.clone(), a.clone()])],
                vec![half.clone()],
                Some((
                    vec![
                        self.hx_rep(Rep::Sqrts1, vec![self.neg_(&a), z.clone()])?,
                        self.neg_(&self.hx_rep(
                            Rep::Sqrts2,
                            vec![self.sub_(&self.neg_(&a), &half), z.clone()],
                        )?),
                    ],
                    vec![one.clone(), self.zero()],
                    vec![vec![self.zero(), self.neg_(&a)], vec![t, t2]],
                )),
            );
        }
        addb(
            &mut fs,
            vec![a.clone(), self.neg_(&a)],
            vec![half.clone()],
            Some((
                vec![
                    self.hx_rep(Rep::Cosasin, vec![a.clone(), z.clone()])?,
                    self.hx_rep(Rep::Sinasin, vec![a.clone(), z.clone()])?,
                ],
                vec![one.clone(), self.zero()],
                vec![
                    vec![self.zero(), self.neg_(&a)],
                    vec![
                        div(&mul(vec![a.clone(), z.clone()]), &one_minus_z),
                        div(&div(&one, &one_minus_z), &int(2)),
                    ],
                ],
            )),
        );
        addb(
            &mut fs,
            vec![one.clone(), one.clone()],
            vec![rat(3, 2)],
            Some((
                vec![self.hx_rep(Rep::Asin2, vec![z.clone()])?, one.clone()],
                vec![one.clone(), self.zero()],
                vec![
                    vec![
                        div(&self.sub_(&z, &half), &one_minus_z),
                        div(&div(&one, &one_minus_z), &int(2)),
                    ],
                    vec![self.zero(), self.zero()],
                ],
            )),
        );
        // Complete elliptic integrals
        {
            let bb = vec![
                f1(Func::EllipticK, z.clone()),
                f1(Func::EllipticE, z.clone()),
            ];
            let m = vec![
                vec![
                    rat(-1, 2),
                    div(&int(-1), &sub(&mul(vec![int(2), z.clone()]), &int(2))),
                ],
                vec![rat(-1, 2), half.clone()],
            ];
            let two_pi = div(&int(2), &pi);
            addb(
                &mut fs,
                vec![half.clone(), half.clone()],
                vec![one.clone()],
                Some((bb.clone(), vec![two_pi.clone(), zero.clone()], m.clone())),
            );
            addb(
                &mut fs,
                vec![rat(-1, 2), half.clone()],
                vec![one.clone()],
                Some((bb, vec![zero.clone(), two_pi], m)),
            );
        }
        // 3F2
        addb(
            &mut fs,
            vec![rat(-1, 2), one.clone(), one.clone()],
            vec![half.clone(), int(2)],
            Some((
                vec![
                    mul(vec![z.clone(), self.hx_rep(Rep::Atanh, vec![z.clone()])?]),
                    self.hx_rep(Rep::Log1, vec![z.clone()])?,
                    one.clone(),
                ],
                vec![
                    rat(-2, 3),
                    div(&self.neg_(&one), &mul(vec![int(3), z.clone()])),
                    rat(2, 3),
                ],
                vec![
                    vec![
                        half.clone(),
                        self.zero(),
                        div(&div(&z, &one_minus_z), &int(2)),
                    ],
                    vec![self.zero(), self.zero(), div(&z, &z_minus_1)],
                    vec![self.zero(), self.zero(), self.zero()],
                ],
            )),
        );
        addb(
            &mut fs,
            vec![rat(-1, 2), one.clone(), one.clone()],
            vec![int(2), int(2)],
            Some((
                vec![
                    self.hx_rep(Rep::Power1, vec![half.clone(), z.clone()])?,
                    self.hx_rep(Rep::Log2, vec![z.clone()])?,
                    one.clone(),
                ],
                vec![
                    self.sub_(&rat(4, 9), &div(&int(16), &mul(vec![int(9), z.clone()]))),
                    div(&int(4), &mul(vec![int(3), z.clone()])),
                    div(&int(16), &mul(vec![int(9), z.clone()])),
                ],
                vec![
                    vec![div(&div(&z, &int(2)), &z_minus_1), self.zero(), self.zero()],
                    vec![
                        div(&one, &mul(vec![int(2), z_minus_1.clone()])),
                        self.zero(),
                        half.clone(),
                    ],
                    vec![self.zero(), self.zero(), self.zero()],
                ],
            )),
        );
        // 1F1 (lowergamma, besseli, erf)
        addb(
            &mut fs,
            vec![one.clone()],
            vec![b.clone()],
            Some((
                vec![
                    mul(vec![
                        pw(&z, &sub(&one, &b)),
                        f1(Func::Exp, z.clone()),
                        f2(Func::Lowergamma, sub(&b, &one), z.clone()),
                    ]),
                    one.clone(),
                ],
                vec![sub(&b, &one), zero.clone()],
                vec![
                    vec![plus(&sub(&one, &b), &z), one.clone()],
                    vec![zero.clone(), zero.clone()],
                ],
            )),
        );
        {
            // z**(1/2 - a)*exp(z/2)*besseli(a -+ 1/2, z/2)*gamma(a + 1/2)/4**(1/2 - a)
            let h_a = sub(&half, &a);
            let z2 = div(&z, &int(2));
            let common = |nu: Expr| {
                div(
                    &mul(vec![
                        pw(&z, &h_a),
                        f1(Func::Exp, z2.clone()),
                        f2(Func::Besseli, nu, z2.clone()),
                        gm(plus(&a, &half)),
                    ]),
                    &pw(&int(4), &h_a),
                )
            };
            addb(
                &mut fs,
                vec![a.clone()],
                vec![mul(vec![int(2), a.clone()])],
                Some((
                    vec![common(sub(&a, &half)), common(plus(&a, &half))],
                    vec![one.clone(), zero.clone()],
                    vec![
                        vec![z2.clone(), z2.clone()],
                        vec![z2.clone(), sub(&z2, &mul(vec![int(2), a.clone()]))],
                    ],
                )),
            );
        }
        addb(
            &mut fs,
            vec![a.clone()],
            vec![self.add_(vec![a.clone(), one.clone()])],
            Some((
                vec![
                    mul(vec![
                        pw(&mz, &self.neg_(&a)),
                        a.clone(),
                        f2(Func::Lowergamma, a.clone(), mz.clone()),
                    ]),
                    mul(vec![a.clone(), f1(Func::Exp, z.clone())]),
                ],
                vec![one.clone(), zero.clone()],
                vec![
                    vec![self.neg_(&a), one.clone()],
                    vec![zero.clone(), z.clone()],
                ],
            )),
        );
        // This one is redundant.
        add(
            &mut fs,
            vec![rat(-1, 2)],
            vec![half.clone()],
            Some(sub(
                &f1(Func::Exp, z.clone()),
                &mul(vec![
                    pw(&mul(vec![pi.clone(), z.clone()]), &half),
                    self.neg_(&iu),
                    f1(Func::Erf, mul(vec![iu.clone(), sqz.clone()])),
                ]),
            )),
        )?;
        // 1F2 (fresnel)
        // fresnel argument 2*root(z, 4)*exp(I*pi/4)/sqrt(pi)
        let e_pi4 = f1(Func::Exp, div(&mul(vec![iu.clone(), pi.clone()]), &int(4)));
        let e_mpi4 = f1(
            Func::Exp,
            div(&mul(vec![int(-1), iu.clone(), pi.clone()]), &int(4)),
        );
        let fres = div(&mul(vec![int(2), root4.clone(), e_pi4.clone()]), &sqrt_pi);
        let sinh2 = f1(Func::Sinh, two_sqz.clone());
        let cosh2 = f1(Func::Cosh, two_sqz.clone());
        {
            let fs_ = f1(Func::Fresnels, fres.clone());
            let fc_ = f1(Func::Fresnelc, fres.clone());
            let b0 = div(
                &mul(vec![
                    sqrt_pi.clone(),
                    plus(
                        &mul(vec![iu.clone(), sinh2.clone(), fs_.clone()]),
                        &mul(vec![cosh2.clone(), fc_.clone()]),
                    ),
                    e_mpi4.clone(),
                ]),
                &mul(vec![int(2), root4.clone()]),
            );
            let b1 = div(
                &mul(vec![
                    sqrt_pi.clone(),
                    root4.clone(),
                    plus(
                        &mul(vec![sinh2.clone(), fc_]),
                        &mul(vec![iu.clone(), cosh2.clone(), fs_]),
                    ),
                    e_mpi4.clone(),
                ]),
                &int(2),
            );
            addb(
                &mut fs,
                vec![one.clone()],
                vec![rat(3, 4), rat(5, 4)],
                Some((
                    vec![b0, b1, one.clone()],
                    vec![one.clone(), zero.clone(), zero.clone()],
                    vec![
                        vec![rat(-1, 4), one.clone(), rat(1, 4)],
                        vec![z.clone(), rat(1, 4), zero.clone()],
                        vec![zero.clone(), zero.clone(), zero.clone()],
                    ],
                )),
            );
        }
        // 2F2 (erf, lowergamma, Ei)
        {
            let k = div(&a, &sub(&mul(vec![int(2), a.clone()]), &one));
            addb(
                &mut fs,
                vec![half.clone(), a.clone()],
                vec![rat(3, 2), self.add_(vec![a.clone(), one.clone()])],
                Some((
                    vec![
                        mul(vec![
                            k.clone(),
                            self.neg_(&iu),
                            pw(&div(&pi, &z), &half),
                            f1(Func::Erf, mul(vec![iu.clone(), sqz.clone()])),
                        ]),
                        mul(vec![
                            k.clone(),
                            pw(&mz, &self.neg_(&a)),
                            f2(Func::Lowergamma, a.clone(), mz.clone()),
                        ]),
                        mul(vec![k, f1(Func::Exp, z.clone())]),
                    ],
                    vec![one.clone(), int(-1), zero.clone()],
                    vec![
                        vec![rat(-1, 2), zero.clone(), one.clone()],
                        vec![zero.clone(), self.neg_(&a), one.clone()],
                        vec![zero.clone(), zero.clone(), z.clone()],
                    ],
                )),
            );
        }
        // A basis of four functions instead of three, with EulerGamma in
        // a slot of its own, as SymPy has it.
        addb(
            &mut fs,
            vec![one.clone(), one.clone()],
            vec![int(2), int(2)],
            Some((
                vec![
                    sub(&f1(Func::Ei, z.clone()), &f1(Func::Log, z.clone())),
                    f1(Func::Exp, z.clone()),
                    one.clone(),
                    euler.clone(),
                ],
                vec![div(&one, &z), zero.clone(), zero.clone(), div(&int(-1), &z)],
                vec![
                    vec![zero.clone(), one.clone(), int(-1), zero.clone()],
                    vec![zero.clone(), z.clone(), zero.clone(), zero.clone()],
                    vec![zero.clone(); 4],
                    vec![zero.clone(); 4],
                ],
            )),
        );
        // 0F1
        {
            let sz = self.pow_(&z, &half);
            let cosh = self.func_(Func::Cosh, vec![mul(vec![int(2), sz])]);
            add(&mut fs, vec![], vec![half.clone()], Some(cosh))?;
        }
        {
            let besseli2 = |nu: Expr| f2(Func::Besseli, nu, two_sqz.clone());
            addb(
                &mut fs,
                vec![],
                vec![b.clone()],
                Some((
                    vec![
                        mul(vec![
                            gm(b.clone()),
                            pw(&z, &div(&sub(&one, &b), &int(2))),
                            besseli2(sub(&b, &one)),
                        ]),
                        mul(vec![
                            gm(b.clone()),
                            pw(&z, &sub(&one, &div(&b, &int(2)))),
                            besseli2(b.clone()),
                        ]),
                    ],
                    vec![one.clone(), zero.clone()],
                    vec![
                        vec![zero.clone(), one.clone()],
                        vec![z.clone(), sub(&one, &b)],
                    ],
                )),
            );
        }
        // 0F3 (bessel)
        {
            let x = mul(vec![int(4), root4.clone()]);
            let fp = |nu: Expr| {
                plus(
                    &f2(Func::Besseli, nu.clone(), x.clone()),
                    &f2(Func::Besselj, nu, x.clone()),
                )
            };
            let fm = |nu: Expr| {
                sub(
                    &f2(Func::Besseli, nu.clone(), x.clone()),
                    &f2(Func::Besselj, nu, x.clone()),
                )
            };
            let a2 = mul(vec![int(2), a.clone()]);
            let a2m1 = sub(&a2, &one);
            let s = mul(vec![
                pw(&int(2), &self.neg_(&a2)),
                gm(a2.clone()),
                pw(&z, &div(&sub(&one, &a2), &int(4))),
            ]);
            let bb = scale(
                &s,
                vec![
                    fp(a2m1.clone()),
                    mul(vec![fm(a2.clone()), root4.clone()]),
                    mul(vec![fm(a2m1), sqz.clone()]),
                    mul(vec![fp(a2.clone()), pw(&z, &rat(3, 4))]),
                ],
            );
            addb(
                &mut fs,
                vec![],
                vec![
                    half.clone(),
                    a.clone(),
                    self.add_(vec![a.clone(), half.clone()]),
                ],
                Some((
                    bb,
                    vec![one.clone(), zero.clone(), zero.clone(), zero.clone()],
                    vec![
                        vec![zero.clone(), one.clone(), zero.clone(), zero.clone()],
                        vec![zero.clone(), sub(&half, &a), one.clone(), zero.clone()],
                        vec![zero.clone(), zero.clone(), half.clone(), one.clone()],
                        vec![z.clone(), zero.clone(), zero.clone(), sub(&one, &a)],
                    ],
                )),
            );
        }
        {
            let x = mul(vec![
                int(2),
                pw(&mul(vec![int(4), z.clone()]), &rat(1, 4)),
                f1(
                    Func::ExpPolar,
                    div(&mul(vec![iu.clone(), pi.clone()]), &int(4)),
                ),
            ]);
            let a2 = mul(vec![int(2), a.clone()]);
            let a2m1 = sub(&a2, &one);
            let bj = |nu: &Expr| f2(Func::Besselj, nu.clone(), x.clone());
            let bi = |nu: &Expr| f2(Func::Besseli, nu.clone(), x.clone());
            let s = mul(vec![
                pw(&mul(vec![int(2), pw(&mz, &half)]), &sub(&one, &a2)),
                pw(&gm(a2.clone()), &int(2)),
            ]);
            let bb = scale(
                &s,
                vec![
                    mul(vec![bj(&a2m1), bi(&a2m1)]),
                    mul(vec![
                        x.clone(),
                        sub(
                            &mul(vec![bi(&a2), bj(&a2m1)]),
                            &mul(vec![bi(&a2m1), bj(&a2)]),
                        ),
                    ]),
                    mul(vec![pw(&x, &int(2)), bi(&a2), bj(&a2)]),
                    mul(vec![
                        pw(&x, &int(3)),
                        plus(
                            &mul(vec![bi(&a2), bj(&a2m1)]),
                            &mul(vec![bi(&a2m1), bj(&a2)]),
                        ),
                    ]),
                ],
            );
            addb(
                &mut fs,
                vec![],
                vec![
                    a.clone(),
                    self.add_(vec![a.clone(), half.clone()]),
                    mul(vec![int(2), a.clone()]),
                ],
                Some((
                    bb,
                    vec![one.clone(), zero.clone(), zero.clone(), zero.clone()],
                    vec![
                        vec![zero.clone(), rat(1, 4), zero.clone(), zero.clone()],
                        vec![
                            zero.clone(),
                            div(&sub(&one, &a2), &int(2)),
                            rat(-1, 2),
                            zero.clone(),
                        ],
                        vec![zero.clone(), zero.clone(), sub(&one, &a2), rat(1, 4)],
                        vec![
                            mul(vec![int(-32), z.clone()]),
                            zero.clone(),
                            zero.clone(),
                            sub(&one, &a),
                        ],
                    ],
                )),
            );
        }
        // 1F2 (bessel, Shi)
        {
            let bi = |nu: Expr| f2(Func::Besseli, nu, sqz.clone());
            let a_h = sub(&a, &half);
            let a_3h = sub(&a, &rat(3, 2));
            addb(
                &mut fs,
                vec![a.clone()],
                vec![self.sub_(&a, &half), mul(vec![int(2), a.clone()])],
                Some((
                    vec![
                        mul(vec![pw(&z, &sub(&half, &a)), pw(&bi(a_h.clone()), &int(2))]),
                        mul(vec![
                            pw(&z, &sub(&one, &a)),
                            bi(a_h.clone()),
                            bi(a_3h.clone()),
                        ]),
                        mul(vec![pw(&z, &sub(&rat(3, 2), &a)), pw(&bi(a_3h), &int(2))]),
                    ],
                    vec![
                        div(
                            &self.neg_(&pw(&gm(plus(&a, &half)), &int(2))),
                            &pw(&int(4), &sub(&half, &a)),
                        ),
                        div(
                            &mul(vec![int(2), gm(a_h.clone()), gm(plus(&a, &half))]),
                            &pw(&int(4), &sub(&one, &a)),
                        ),
                        zero.clone(),
                    ],
                    vec![
                        vec![
                            sub(&one, &mul(vec![int(2), a.clone()])),
                            one.clone(),
                            zero.clone(),
                        ],
                        vec![div(&z, &int(2)), sub(&half, &a), half.clone()],
                        vec![zero.clone(), z.clone(), zero.clone()],
                    ],
                )),
            );
        }
        {
            let bi = |nu: Expr| f2(Func::Besseli, nu, sqz.clone());
            let s = div(
                &mul(vec![pi.clone(), sub(&one, &b)]),
                &f1(Func::Sin, mul(vec![pi.clone(), b.clone()])),
            );
            let bb = scale(
                &s,
                vec![
                    mul(vec![bi(sub(&one, &b)), bi(sub(&b, &one))]),
                    mul(vec![
                        sqz.clone(),
                        plus(
                            &mul(vec![bi(self.neg_(&b)), bi(sub(&b, &one))]),
                            &mul(vec![bi(sub(&one, &b)), bi(b.clone())]),
                        ),
                    ]),
                    mul(vec![bi(self.neg_(&b)), bi(b.clone())]),
                ],
            );
            addb(
                &mut fs,
                vec![half.clone()],
                vec![b.clone(), self.sub_(&int(2), &b)],
                Some((
                    bb,
                    vec![one.clone(), zero.clone(), zero.clone()],
                    vec![
                        vec![sub(&b, &one), half.clone(), zero.clone()],
                        vec![z.clone(), zero.clone(), z.clone()],
                        vec![zero.clone(), half.clone(), self.neg_(&b)],
                    ],
                )),
            );
        }
        {
            // Shi(2*sqrt(z))/2/sqrt(z), sinh(2*sqrt(z))/2/sqrt(z), cosh(2*sqrt(z))
            let over = |e: Expr| div(&div(&e, &int(2)), &sqz);
            let bb = vec![
                over(f1(Func::Shi, two_sqz.clone())),
                over(sinh2.clone()),
                cosh2.clone(),
            ];
            let m = vec![
                vec![rat(-1, 2), half.clone(), zero.clone()],
                vec![zero.clone(), rat(-1, 2), half.clone()],
                vec![zero.clone(), mul(vec![int(2), z.clone()]), zero.clone()],
            ];
            addb(
                &mut fs,
                vec![half.clone()],
                vec![rat(3, 2), rat(3, 2)],
                Some((bb, vec![one.clone(), zero.clone(), zero.clone()], m)),
            );
        }
        // FresnelS
        {
            let arg = div(&mul(vec![e_pi4.clone(), root4.clone(), int(2)]), &sqrt_pi);
            addb(
                &mut fs,
                vec![rat(3, 4)],
                vec![rat(3, 2), rat(7, 4)],
                Some((
                    vec![
                        div(
                            &f1(Func::Fresnels, arg.clone()),
                            &mul(vec![pi.clone(), pw(&arg, &int(3))]),
                        ),
                        div(&sinh2, &sqz),
                        cosh2.clone(),
                    ],
                    vec![int(6), zero.clone(), zero.clone()],
                    vec![
                        vec![rat(-3, 4), rat(1, 16), zero.clone()],
                        vec![zero.clone(), rat(-1, 2), one.clone()],
                        vec![zero.clone(), z.clone(), zero.clone()],
                    ],
                )),
            );
        }
        // FresnelC
        addb(
            &mut fs,
            vec![rat(1, 4)],
            vec![half.clone(), rat(5, 4)],
            Some((
                vec![
                    div(
                        &mul(vec![
                            sqrt_pi.clone(),
                            e_mpi4.clone(),
                            f1(Func::Fresnelc, fres.clone()),
                        ]),
                        &mul(vec![int(2), root4.clone()]),
                    ),
                    cosh2.clone(),
                    mul(vec![sinh2.clone(), sqz.clone()]),
                ],
                vec![one.clone(), zero.clone(), zero.clone()],
                vec![
                    vec![rat(-1, 4), rat(1, 4), zero.clone()],
                    vec![zero.clone(), zero.clone(), one.clone()],
                    vec![zero.clone(), z.clone(), half.clone()],
                ],
            )),
        );
        // 2F3 (bessel, Chi)
        {
            let bi = |nu: Expr| f2(Func::Besseli, nu, sqz.clone());
            let a2 = mul(vec![int(2), a.clone()]);
            let a2b = sub(&a2, &b);
            let a2b1 = plus(&a2b, &one);
            let s = mul(vec![
                gm(b.clone()),
                gm(a2b1.clone()),
                pw(&div(&sqz, &int(2)), &sub(&one, &a2)),
            ]);
            let bb = scale(
                &s,
                vec![
                    mul(vec![bi(sub(&b, &one)), bi(a2b.clone())]),
                    mul(vec![sqz.clone(), bi(b.clone()), bi(a2b.clone())]),
                    mul(vec![sqz.clone(), bi(sub(&b, &one)), bi(a2b1.clone())]),
                    mul(vec![bi(b.clone()), bi(a2b1.clone())]),
                ],
            );
            let z2 = div(&z, &int(2));
            addb(
                &mut fs,
                vec![a.clone(), self.add_(vec![a.clone(), half.clone()])],
                vec![
                    mul(vec![int(2), a.clone()]),
                    b.clone(),
                    self.add_(vec![
                        self.sub_(&mul(vec![int(2), a.clone()]), &b),
                        one.clone(),
                    ]),
                ],
                Some((
                    bb,
                    vec![one.clone(), zero.clone(), zero.clone(), zero.clone()],
                    vec![
                        vec![zero.clone(), half.clone(), half.clone(), zero.clone()],
                        vec![z2.clone(), sub(&one, &b), zero.clone(), z2.clone()],
                        vec![z2.clone(), zero.clone(), sub(&b, &a2), z2.clone()],
                        vec![zero.clone(), half.clone(), half.clone(), self.neg_(&a2)],
                    ],
                )),
            );
        }
        addb(
            &mut fs,
            vec![one.clone(), one.clone()],
            vec![int(2), int(2), rat(3, 2)],
            Some((
                vec![
                    sub(
                        &f1(Func::Chi, two_sqz.clone()),
                        &f1(Func::Log, two_sqz.clone()),
                    ),
                    cosh2.clone(),
                    mul(vec![sqz.clone(), sinh2.clone()]),
                    one.clone(),
                    euler.clone(),
                ],
                vec![
                    div(&one, &z),
                    zero.clone(),
                    zero.clone(),
                    zero.clone(),
                    div(&int(-1), &z),
                ],
                vec![
                    vec![
                        zero.clone(),
                        half.clone(),
                        zero.clone(),
                        rat(-1, 2),
                        zero.clone(),
                    ],
                    vec![
                        zero.clone(),
                        zero.clone(),
                        one.clone(),
                        zero.clone(),
                        zero.clone(),
                    ],
                    vec![
                        zero.clone(),
                        z.clone(),
                        half.clone(),
                        zero.clone(),
                        zero.clone(),
                    ],
                    vec![zero.clone(); 5],
                    vec![zero.clone(); 5],
                ],
            )),
        );
        // 3F3 (expint)
        {
            let mzz = self.neg_(&z);
            let d = sub(&plus(&pw(&a, &int(2)), &one), &mul(vec![int(2), a.clone()]));
            addb(
                &mut fs,
                vec![one.clone(), one.clone(), a.clone()],
                vec![int(2), int(2), self.add_(vec![a.clone(), one.clone()])],
                Some((
                    vec![
                        div(
                            &mul(vec![
                                a.clone(),
                                self.add_(vec![
                                    f1(Func::Log, mzz.clone()),
                                    f2(Func::Expint, one.clone(), mzz.clone()),
                                    euler.clone(),
                                ]),
                            ]),
                            &mul(vec![z.clone(), d.clone()]),
                        ),
                        div(
                            &mul(vec![
                                a.clone(),
                                pw(&mzz, &self.neg_(&a)),
                                sub(
                                    &gm(a.clone()),
                                    &f2(Func::Uppergamma, a.clone(), mzz.clone()),
                                ),
                            ]),
                            &pw(&sub(&a, &one), &int(2)),
                        ),
                        div(&mul(vec![a.clone(), f1(Func::Exp, z.clone())]), &d),
                        div(&a, &mul(vec![z.clone(), d.clone()])),
                    ],
                    vec![sub(&one, &a), one.clone(), div(&int(-1), &z), one.clone()],
                    vec![
                        vec![int(-1), zero.clone(), div(&int(-1), &z), one.clone()],
                        vec![zero.clone(), self.neg_(&a), one.clone(), zero.clone()],
                        vec![zero.clone(), zero.clone(), z.clone(), zero.clone()],
                        vec![zero.clone(), zero.clone(), zero.clone(), int(-1)],
                    ],
                )),
            );
        }
        let _ = c;
        Ok(Coll {
            a,
            b,
            z,
            formulas: fs,
        })
    }
}
