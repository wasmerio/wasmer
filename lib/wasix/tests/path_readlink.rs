#![cfg(not(target_family = "wasm"))]

use std::path::Path;
use std::sync::Arc;

use wasmer::{Instance, Memory, Module, Store, Value};
use wasmer_wasix::WasiEnvBuilder;
use wasmer_wasix::virtual_fs::{FileSystem, mem_fs};
use wasmer_wasix::wasmer_wasix_types::wasi::Errno;

const MEMORY_SIZE: u32 = 65_536;
const PATH_ADDR: u32 = 1024;
const OUT_ADDR: u32 = 4096;
const BUF_ADDR: u32 = 8192;
const GUARD_LEN: usize = 32;
const SENTINEL: u8 = 0xAA;

const GUEST: &str = r#"
(module
  (import "wasi_snapshot_preview1" "fd_prestat_get" (func $fd_prestat_get (param i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "fd_prestat_dir_name" (func $fd_prestat_dir_name (param i32 i32 i32) (result i32)))
  (import "wasi_snapshot_preview1" "path_readlink" (func $path_readlink (param i32 i32 i32 i32 i32 i32) (result i32)))
  (memory (export "memory") 1)
  (export "fd_prestat_get" (func $fd_prestat_get))
  (export "fd_prestat_dir_name" (func $fd_prestat_dir_name))
  (export "path_readlink" (func $path_readlink))
)
"#;

struct Guest {
    runtime: tokio::runtime::Runtime,
    store: Store,
    instance: Instance,
    memory: Memory,
}

impl Guest {
    fn new() -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .unwrap();
        let _guard = runtime.enter();

        let fs = mem_fs::FileSystem::default();
        fs.create_dir(Path::new("/work")).unwrap();
        fs.new_open_options()
            .create(true)
            .write(true)
            .open(Path::new("/work/regular"))
            .unwrap();
        fs.create_symlink(Path::new("target"), Path::new("/work/link"))
            .unwrap();
        fs.create_dir(Path::new("/write_only")).unwrap();
        fs.create_symlink(Path::new("target"), Path::new("/write_only/link"))
            .unwrap();

        let mut store = Store::default();
        let module = Module::new(&store, GUEST).unwrap();
        let (instance, _env) = WasiEnvBuilder::new("path-readlink")
            .engine(store.engine().clone())
            .fs(Arc::new(fs) as Arc<dyn FileSystem + Send + Sync>)
            .preopen_build(|p| p.directory("/work").alias("work").read(true))
            .unwrap()
            .preopen_build(|p| p.directory("/write_only").alias("write_only").write(true))
            .unwrap()
            .instantiate(module, &mut store)
            .unwrap();
        let memory = instance.exports.get_memory("memory").unwrap().clone();

        Self {
            runtime,
            store,
            instance,
            memory,
        }
    }

    fn call(&mut self, name: &str, args: &[Value]) -> Errno {
        let _guard = self.runtime.enter();
        let func = self.instance.exports.get_function(name).unwrap().clone();
        let result = func.call(&mut self.store, args).unwrap();
        Errno::try_from(result[0].unwrap_i32() as u16).unwrap()
    }

    fn write(&self, offset: u32, bytes: &[u8]) {
        self.memory
            .view(&self.store)
            .write(offset as u64, bytes)
            .unwrap();
    }

    fn read(&self, offset: u32, len: usize) -> Vec<u8> {
        let mut buf = vec![0u8; len];
        self.memory
            .view(&self.store)
            .read(offset as u64, &mut buf)
            .unwrap();
        buf
    }

    fn read_u32(&self, offset: u32) -> u32 {
        let bytes = self.read(offset, 4);
        u32::from_le_bytes(bytes.try_into().unwrap())
    }

    fn preopen(&mut self, name: &str) -> i32 {
        for fd in 3..32 {
            if self.call(
                "fd_prestat_get",
                &[Value::I32(fd), Value::I32(OUT_ADDR as i32)],
            ) != Errno::Success
            {
                continue;
            }
            let len = self.read_u32(OUT_ADDR + 4);
            assert_eq!(
                self.call(
                    "fd_prestat_dir_name",
                    &[
                        Value::I32(fd),
                        Value::I32(BUF_ADDR as i32),
                        Value::I32(len as i32),
                    ],
                ),
                Errno::Success
            );
            let dir_name = self.read(BUF_ADDR, len as usize);
            if String::from_utf8_lossy(&dir_name).trim_matches('/') == name {
                return fd;
            }
        }
        panic!("no preopen named {name}");
    }

    fn path_readlink_raw(
        &mut self,
        fd: i32,
        path: &str,
        buf_addr: u32,
        buf_len: u32,
        out_addr: u32,
    ) -> Errno {
        self.write(PATH_ADDR, path.as_bytes());
        self.call(
            "path_readlink",
            &[
                Value::I32(fd),
                Value::I32(PATH_ADDR as i32),
                Value::I32(path.len() as i32),
                Value::I32(buf_addr as i32),
                Value::I32(buf_len as i32),
                Value::I32(out_addr as i32),
            ],
        )
    }

    fn prepare_sentinels(&self) {
        self.write(BUF_ADDR, &[SENTINEL; GUARD_LEN]);
        self.write(OUT_ADDR, &0xDEAD_BEEFu32.to_le_bytes());
    }
}

#[test]
fn readlink_zero_length_buffer() {
    let mut guest = Guest::new();
    let work = guest.preopen("work");

    guest.prepare_sentinels();
    let errno = guest.path_readlink_raw(work, "link", BUF_ADDR, 0, OUT_ADDR);
    assert_eq!(errno, Errno::Success);
    assert_eq!(guest.read_u32(OUT_ADDR), 0);
    assert_eq!(guest.read(BUF_ADDR, GUARD_LEN), vec![SENTINEL; GUARD_LEN]);

    // A zero-length slice at the exact end of linear memory is valid.
    guest.write(OUT_ADDR, &0xDEAD_BEEFu32.to_le_bytes());
    let errno = guest.path_readlink_raw(work, "link", MEMORY_SIZE, 0, OUT_ADDR);
    assert_eq!(errno, Errno::Success);
    assert_eq!(guest.read_u32(OUT_ADDR), 0);
}

#[test]
fn readlink_truncates_when_buffer_is_smaller_than_target() {
    let mut guest = Guest::new();
    let work = guest.preopen("work");

    guest.prepare_sentinels();
    let errno = guest.path_readlink_raw(work, "link", BUF_ADDR, 4, OUT_ADDR);
    assert_eq!(errno, Errno::Success);
    assert_eq!(guest.read_u32(OUT_ADDR), 4);

    let buf = guest.read(BUF_ADDR, GUARD_LEN);
    assert_eq!(&buf[..4], b"targ");
    assert!(buf[4..].iter().all(|&b| b == SENTINEL));
}

#[test]
fn readlink_exact_fit_buffer() {
    let mut guest = Guest::new();
    let work = guest.preopen("work");

    guest.prepare_sentinels();
    let errno = guest.path_readlink_raw(work, "link", BUF_ADDR, 6, OUT_ADDR);
    assert_eq!(errno, Errno::Success);
    assert_eq!(guest.read_u32(OUT_ADDR), 6);

    let buf = guest.read(BUF_ADDR, GUARD_LEN);
    assert_eq!(&buf[..6], b"target");
    assert!(buf[6..].iter().all(|&b| b == SENTINEL));
}

#[test]
fn readlink_larger_buffer_leaves_trailing_bytes_untouched() {
    let mut guest = Guest::new();
    let work = guest.preopen("work");

    guest.prepare_sentinels();
    let errno = guest.path_readlink_raw(work, "link", BUF_ADDR, 16, OUT_ADDR);
    assert_eq!(errno, Errno::Success);
    assert_eq!(guest.read_u32(OUT_ADDR), 6);

    let buf = guest.read(BUF_ADDR, GUARD_LEN);
    assert_eq!(&buf[..6], b"target");
    assert_eq!(&buf[6..16], &[SENTINEL; 10]);
    assert!(buf[16..].iter().all(|&b| b == SENTINEL));
}

#[test]
fn readlink_preserves_error_paths() {
    let mut guest = Guest::new();
    let work = guest.preopen("work");
    let write_only = guest.preopen("write_only");

    // Invalid fd.
    assert_eq!(
        guest.path_readlink_raw(99, "link", BUF_ADDR, 16, OUT_ADDR),
        Errno::Badf
    );

    // Missing PATH_READLINK right.
    assert_eq!(
        guest.path_readlink_raw(write_only, "link", BUF_ADDR, 16, OUT_ADDR),
        Errno::Access
    );

    // Non-existent path.
    assert_eq!(
        guest.path_readlink_raw(work, "missing", BUF_ADDR, 16, OUT_ADDR),
        Errno::Noent
    );

    // Regular file (not a symlink).
    assert_eq!(
        guest.path_readlink_raw(work, "regular", BUF_ADDR, 16, OUT_ADDR),
        Errno::Inval
    );

    // Out-of-bounds buffer pointer even when buf_len == 0.
    assert_eq!(
        guest.path_readlink_raw(work, "link", MEMORY_SIZE + 1, 0, OUT_ADDR),
        Errno::Memviolation
    );

    // Buffer extending past the end of linear memory.
    assert_eq!(
        guest.path_readlink_raw(work, "link", MEMORY_SIZE - 2, 16, OUT_ADDR),
        Errno::Memviolation
    );

    // Out-of-bounds buf_used pointer leaves buf untouched.
    guest.prepare_sentinels();
    assert_eq!(
        guest.path_readlink_raw(work, "link", BUF_ADDR, 16, MEMORY_SIZE),
        Errno::Memviolation
    );
    assert_eq!(guest.read(BUF_ADDR, GUARD_LEN), vec![SENTINEL; GUARD_LEN]);
}

#[test]
fn readlink_memory64_truncation_and_exact_fit() {
    const GUEST64: &str = r#"
    (module
      (import "wasix_64v1" "path_readlink" (func $path_readlink (param i32 i64 i64 i64 i64 i64) (result i32)))
      (memory (export "memory") 1)
      (export "path_readlink" (func $path_readlink))
    )
    "#;

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();
    let _guard = runtime.enter();

    let fs = mem_fs::FileSystem::default();
    fs.create_dir(Path::new("/work")).unwrap();
    fs.create_symlink(Path::new("target"), Path::new("/work/link"))
        .unwrap();

    let mut store = Store::default();
    let module = Module::new(&store, GUEST64).unwrap();
    let (instance, _env) = WasiEnvBuilder::new("path-readlink-64")
        .engine(store.engine().clone())
        .fs(Arc::new(fs) as Arc<dyn FileSystem + Send + Sync>)
        .preopen_build(|p| p.directory("/work").alias("work").read(true))
        .unwrap()
        .instantiate(module, &mut store)
        .unwrap();
    let memory = instance.exports.get_memory("memory").unwrap().clone();
    let func = instance
        .exports
        .get_function("path_readlink")
        .unwrap()
        .clone();

    let path = b"/work/link";
    memory.view(&store).write(PATH_ADDR as u64, path).unwrap();

    for (buf_len, expected) in [
        (0u64, &b""[..]),
        (4u64, &b"targ"[..]),
        (6u64, &b"target"[..]),
        (16u64, &b"target"[..]),
    ] {
        memory
            .view(&store)
            .write(BUF_ADDR as u64, &[SENTINEL; GUARD_LEN])
            .unwrap();
        memory
            .view(&store)
            .write(OUT_ADDR as u64, &0xDEAD_BEEF_CAFE_BABEu64.to_le_bytes())
            .unwrap();

        let result = func
            .call(
                &mut store,
                &[
                    Value::I32(3),
                    Value::I64(PATH_ADDR as i64),
                    Value::I64(path.len() as i64),
                    Value::I64(BUF_ADDR as i64),
                    Value::I64(buf_len as i64),
                    Value::I64(OUT_ADDR as i64),
                ],
            )
            .unwrap();
        let errno = Errno::try_from(result[0].unwrap_i32() as u16).unwrap();
        assert_eq!(errno, Errno::Success, "buf_len={buf_len}");

        let mut used_bytes = [0u8; 8];
        memory
            .view(&store)
            .read(OUT_ADDR as u64, &mut used_bytes)
            .unwrap();
        let used = u64::from_le_bytes(used_bytes);
        assert_eq!(used, expected.len() as u64, "buf_len={buf_len}");

        let mut buf = vec![0u8; GUARD_LEN];
        memory.view(&store).read(BUF_ADDR as u64, &mut buf).unwrap();
        assert_eq!(&buf[..expected.len()], expected, "buf_len={buf_len}");
        assert!(
            buf[expected.len()..].iter().all(|&b| b == SENTINEL),
            "buf_len={buf_len}"
        );
    }
}
