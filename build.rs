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
    let is_webos = env::var("WEBOS_SDK_PATH").is_ok();

    if is_webos {
        // Link against webOS system libraries only when the SDK is present.
        // Starfish is resolved at runtime; webos-service is not used by the code.
        println!("cargo:rustc-link-lib=dylib=glesv2");
        println!("cargo:rustc-link-lib=dylib=egl");
        println!("cargo:rustc-link-lib=dylib=SDL2");
        println!("cargo:rustc-link-lib=dylib=SDL2_image");
        println!("cargo:rustc-link-lib=dylib=SDL2_ttf");

        // Library search paths for webOS SDK
        if let Ok(sdk_path) = env::var("WEBOS_SDK_PATH") {
            println!("cargo:rustc-link-search=native={}/lib", sdk_path);
        }
    } else {
        // Development/desktop/CI build - use pkg-config
        for probe in ["sdl2", "SDL2_image", "SDL2_ttf", "glesv2", "egl"] {
            if let Ok(lib_dir) = pkg_config::probe_library(probe) {
                for path in lib_dir.link_paths {
                    println!("cargo:rustc-link-search=native={}", path.display());
                }
            }
        }
    }

    // Generate bindgen bindings for StarfishMediaAPIs only when explicitly asked,
    // since the header only exists inside the real webOS SDK.
    if env::var("WEBOS_SDK_PATH").is_ok() {
        generate_starfish_bindings();
    }

    // Generate bindgen bindings for StarfishMediaAPIs
    if is_webos || env::var("DOCS_RS").is_ok() {
        generate_starfish_bindings();
    }

    // Set up link arguments for webOS
    if target.contains("linux") {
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