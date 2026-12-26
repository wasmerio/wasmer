#![cfg(not(target_family = "wasm"))]

use wasmer::Module;
use wasmer_types::ModuleHash;
use wasmer_wasix::WasiError;
use wasmer_wasix::runners::{
    MappedDirectory,
    wasi::{RuntimeOrEngine, WasiRunner},
};

#[test]
fn symlink_below_file_returns_notdir() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let _guard = runtime.enter();
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("file"), "file").unwrap();

    let engine = wasmer::Engine::default();
    let module = Module::new(
        &engine,
        r#"
        (module
            (import "wasi_snapshot_preview1" "path_symlink"
                (func $symlink (param i32 i32 i32 i32 i32) (result i32)))
            (import "wasi_snapshot_preview1" "proc_exit" (func $exit (param i32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "target")
            (data (i32.const 32) "/data/file/link")

            (func (export "_start")
                ;; exit code = 40 + errno of path_symlink
                (call $exit (i32.add (i32.const 40)
                    (call $symlink
                        (i32.const 0) (i32.const 6)
                        (i32.const 3) (i32.const 32) (i32.const 15))))))
        "#,
    )
    .unwrap();

    let err = WasiRunner::new()
        .with_mapped_directories([MappedDirectory {
            guest: "/data".into(),
            host: root.path().to_path_buf(),
        }])
        .run_wasm(
            RuntimeOrEngine::Engine(engine),
            "symlink-below-file",
            module,
            ModuleHash::random(),
        )
        .unwrap_err();
    let runtime_error = err.chain().find_map(|e| e.downcast_ref::<WasiError>());
    let exit_code = match runtime_error {
        Some(WasiError::Exit(code)) => *code,
        Some(other) => panic!("not an exit error: {other:?}"),
        None => panic!("not a WASI error: {err:?}"),
    };
    assert_eq!(exit_code.raw(), 94);

    assert_eq!(
        std::fs::read_to_string(root.path().join("file")).unwrap(),
        "file"
    );
}
