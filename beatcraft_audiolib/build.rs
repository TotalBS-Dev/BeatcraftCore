use std::env;
use std::fs;
use std::path::{Path, PathBuf};

/// Headers (the same for every target), in priority order:
///   OPENAL_INCLUDE_DIR, then OPENAL_DIR/include, then <crate>/../lib/include
///
/// The library to link against:
///   native build:   OPENAL_LIB_DIR, then OPENAL_DIR, then <crate>/../lib
///   cross build:    OPENAL_LIB_DIR_<TARGET> (e.g. OPENAL_LIB_DIR_X86_64_PC_WINDOWS_MSVC),
///                   then <lib folder>/<target triple>/
///                   OPENAL_LIB_DIR is deliberately ignored here, since it would
///                   normally hold the host's library and link the wrong architecture.
fn main() {
    println!("cargo:rerun-if-changed=wrapper.h");
    for var in ["OPENAL_DIR", "OPENAL_INCLUDE_DIR", "OPENAL_LIB_DIR"] {
        println!("cargo:rerun-if-env-changed={var}");
    }

    let link = env::var_os("CARGO_FEATURE_LINK_OPEN_AL").is_some();
    let out_path = PathBuf::from(env::var("OUT_DIR").unwrap());

    let local = env::var_os("OPENAL_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("../lib"));
    let target = env::var("TARGET").unwrap();
    let cross = target != env::var("HOST").unwrap();
    let target_var = format!("OPENAL_LIB_DIR_{}", target.replace(['-', '.'], "_").to_uppercase());
    println!("cargo:rerun-if-env-changed={target_var}");
    let lib_dir = if cross {
        env::var_os(&target_var).map(PathBuf::from).or_else(|| {
            let per_target = local.join(&target);
            per_target.is_dir().then_some(per_target)
        })
    } else {
        Some(
            env::var_os("OPENAL_LIB_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| local.clone()),
        )
    };
    let include = env::var_os("OPENAL_INCLUDE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| local.join("include"));

    println!("cargo:rerun-if-changed={}", local.display());

    if link {
        let Some(lib_dir) = lib_dir else {
            panic!(
                "cross-compiling to {target}: set {target_var} to a folder containing the \
                 OpenAL library built for that target (or put it in {}/{target}/)",
                local.display()
            );
        };
        link_openal(&lib_dir, &out_path);
    }

    let mut bindings = bindgen::Builder::default().header("wrapper.h");

    if include.is_dir() {
        bindings = bindings.clang_arg(format!("-I{}", include.display()));
    } else if env::var_os("OPENAL_INCLUDE_DIR").is_some() {
        // An explicit path that doesn't exist is a mistake worth surfacing.
        panic!("OPENAL_INCLUDE_DIR={} is not a directory", include.display());
    }

    if link {
        bindings = bindings
            .allowlist_function("al[A-Z].*")
            .allowlist_function("alc[A-Z].*");
    }

    bindings
        .allowlist_var("AL_.*")
        .allowlist_var("ALC_.*")
        .allowlist_type("AL[C]?.*")
        .default_macro_constant_type(bindgen::MacroTypeVariation::Signed)
        .generate()
        .expect(
            "Unable to generate OpenAL bindings - install libopenal-dev (or equivalent) \
             and/or set OPENAL_INCLUDE_DIR (headers) and OPENAL_LIB_DIR (library), \
             or OPENAL_DIR for a folder with the libs and an include/ subfolder",
        )
        .write_to_file(out_path.join("al_bindings.rs"))
        .expect("Couldn't write bindings");
}

fn link_openal(lib_dir: &Path, out_path: &Path) {
    println!("cargo:rustc-link-search=native={}", lib_dir.display());

    // The official Windows download calls it OpenAL32, so accept that without a rename
    let windows = env::var("CARGO_CFG_TARGET_OS").unwrap() == "windows";
    let name = if windows && lib_dir.join("OpenAL32.lib").exists() {
        "OpenAL32"
    } else {
        "openal"
    };
    println!("cargo:rustc-link-lib={name}");

    if !windows {
        return;
    }
    // Windows looks for DLLs next to the exe, so put a copy there. The import
    // lib asks for OpenAL32.dll, but the official download ships soft_oal.dll.
    let dll = ["OpenAL32.dll", "soft_oal.dll"]
        .map(|file| lib_dir.join(file))
        .into_iter()
        .find(|path| path.exists());
    if let Some(dll) = dll {
        // OUT_DIR is <profile>/build/<crate>-<hash>/out
        let profile_dir = out_path.ancestors().nth(3).expect("unexpected OUT_DIR");
        fs::copy(dll, profile_dir.join("OpenAL32.dll")).expect("Couldn't copy the OpenAL DLL");
    }
}