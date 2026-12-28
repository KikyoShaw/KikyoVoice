//! Build the bundled native inference engine with the target's C++ ABI.
//! Windows MSVC builds require clang-cl (LLVM), Visual Studio C++ build tools,
//! and a Windows SDK. No compiler or runtime is downloaded by this build script.
use std::{env, path::PathBuf};

fn main() {
    for name in ["KIKYO_VOICE_NATIVE_LIB_DIR", "KIKYO_VOICE_NATIVE_DIR", "CXX"] {
        println!("cargo:rerun-if-env-changed={name}");
    }
    let manifest = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let engine = env::var_os("KIKYO_VOICE_NATIVE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest.join("../../native/rvc"));
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let env_abi = env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    let msvc = os == "windows" && env_abi == "msvc";
    let metal = env::var_os("CARGO_FEATURE_METAL").is_some();
    let directml = env::var_os("CARGO_FEATURE_DIRECTML").is_some();
    assert!(!metal || os == "macos", "feature `metal` requires macOS");
    assert!(!directml || os == "windows", "feature `directml` requires Windows");
    assert!(!msvc || arch == "x86_64", "Windows MSVC inference requires x86-64");

    if let Some(dir) = env::var_os("KIKYO_VOICE_NATIVE_LIB_DIR") {
        let dir = PathBuf::from(dir);
        let lib = dir.join(if msvc { "rvcn.lib" } else { "librvcn.a" });
        assert!(lib.exists(), "native static library not found: {}", lib.display());
        println!("cargo:rerun-if-changed={}", lib.display());
        println!("cargo:rustc-link-search=native={}", dir.display());
        println!("cargo:rustc-link-lib=static=rvcn");
        match os.as_str() {
            "macos" => println!("cargo:rustc-link-lib=dylib=c++"),
            "windows" if msvc => {}
            _ => println!("cargo:rustc-link-lib=dylib=stdc++"),
        }
    } else {
        for sub in ["include", "src", "third_party/DirectX-Headers/include"] {
            println!("cargo:rerun-if-changed={}", engine.join(sub).display());
        }
        let mut build = cc::Build::new();
        build
            .cpp(true)
            .std("c++20")
            .include(engine.join("include"))
            .include(engine.join("src"))
            .file(engine.join("src/rvcn_c.cpp"))
            .file(engine.join("src/rvcn_stream.cpp"))
            .opt_level(3)
            .define("NDEBUG", None)
            .warnings(false);
        if msvc {
            // clang-cl accepts the engine's Clang extensions and emits the MSVC ABI.
            // cc applies the target CRT selection so it remains aligned with Rust.
            let compiler = env::var_os("CXX").unwrap_or_else(|| "clang-cl".into());
            let compiler_name = PathBuf::from(&compiler);
            assert!(compiler_name.file_stem().is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case("clang-cl")),
                "MSVC inference requires clang-cl; install LLVM, Visual Studio C++ build tools and a Windows SDK, then set CXX to clang-cl.exe");
            build.compiler(compiler);
            for flag in ["/EHsc", "/utf-8", "/arch:AVX2", "/clang:-mfma", "/clang:-mf16c", "/clang:-ffp-contract=off"] {
                build.flag(flag);
            }
            build.define("NOMINMAX", None).define("WIN32_LEAN_AND_MEAN", None);
        } else {
            // Keep cross-compilers selectable through cc's normal CXX_<target> rules.
            if env::var("HOST").ok() == env::var("TARGET").ok() && env::var_os("CXX").is_none() {
                build.compiler("clang++");
            }
            build.flag("-ffp-contract=off");
            match (arch.as_str(), os.as_str()) {
                ("x86_64", _) => { for flag in ["-mavx2", "-mfma", "-mf16c"] { build.flag(flag); } }
                ("aarch64", "macos") => { build.flag("-mcpu=apple-m1"); }
                ("aarch64", _) => { build.flag("-march=armv8-a"); }
                _ => panic!("native inference supports x86-64 and AArch64 only"),
            }
        }
        if metal {
            build.define("RVCN_WITH_METAL", None);
            build.file(engine.join("src/rvcn_metal_backend.mm"));
            build.flag("-fobjc-arc");
        }
        if directml {
            build.define("RVCN_WITH_DIRECTML", None);
            build.file(engine.join("src/rvcn_directml_backend.cpp"));
            build.include(engine.join("third_party/DirectX-Headers/include"));
        }
        build.compile("rvcn");
    }
    // Also required when linking a prebuilt library with these backends enabled.
    if directml {
        for lib in ["d3d12", "dxgi", "dxguid", "winmm"] {
            println!("cargo:rustc-link-lib=dylib={lib}");
        }
    }
    if metal {
        for framework in ["Metal", "MetalPerformanceShaders", "MetalPerformanceShadersGraph", "Foundation"] {
            println!("cargo:rustc-link-lib=framework={framework}");
        }
    }
    if os == "linux" {
        println!("cargo:rustc-link-lib=dylib=dl");
        println!("cargo:rustc-link-lib=dylib=pthread");
    }
}
