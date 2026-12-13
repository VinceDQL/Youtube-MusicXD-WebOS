// build.rs - Build script for webOS TV target
// Generates StarfishMediaAPIs bindings and configures linking

use std::env;
use std::path::PathBuf;

fn main() {
    // Tell cargo to re-run if these files change
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/starfish_bindings.h");

    // Target webOS TV
    let target = env::var("TARGET").unwrap_or_default();

    if env::var("WEBOS_SDK_PATH").is_ok() {
        // Link against the bundled SDL-webOS (soname libSDL2-2.0.so.0) and firmware GLES.
        // SDL-webOS registers with the TV's SAM and speaks Wayland; stock SDL2 cannot.
        // GLESv2/EGL are resolved by SDL-webOS via dlopen at runtime, so we don't link them here.
        let sdl_dir = env::var("SDL_WEBOS_LIB_DIR").unwrap_or_else(|_| "sdl-lib".to_string());
        println!("cargo:rustc-link-search=native={}", sdl_dir);
        // The sdl2 crate emits -lSDL2; the symlink libSDL2.so -> libSDL2-2.0.so.0
        // (created by the workflow) makes that resolve to the versioned webOS library.
        // The resulting DT_NEEDED is libSDL2-2.0.so.0 (its SONAME), which we bundle.
        println!("cargo:rustc-link-arg=-Wl,-rpath,$ORIGIN/lib");
    } else {
        // Development/desktop/CI build - use pkg-config (core SDL2 only)
        if let Ok(lib) = pkg_config::probe_library("sdl2") {
            for path in lib.link_paths {
                println!("cargo:rustc-link-search=native={}", path.display());
            }
        }
    }

    // Generate bindgen bindings for StarfishMediaAPIs only when explicitly asked,
    // since the bindings are declared inline in player.rs and bindgen output is unused.
    if env::var("GENERATE_STARFISH_BINDINGS").is_ok() {
        generate_starfish_bindings();
    }

    // Set up link arguments for webOS
    if target.contains("linux") {
        println!("cargo:rustc-link-lib=dylib=dl");
        println!("cargo:rustc-link-arg=-Wl,--as-needed");
        println!("cargo:rustc-link-arg=-Wl,-z,relro");
        println!("cargo:rustc-link-arg=-Wl,-z,now");
    }
}

fn generate_starfish_bindings() {
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    // Generate Rust bindings using bindgen
    let bindings = bindgen::Builder::default()
        .header("src/starfish_bindings.h")
        .parse_callbacks(Box::new(bindgen::CargoCallbacks::new()))
        .allowlist_function("Starfish.*")
        .allowlist_type("Starfish.*")
        .allowlist_var("STARFISH_.*")
        .generate()
        .expect("Unable to generate StarfishMediaAPIs bindings");

    let out_path = out_dir.join("starfish_bindings.rs");
    bindings
        .write_to_file(out_path)
        .expect("Couldn't write bindings");
}