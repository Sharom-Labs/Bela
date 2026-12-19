// This Apple debug target exceeds the linker's 16 MiB compact-unwind
// offset limit. Keep its DWARF unwind data despite the linker note.
#![cfg_attr(all(target_os = "macos", debug_assertions), allow(linker_messages))]

use bela_native::schema_shadow::{Shard, compare, coverage, inventory};

fn main() -> std::process::ExitCode {
    let shards = Shard::ALL;
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if let [flag, name] = args.as_slice()
        && flag == "--inventory"
        && let Some(shard) = shards.iter().copied().find(|shard| shard.name() == name)
    {
        print!("{}", inventory(shard));
        return std::process::ExitCode::SUCCESS;
    }
    if !args.is_empty() {
        let names = shards.map(Shard::name).join("|");
        eprintln!("usage: schema_shadow [--inventory {names}]");
        return std::process::ExitCode::FAILURE;
    }
    let mut failed = false;
    for shard in shards {
        let report = compare(shard);
        println!("{report}");
        failed |= report.mismatches() != 0;
    }
    let (covered, total) = coverage();
    if shards.into_iter().all(Shard::is_promoted) && covered != total {
        eprintln!(
            "fully promoted registry is missing {} native entries",
            total - covered
        );
        failed = true;
    }
    println!(
        "schema coverage: {covered}/{total} native table entries ({:.2}%)",
        100.0 * covered as f64 / total as f64
    );
    if failed {
        std::process::ExitCode::FAILURE
    } else {
        std::process::ExitCode::SUCCESS
    }
}
