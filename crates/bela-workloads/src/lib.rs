//! Benchmark workloads shared by tests, examples and benches.

pub mod kinematic {
    //! Rust port of `bench/workloads/kinematic_chain.py`: a floating base
    //! carrying a serial chain of revolute joints, with a target point
    //! projected into the end-effector frame. The defaults (11 joints, a
    //! twist every 2nd joint) give 20 inputs, 3 outputs and about 3.7M tree
    //! operations.

    use bela_core::{Context, Expr};

    type M3 = [[Expr; 3]; 3];

    pub(crate) fn matmul(a: &M3, b: &M3) -> M3 {
        std::array::from_fn(|i| {
            std::array::from_fn(|j| &a[i][0] * &b[0][j] + &a[i][1] * &b[1][j] + &a[i][2] * &b[2][j])
        })
    }

    fn matvec(a: &M3, v: &[Expr; 3]) -> [Expr; 3] {
        std::array::from_fn(|i| &a[i][0] * &v[0] + &a[i][1] * &v[1] + &a[i][2] * &v[2])
    }

    fn rot(c: &Context, axis: usize, q: &Expr) -> M3 {
        let (co, si) = (q.cos(), q.sin());
        let (o, z, ns) = (c.one(), c.zero(), -&si);
        match axis {
            0 => [
                [o, z.clone(), z.clone()],
                [z.clone(), co.clone(), ns],
                [z, si, co],
            ],
            1 => [
                [co.clone(), z.clone(), si],
                [z.clone(), o, z.clone()],
                [ns, z, co],
            ],
            _ => [
                [co.clone(), ns, z.clone()],
                [si, co, z.clone()],
                [z.clone(), z, o],
            ],
        }
    }

    /// Returns (inputs, outputs), matching the Python workload.
    pub fn build(c: &Context, joints: usize, twist_every: usize) -> (Vec<Expr>, Vec<Expr>) {
        let i = |v: i64| c.integer(v);
        let twist: M3 = [[i(5), i(0), i(0)], [i(0), i(3), i(-4)], [i(0), i(4), i(3)]];
        let base: Vec<Expr> = (0..3).map(|k| c.symbol(&format!("p{k}"))).collect();
        let (roll, pitch, yaw) = (c.symbol("roll"), c.symbol("pitch"), c.symbol("yaw"));
        let qs: Vec<Expr> = (0..joints).map(|k| c.symbol(&format!("q{k}"))).collect();
        let target: Vec<Expr> = (0..3).map(|k| c.symbol(&format!("t{k}"))).collect();

        let mut r = matmul(
            &matmul(&rot(c, 2, &yaw), &rot(c, 1, &pitch)),
            &rot(c, 0, &roll),
        );
        let mut p: [Expr; 3] = std::array::from_fn(|k| base[k].clone());
        for (k, q) in qs.iter().enumerate() {
            r = matmul(&r, &rot(c, (k + 1) % 3, q));
            if twist_every > 0 && k % twist_every == 0 {
                r = matmul(&r, &twist);
            }
            let link = [i(1 + (k % 2) as i64), i(0), i((k % 3) as i64)];
            let d = matvec(&r, &link);
            p = std::array::from_fn(|n| &p[n] + &d[n]);
        }
        let rel: [Expr; 3] = std::array::from_fn(|n| &target[n] - &p[n]);
        let rt: M3 = std::array::from_fn(|a| std::array::from_fn(|b| r[b][a].clone()));
        let [x, y, z] = matvec(&rt, &rel);
        let inv_z = 1 / &z;
        let range = (&x * &x + &y * &y + &z * &z).sqrt();
        let outputs = vec![&x * &inv_z, &y * &inv_z, range];
        let inputs = [base, vec![roll, pitch, yaw], qs, target].concat();
        (inputs, outputs)
    }
}
