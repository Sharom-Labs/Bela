fn main() {
    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rustc-check-cfg=cfg(bela_flint)");
    #[cfg(feature = "flint")]
    flint();
}

#[cfg(feature = "flint")]
fn flint() {
    use std::{env, path::Path, process::Command};

    let os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    if matches!(os.as_str(), "none" | "uefi")
        || env::var("CARGO_CFG_TARGET_FAMILY")
            .unwrap()
            .split(',')
            .any(|f| f == "wasm")
    {
        return;
    }
    assert_eq!(
        env::var("HOST"),
        env::var("TARGET"),
        "FLINT requires a native build"
    );
    println!("cargo::rerun-if-changed=src/integer_backend/flint_bridge.c");
    for key in [
        "PKG_CONFIG",
        "PKG_CONFIG_PATH",
        "PKG_CONFIG_LIBDIR",
        "PKG_CONFIG_SYSROOT_DIR",
    ] {
        println!("cargo::rerun-if-env-changed={key}");
    }
    let executable = env::var_os("PKG_CONFIG").unwrap_or_else(|| "pkg-config".into());
    let query = |arg: &str| {
        let out = Command::new(&executable)
            .args([arg, "flint"])
            .output()
            .expect("run pkg-config for FLINT");
        assert!(
            out.status.success(),
            "FLINT development files not found; set PKG_CONFIG_PATH to the directory containing flint.pc: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).expect("FLINT pkg-config output is UTF-8")
    };
    let version = query("--modversion");
    assert!(
        version.trim().starts_with("3."),
        "FLINT 3.x required, found {}",
        version.trim()
    );
    let libdir = query("--variable=libdir");
    let libdir = Path::new(libdir.trim());
    let dynamic_library = match os.as_str() {
        "macos" => "libflint.dylib",
        "windows" => "flint.dll",
        _ => "libflint.so",
    };
    assert!(
        libdir.join(dynamic_library).is_file()
            || (os == "windows" && libdir.join("../bin").join(dynamic_library).is_file()),
        "shared FLINT library ({dynamic_library}) not found in {}",
        libdir.display()
    );
    let mut bridge = cc::Build::new();
    bridge.file("src/integer_backend/flint_bridge.c").std("c11");
    for flag in query("--cflags-only-I").split_whitespace() {
        bridge.include(flag.strip_prefix("-I").expect("pkg-config include flag"));
    }
    bridge.compile("bela_flint_bridge");
    println!("cargo::rustc-link-search=native={}", libdir.display());
    for flag in query("--libs-only-L").split_whitespace() {
        println!(
            "cargo::rustc-link-search=native={}",
            flag.strip_prefix("-L").expect("pkg-config library path")
        );
    }
    for flag in query("--libs-only-l").split_whitespace() {
        println!(
            "cargo::rustc-link-lib=dylib={}",
            flag.strip_prefix("-l").expect("pkg-config library flag")
        );
    }
    println!("cargo::rustc-cfg=bela_flint");
}
