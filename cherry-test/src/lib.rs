//! Cherry's test harness library: opening carts, running, hashing and dumping the picture, for
//! the headless runner, the `cherry-test` CLI and the integration tests.

pub mod cpm;

use std::path::{Path, PathBuf};

/// `CHERRY_TESTS_REQUIRED=1`: a missing test directory is a failure, not a skip (CI sets it).
pub fn tests_required() -> bool {
    std::env::var("CHERRY_TESTS_REQUIRED").as_deref() == Ok("1")
}

/// A directory from env var `var`, relative paths taken from the workspace root. `None` when
/// unset (tests skip), unless `required` and `CHERRY_TESTS_REQUIRED=1`. `CHERRY_ROMS`
/// (commercial carts) is never required.
fn env_dir(var: &str, required: bool) -> Option<PathBuf> {
    match std::env::var_os(var) {
        Some(d) => {
            let p = PathBuf::from(d);
            Some(if p.is_relative() { workspace().join(p) } else { p })
        }
        None => {
            if required && tests_required() {
                panic!("{var} is unset and CHERRY_TESTS_REQUIRED=1");
            }
            None
        }
    }
}

/// The workspace root.
pub fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The downloaded test-ROM directory (`CHERRY_TESTS_DIR`, filled by `scripts/fetch-tests.ps1`).
pub fn tests_dir() -> Option<PathBuf> {
    env_dir("CHERRY_TESTS_DIR", true)
}

/// The commercial cart directory (`CHERRY_ROMS`, with `sms\` and `gg\`). Read only: never write
/// files beside the carts.
pub fn roms_dir() -> Option<PathBuf> {
    env_dir("CHERRY_ROMS", false)
}
