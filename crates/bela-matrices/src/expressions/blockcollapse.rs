//! `block_collapse`: evaluate the sums, products, powers, transposes and
//! inverses of block matrices block by block (`blockmatrix.py`'s
//! `bc_*` rules), and the block algebra they use (`_blockadd`,
//! `_blockmul`, `schur`).

use super::blockmatrix::{block_sizes, blocks, diag, is_block};
use super::matadd::unpack;
use super::ops::{Op, binary, mul};
use super::special::is_identity;
use super::{MatClass, class, is, raw, shape};
use crate::error::{Error, Result};
use crate::expr::{Context, Expr};
use crate::matrix_data::Matrix;
use crate::matrix_node as immutable;

thread_local! {
    /// The global assumptions of the `block_collapse` in progress, for
    /// its `ask(Q.invertible(...))`.
    static GLOBAL: std::cell::RefCell<Vec<Expr>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Whether no `bc_matadd`-style scope is open (see `crate::par`).
pub(crate) fn at_default() -> bool {
    GLOBAL.with(|g| g.borrow().is_empty())
}

/// `ask(Q.invertible(x))` under the global assumptions.
pub(crate) fn invertible(x: &Expr) -> Option<bool> {
    let ctx = x.context();
    let q = ctx.q(crate::predicate::Pred::Invertible, std::slice::from_ref(x));
    let t = ctx.boolean(true);
    GLOBAL.with(|g| {
        let g = g.borrow();
        crate::ext::ask::ask(&ctx, &q, &t, &g, &g).ok().flatten()
    })
}

/// Run `f` with `global` as the global assumptions of the asks it makes.
pub fn with_global<T>(global: &[Expr], f: impl FnOnce() -> T) -> T {
    crate::install();
    let mut old = Some(GLOBAL.with(|g| std::mem::replace(&mut *g.borrow_mut(), global.to_vec())));
    let _scope = crate::unwind::OnDrop(|| {
        if let Some(old) = old.take() {
            GLOBAL.with(|g| *g.borrow_mut() = old);
        }
    });
    f()
}

fn op(o: Op, a: &Expr, b: &Expr) -> Result<Expr> {
    binary(o, a, b)?.ok_or_else(|| Error::Type("unsupported operand type(s)".into()))
}

fn add(a: &Expr, b: &Expr) -> Result<Expr> {
    op(Op::Add, a, b)
}

/// `BlockMatrix(matrix of blocks)`, unchecked.
fn block(ctx: &Context, m: &Matrix) -> Expr {
    raw(
        ctx,
        MatClass::BlockMatrix,
        vec![immutable::from_matrix(ctx, m)],
    )
}

/// `structurally_equal`.
fn structurally_equal(a: &Expr, b: &Expr) -> Result<bool> {
    if !is_block(b) {
        return Ok(false);
    }
    let (ba, bb) = (blocks(a)?, blocks(b)?);
    Ok(shape(a)? == shape(b)?
        && (ba.rows, ba.cols) == (bb.rows, bb.cols)
        && block_sizes(a)? == block_sizes(b)?)
}

/// `A._blockadd(B)`.
pub fn blockadd(a: &Expr, b: &Expr) -> Result<Expr> {
    let ctx = a.context();
    if is(a, MatClass::BlockDiagMatrix) && is(b, MatClass::BlockDiagMatrix) {
        let (sa, sb) = (block_sizes(a)?, block_sizes(b)?);
        if a.args().len() == b.args().len() && sa == sb {
            let args = a
                .args()
                .iter()
                .zip(b.args())
                .map(|(x, y)| add(x, y))
                .collect::<Result<Vec<_>>>()?;
            return diag(&ctx, args);
        }
    }
    if is_block(b) && structurally_equal(a, b)? {
        let (ba, bb) = (blocks(a)?, blocks(b)?);
        let data = ba
            .data
            .iter()
            .zip(&bb.data)
            .map(|(x, y)| add(x, y))
            .collect::<Result<Vec<_>>>()?;
        return Ok(block(&ctx, &Matrix::new(ba.rows, ba.cols, data)));
    }
    add(a, b)
}

/// `A._blockmul(B)`.
pub fn blockmul(a: &Expr, b: &Expr) -> Result<Expr> {
    let ctx = a.context();
    let (_, acols) = block_sizes(a)?;
    if is(a, MatClass::BlockDiagMatrix) && is(b, MatClass::BlockDiagMatrix) {
        let (brows, _) = block_sizes(b)?;
        if acols == brows {
            let args = a
                .args()
                .iter()
                .zip(b.args())
                .map(|(x, y)| mul(x, y))
                .collect::<Result<Vec<_>>>()?;
            return diag(&ctx, args);
        }
    }
    if is_block(b) && acols == block_sizes(b)?.0 {
        let (ba, bb) = (blocks(a)?, blocks(b)?);
        let mut data = Vec::with_capacity(ba.rows * bb.cols);
        for i in 0..ba.rows {
            for j in 0..bb.cols {
                let mut terms = Vec::with_capacity(ba.cols);
                for k in 0..ba.cols {
                    terms.push(mul(ba.get(i, k), bb.get(k, j))?);
                }
                data.push(ctx.add_(terms));
            }
        }
        return Ok(block(&ctx, &Matrix::new(ba.rows, bb.cols, data)));
    }
    mul(a, b)
}

/// `B.schur(mat)`: the Schur complement of the block `mat` of a 2x2 block
/// matrix.
pub fn schur(e: &Expr, which: &str, generalized: bool) -> Result<Expr> {
    let b = blocks(e)?;
    if (b.rows, b.cols) != (2, 2) {
        return Err(Error::Shape(
            "Schur Complement can only be calculated for 2x2 block matrices".into(),
        ));
    }
    let (a, bb, c, d) = (b.get(0, 0), b.get(0, 1), b.get(1, 0), b.get(1, 1));
    let m = match which {
        "A" => a,
        "B" => bb,
        "C" => c,
        "D" => d,
        _ => return Err(Error::Key(which.into())),
    };
    let inv = (|| -> Result<Expr> {
        if generalized {
            let t = super::doit::transpose(m)?;
            let p = super::doit::inverse(&mul(&t, m)?)?;
            mul(&p, &t)
        } else {
            super::doit::inverse(m)
        }
    })();
    let inv = match inv {
        Err(Error::NonInvertible(_)) => {
            return Err(Error::NonInvertible(
                "The given matrix is not invertible. Please set generalized=True             to compute the generalized Schur Complement which uses Moore-Penrose Inverse".into(),
            ));
        }
        r => r?,
    };
    let (x, y, z, w) = match which {
        "A" => (d, c, bb, &inv),
        "B" => (c, d, a, &inv),
        "C" => (bb, a, d, &inv),
        _ => (a, bb, c, &inv),
    };
    // x - y*inv*z
    let prod = mul(&mul(y, w)?, z)?;
    op(Op::Sub, x, &prod)
}

/// `LDUdecomposition`, `UDLdecomposition` and `LUdecomposition` of a 2x2
/// block matrix.
pub fn decomposition(e: &Expr, kind: &str) -> Result<Vec<Expr>> {
    let ctx = e.context();
    let b = blocks(e)?;
    let name = match kind {
        "LDU" => "Block LDU decomposition",
        "UDL" => "Block UDL decomposition",
        _ => "Block LU decomposition",
    };
    if (b.rows, b.cols) != (2, 2) {
        return Err(Error::Shape(format!(
            "{name} is supported only for 2x2 block matrices"
        )));
    }
    let (a, bb, c, d) = (
        b.get(0, 0).clone(),
        b.get(0, 1).clone(),
        b.get(1, 0).clone(),
        b.get(1, 1).clone(),
    );
    let singular = |which: &str| {
        Error::NonInvertible(format!(
            "{name} cannot be calculated when                    \"{which}\" is singular"
        ))
    };
    let inv = |m: &Expr, which: &str| match super::doit::inverse(m) {
        Err(Error::NonInvertible(_)) => Err(singular(which)),
        r => r,
    };
    let (bshape0, bshape1) = shape(&bb)?;
    let z = super::special::zero(&ctx, &bshape0, &bshape1)?;
    let zt = super::doit::transpose(&z)?;
    let bm = |rows: Vec<Vec<Expr>>| super::blockmatrix::new(&ctx, rows);
    match kind {
        "LDU" => {
            let ai = inv(&a, "A")?;
            let ip = super::special::identity(&ctx, &bshape0)?;
            let iq = super::special::identity(&ctx, &bshape1)?;
            let l = bm(vec![
                vec![ip.clone(), z.clone()],
                vec![mul(&c, &ai)?, iq.clone()],
            ])?;
            let dd = diag(&ctx, vec![a.clone(), schur(e, "A", false)?])?;
            let u = bm(vec![vec![ip, mul(&ai, &bb)?], vec![zt, iq]])?;
            Ok(vec![l, dd, u])
        }
        "UDL" => {
            let di = inv(&d, "D")?;
            let ip = super::special::identity(&ctx, &shape(&a)?.0)?;
            let iq = super::special::identity(&ctx, &bshape1)?;
            let u = bm(vec![vec![ip.clone(), mul(&bb, &di)?], vec![zt, iq.clone()]])?;
            let dd = diag(&ctx, vec![schur(e, "D", false)?, d.clone()])?;
            let l = bm(vec![vec![ip, z], vec![mul(&di, &c)?, iq]])?;
            Ok(vec![u, dd, l])
        }
        _ => {
            let half = ctx.rat(1.into(), 2.into());
            let a = op(Op::Pow, &a, &half)?;
            let ai = inv(&a, "A")?;
            let q = op(Op::Pow, &schur(e, "A", false)?, &half)?;
            let l = bm(vec![vec![a.clone(), z], vec![mul(&c, &ai)?, q.clone()]])?;
            let u = bm(vec![vec![a, mul(&ai, &bb)?], vec![zt, q]])?;
            Ok(vec![l, u])
        }
    }
}

/// Whether `e` has a block matrix in it (`expr.has(BlockMatrix)`).
fn has_block(e: &Expr) -> bool {
    crate::traverse::post_order(std::slice::from_ref(e))
        .iter()
        .any(is_block)
}

fn bc_unpack(e: &Expr) -> Result<Expr> {
    // `expr.blockshape`: only a BlockMatrix has it.
    if !is_block(e) {
        return Err(crate::Error::Attribute(format!(
            "'{}' object has no attribute 'blockshape'",
            crate::order::class_name(e)
        )));
    }
    let b = blocks(e)?;
    if (b.rows, b.cols) == (1, 1) {
        return Ok(b.get(0, 0).clone());
    }
    Ok(e.clone())
}

/// `deblock`: a block matrix of block matrices, flattened.
fn deblock(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let b = blocks(e)?;
    if !b.data.iter().any(has_block) {
        return Ok(e.clone());
    }
    let wrap = |x: &Expr| -> Result<Matrix> {
        if is_block(x) {
            blocks(x)
        } else {
            Ok(Matrix::new(1, 1, vec![x.clone()]))
        }
    };
    let mut rows: Vec<Vec<Expr>> = Vec::new();
    for i in 0..b.rows {
        let parts = (0..b.cols)
            .map(|j| wrap(b.get(i, j)))
            .collect::<Result<Vec<_>>>()?;
        let n = parts[0].rows;
        if parts.iter().any(|p| p.rows != n) {
            return Ok(e.clone());
        }
        for r in 0..n {
            rows.push(parts.iter().flat_map(|p| p.row(r).to_vec()).collect());
        }
    }
    let cols = rows.first().map_or(0, Vec::len);
    if rows.iter().any(|r| r.len() != cols) {
        return Ok(e.clone());
    }
    let n = rows.len();
    Ok(block(
        &ctx,
        &Matrix::new(n, cols, rows.into_iter().flatten().collect()),
    ))
}

fn bc_matadd(e: &Expr) -> Result<Expr> {
    let (blocks_, nonblocks): (Vec<Expr>, Vec<Expr>) = e.args().iter().cloned().partition(is_block);
    if blocks_.is_empty() {
        return Ok(e.clone());
    }
    let mut acc = blocks_[0].clone();
    for b in &blocks_[1..] {
        acc = if is_block(&acc) {
            blockadd(&acc, b)?
        } else {
            add(&acc, b)?
        };
    }
    if nonblocks.is_empty() {
        return Ok(acc);
    }
    add(&super::matadd::new(&e.context(), nonblocks, true)?, &acc)
}

fn bc_block_plus_ident(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let idents = e
        .args()
        .iter()
        .filter(|a| is_identity(a) == Some(true))
        .count();
    if idents == 0 {
        return Ok(e.clone());
    }
    let blocks_: Vec<Expr> = e.args().iter().filter(|a| is_block(a)).cloned().collect();
    if blocks_.is_empty() {
        return Ok(e.clone());
    }
    for b in &blocks_ {
        if !structurally_equal(&blocks_[0], b)? {
            return Ok(e.clone());
        }
    }
    let (rows, cols) = block_sizes(&blocks_[0])?;
    if rows != cols {
        return Ok(e.clone());
    }
    let ids = rows
        .iter()
        .map(|k| super::special::identity(&ctx, k))
        .collect::<Result<Vec<_>>>()?;
    let block_id = mul(&diag(&ctx, ids)?, &ctx.int(idents as i64))?;
    let rest = e
        .args()
        .iter()
        .filter(|a| is_identity(a) != Some(true) && !is_block(a))
        .cloned();
    let args: Vec<Expr> = std::iter::once(block_id)
        .chain(blocks_)
        .chain(rest)
        .collect();
    super::doit::doit(&super::matadd::new(&ctx, args, true)?, true)
}

fn bc_dist(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (factor, mat) = super::matadd::as_coeff_mmul(e)?;
    if factor.is_one() {
        return Ok(e.clone());
    }
    let unpacked = unpack(&mat);
    if is(&unpacked, MatClass::BlockDiagMatrix) {
        let args = unpacked
            .args()
            .iter()
            .map(|m| mul(&factor, m))
            .collect::<Result<Vec<_>>>()?;
        return diag(&ctx, args);
    }
    if is(&unpacked, MatClass::BlockMatrix) {
        let b = blocks(&unpacked)?;
        let data = b
            .data
            .iter()
            .map(|m| mul(&factor, m))
            .collect::<Result<Vec<_>>>()?;
        return Ok(block(&ctx, &Matrix::new(b.rows, b.cols, data)));
    }
    Ok(e.clone())
}

fn bc_matmul(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let (factor, mut mats) = if is(e, MatClass::MatPow) {
        match super::as_int(&e.args()[1]) {
            Some(k) if k > 0 => (ctx.one(), vec![e.args()[0].clone(); k as usize]),
            _ => return Ok(e.clone()),
        }
    } else {
        super::matmul::as_coeff_matrices(e)?
    };
    let wrap = |x: &Expr| block(&ctx, &Matrix::new(1, 1, vec![x.clone()]));
    let mut i = 0;
    while i + 1 < mats.len() {
        let (a, b) = (mats[i].clone(), mats[i + 1].clone());
        let merged = match (is_block(&a), is_block(&b)) {
            (true, true) => blockmul(&a, &b)?,
            (true, false) => blockmul(&a, &wrap(&b))?,
            (false, true) => blockmul(&wrap(&a), &b)?,
            (false, false) => {
                i += 1;
                continue;
            }
        };
        mats[i] = merged;
        mats.remove(i + 1);
    }
    let mut args = vec![factor];
    args.extend(mats);
    super::doit::doit(&super::matmul::new(&ctx, args, true)?, true)
}

fn bc_transpose(e: &Expr) -> Result<Expr> {
    let collapsed = block_collapse(&e.args()[0])?;
    Ok(super::doit::eval_transpose(&collapsed)?
        .unwrap_or_else(|| super::transpose::transpose(&e.context(), &collapsed)))
}

fn bc_inverse(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let arg = &e.args()[0];
    if is(arg, MatClass::BlockDiagMatrix) {
        // `expr.inverse()`: an Inverse's inverse is its argument.
        return Ok(arg.clone());
    }
    let one = blockinverse_1x1(e)?;
    if one != *e {
        return Ok(one);
    }
    let re = reblock_2x2(arg)?;
    blockinverse_2x2(&super::matpow::inverse(&ctx, &re, None)?)
}

/// `_choose_2x2_inversion_formula`: without facts about invertibility, the
/// first block not known to be singular.
pub(crate) fn choose_formula(a: &Expr, b: &Expr, c: &Expr, d: &Expr) -> Option<&'static str> {
    let inv = invertible;
    let facts = [(inv(a), "A"), (inv(b), "B"), (inv(c), "C"), (inv(d), "D")];
    if let Some((_, f)) = facts.iter().find(|(v, _)| *v == Some(true)) {
        return Some(f);
    }
    facts
        .iter()
        .find(|(v, _)| *v != Some(false))
        .map(|(_, f)| *f)
}

fn blockinverse_1x1(e: &Expr) -> Result<Expr> {
    let arg = &e.args()[0];
    if is(arg, MatClass::BlockMatrix) {
        let b = blocks(arg)?;
        if (b.rows, b.cols) == (1, 1) {
            let inv = super::doit::inverse(b.get(0, 0))?;
            return Ok(block(&e.context(), &Matrix::new(1, 1, vec![inv])));
        }
    }
    Ok(e.clone())
}

fn blockinverse_2x2(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let arg = &e.args()[0];
    if !is(arg, MatClass::BlockMatrix) {
        return Ok(e.clone());
    }
    let bl = blocks(arg)?;
    if (bl.rows, bl.cols) != (2, 2) {
        return Ok(e.clone());
    }
    let (a, b, c, d) = (bl.get(0, 0), bl.get(0, 1), bl.get(1, 0), bl.get(1, 1));
    let Some(formula) = choose_formula(a, b, c, d) else {
        return Ok(e.clone());
    };
    let mi = super::doit::inverse(&schur(arg, formula, false)?)?;
    let m = |x: &Expr, y: &Expr| mul(x, y);
    let neg = super::ops::neg;
    let rows = match formula {
        "A" => {
            let ai = super::doit::inverse(a)?;
            let t = m(&m(&m(&m(&ai, b)?, &mi)?, c)?, &ai)?;
            [
                add(&ai, &t)?,
                neg(&m(&m(&ai, b)?, &mi)?)?,
                neg(&m(&m(&mi, c)?, &ai)?)?,
                mi.clone(),
            ]
        }
        "B" => {
            let bi = super::doit::inverse(b)?;
            let t = m(&m(&m(&m(&bi, a)?, &mi)?, d)?, &bi)?;
            [
                neg(&m(&m(&mi, d)?, &bi)?)?,
                mi.clone(),
                add(&bi, &t)?,
                neg(&m(&m(&bi, a)?, &mi)?)?,
            ]
        }
        "C" => {
            let ci = super::doit::inverse(c)?;
            let t = m(&m(&m(&m(&ci, d)?, &mi)?, a)?, &ci)?;
            [
                neg(&m(&m(&ci, d)?, &mi)?)?,
                add(&ci, &t)?,
                mi.clone(),
                neg(&m(&m(&mi, a)?, &ci)?)?,
            ]
        }
        _ => {
            let di = super::doit::inverse(d)?;
            let t = m(&m(&m(&m(&di, c)?, &mi)?, b)?, &di)?;
            [
                mi.clone(),
                neg(&m(&m(&mi, b)?, &di)?)?,
                neg(&m(&m(&di, c)?, &mi)?)?,
                add(&di, &t)?,
            ]
        }
    };
    Ok(block(&ctx, &Matrix::new(2, 2, rows.to_vec())))
}

/// `reblock_2x2`: a block matrix with more than two block rows and columns
/// regrouped into 2x2 blocks.
pub fn reblock_2x2(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    if !is(e, MatClass::BlockMatrix) {
        return Ok(e.clone());
    }
    let b = blocks(e)?;
    if b.rows <= 2 || b.cols <= 2 {
        return Ok(e.clone());
    }
    let sub = |r: std::ops::Range<usize>, c: std::ops::Range<usize>| -> Result<Expr> {
        bc_unpack(&block(&ctx, &b.slice(r, c)))
    };
    for i in 1..b.rows {
        for j in 1..b.cols {
            let a = sub(0..i, 0..j)?;
            let bb = sub(0..i, j..b.cols)?;
            let c = sub(i..b.rows, 0..j)?;
            let d = sub(i..b.rows, j..b.cols)?;
            if choose_formula(&a, &bb, &c, &d).is_some() {
                return Ok(block(&ctx, &Matrix::new(2, 2, vec![a, bb, c, d])));
            }
        }
    }
    let one = |r: std::ops::Range<usize>, c: std::ops::Range<usize>| block(&ctx, &b.slice(r, c));
    Ok(block(
        &ctx,
        &Matrix::new(
            2,
            2,
            vec![
                b.get(0, 0).clone(),
                one(0..1, 1..b.cols),
                one(1..b.rows, 0..1),
                one(1..b.rows, 1..b.cols),
            ],
        ),
    ))
}

/// The rule for one node: `typed({...})` under `condition(hasbm)`.
fn rule(e: &Expr) -> Result<Expr> {
    if !super::is_matrix_expr(e) || !has_block(e) {
        return Ok(e.clone());
    }
    let first = |rules: &[fn(&Expr) -> Result<Expr>]| -> Result<Expr> {
        for r in rules {
            let v = r(e)?;
            if v != *e {
                return Ok(v);
            }
        }
        Ok(e.clone())
    };
    match class(e) {
        Some(MatClass::MatAdd) => first(&[bc_matadd, bc_block_plus_ident]),
        Some(MatClass::MatMul) => first(&[bc_matmul, bc_dist]),
        Some(MatClass::MatPow) => bc_matmul(e),
        Some(MatClass::Transpose) => bc_transpose(e),
        Some(MatClass::Inverse) => bc_inverse(e),
        Some(MatClass::BlockMatrix) => first(&[bc_unpack, deblock]),
        _ => Ok(e.clone()),
    }
}

fn exhaust(e: &Expr, f: impl Fn(&Expr) -> Result<Expr>) -> Result<Expr> {
    let mut e = e.clone();
    loop {
        let next = f(&e)?;
        if next == e {
            return Ok(e);
        }
        e = next;
    }
}

fn bottom_up(e: &Expr) -> Result<Expr> {
    let ctx = e.context();
    let args = e.args();
    let new = if args.is_empty() {
        e.clone()
    } else {
        let new_args = args.iter().map(bottom_up).collect::<Result<Vec<_>>>()?;
        if new_args.as_slice() == args {
            e.clone()
        } else {
            ctx.rebuild(e.node(), new_args)?
        }
    };
    exhaust(&new, rule)
}

/// One of the `bc_*` rules, `deblock` or `reblock_2x2`, by name.
pub fn rule_by_name(name: &str, e: &Expr) -> Result<Expr> {
    // These rules read `expr.arg`, which only the unary matrix
    // expressions have.
    if matches!(
        name,
        "bc_transpose" | "bc_inverse" | "blockinverse_1x1" | "blockinverse_2x2"
    ) && !matches!(
        class(e),
        Some(MatClass::Inverse | MatClass::Transpose | MatClass::Adjoint)
    ) {
        return Err(Error::Attribute(format!(
            "'{}' object has no attribute 'arg'",
            crate::order::class_name(e)
        )));
    }
    match name {
        "bc_matadd" => bc_matadd(e),
        "bc_block_plus_ident" => bc_block_plus_ident(e),
        "bc_dist" => bc_dist(e),
        "bc_matmul" => bc_matmul(e),
        "bc_transpose" => bc_transpose(e),
        "bc_inverse" => bc_inverse(e),
        "blockinverse_1x1" => blockinverse_1x1(e),
        "blockinverse_2x2" => blockinverse_2x2(e),
        "bc_unpack" => bc_unpack(e),
        "deblock" => deblock(e),
        "reblock_2x2" => reblock_2x2(e),
        _ => Err(Error::InvalidArgument(format!("unknown block rule {name}"))),
    }
}

/// `block_collapse(expr)`.
pub fn block_collapse(e: &Expr) -> Result<Expr> {
    let r = exhaust(e, bottom_up)?;
    if super::is_matrix(&r) || class(&r).is_some() {
        return super::doit::doit(&r, true);
    }
    r.context().doit(&r)
}
