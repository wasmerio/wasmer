#![cfg(not(target_family = "wasm"))]

use wasmer::Module;
use wasmer_types::ModuleHash;
use wasmer_wasix::runners::{
    MappedDirectory,
    wasi::{RuntimeOrEngine, WasiRunner},
};

#[test]
fn failed_directory_rename_preserves_source_entry() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let _guard = runtime.enter();
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("source")).unwrap();
    std::fs::create_dir(root.path().join("destination")).unwrap();
    std::fs::write(root.path().join("destination/child"), "keep").unwrap();

    let engine = wasmer::Engine::default();
    let module = Module::new(
        &engine,
        r#"
        (module
            (import "wasi_snapshot_preview1" "path_rename"
                (func $rename (param i32 i32 i32 i32 i32 i32) (result i32)))
            (import "wasi_snapshot_preview1" "path_remove_directory"
                (func $rmdir (param i32 i32 i32) (result i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "/data/source")
            (data (i32.const 32) "/data/destination")

            (func (export "_start")
                ;; Replacing a nonempty directory must fail on every host.
                (if (i32.eqz (call $rename
                        (i32.const 3) (i32.const 0) (i32.const 12)
                        (i32.const 3) (i32.const 32) (i32.const 17)))
                    (then unreachable))
                ;; Do not re-stat first: that would reload a lost cache entry.
                (if (call $rmdir (i32.const 3) (i32.const 0) (i32.const 12))
                    (then unreachable))))
        "#,
    )
    .unwrap();

    WasiRunner::new()
        .with_mapped_directories([MappedDirectory {
            guest: "/data".into(),
            host: root.path().to_path_buf(),
        }])
        .run_wasm(
            RuntimeOrEngine::Engine(engine),
            "failed-directory-rename",
            module,
            ModuleHash::random(),
        )
        .unwrap();

    assert!(!root.path().join("source").exists());
    assert_eq!(
        std::fs::read_to_string(root.path().join("destination/child")).unwrap(),
        "keep",
    );
}

/// `mv tmp/inner dest; rmdir tmp; stat f` with the moved directory as the base: the moved
/// directory must not keep its old parent, which is gone after the rmdir.
#[test]
fn moved_directory_outlives_its_old_parent() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let _guard = runtime.enter();
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("tmp/inner")).unwrap();
    std::fs::write(root.path().join("tmp/inner/f"), "hi").unwrap();

    let engine = wasmer::Engine::default();
    let module = Module::new(
        &engine,
        r#"
        (module
            (import "wasi_snapshot_preview1" "path_rename"
                (func $rename (param i32 i32 i32 i32 i32 i32) (result i32)))
            (import "wasi_snapshot_preview1" "path_remove_directory"
                (func $rmdir (param i32 i32 i32) (result i32)))
            (import "wasi_snapshot_preview1" "path_open"
                (func $open (param i32 i32 i32 i32 i32 i64 i64 i32 i32) (result i32)))
            (import "wasi_snapshot_preview1" "path_filestat_get"
                (func $stat (param i32 i32 i32 i32 i32) (result i32)))
            (import "wasi_snapshot_preview1" "proc_exit"
                (func $exit (param i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "/data/tmp/inner")
            (data (i32.const 32) "/data/dest")
            (data (i32.const 64) "/data/tmp")
            (data (i32.const 80) "f")

            ;; ends the run with (STEP - 1) * 64 + ERRNO when a call failed (an exit code is one byte)
            (func $check (param $step i32) (param $errno i32)
                (if (local.get $errno)
                    (then (call $exit (i32.add (i32.mul (i32.sub (local.get $step) (i32.const 1)) (i32.const 64))
                        (local.get $errno))))))

            (func (export "_start")
                (call $check (i32.const 1) (call $rename
                    (i32.const 3) (i32.const 0) (i32.const 15)
                    (i32.const 3) (i32.const 32) (i32.const 10)))
                (call $check (i32.const 2) (call $rmdir (i32.const 3) (i32.const 64) (i32.const 9)))
                ;; open dest as a directory, then stat f relative to it
                (call $check (i32.const 3) (call $open
                    (i32.const 3) (i32.const 1) (i32.const 32) (i32.const 10)
                    (i32.const 2) (i64.const 2383872) (i64.const 2383872) (i32.const 0) (i32.const 96)))
                (call $check (i32.const 4) (call $stat
                    (i32.load (i32.const 96)) (i32.const 1) (i32.const 80) (i32.const 1)
                    (i32.const 128)))))
        "#,
    )
    .unwrap();

    let result = WasiRunner::new()
        .with_mapped_directories([MappedDirectory {
            guest: "/data".into(),
            host: root.path().to_path_buf(),
        }])
        .run_wasm(
            RuntimeOrEngine::Engine(engine),
            "moved-directory-outlives-its-old-parent",
            module,
            ModuleHash::random(),
        );
    // a failed call exits with (STEP - 1) * 64 + ERRNO; 194 is the bug (step 4, stat of f: EACCES)
    assert!(result.is_ok(), "{result:?}");
    assert!(!root.path().join("tmp").exists());
    assert_eq!(
        std::fs::read_to_string(root.path().join("dest/f")).unwrap(),
        "hi",
    );
}
