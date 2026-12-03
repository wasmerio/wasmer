//! `std::time::SystemTime::now` panics on `wasm32-unknown-unknown`, so the
//! mount filesystem behind every WASI environment must not call it there.
#![cfg(all(feature = "js", target_arch = "wasm32"))]

use wasm_bindgen_test::wasm_bindgen_test;
use wasmer_wasix::virtual_fs::MountFileSystem;

#[wasm_bindgen_test]
fn mount_fs_can_be_created() {
    MountFileSystem::new();
}
