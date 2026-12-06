//! Builds the dashboard SPA and places it in `$OUT_DIR/dashboard` so that
//! `src/dashboard.rs` can embed it.
//!
//! Modes, first match wins:
//! 1. `SKIP_DASHBOARD_BUILD` set to a non-empty value other than `0`/`false`: write a placeholder `index.html`.
//! 2. `DASHBOARD_DIST=<path>` set: copy that prebuilt directory (used by Docker).
//! 3. Otherwise: `pnpm install --frozen-lockfile` then `pnpm build` in `dashboard/`.

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

const PLACEHOLDER: &str = "<!doctype html>
<html lang=\"en\">
<head><meta charset=\"utf-8\"><title>FusionSnake dashboard</title></head>
<body>
<h1>Dashboard not built</h1>
<p>This binary was compiled with <code>SKIP_DASHBOARD_BUILD</code> set, so the dashboard was not built.</p>
<p>To include it, install pnpm and rebuild without that variable (<code>cargo build</code>),
or point <code>DASHBOARD_DIST</code> at a prebuilt <code>dashboard/dist</code> directory.</p>
</body>
</html>
";

const RERUN_PATHS: &[&str] = &[
    "dashboard/src",
    "dashboard/index.html",
    "dashboard/package.json",
    "dashboard/pnpm-lock.yaml",
    "dashboard/vite.config.ts",
    "dashboard/components.json",
    "dashboard/public",
    "dashboard/svelte.config.js",
    "dashboard/tsconfig.json",
    "dashboard/tsconfig.app.json",
    "dashboard/tsconfig.node.json",
];

fn copy_dir(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let target = dst.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn run_pnpm(args: &[&str], dir: &Path) {
    let status = Command::new("pnpm")
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap_or_else(|e| {
            panic!(
                "failed to run `pnpm {}`: {e}. Install pnpm, or set SKIP_DASHBOARD_BUILD=1 \
                 to build without the dashboard (or DASHBOARD_DIST to use a prebuilt one)",
                args.join(" ")
            )
        });
    assert!(
        status.success(),
        "`pnpm {}` failed with {status}. Set SKIP_DASHBOARD_BUILD=1 to build without the dashboard",
        args.join(" ")
    );
}

/// True when `SKIP_DASHBOARD_BUILD` is set to a non-empty value other than `0` or `false`.
fn skip_requested() -> bool {
    env::var("SKIP_DASHBOARD_BUILD").is_ok_and(|v| {
        let v = v.trim();
        !(v.is_empty() || v == "0" || v.eq_ignore_ascii_case("false"))
    })
}

fn main() {
    println!("cargo:rerun-if-env-changed=SKIP_DASHBOARD_BUILD");
    println!("cargo:rerun-if-env-changed=DASHBOARD_DIST");
    for path in RERUN_PATHS {
        println!("cargo:rerun-if-changed={path}");
    }

    let out =
        PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set by cargo")).join("dashboard");
    if out.exists() {
        fs::remove_dir_all(&out).expect("failed to clear previous dashboard output");
    }
    fs::create_dir_all(&out).expect("failed to create dashboard output dir");

    // rust-embed's `interpolate-folder-path` feature would pull in extra crates, so
    // generate the derive with the absolute path instead.
    let generated = format!(
        "#[derive(Embed)]\n#[folder = {:?}]\nstruct Assets;\n",
        out.to_str().expect("OUT_DIR is not valid UTF-8")
    );
    fs::write(out.with_file_name("dashboard_assets.rs"), generated)
        .expect("failed to write dashboard_assets.rs");

    if skip_requested() {
        fs::write(out.join("index.html"), PLACEHOLDER).expect("failed to write placeholder");
    } else if let Some(dist) = env::var_os("DASHBOARD_DIST") {
        let dist = PathBuf::from(dist);
        println!("cargo:rerun-if-changed={}", dist.display());
        copy_dir(&dist, &out)
            .unwrap_or_else(|e| panic!("failed to copy DASHBOARD_DIST {}: {e}", dist.display()));
    } else {
        let dir = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("set by cargo"))
            .join("dashboard");
        run_pnpm(&["install", "--frozen-lockfile"], &dir);
        let out_str = out.to_str().expect("OUT_DIR is not valid UTF-8");
        run_pnpm(&["build", "--outDir", out_str, "--emptyOutDir"], &dir);
    }
}
