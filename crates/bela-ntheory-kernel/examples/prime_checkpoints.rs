//! Generate equally spaced inclusive pi(x) checkpoints by sieving once.
//! Pass a gap and cap; redirect stdout to the checkpoint data file.

use std::io::{self, Write};
use bela_ntheory_kernel::generate::count_prime_interval;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [gap, cap] = args.as_slice() else {
        return Err("usage: prime_checkpoints GAP CAP (writes little-endian u64 counts)".into());
    };
    let (gap, cap): (u64, u64) = (gap.parse()?, cap.parse()?);
    if gap == 0 || cap == u64::MAX || cap % gap != 0 {
        return Err("use a positive gap and a divisible cap below u64::MAX".into());
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    let mut total = 0u64;
    out.write_all(&total.to_le_bytes())?;
    for i in 1..=cap / gap {
        total += count_prime_interval((i - 1) * gap + 1, i * gap + 1);
        out.write_all(&total.to_le_bytes())?;
    }
    out.flush()?;
    Ok(())
}
