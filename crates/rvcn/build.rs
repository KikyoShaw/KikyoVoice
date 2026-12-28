//! Build the bundled native inference engine with the target's C++ ABI.
//! Windows MSVC builds require clang-cl (LLVM), Visual Studio C++ build tools,
//! and a Windows SDK. No compiler or runtime is downloaded by this build script.
use std::{env, path::PathBuf};

fn configure_msvc_clang(build: &mut cc::Build) {
    const SETUP_HELP: &str = "KikyoVoice requires clang-cl.exe, Visual Studio C++ build tools and a Windows SDK. Install LLVM or the Visual Studio 'C++ Clang tools for Windows' component. For a custom installation, set CXX to the full path of clang-cl.exe.";
    let target = env::var("TARGET").expect("Cargo must provide TARGET");
    let prefix = if env::var("HOST").ok().as_deref() == Some(target.as_str()) { "HOST_CXX" } else { "TARGET_CXX" };
    let overrides = [format!("CXX_{target}"), format!("CXX_{}", target.replace('-', "_")), prefix.into(), "CXX".into()];
    for key in &overrides {
        println!("cargo:rerun-if-env-changed={key}");
    }
    for key in ["PATH", "ProgramFiles", "ProgramFiles(x86)", "CC_PREFER_CLANG_CL_OVER_MSVC"] {
        println!("cargo:rerun-if-env-changed={key}");
    }

    // Let cc preserve target-specific CXX settings, compiler arguments and wrappers.
    build.prefer_clang_cl_over_msvc(true);
    let configured = overrides.iter().any(|key| env::var_os(key).is_some());
    let prefer_msvc = env::var("CC_PREFER_CLANG_CL_OVER_MSVC")
        .is_ok_and(|value| matches!(value.to_ascii_lowercase().as_str(), "0" | "no" | "false"));
    if !configured && !prefer_msvc {
        let in_path = env::var_os("PATH").is_some_and(|paths| {
            env::split_paths(&paths).any(|dir| dir.join("clang-cl.exe").is_file())
        });
        let in_visual_studio = cc::windows_registry::find(&target, "clang-cl.exe").is_some();
        if !in_path && !in_visual_studio {
            // Standalone LLVM installers need not add their bin directory to PATH.
            if let Some(compiler) = ["ProgramFiles", "ProgramFiles(x86)"].into_iter()
                .filter_map(env::var_os)
                .map(|root| PathBuf::from(root).join("LLVM/bin/clang-cl.exe"))
                .find(|path| path.is_file())
            {
                build.compiler(compiler);
            } else {
                panic!("clang-cl.exe was not found in PATH, Visual Studio or the standard LLVM installation directories.\n{SETUP_HELP}");
            }
        }
    }

    // clang-cl discovery does not supply the MSVC/SDK include and library paths.
    // Apply the discovered environment to build subprocesses only.
    if let Some(msvc) = cc::windows_registry::find(&target, "cl.exe") {
        for (name, value) in msvc.get_envs() {
            if let Some(value) = value {
                build.env(name, value);
            }
        }
    }
    let compiler = build.try_get_compiler()
        .unwrap_or_else(|error| panic!("{SETUP_HELP}\nCompiler discovery failed: {error}"));
    assert!(compiler.is_like_clang_cl(), "{SETUP_HELP}\nSelected compiler: {}", compiler.path().display());
}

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
            // clang-cl emits the MSVC ABI; cc selects the matching target CRT.
            configure_msvc_clang(&mut build);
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
