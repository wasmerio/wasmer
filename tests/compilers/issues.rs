//! This file is mainly to assure specific issues are working well

#[cfg(feature = "llvm")]
use std::{fs, path::Path};

use anyhow::{Context, Result};
use bytesize::ByteSize;
use itertools::Itertools;
use wasmer::FunctionEnv;
use wasmer::*;

/// Corruption of WasmerEnv when using call indirect.
///
/// Note: this one is specific to Singlepass, but we want to test in all
/// available compilers.
///
/// https://github.com/wasmerio/wasmer/issues/2329
#[compiler_test(issues)]
fn issue_2329(mut config: crate::Config) -> Result<()> {
    let mut store = config.store();

    #[derive(Clone, Default)]
    pub struct Env {
        memory: Option<Memory>,
    }

    impl Env {
        pub fn new() -> Self {
            Self { memory: None }
        }
    }

    pub fn read_memory(mut ctx: FunctionEnvMut<Env>, guest_ptr: u32) -> u32 {
        dbg!(ctx.data().memory.as_ref());
        dbg!(guest_ptr);
        0
    }

    let wat = r#"
    (module
        (type (;0;) (func (param i32) (result i32)))
        (type (;1;) (func))
        (type (;2;) (func (param i32 i32) (result i32)))
        (import "env" "__read_memory" (func $__read_memory (type 0)))
        (func $read_memory (type 1)
          (drop
            (call $_ZN5other8dispatch17h053cb34ef5d0d7b0E
              (i32.const 1)
              (i32.const 2)))
          (drop
            (call $__read_memory
              (i32.const 1))))
        (func $_ZN5other8dispatch17h053cb34ef5d0d7b0E (type 2) (param i32 i32) (result i32)
          (call_indirect (type 0)
            (local.get 1)
            (local.get 0)))
        (table (;0;) 2 2 funcref)
        (memory (;0;) 16)
        (global (;0;) (mut i32) (i32.const 1048576))
        (global (;1;) i32 (i32.const 1048576))
        (global (;2;) i32 (i32.const 1048576))
        (export "memory" (memory 0))
        (export "read_memory" (func $read_memory))
        (export "__data_end" (global 1))
        (export "__heap_base" (global 2))
        (elem (;0;) (i32.const 1) func $__read_memory))
    "#;
    let module = Module::new(&store, wat)?;
    let env = Env::new();
    let mut env = FunctionEnv::new(&mut store, env);
    let imports: Imports = imports! {
        "env" => {
            "__read_memory" => Function::new_typed_with_env(
                &mut store,
                &env,
                read_memory
            ),
        }
    };
    let instance = Instance::new(&mut store, &module, &imports)?;
    instance
        .exports
        .get_function("read_memory")?
        .call(&mut store, &[])?;
    Ok(())
}

#[compiler_test(issues)]
fn call_with_static_data_pointers(mut config: crate::Config) -> Result<()> {
    let mut store = config.store();

    #[derive(Clone)]
    pub struct Env {
        memory: Option<Memory>,
    }

    #[allow(clippy::too_many_arguments)]
    pub fn banana(
        mut ctx: FunctionEnvMut<Env>,
        a: u64,
        b: u64,
        c: u64,
        d: u64,
        e: u64,
        f: u64,
        g: u64,
        h: u64,
    ) -> u64 {
        println!("{:?}", (a, b, c, d, e, f, g, h));
        let mut buf = vec![0; d as usize];
        let memory = ctx.data().memory.as_ref().unwrap().clone();
        memory.view(&ctx).read(e, &mut buf).unwrap();
        let input_string = std::str::from_utf8(&buf).unwrap();
        assert_eq!(input_string, "bananapeach");
        0
    }

    pub fn mango(ctx: FunctionEnvMut<Env>, a: u64) {}

    pub fn chaenomeles(ctx: FunctionEnvMut<Env>, a: u64) -> u64 {
        0
    }

    pub fn peach(ctx: FunctionEnvMut<Env>, a: u64, b: u64) -> u64 {
        0
    }

    pub fn gas(ctx: FunctionEnvMut<Env>, a: u32) {}

    let wat = r#"
    (module
      (type (;0;) (func (param i64)))
      (type (;1;) (func (param i64) (result i64)))
      (type (;2;) (func (param i64 i64) (result i64)))
      (type (;3;) (func (param i64 i64 i64 i64 i64 i64 i64 i64) (result i64)))
      (type (;4;) (func))
      (import "env" "mango" (func (;0;) (type 0)))
      (import "env" "chaenomeles" (func (;1;) (type 1)))
      (import "env" "peach" (func (;2;) (type 2)))
      (import "env" "banana" (func (;3;) (type 3)))
      (import "env" "memory" (memory (;0;) 1024 2048))
      (func (;4;) (type 4)
        (local i32 i64)
        global.get 0
        i32.const 32
        i32.sub
        local.tee 0
        global.set 0
        local.get 0
        i32.const 8
        i32.add
        i64.const 0
        i64.store
        local.get 0
        i64.const 0
        i64.store
        i64.const 0
        call 0
        i64.const 0
        call 1
        local.set 1
        local.get 0
        i64.const 0
        i64.store offset=24
        local.get 0
        i64.const 0
        i64.store offset=16
        i64.const 0
        i64.const 0
        call 2
        local.get 1
        local.get 0
        i64.extend_i32_u
        i64.const 11
        i32.const 1048576
        i64.extend_i32_u
        i64.const 0
        i64.const 0
        local.get 0
        i32.const 16
        i32.add
        i64.extend_i32_u
        call 3
        return)
      (global (;0;) (mut i32) (i32.const 1048576))
      (global (;1;) i32 (i32.const 1048587))
      (global (;2;) i32 (i32.const 1048592))
      (global (;3;) (mut i32) (i32.const 0))
      (export "memory" (memory 0))
      (export "repro" (func 4))
      (export "__data_end" (global 1))
      (export "__heap_base" (global 2))
      (data (;0;) (i32.const 1048576) "bananapeach"))
    "#;

    let module = Module::new(&store, wat)?;
    let env = Env { memory: None };
    let mut env = FunctionEnv::new(&mut store, env);
    let memory = Memory::new(
        &mut store,
        MemoryType::new(Pages(1024), Some(Pages(2048)), false),
    )
    .unwrap();
    env.as_mut(&mut store).memory = Some(memory.clone());
    let mut exports = Exports::new();
    exports.insert("memory", memory);
    exports.insert(
        "banana",
        Function::new_typed_with_env(&mut store, &env, banana),
    );
    exports.insert(
        "peach",
        Function::new_typed_with_env(&mut store, &env, peach),
    );
    exports.insert(
        "chaenomeles",
        Function::new_typed_with_env(&mut store, &env, chaenomeles),
    );
    exports.insert(
        "mango",
        Function::new_typed_with_env(&mut store, &env, mango),
    );
    exports.insert("gas", Function::new_typed_with_env(&mut store, &env, gas));
    let mut imports = Imports::new();
    imports.register_namespace("env", exports);
    let instance = Instance::new(&mut store, &module, &imports)?;
    instance
        .exports
        .get_function("repro")?
        .call(&mut store, &[])?;
    Ok(())
}

/// Exhaustion of GPRs when calling a function with many floating point arguments
///
/// Note: this one is specific to Singlepass, but we want to test in all
/// available compilers.
#[compiler_test(issues)]
fn regression_gpr_exhaustion_for_calls(mut config: crate::Config) -> Result<()> {
    let mut store = config.store();
    let wat = r#"
        (module
          (type (;0;) (func (param f64) (result i32)))
          (type (;1;) (func (param f64 f64 f64 f64 f64 f64)))
          (func (;0;) (type 0) (param f64) (result i32)
            local.get 0
            local.get 0
            local.get 0
            local.get 0
            f64.const 0
            f64.const 0
            f64.const 0
            f64.const 0
            f64.const 0
            f64.const 0
            f64.const 0
            i32.const 0
            call_indirect (type 0)
            call_indirect (type 1)
            drop
            drop
            drop
            drop
            i32.const 0)
          (table (;0;) 1 1 funcref))
    "#;
    let mut env = FunctionEnv::new(&mut store, ());
    let module = Module::new(&store, wat)?;
    let imports: Imports = imports! {};
    let instance = Instance::new(&mut store, &module, &imports)?;
    Ok(())
}

#[compiler_test(issues)]
fn test_start(mut config: crate::Config) -> Result<()> {
    let mut store = config.store();
    let mut env = FunctionEnv::new(&mut store, ());
    let imports: Imports = imports! {};
    let wat = r#"
    (module (func $main (unreachable)) (start $main))
    "#;
    let module = Module::new(&store, wat)?;
    let instance = Instance::new(&mut store, &module, &imports);
    assert!(instance.is_err());
    if let InstantiationError::Start(err) = instance.unwrap_err() {
        assert!(err.message().contains("unreachable"));
    } else {
        panic!("_start should have failed with an unreachable error")
    }

    Ok(())
}

#[compiler_test(issues)]
fn test_popcnt(mut config: crate::Config) -> Result<()> {
    let mut store = config.store();
    let mut env = FunctionEnv::new(&mut store, ());
    let imports: Imports = imports! {};

    let wat = r#"
    (module
        (func $popcnt_i32 (export "popcnt_i32") (param i32) (result i32)
            local.get 0
            i32.popcnt
        )
        (func $popcnt_i64 (export "popcnt_i64") (param i64) (result i64)
            local.get 0
            i64.popcnt
        )
    )"#;

    let module = Module::new(&store, wat)?;
    let instance = Instance::new(&mut store, &module, &imports)?;

    let popcnt_i32 = instance.exports.get_function("popcnt_i32").unwrap();
    let popcnt_i64 = instance.exports.get_function("popcnt_i64").unwrap();

    let get_next_number_i32 = |mut num: i32| {
        num ^= num << 13;
        num ^= num >> 17;
        num ^= num << 5;
        num
    };
    let get_next_number_i64 = |mut num: i64| {
        num ^= num << 34;
        num ^= num >> 40;
        num ^= num << 7;
        num
    };

    let mut num = 1;
    for _ in 1..10000 {
        let result = popcnt_i32.call(&mut store, &[Value::I32(num)]).unwrap();
        assert_eq!(
            &Value::I32(num.count_ones() as i32),
            result.first().unwrap()
        );
        num = get_next_number_i32(num);
    }

    let mut num = 1;
    for _ in 1..10000 {
        let result = popcnt_i64.call(&mut store, &[Value::I64(num)]).unwrap();
        assert_eq!(
            &Value::I64(num.count_ones() as i64),
            result.first().unwrap()
        );
        num = get_next_number_i64(num);
    }

    Ok(())
}

/// Create a large number of local (more than 0x1_0000 bytes, thats 32*16 i64 + 1)
/// to trigger an issue in the arm64 singlepass compiler
/// sequence
///   mov x17, #0x1010
///   sub xsp, xsp, x17
/// will transform to
///   mov x17, #0x1010
///   sub xzr, xzr, x17
/// and the locals
/// on stack can get corrupted by subsequent calls if they also have locals on stack
#[compiler_test(issues)]
fn large_number_local(mut config: crate::Config) -> Result<()> {
    let mut store = config.store();
    let wat = r#"
      (module
        (func (;0;)
          (local i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64)
          i64.const 0
          i64.const 5555
          i64.add
          local.set 8
          i64.const 0
          i64.const 5555
          i64.add
          local.set 9
          i64.const 0
          i64.const 5555
          i64.add
          local.set 10
        )
        (func $large_local (export "large_local") (result i64)
          (local
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64 i64
           i64
          )
          (local.set 15 (i64.const 1))
          (call 0)
          local.get 6
          local.get 7
          i64.add
          local.get 8
          i64.add
          local.get 9
          i64.add
          local.get 10
          i64.add
          local.get 11
          i64.add
          local.get 12
          i64.add
          local.get 13
          i64.add
          local.get 14
          i64.add
          local.get 15
          i64.add
          local.get 16
          i64.add
          local.get 512
          i64.add
        )
      )
    "#;
    let mut env = FunctionEnv::new(&mut store, ());
    let module = Module::new(&store, wat)?;
    let imports: Imports = imports! {};
    let instance = Instance::new(&mut store, &module, &imports)?;
    let result = instance
        .exports
        .get_function("large_local")?
        .call(&mut store, &[])
        .unwrap();
    assert_eq!(&Value::I64(1_i64), result.first().unwrap());
    Ok(())
}

// TODO: the tests fails on RISC-V as the `j` instruction can reach only +- 1MiB offset.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[compiler_test(issues)]
/// Singlepass panics on aarch64 for long relocations.
///
/// Note: this one is specific to Singlepass, but we want to test in all
/// available compilers.
///
/// https://github.com/wasmerio/wasmer/issues/4519
fn issue_4519(mut config: crate::Config) -> Result<()> {
    let wasm = include_bytes!("./data/4519_singlepass_panic.wasm");

    let mut store = config.store();
    let module = Module::new(&store, wasm)?;

    Ok(())
}

// TODO: the tests fails on RISC-V as the `j` instruction can reach only +- 1MiB offset.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[compiler_test(issues)]
/// Singlepass panics on aarch64 for long relocations.
/// This test specifically targets the emission of sdiv64, srem64, urem64 binops.
///
/// Note: this one is specific to Singlepass, but we want to test in all
/// available compilers.
///
/// https://github.com/wasmerio/wasmer/issues/4519
fn issue_4519_sdiv64_srem64_urem64(mut config: crate::Config) -> Result<()> {
    const REPEATS_TO_REPRODUCE: usize = 30_000;

    let ops = ["i64.div_s", "i64.rem_s", "i64.rem_u"];

    for op in ops {
        let sdiv64 = format!(
            r#"
            i64.const 3155225962131072202
            i64.const -6717269760755396770
            {op}
            drop
        "#
        );

        let wat = format!(
            r#"
        (module
            (func (;0;)
                {}
            )
        )
        "#,
            sdiv64.repeat(REPEATS_TO_REPRODUCE)
        );

        let mut store = config.store();
        let module = Module::new(&store, wat)?;
    }

    Ok(())
}

#[compiler_test(issues)]
fn issue_5309_reftype(mut config: crate::Config) -> Result<(), CompileError> {
    let wat = r#"
      (module
        (type $x1 (func (param funcref)))
        (import "env" "abort" (func $f (type $x1)))
      )
    "#
    .to_string();

    let mut store = config.store();
    Module::new(&store, wat)?;
    Ok(())
}

#[compiler_test(issues)]
fn local_and_imported_tables(mut config: crate::Config) -> Result<()> {
    let mut store = config.store();

    let imported_table0 = Table::new(
        &mut store,
        TableType::new(Type::FuncRef, 1, Some(2)),
        Value::FuncRef(None),
    )?;
    let imported_table1 = Table::new(
        &mut store,
        TableType::new(Type::FuncRef, 2, Some(3)),
        Value::FuncRef(None),
    )?;
    let imports = imports! {
        "env" => {
            "imported_table0" => imported_table0,
            "imported_table1" => imported_table1,
        },
    };

    let wasm_bytes = wat2wasm(
        br#"
        (module
          (type $target_type (func (result i32)))
          (import "env" "imported_table0" (table $imported0 1 2 funcref))
          (import "env" "imported_table1" (table $imported1 2 3 funcref))
          (table $local 3 4 funcref)

          (func $target (type $target_type) (result i32)
            i32.const 42)
          (elem (table $imported0) (i32.const 0) func $target)

          (func (export "size_imported0") (result i32)
            table.size $imported0)
          (func (export "get_imported0") (result i32)
            i32.const 0
            table.get $imported0
            ref.is_null)
          (func (export "set_imported0")
            i32.const 0
            ref.func $target
            table.set $imported0)
          (func (export "call_imported0") (result i32)
            i32.const 0
            call_indirect $imported0 (type $target_type))
          (func (export "grow_imported0") (result i32)
            ref.null func
            i32.const 1
            table.grow $imported0)

          (func (export "size_imported1") (result i32)
            table.size $imported1)
          (func (export "get_imported1") (result i32)
            i32.const 1
            table.get $imported1
            ref.is_null)
          (func (export "set_imported1")
            i32.const 1
            ref.func $target
            table.set $imported1)
          (func (export "call_imported1") (result i32)
            i32.const 1
            call_indirect $imported1 (type $target_type))
          (func (export "grow_imported1") (result i32)
            ref.null func
            i32.const 1
            table.grow $imported1)

          (func (export "size_local") (result i32)
            table.size $local)
          (func (export "get_local") (result i32)
            i32.const 2
            table.get $local
            ref.is_null)
          (func (export "set_local")
            i32.const 2
            ref.func $target
            table.set $local)
          (func (export "call_local") (result i32)
            i32.const 2
            call_indirect $local (type $target_type))
          (func (export "grow_local") (result i32)
            ref.null func
            i32.const 1
            table.grow $local)
        )
        "#,
    )?;

    let module = Module::new(&store, wasm_bytes)?;
    let instance = Instance::new(&mut store, &module, &imports)?;
    let size_imported0 = instance.exports.get_function("size_imported0")?;
    let get_imported0 = instance.exports.get_function("get_imported0")?;
    let set_imported0 = instance.exports.get_function("set_imported0")?;
    let call_imported0 = instance.exports.get_function("call_imported0")?;
    let grow_imported0 = instance.exports.get_function("grow_imported0")?;

    let size_imported1 = instance.exports.get_function("size_imported1")?;
    let get_imported1 = instance.exports.get_function("get_imported1")?;
    let set_imported1 = instance.exports.get_function("set_imported1")?;
    let call_imported1 = instance.exports.get_function("call_imported1")?;
    let grow_imported1 = instance.exports.get_function("grow_imported1")?;

    let size_local = instance.exports.get_function("size_local")?;
    let get_local = instance.exports.get_function("get_local")?;
    let set_local = instance.exports.get_function("set_local")?;
    let call_local = instance.exports.get_function("call_local")?;
    let grow_local = instance.exports.get_function("grow_local")?;

    // It's already initialized by 'elem'.
    assert_eq!(&*get_imported0.call(&mut store, &[])?, &[Value::I32(0)]);
    assert_eq!(&*size_imported0.call(&mut store, &[])?, &[Value::I32(1)]);
    assert!(set_imported0.call(&mut store, &[])?.is_empty());
    assert_eq!(&*call_imported0.call(&mut store, &[])?, &[Value::I32(42)]);
    assert_eq!(&*grow_imported0.call(&mut store, &[])?, &[Value::I32(1)]);
    assert_eq!(&*size_imported0.call(&mut store, &[])?, &[Value::I32(2)]);

    assert_eq!(&*get_imported1.call(&mut store, &[])?, &[Value::I32(1)]);
    assert_eq!(&*size_imported1.call(&mut store, &[])?, &[Value::I32(2)]);
    assert!(set_imported1.call(&mut store, &[])?.is_empty());
    assert_eq!(&*call_imported1.call(&mut store, &[])?, &[Value::I32(42)]);
    assert_eq!(&*grow_imported1.call(&mut store, &[])?, &[Value::I32(2)]);
    assert_eq!(&*size_imported1.call(&mut store, &[])?, &[Value::I32(3)]);

    assert_eq!(&*get_local.call(&mut store, &[])?, &[Value::I32(1)]);
    assert_eq!(&*size_local.call(&mut store, &[])?, &[Value::I32(3)]);
    assert!(set_local.call(&mut store, &[])?.is_empty());
    assert_eq!(&*call_local.call(&mut store, &[])?, &[Value::I32(42)]);
    assert_eq!(&*grow_local.call(&mut store, &[])?, &[Value::I32(3)]);
    assert_eq!(&*size_local.call(&mut store, &[])?, &[Value::I32(4)]);

    Ok(())
}

#[compiler_test(issues)]
fn issue_memory_atomic_notify_stack_offset(mut config: crate::Config) -> Result<()> {
    let store = config.store();
    let wat = r#"
    (module
      (table 1 externref)
      (memory 7)
      (func
        loop
          table.size
          table.size
          memory.atomic.notify
          unreachable
        end))
    "#;

    let _module = Module::new(&store, wat)?;
    Ok(())
}

#[compiler_test(issues)]
fn atomic_cmpxchg(mut config: crate::Config) -> Result<()> {
    let mut features = config.features.clone().unwrap_or_default();
    features.threads(true);
    config.set_features(features);

    let mut store = config.store();
    let wat = r#"
    (module
      (memory 1)
      (global $g (mut i32) (i32.const 0))
      (func (export "f") (param $addr i32) (param $exp i32) (param $new i32) (result i32)
        (local $old i32)
        (i32.store (i32.const 16) (i32.const 42))
        (global.get $g) (global.get $g) (global.get $g) (global.get $g) ;; R8..R11 busy
        (local.set $old
          (i32.atomic.rmw.cmpxchg (local.get $addr) (local.get $exp) (local.get $new)))
        drop drop drop drop
        (i32.add (i32.mul (local.get $old) (i32.const 1000)) (i32.load (i32.const 16)))))
    "#;

    let module = Module::new(&store, wat)?;
    let instance = Instance::new(&mut store, &module, &imports! {})?;
    let f: TypedFunction<(i32, i32, i32), i32> =
        instance.exports.get_typed_function(&store, "f")?;

    assert_eq!(f.call(&mut store, 0, 0, 7)?, 0_42);
    assert_eq!(f.call(&mut store, 0, 0, 9)?, 7_042);
    assert_eq!(f.call(&mut store, 0, 7, 11)?, 7_042);
    assert_eq!(f.call(&mut store, 0, 11, 0)?, 11_042);

    Ok(())
}

#[compiler_test(issues)]
fn atomic_rmw_add_race(mut config: crate::Config) -> Result<()> {
    const THREADS: i32 = 8;
    const ITERS_PER_THREAD: i32 = 1_000_000;
    const MEMORY_PAGES: usize = 64;
    const MEMORY_SIZE: usize = MEMORY_PAGES * WASM_PAGE_SIZE;

    let mut features = config.features.clone().unwrap_or_default();
    features.threads(true);
    config.set_features(features);

    let wat = r#"
    (module
      (import "env" "memory" (memory 64 64 shared))
      (func (export "add")
        (local $i i32)
        (local.set $i (i32.const 1000000))
        (loop $add
          (drop (i32.atomic.rmw.add (i32.const 1024) (i32.const 4)))
          (local.set $i (i32.sub (local.get $i) (i32.const 1)))
          (br_if $add (local.get $i))))
      (func (export "or_zero")
        (local $i i32) (local $z i32)
        (local.set $i (i32.const 10000000))
        (loop $or
          (drop (i32.atomic.rmw.or (i32.const 1024) (local.get $z)))
          (local.set $i (i32.sub (local.get $i) (i32.const 1)))
          (br_if $or (local.get $i)))))
    "#;

    let mut store = config.store();
    let memory = Memory::new(
        &mut store,
        MemoryType::new(MEMORY_PAGES as u32, Some(MEMORY_PAGES as u32), true),
    )?;
    let shared_memory = memory.as_shared(&store).context("memory is not shared")?;

    std::thread::scope(|s| {
        for export in std::iter::repeat_n("add", THREADS as usize)
            .chain(std::iter::repeat_n("or_zero", THREADS as usize))
        {
            let config = config.clone();
            let shared_memory = shared_memory.clone();
            s.spawn(move || {
                let result: Result<()> = (|| {
                    let mut store = config.store();
                    let module = Module::new(&store, wat)?;
                    let memory = shared_memory.attach(&mut store);
                    let imports = imports! {
                        "env" => {
                            "memory" => memory,
                        }
                    };
                    let instance = Instance::new(&mut store, &module, &imports)?;
                    let function = instance
                        .exports
                        .get_typed_function::<(), ()>(&store, export)?;
                    function.call(&mut store)?;
                    Ok(())
                })();
                result.unwrap();
            });
        }
    });

    let view = memory.view(&store);
    let mut counter = [0; 4];
    view.read(1024, &mut counter)?;
    let good = i32::from_le_bytes(counter);
    assert_eq!(good, THREADS * ITERS_PER_THREAD * 4);

    let mut scan = vec![0; MEMORY_SIZE];
    view.read(0, &mut scan)?;
    // Skip place where we accumulated the value.
    scan[1024..1028].fill(0);
    // Check the rest of the memory is not accidentally modified.
    let bad = scan.iter().filter(|byte| **byte != 0).count() as i32;
    assert_eq!(bad, 0);

    Ok(())
}

fn gen_wat_sum_function(arguments: usize) -> String {
    assert!(arguments > 0);
    let arg_types = std::iter::repeat_n("i64", arguments).collect_vec();
    let params = (0..arguments)
        .map(|idx| format!("(param $p{} i64)", idx + 1))
        .collect_vec();
    let fn_body = (2..=arguments)
        .map(|idx| format!("local.get $p{idx}\ni64.add"))
        .collect_vec();

    format!(
        r#"
    (module
    (type $sum_t (func (param {}) (result i64)))
    (func $sum_f (type $sum_t)
    {}
    (result i64)
    local.get $p1
    {}
    )
    (export "sum" (func $sum_f)))
    "#,
        arg_types.join(" "),
        params.join(" "),
        fn_body.join("\n")
    )
}

#[compiler_test(issues)]
fn huge_number_of_arguments_fn(
    mut config: crate::Config,
) -> Result<(), Box<dyn std::error::Error>> {
    for params in [1, 10, 100, 500, 1000] {
        println!("Testing sum fn with {params} parameters");
        let mut store = config.store();
        let wat_body = gen_wat_sum_function(params as usize);
        let wat = wat2wasm(wat_body.as_bytes())
            .with_context(|| format!("Cannot build sum function with {params} parameters"))?;

        let mut env = FunctionEnv::new(&mut store, ());
        let module = Module::new(&store, wat).unwrap();
        let imports: Imports = imports! {};
        let instance = Instance::new(&mut store, &module, &imports)?;
        let args = (1..=params).map(Value::I64).collect_vec();
        let result = instance
            .exports
            .get_function("sum")?
            .call(&mut store, &args)
            .unwrap();
        assert_eq!(&Value::I64((1..=params).sum()), result.first().unwrap());
    }

    Ok(())
}

#[cfg(feature = "llvm")]
#[compiler_test(issues)]
fn compiler_debug_dir_test(mut config: crate::Config) {
    use tempfile::TempDir;
    use wasmer_compiler::EngineBuilder;
    use wasmer_compiler_llvm::LLVMCallbacks;

    let mut compiler_config = wasmer_compiler_llvm::LLVM::default();
    let temp = TempDir::new().expect("temp folder creation failed");
    compiler_config.callbacks(Some(LLVMCallbacks::new(temp.path().to_path_buf()).unwrap()));
    let mut store = Store::new(EngineBuilder::new(compiler_config));

    let mut wat = include_str!("../wast/wasmer/fac.wast").to_string();
    wat.truncate(
        wat.find("(assert_return")
            .expect("assert expected in the test"),
    );

    assert!(Module::new(&store, wat).is_ok());
}

#[compiler_test(issues)]
fn issue_5795_memory_reset_size(mut config: crate::Config) {
    // TODO: V8 appears to handle this differently
    if config.compiler == crate::Compiler::V8 {
        return;
    }

    let wasm_bytes = wat2wasm(
        r#"
(module
   (memory (export "memory") 1 65536)
   (func (export "mem_size") (result i32)
       memory.size)
   (func (export "grow") (param i32) (result i32)
       local.get 0
       memory.grow))
"#
        .as_bytes(),
    )
    .expect("wat2wasm must succeed");

    let mut store = config.store();
    let module = Module::new(&store, wasm_bytes).unwrap();
    let instance = Instance::new(&mut store, &module, &imports! {}).unwrap();
    let memory = instance.exports.get_memory("memory").unwrap();

    let _ = memory.grow(&mut store, 999).unwrap();
    memory.reset(&mut store);

    assert_eq!(memory.size(&store).bytes().0, 0);
    assert_eq!(memory.view(&store).size().0, 0);

    assert_eq!(memory.grow(&mut store, 1).unwrap().0, 0);

    assert_eq!(memory.view(&store).size().0, 1);
}

#[compiler_test(issues)]
fn issue_exnref_global(mut config: crate::Config) {
    if config.compiler == crate::Compiler::Singlepass {
        return;
    }

    let wasm_bytes = wat2wasm(
        r#"
(module
  (global (mut exnref) ref.null exn)
  (func (export "run")
    (local exnref)
    global.get 0
    local.set 0))
"#
        .as_bytes(),
    )
    .unwrap();

    let mut store = config.store();
    let module = Module::new(&store, wasm_bytes).unwrap();
    let instance = Instance::new(&mut store, &module, &imports! {}).unwrap();
    instance
        .exports
        .get_function("run")
        .unwrap()
        .call(&mut store, &[])
        .unwrap();
}

/// Exception payloads must use the VM's RawValue slots in both directions.
#[compiler_test(issues)]
fn issue_7036_exception_payload(mut config: crate::Config) -> Result<()> {
    if config.compiler == crate::Compiler::Singlepass {
        return Ok(());
    }

    // The VMExceptionRef is unsupported for V8
    if config.compiler == crate::Compiler::V8 {
        return Ok(());
    }

    let cases = [
        ("", "", vec![]),
        ("f64", "(f64.const 121894)", vec![Value::F64(121894.0)]),
        (
            "f32 f64",
            "(f32.const -1.5) (f64.const 121894)",
            vec![Value::F32(-1.5), Value::F64(121894.0)],
        ),
        (
            "f64 f32",
            "(f64.const 121894) (f32.const -1.5)",
            vec![Value::F64(121894.0), Value::F32(-1.5)],
        ),
        (
            "i32 f64",
            "(i32.const 7) (f64.const 121894)",
            vec![Value::I32(7), Value::F64(121894.0)],
        ),
        (
            "i64 i64",
            "(i64.const 5) (i64.const 6)",
            vec![Value::I64(5), Value::I64(6)],
        ),
        (
            "f32 f32",
            "(f32.const -1.5) (f32.const 2.5)",
            vec![Value::F32(-1.5), Value::F32(2.5)],
        ),
        (
            "i32 i32 i32 i32 i32",
            "(i32.const 1) (i32.const 2) (i32.const 3) (i32.const 4) (i32.const 5)",
            (1..=5).map(Value::I32).collect(),
        ),
    ];

    let mut store = config.store();
    for (types, values, expected) in cases {
        let wat = format!(
            r#"(module
                (tag $e (export "tag") (param {types}))
                (func (export "throw")
                    (throw $e {values}))
                (func (export "catch") (param exnref) (result {types})
                    (block $caught (result {types})
                        (try_table (catch $e $caught)
                            (throw_ref (local.get 0)))
                        unreachable)))"#
        );
        let module = Module::new(&store, wat2wasm(wat.as_bytes())?)?;
        let instance = Instance::new(&mut store, &module, &imports! {})?;
        let error = instance
            .exports
            .get_function("throw")?
            .call(&mut store, &[])
            .expect_err("the function must throw");
        let exception = error.to_exception().expect("expected a Wasm exception");
        assert_eq!(exception.payload(&mut store), expected, "payload: {types}");

        let tag: &Tag = instance.exports.get::<Tag>("tag")?;
        let host_exception = Exception::new(&mut store, tag, &expected);
        let catch = instance.exports.get_function("catch")?;
        for exception in [exception, host_exception] {
            let result = catch.call(&mut store, &[Value::ExceptionRef(Some(exception))])?;
            assert_eq!(result.as_ref(), expected, "catch: {types}");
        }
    }
    Ok(())
}

#[cfg(not(target_os = "windows"))]
#[compiler_test(issues)]
fn issue_6004_exception(mut config: crate::Config) {
    let wasm_bytes = wat2wasm(
        r#"
(module
  (tag $e)

  (func (export "throw-expect-42") (result i32)
    (block $h1 (result exnref)
      (try_table (result exnref) (catch_all_ref $h1)
        (block $h2 (result exnref)
          (try_table (result exnref) (catch_ref $e $h2)
            (throw $e)
          )
        )
        (i32.const 42)
        (return)
      )
    )
    (drop)
    (i32.const 1)
  )
)
"#
        .as_bytes(),
    )
    .expect("wat2wasm must succeed");

    let mut store = config.store();
    let module = match Module::new(&store, wasm_bytes) {
        Err(CompileError::Validate(message))
            if message.contains("exceptions proposal not enabled") =>
        {
            // Skip the test in that case.
            return;
        }
        Ok(module) => module,
        _ => unreachable!(),
    };
    let instance = Instance::new(&mut store, &module, &imports! {}).unwrap();
    let result = instance
        .exports
        .get_function("throw-expect-42")
        .unwrap()
        .call(&mut store, &[])
        .unwrap();
    assert_eq!(&Value::I32(42), result.first().unwrap());
}

#[cfg(not(target_os = "windows"))]
#[compiler_test(issues)]
fn issue_5719_shared_catch_clause_block(mut config: crate::Config) {
    let wasm_bytes = wat2wasm(
        r#"
(module
    (tag $err (param))
    (tag $err2 (param))
    (export "f" (func $f))
    (func $f (result i32)
        block
            block
                try_table (catch $err 0) (catch $err2 0)
                    throw $err2
                end
                unreachable
            end
            i32.const 42
            return
        end
        i32.const 13
        return
    )
)
"#
        .as_bytes(),
    )
    .expect("wat2wasm must succeed");

    let mut store = config.store();
    let module = match Module::new(&store, wasm_bytes) {
        Err(CompileError::Validate(message))
            if message.contains("exceptions proposal not enabled") =>
        {
            // Skip the test in that case.
            return;
        }
        Ok(module) => module,
        _ => unreachable!(),
    };
    let instance = Instance::new(&mut store, &module, &imports! {}).unwrap();
    let result = instance
        .exports
        .get_function("f")
        .unwrap()
        .call(&mut store, &[])
        .unwrap();
    assert_eq!(&Value::I32(42), result.first().unwrap());
}

#[compiler_test(issues)]
fn issue_4169_funcref_externref_import(mut config: crate::Config) -> Result<()> {
    let wasm_bytes = wat2wasm(
        r#"
        (module
            (type $t0 (func (param funcref externref)))
            (import "" "" (func $hello (type $t0)))
        )
        "#
        .as_bytes(),
    )
    .unwrap();

    let mut store = config.store();
    let module = Module::new(&store, wasm_bytes).unwrap();
    let imports: Imports = imports! {
        "" => {
            "" => Function::new_typed(
                &mut store,
                |_fr: Option<Function>, _er: Option<ExternRef>| {},
            ),
        }
    };

    let _instance = Instance::new(&mut store, &module, &imports)?;

    Ok(())
}

#[cfg(feature = "llvm")]
#[compiler_test(issues)]
fn issue_return_call_import(mut config: crate::Config) -> Result<()> {
    if config.compiler != crate::Compiler::LLVM {
        return Ok(());
    }

    let mut features = wasmer::sys::Features::new();
    features.tail_call(true);
    config.set_features(features);

    let mut store = config.store();
    let wasm_bytes = wat2wasm(
        br#"
        (module
            (type $t0 (func (param i32) (result i32)))
            (import "env" "add_one" (func $add_one (type $t0)))
            (memory 1 1)
            (func (export "run") (param i32) (result i32)
                local.get 0
                return_call $add_one
            )
        )
        "#,
    )?;

    let module = Module::new(&store, wasm_bytes)?;
    let imports: Imports = imports! {
        "env" => {
            "add_one" => Function::new_typed(&mut store, |value: i32| value + 1),
        }
    };
    let instance = Instance::new(&mut store, &module, &imports)?;
    let result = instance
        .exports
        .get_function("run")?
        .call(&mut store, &[Value::I32(41)])?;

    assert_eq!(&*result, &[Value::I32(42)]);

    Ok(())
}

#[cfg(feature = "llvm")]
#[compiler_test(issues)]
fn issue_return_call_import_without_m0(mut config: crate::Config) -> Result<()> {
    if config.compiler != crate::Compiler::LLVM {
        return Ok(());
    }

    let mut features = wasmer::sys::Features::new();
    features.tail_call(true);
    config.set_features(features);
    let mut store = config.store();

    let provider = Module::new(
        &store,
        r#"(module
            (memory 1 1)
            (data (i32.const 0) "\49\00\00\00")
            (func (export "read") (param i32 i32) (result i32)
                i32.const 0 i32.load local.get 0 i32.add))"#,
    )?;
    assert_eq!(
        provider.info().m0_pass_param_enabled,
        !config.dynamic_memory
    );
    let provider = Instance::new(&mut store, &provider, &imports! {})?;
    let foreign = provider.exports.get_function("read")?.clone();
    let host = Function::new_typed(&mut store, |value: i32, _: i32| value + 101);

    let caller = Module::new(
        &store,
        r#"(module
            (import "env" "read" (func $read (param i32 i32) (result i32)))
            (func (export "direct") (param i32 i32) (result i32)
                local.get 0 local.get 1 call $read)
            (func (export "tail") (param i32 i32) (result i32)
                local.get 0 local.get 1 return_call $read
                unreachable))"#,
    )?;
    assert!(!caller.info().m0_pass_param_enabled);

    // Exercise both imported-call ABI branches. A tail call must not execute
    // the unreachable instruction, even when the callee requires an m0 argument.
    for (target, expected) in [(foreign, 73), (host, 101)] {
        let instance = Instance::new(
            &mut store,
            &caller,
            &imports! { "env" => { "read" => target } },
        )?;
        for name in ["direct", "tail"] {
            let run: TypedFunction<(i32, i32), i32> =
                instance.exports.get_typed_function(&store, name)?;
            assert_eq!(run.call(&mut store, 0, 37)?, expected);
        }
    }

    Ok(())
}

#[cfg(feature = "llvm")]
#[compiler_test(issues)]
fn issue_return_call_indirect_mixed_local_import(mut config: crate::Config) -> Result<()> {
    if config.compiler != crate::Compiler::LLVM {
        return Ok(());
    }

    let mut features = wasmer::sys::Features::new();
    features.tail_call(true);
    config.set_features(features);

    let mut store = config.store();
    let wasm_bytes = wat2wasm(
        br#"
        (module
            (type $t0 (func (param i32) (result i32)))
            (import "env" "add_one" (func $add_one (type $t0)))
            (memory 1 1)
            (table 2 funcref)
            (elem (i32.const 0) func $add_one $add_ten)
            (func $add_ten (type $t0) (param i32) (result i32)
                local.get 0
                i32.const 10
                i32.add
            )
            (func $dispatch (param i32 i32) (result i32)
                local.get 0
                local.get 1
                return_call_indirect (type $t0)
            )
            (func (export "run") (param i32 i32) (result i32)
                local.get 0
                local.get 1
                call $dispatch
            )
        )
        "#,
    )?;

    let module = Module::new(&store, wasm_bytes)?;
    let imports: Imports = imports! {
        "env" => {
            "add_one" => Function::new_typed(&mut store, |value: i32| value + 1),
        }
    };
    let instance = Instance::new(&mut store, &module, &imports)?;
    let run = instance.exports.get_function("run")?;

    let imported = run.call(&mut store, &[Value::I32(41), Value::I32(0)])?;
    assert_eq!(&*imported, &[Value::I32(42)]);

    let local = run.call(&mut store, &[Value::I32(32), Value::I32(1)])?;
    assert_eq!(&*local, &[Value::I32(42)]);

    Ok(())
}

#[cfg(feature = "llvm")]
#[compiler_test(issues)]
fn issue_return_call_sret_multivalue(mut config: crate::Config) -> Result<()> {
    if config.compiler != crate::Compiler::LLVM {
        return Ok(());
    }

    let mut features = wasmer::sys::Features::new();
    features.tail_call(true);
    config.set_features(features);

    let mut store = config.store();
    let wasm_bytes = wat2wasm(
        br#"
        (module
            (type $t0 (func (result i64 i64 i64)))
            (func $values (type $t0) (result i64 i64 i64)
                i64.const 11
                i64.const 22
                i64.const 33
            )
            (func (export "run") (type $t0) (result i64 i64 i64)
                return_call $values
            )
        )
        "#,
    )?;

    let module = Module::new(&store, wasm_bytes)?;
    let instance = Instance::new(&mut store, &module, &imports! {})?;
    let run: TypedFunction<(), (i64, i64, i64)> =
        instance.exports.get_typed_function(&store, "run")?;

    assert_eq!(run.call(&mut store)?, (11, 22, 33));

    Ok(())
}

#[cfg(feature = "llvm")]
#[compiler_test(issues)]
fn issue_return_call_indirect_import(mut config: crate::Config) -> Result<()> {
    // Reproducer for LLVM `musttail` selection based only on wasm signatures:
    // the caller has static memory and therefore an `m0` parameter, but the
    // imported target does not.
    if config.compiler != crate::Compiler::LLVM {
        return Ok(());
    }

    let mut features = wasmer::sys::Features::new();
    features.tail_call(true);
    config.set_features(features);

    let mut store = config.store();
    let wasm_bytes = wat2wasm(
        br#"
        (module
            (type $t0 (func (param i32) (result i32)))
            (import "env" "add_one" (func $add_one (type $t0)))
            (memory 1 1)
            (table 1 funcref)
            (elem (i32.const 0) func $add_one)
            (func $dispatch (param i32) (result i32)
                local.get 0
                i32.const 0
                return_call_indirect (type $t0)
            )
            (func (export "run") (param i32) (result i32)
                local.get 0
                call $dispatch
            )
        )
        "#,
    )?;

    let module = Module::new(&store, wasm_bytes)?;
    let imports: Imports = imports! {
        "env" => {
            "add_one" => Function::new_typed(&mut store, |value: i32| value + 1),
        }
    };
    let instance = Instance::new(&mut store, &module, &imports)?;
    let result = instance
        .exports
        .get_function("run")?
        .call(&mut store, &[Value::I32(41)])?;

    assert_eq!(&*result, &[Value::I32(42)]);

    Ok(())
}

#[compiler_test(issues)]
fn issue_6334_foldable_comparison_expressions(mut config: crate::Config) -> Result<()> {
    if config.compiler != crate::Compiler::Singlepass {
        return Ok(());
    }

    let mut store = config.store();
    let wasm_bytes = wat2wasm(
        br#"
        (module
            (func (export "i32_ge_u_false") (result i32)
                i32.const 1
                i32.const 2
                i32.ge_u
            )
            (func (export "i32_ge_u_true") (result i32)
                i32.const 2
                i32.const 1
                i32.ge_u
            )
            (func (export "i32_gt_u_false") (result i32)
                i32.const 1
                i32.const 2
                i32.gt_u
            )
            (func (export "i32_gt_u_true") (result i32)
                i32.const 2
                i32.const 1
                i32.gt_u
            )
            (func (export "i32_eq_false") (result i32)
                i32.const 1
                i32.const 2
                i32.eq
            )
            (func (export "i32_eq_true") (result i32)
                i32.const 2
                i32.const 2
                i32.eq
            )
            (func (export "i32_ne_false") (result i32)
                i32.const 2
                i32.const 2
                i32.ne
            )
            (func (export "i32_ne_true") (result i32)
                i32.const 1
                i32.const 2
                i32.ne
            )
            (func (export "i64_ge_u_false") (result i32)
                i64.const 1
                i64.const 2
                i64.ge_u
            )
            (func (export "i64_ge_u_true") (result i32)
                i64.const 2
                i64.const 1
                i64.ge_u
            )
            (func (export "i64_gt_u_false") (result i32)
                i64.const 1
                i64.const 2
                i64.gt_u
            )
            (func (export "i64_gt_u_true") (result i32)
                i64.const 2
                i64.const 1
                i64.gt_u
            )
            (func (export "i64_eq_false") (result i32)
                i64.const 1
                i64.const 2
                i64.eq
            )
            (func (export "i64_eq_true") (result i32)
                i64.const 2
                i64.const 2
                i64.eq
            )
            (func (export "i64_ne_false") (result i32)
                i64.const 2
                i64.const 2
                i64.ne
            )
            (func (export "i64_ne_true") (result i32)
                i64.const 1
                i64.const 2
                i64.ne
            )
        )
        "#,
    )?;

    let module = Module::new(&store, wasm_bytes)?;
    let instance = Instance::new(&mut store, &module, &imports! {})?;

    let i32_ge_u_false: TypedFunction<(), i32> = instance
        .exports
        .get_typed_function(&store, "i32_ge_u_false")?;
    let i32_ge_u_true: TypedFunction<(), i32> = instance
        .exports
        .get_typed_function(&store, "i32_ge_u_true")?;
    let i32_gt_u_false: TypedFunction<(), i32> = instance
        .exports
        .get_typed_function(&store, "i32_gt_u_false")?;
    let i32_gt_u_true: TypedFunction<(), i32> = instance
        .exports
        .get_typed_function(&store, "i32_gt_u_true")?;
    let i32_eq_false: TypedFunction<(), i32> = instance
        .exports
        .get_typed_function(&store, "i32_eq_false")?;
    let i32_eq_true: TypedFunction<(), i32> =
        instance.exports.get_typed_function(&store, "i32_eq_true")?;
    let i32_ne_false: TypedFunction<(), i32> = instance
        .exports
        .get_typed_function(&store, "i32_ne_false")?;
    let i32_ne_true: TypedFunction<(), i32> =
        instance.exports.get_typed_function(&store, "i32_ne_true")?;
    let i64_ge_u_false: TypedFunction<(), i32> = instance
        .exports
        .get_typed_function(&store, "i64_ge_u_false")?;
    let i64_ge_u_true: TypedFunction<(), i32> = instance
        .exports
        .get_typed_function(&store, "i64_ge_u_true")?;
    let i64_gt_u_false: TypedFunction<(), i32> = instance
        .exports
        .get_typed_function(&store, "i64_gt_u_false")?;
    let i64_gt_u_true: TypedFunction<(), i32> = instance
        .exports
        .get_typed_function(&store, "i64_gt_u_true")?;
    let i64_eq_false: TypedFunction<(), i32> = instance
        .exports
        .get_typed_function(&store, "i64_eq_false")?;
    let i64_eq_true: TypedFunction<(), i32> =
        instance.exports.get_typed_function(&store, "i64_eq_true")?;
    let i64_ne_false: TypedFunction<(), i32> = instance
        .exports
        .get_typed_function(&store, "i64_ne_false")?;
    let i64_ne_true: TypedFunction<(), i32> =
        instance.exports.get_typed_function(&store, "i64_ne_true")?;

    assert_eq!(i32_ge_u_false.call(&mut store)?, 0);
    assert_eq!(i32_ge_u_true.call(&mut store)?, 1);
    assert_eq!(i32_gt_u_false.call(&mut store)?, 0);
    assert_eq!(i32_gt_u_true.call(&mut store)?, 1);
    assert_eq!(i32_eq_false.call(&mut store)?, 0);
    assert_eq!(i32_eq_true.call(&mut store)?, 1);
    assert_eq!(i32_ne_false.call(&mut store)?, 0);
    assert_eq!(i32_ne_true.call(&mut store)?, 1);
    assert_eq!(i64_ge_u_false.call(&mut store)?, 0);
    assert_eq!(i64_ge_u_true.call(&mut store)?, 1);
    assert_eq!(i64_gt_u_false.call(&mut store)?, 0);
    assert_eq!(i64_gt_u_true.call(&mut store)?, 1);
    assert_eq!(i64_eq_false.call(&mut store)?, 0);
    assert_eq!(i64_eq_true.call(&mut store)?, 1);
    assert_eq!(i64_ne_false.call(&mut store)?, 0);
    assert_eq!(i64_ne_true.call(&mut store)?, 1);

    Ok(())
}

/// Regression test for LLVM `v128.load16x4_s` near memory end.
/// Default config must trap (`HeapAccessOutOfBounds`); non-volatile memops currently do not
/// as it's a dead load.
#[cfg(feature = "llvm")]
#[test]
fn issue_6401_llvm_v128_load16x4_s_oob() -> Result<()> {
    use wasmer_compiler::CompilerConfig;
    use wasmer_compiler::EngineBuilder;

    let wasm_bytes = wat2wasm(
        br#"
        (module
          (memory 1)
          (func (export "main")
              i32.const 0xFFFFFFFE
              v128.load16x4_s align=1
              drop
          )
        )
        "#,
    )?;

    let config = wasmer_compiler_llvm::LLVM::default();
    let mut store = Store::new(EngineBuilder::new(config));

    let module = Module::new(&store, &wasm_bytes)?;
    let instance = Instance::new(&mut store, &module, &imports! {})?;
    let result = instance
        .exports
        .get_function("main")?
        .call(&mut store, &[])
        .unwrap_err();
    assert_eq!(
        result.to_trap(),
        Some(wasmer_types::TrapCode::HeapAccessOutOfBounds)
    );

    let mut config = wasmer_compiler_llvm::LLVM::default();
    config.enable_non_volatile_memops();
    let mut store = Store::new(EngineBuilder::new(config));

    let module = Module::new(&store, wasm_bytes)?;
    let instance = Instance::new(&mut store, &module, &imports! {})?;
    let result = instance.exports.get_function("main")?.call(&mut store, &[]);
    assert!(result.is_ok());

    Ok(())
}

#[compiler_test(issues)]
fn issue_6534_declared_element_segment_with_global(config: crate::Config) -> Result<()> {
    // #6570
    if config.compiler == crate::Compiler::V8 {
        return Ok(());
    }

    let mut store = config.store();
    let wasm_bytes = wat2wasm(
        br#"
        (module
          (type $add_one_ty (func (param i32) (result i32)))
          (import "env" "g" (global funcref))
          (table 1 funcref)

          (elem declare funcref (global.get 0))

          (func (export "run") (param i32) (result i32)
            i32.const 0
            global.get 0
            table.set 0

            local.get 0
            i32.const 0
            call_indirect (type $add_one_ty))
        )
        "#,
    )?;

    let module = Module::new(&store, wasm_bytes)?;
    let add_one = Function::new_typed(&mut store, |value: i32| value + 1);
    let g = Global::new(&mut store, Value::FuncRef(Some(add_one)));
    let imports = imports! {
        "env" => {
            "g" => g,
        },
    };
    let instance = Instance::new(&mut store, &module, &imports)?;
    let run: TypedFunction<i32, i32> = instance.exports.get_typed_function(&store, "run")?;

    assert_eq!(run.call(&mut store, 41)?, 42);

    Ok(())
}

#[compiler_test(issues)]
fn nested_blocks_with_large_br_table(mut config: crate::Config) -> Result<()> {
    const MAX_NESTED_BLOCKS: usize = 4096;
    const MAX_BR_TABLE_VALUES: usize = 10_000;

    let mut store = config.store();

    let nested_blocks = MAX_NESTED_BLOCKS;
    let branch_depth = nested_blocks - 1;
    let branch_targets =
        std::iter::repeat_n(branch_depth.to_string(), MAX_BR_TABLE_VALUES).join(" ");
    let wat = format!(
        "(module
                (func (export \"run\") (result i32)
                    {}
                    i64.const 0
                    i32.const 100
                    br_table {}
                    {}
                    drop
                    i32.const 0))",
        "block (result i64)\n".repeat(nested_blocks),
        branch_targets,
        "end\n".repeat(nested_blocks),
    );

    let module = Module::new(&store, wat)?;
    let artifact_size = module.serialize()?.len();
    assert!(artifact_size < ByteSize::mib(1).as_u64() as usize);
    let instance = Instance::new(&mut store, &module, &imports! {})?;
    let run: TypedFunction<(), i32> = instance.exports.get_typed_function(&store, "run")?;
    assert_eq!(run.call(&mut store)?, 0);

    Ok(())
}

#[compiler_test(issues)]
fn functions_max_stack_usage(mut config: crate::Config) -> Result<()> {
    if config.compiler == crate::Compiler::V8 {
        return Ok(());
    }

    let mut store = config.store();
    let wasm_bytes = wat2wasm(
        br#"
        (module
            (func $foo (param i32 i32 i32 i32) (result i32)
                (local.get 0)
                (local.get 1)
                (local.get 2)
                (local.get 3)
                i32.add
                i32.add
                i32.add
            )
            (func $bar)
        )
        "#,
    )?;

    let module = Module::new(&store, wasm_bytes)?;
    let finished_functions_max_stack_usage = module
        .sys_artifact()
        .expect("sys back-end expected")
        .finished_functions_max_stack_usage()
        .expect("max stack usage must be available")
        .iter()
        .map(|(_, stack_usage)| *stack_usage)
        .collect_vec();

    match config.compiler {
        crate::Compiler::Singlepass => {
            assert!(finished_functions_max_stack_usage[0].is_some_and(|u| u >= 72));
            assert!(finished_functions_max_stack_usage[1].is_some_and(|u| u >= 40));
        }
        crate::Compiler::Cranelift | crate::Compiler::LLVM => {
            assert_eq!(finished_functions_max_stack_usage, [None, None])
        }
        crate::Compiler::V8 => unreachable!(),
    }

    Ok(())
}

#[compiler_test(issues)]
fn table_huge(config: crate::Config) -> Result<()> {
    if config.compiler == crate::Compiler::V8 {
        return Ok(());
    }

    // It's fine to create all these table per se, the failure will occur during instantiation.
    let mut store = config.store();
    Module::new(&store, "(module (table 10000000 funcref))")?;

    Table::new(
        &mut store,
        TableType::new(Type::FuncRef, 1, Some(10_000_000)),
        Value::FuncRef(None),
    )
    .unwrap();
    Table::new(
        &mut store,
        TableType::new(Type::FuncRef, 10_000_000, None),
        Value::FuncRef(None),
    )
    .unwrap();
    Table::new(
        &mut store,
        TableType::new(Type::FuncRef, 10_000_000, Some(10_000_000)),
        Value::FuncRef(None),
    )
    .unwrap();

    Ok(())
}

#[compiler_test(issues)]
fn table_import_element_type_mismatch(mut config: crate::Config) -> Result<()> {
    let mut store = config.store();
    let module = Module::new(
        &store,
        r#"(module (import "env" "table" (table 1 externref)))"#,
    )?;
    let table = Table::new(
        &mut store,
        TableType::new(Type::FuncRef, 1, None),
        Value::FuncRef(None),
    )?;
    let imports = imports! {
        "env" => {
            "table" => table,
        },
    };

    assert!(
        Instance::new(&mut store, &module, &imports).is_err(),
        "a funcref table was accepted for an externref table import"
    );

    Ok(())
}

#[cfg(feature = "llvm")]
fn static_memory_calls(enable_m0: bool) -> Result<()> {
    use wasmer_compiler::{BaseTunables, CompilerConfig, EngineBuilder, Tunables};
    use wasmer_compiler_llvm::{LLVM, LLVMCallbacks};

    fn read_preopt_ir(path: &Path) -> Result<Vec<String>> {
        let mut modules = Vec::new();
        for entry in fs::read_dir(path)? {
            let path = entry?.path();
            if path.is_dir() {
                modules.extend(read_preopt_ir(&path)?);
            } else if path.to_string_lossy().ends_with(".preopt.ll") {
                modules.push(fs::read_to_string(path)?);
            }
        }
        Ok(modules)
    }

    let temp = tempfile::tempdir()?;
    let mut config = LLVM::new();
    config.enable_m0_pass_param(enable_m0);
    config.callbacks(Some(LLVMCallbacks::new(temp.path().to_owned())?));

    let tunables = BaseTunables::new();
    assert!(matches!(
        tunables.memory_style(&MemoryType::new(1, Some(2), false)),
        MemoryStyle::Static
    ));
    let mut engine = EngineBuilder::new(config).engine();
    engine.set_tunables(tunables);
    let mut store = Store::new(engine);
    let module = Module::new(
        &store,
        r#"(module
            (type $unary (func (param i32) (result i32)))
            (import "host" "typed" (func $typed (type $unary)))
            (import "host" "dynamic" (func $dynamic (type $unary)))
            (memory (export "memory") 1 2)
            (table (export "table") 4 funcref)
            (elem (i32.const 0) $load $typed $dynamic)
            (data (i32.const 0) "\2a\00\00\00")
            (func $load (export "load") (type $unary)
                (i32.load (local.get 0)))
            (func (export "direct") (type $unary)
                (call $load (local.get 0)))
            (func (export "indirect") (param i32 i32) (result i32)
                (call_indirect (type $unary) (local.get 0) (local.get 1)))
            (func (export "host_calls") (type $unary)
                (i32.add (call $typed (local.get 0)) (call $dynamic (local.get 0))))
            (func (export "multi") (param i32) (result i32 i64 i32)
                (call $load (local.get 0))
                (i64.const 123456789)
                (i32.const 7))
            (func (export "grow") (result i32)
                (memory.grow (i32.const 1))))"#,
    )?;

    // Check the lowered ABI before executing it: functions and call trampolines
    // must agree, and disabling m0 must retain static memory code generation.
    let ir = read_preopt_ir(temp.path())?;
    assert!(!ir.is_empty());
    assert_eq!(ir.iter().any(|ir| ir.contains("%m0_base_ptr")), enable_m0);
    assert_eq!(
        ir.iter().any(|ir| ir.contains("%trmpl_m0_base_ptr")),
        enable_m0
    );
    assert!(ir.iter().all(|ir| !ir.contains("load_offset_end")));

    let typed = Function::new_typed(&mut store, |value: i32| value + 10);
    let dynamic = Function::new(
        &mut store,
        FunctionType::new([Type::I32], [Type::I32]),
        |args| Ok(vec![Value::I32(args[0].unwrap_i32() + 20)]),
    );
    let imports = imports! { "host" => { "typed" => typed, "dynamic" => dynamic } };
    // Exercise the serialized artifact too: its trampolines must retain this ABI.
    let serialized = module.serialize()?;
    let module = unsafe { Module::deserialize(&store, serialized)? };
    let instance = Instance::new(&mut store, &module, &imports)?;
    let direct = instance
        .exports
        .get_typed_function::<i32, i32>(&store, "direct")?;
    assert_eq!(direct.call(&mut store, 0)?, 42);
    let indirect = instance
        .exports
        .get_typed_function::<(i32, i32), i32>(&store, "indirect")?;
    assert_eq!(indirect.call(&mut store, 0, 0)?, 42);
    assert_eq!(indirect.call(&mut store, 7, 1)?, 17);
    assert_eq!(indirect.call(&mut store, 7, 2)?, 27);
    assert_eq!(
        &*instance
            .exports
            .get_function("host_calls")?
            .call(&mut store, &[Value::I32(7)])?,
        &[Value::I32(44)]
    );
    assert_eq!(
        &*instance
            .exports
            .get_function("multi")?
            .call(&mut store, &[Value::I32(0)])?,
        &[Value::I32(42), Value::I64(123456789), Value::I32(7)]
    );
    let memory = instance.exports.get_memory("memory")?;
    let base = memory.view(&store).data_ptr();
    let grow = instance
        .exports
        .get_typed_function::<(), i32>(&store, "grow")?;
    assert_eq!(grow.call(&mut store)?, 1);
    assert_eq!(memory.view(&store).data_ptr(), base);
    memory.view(&store).write(65536, &99_i32.to_le_bytes())?;
    assert_eq!(direct.call(&mut store, 65536)?, 99);
    assert_eq!(indirect.call(&mut store, 65536, 0)?, 99);
    assert!(direct.call(&mut store, 131072).is_err());
    assert_eq!(grow.call(&mut store)?, -1);

    if !enable_m0 {
        // A runtime-populated table entry must not be dispatched using the m0
        // optimization's assumptions about the original element initializer.
        let load = instance.exports.get_function("load")?.clone();
        instance
            .exports
            .get_table("table")?
            .set(&mut store, 3, Value::FuncRef(Some(load)))?;
        assert_eq!(indirect.call(&mut store, 65536, 3)?, 99);
    }
    Ok(())
}

#[cfg(feature = "llvm")]
#[test]
fn llvm_static_memory_without_m0() -> Result<()> {
    static_memory_calls(false)
}

#[cfg(feature = "llvm")]
#[test]
fn llvm_static_memory_with_m0() -> Result<()> {
    static_memory_calls(true)
}

#[compiler_test(issues)]
fn i32_clz_ctz_after_i64_wrap(config: crate::Config) -> Result<()> {
    let mut store = if config.compiler == crate::Compiler::Singlepass {
        use wasmer::sys::{CpuFeature, EngineBuilder, Target};

        let target = Target::default();
        let mut cpu_features = *target.cpu_features();
        cpu_features.remove(CpuFeature::LZCNT);
        let target = Target::new(target.triple().clone(), cpu_features);
        let compiler = config.compiler_config(
            config.canonicalize_nans,
            config.allow_unaligned_memory_accesses,
        );
        let engine = EngineBuilder::new(compiler)
            .set_target(Some(target))
            .engine();
        Store::new(engine)
    } else {
        config.store()
    };
    let wat = r#"
    (module
      (type (;0;) (func (param i64) (result i32)))
      (export "clz" (func 0))
      (export "ctz" (func 1))
      (func (;0;) (type 0) (param $x i64) (result i32)
        (local $t i32)
        i64.const 1
        i64.const 2
        i64.const 3
        i64.const 4
        local.get $x
        drop
        local.get $x
        drop
        local.get $x
        drop
        local.get $x
        drop
        drop
        drop
        drop
        drop
        local.get $x
        local.get $x
        local.get $x
        local.get $x
        local.get $x
        i32.wrap_i64
        local.set $t
        drop
        drop
        drop
        drop
        local.get $t
        i32.clz
      )
      (func (;1;) (type 0) (param $x i64) (result i32)
        (local $t i32)
        local.get $x
        local.get $x
        local.get $x
        local.get $x
        local.get $x
        i32.wrap_i64
        local.set $t
        drop
        drop
        drop
        drop
        local.get $t
        i32.ctz
      )
    )
    "#;
    let module = Module::new(&store, wat)?;
    let instance = Instance::new(&mut store, &module, &imports! {})?;
    let clz: TypedFunction<i64, i32> = instance.exports.get_typed_function(&store, "clz")?;
    let ctz: TypedFunction<i64, i32> = instance.exports.get_typed_function(&store, "ctz")?;

    for upper in [0_u64, 1, 0x8000_0000, 0xffff_ffff] {
        for lower in [0_u32, 1, 2, 0x8000_0000, 0xffff_ffff] {
            let input = ((upper << 32) | u64::from(lower)) as i64;
            assert_eq!(
                clz.call(&mut store, input)?,
                lower.leading_zeros() as i32,
                "clz({input:#x})"
            );
            assert_eq!(
                ctz.call(&mut store, input)?,
                lower.trailing_zeros() as i32,
                "ctz({input:#x})"
            );
        }
    }
    Ok(())
}

#[compiler_test(control_flow)]
fn implicit_else_reclaims_inputs(config: crate::Config) -> Result<()> {
    for param_count in [0, 1, 2] {
        // Cover register inputs, spills, and both ARM64 stack-alignment parities.
        for prefix_count in [0, 4, 31, 32] {
            let types = " i64".repeat(param_count);
            let block_type = if param_count == 0 { "" } else { "(type $pass)" };
            let pushes = "local.get $value\n".repeat(prefix_count + param_count);
            let drops = "drop\n".repeat(prefix_count);
            let checks = "local.get $expected i64.ne if unreachable end\n".repeat(param_count);
            let replace = "drop\n".repeat(param_count) + &"i64.const 42\n".repeat(param_count);
            for (name, body, explicit_else, true_reachable, true_result) in [
                ("empty", "", false, true, 123),
                ("replace", replace.as_str(), false, true, 42),
                ("branch", "br 0", false, true, 123),
                ("unreachable", "unreachable", false, false, 123),
                (
                    "nested-unreachable",
                    "unreachable block i32.const 0 if end end",
                    false,
                    false,
                    123,
                ),
                ("explicit-else", replace.as_str(), true, true, 42),
            ] {
                let else_text = if explicit_else { "else" } else { "" };
                let wat = format!(
                    r#"(module
                        (type $pass (func (param {types}) (result {types})))
                        (func $probe)
                        (func (export "check")
                            (param $value i64) (param $condition i32) (param $expected i64)
                            (result i32) (local $remaining i32)
                            i32.const 400000 local.set $remaining
                            loop
                                {pushes}
                                local.get $condition
                                if {block_type} {body} {else_text} end
                                {checks}
                                {drops}
                                call $probe
                                local.get $remaining i32.const 1 i32.sub
                                local.tee $remaining br_if 0
                            end
                            i32.const 1))"#
                );
                let mut store = config.store();
                let module = Module::new(&store, &wat)?;
                let instance = Instance::new(&mut store, &module, &imports! {})?;
                let check = instance
                    .exports
                    .get_typed_function::<(i64, i32, i64), i32>(&store, "check")?;
                for condition in 0..=i32::from(true_reachable) {
                    let expected = if condition == 0 { 123 } else { true_result };
                    // A return-value assertion alone misses leaked native stack slots:
                    // the function epilogue restores SP from FP. Repetition exposes
                    // the leak, and the nonrecursive probe touches the stack on every
                    // iteration so an imbalance traps at the stack's guard page.
                    let result = check
                        .call(&mut store, 123, condition, expected)
                        .with_context(|| {
                            format!(
                                "{name}: params={param_count}, prefix={prefix_count}, condition={condition}"
                            )
                        })?;
                    assert_eq!(result, 1);
                }
            }
        }
    }

    Ok(())
}

#[compiler_test(issues)]
fn table_mismatch_types(mut config: crate::Config) -> Result<()> {
    if config.compiler == crate::Compiler::V8 {
        return Ok(());
    }

    let mut store = config.store();
    let table = Table::new(
        &mut store,
        TableType::new(Type::ExternRef, 0, Some(1)),
        Value::ExternRef(None),
    )?;
    let funcref = Function::new_typed(&mut store, || {});

    let result = Table::new(
        &mut store,
        TableType::new(Type::ExternRef, 1, Some(1)),
        Value::FuncRef(Some(funcref.clone())),
    );
    assert!(result.is_err());

    let result = table.grow(&mut store, 1, Value::FuncRef(Some(funcref.clone())));
    assert!(result.is_err());
    assert_eq!(table.size(&store), 0);
    assert_eq!(table.get(&mut store, 0), None);

    let table = Table::new(
        &mut store,
        TableType::new(Type::FuncRef, 0, Some(1)),
        Value::FuncRef(None),
    )?;
    let externref = ExternRef::new(&mut store, 42usize);

    let result = table.grow(&mut store, 1, Value::ExternRef(Some(externref)));
    assert!(result.is_err());
    assert_eq!(table.size(&store), 0);
    assert_eq!(table.get(&mut store, 0), None);

    let table = Table::new(
        &mut store,
        TableType::new(Type::ExternRef, 1, Some(1)),
        Value::ExternRef(None),
    )?;

    let result = table.set(&mut store, 0, Value::FuncRef(Some(funcref)));
    assert!(result.is_err());
    assert!(matches!(
        table.get(&mut store, 0),
        Some(Value::ExternRef(None))
    ));

    let result = table.set(&mut store, 0, Value::I32(42));
    assert!(result.is_err());
    assert!(matches!(
        table.get(&mut store, 0),
        Some(Value::ExternRef(None))
    ));

    let table = Table::new(
        &mut store,
        TableType::new(Type::FuncRef, 1, Some(1)),
        Value::FuncRef(None),
    )?;
    let externref = ExternRef::new(&mut store, 42usize);

    let result = table.set(&mut store, 0, Value::ExternRef(Some(externref)));
    assert!(result.is_err());
    assert!(matches!(
        table.get(&mut store, 0),
        Some(Value::FuncRef(None))
    ));

    let externref_table = Table::new(
        &mut store,
        TableType::new(Type::ExternRef, 1, Some(1)),
        Value::ExternRef(None),
    )?;
    let result = Table::copy(&mut store, &externref_table, 0, &table, 0, 1);
    assert!(result.is_err());
    assert!(matches!(
        externref_table.get(&mut store, 0),
        Some(Value::ExternRef(None))
    ));
    Ok(())
}

#[cfg(feature = "llvm")]
#[compiler_test(issues)]
fn indirect_call_runtime_m0_abi(mut config: crate::Config) -> Result<()> {
    if config.compiler != crate::Compiler::LLVM {
        return Ok(());
    }
    let mut features = wasmer::sys::Features::new();
    features.tail_call(true);
    config.set_features(features);
    let mut store = config.store();

    let provider = Module::new(
        &store,
        r#"
        (module
          (import "env" "memory" (memory 1 1))
          (func (export "read") (param i32) (result i32)
            i32.const 0 i32.load local.get 0 i32.add))
    "#,
    )?;
    let memory = Memory::new(&mut store, MemoryType::new(1, Some(1), false))?;
    memory.view(&store).write(0, &73_i32.to_le_bytes())?;
    let provider = Instance::new(
        &mut store,
        &provider,
        &imports! {
            "env" => { "memory" => memory }
        },
    )?;
    let foreign = provider.exports.get_function("read")?.clone();

    let no_memory = Module::new(
        &store,
        r#"
        (module (func (export "read") (param i32) (result i32)
          local.get 0 i32.const 91 i32.add))
    "#,
    )?;
    let no_memory = Instance::new(&mut store, &no_memory, &imports! {})?;
    let no_m0 = no_memory.exports.get_function("read")?.clone();
    let host = Function::new_typed(&mut store, |value: i32| value + 101);

    for (caller_has_memory, table_max) in [(false, ""), (false, "2"), (true, ""), (true, "2")] {
        let memory = if caller_has_memory {
            r#"(memory (export "memory") 1 1)
               (data (i32.const 0) "\17\00\00\00")"#
        } else {
            ""
        };
        let local_value = if caller_has_memory {
            "i32.const 0 i32.load"
        } else {
            "i32.const 23"
        };
        let module = Module::new(
            &store,
            format!(
                r#"
            (module
              (type $t (func (param i32) (result i32)))
              {memory}
              (table (export "table") 2 {table_max} funcref)
              (elem (i32.const 0) $local)
              (func $local (export "local") (type $t) (param i32) (result i32)
                {local_value} local.get 0 i32.add)
              (func (export "set") (param i32 funcref)
                local.get 0 local.get 1 table.set)
              (func (export "run") (param i32 i32) (result i32)
                local.get 0 local.get 1 call_indirect (type $t))
              (func (export "tail") (param i32 i32) (result i32)
                local.get 0 local.get 1 return_call_indirect (type $t)))
        "#
            ),
        )?;
        // The entry-point ABI flag must survive artifact serialization.
        let module = unsafe { Module::deserialize(&store, module.serialize()?)? };
        let instance = Instance::new(&mut store, &module, &imports! {})?;
        let other_instance = Instance::new(&mut store, &module, &imports! {})?;
        if caller_has_memory {
            other_instance
                .exports
                .get_memory("memory")?
                .view(&store)
                .write(0, &53_i32.to_le_bytes())?;
        }
        let set = instance.exports.get_function("set")?;
        let run: TypedFunction<(i32, i32), i32> =
            instance.exports.get_typed_function(&store, "run")?;
        let tail: TypedFunction<(i32, i32), i32> =
            instance.exports.get_typed_function(&store, "tail")?;
        assert_eq!(run.call(&mut store, 7, 0)?, 30);
        assert!(run.call(&mut store, 7, 1).is_err());
        assert!(run.call(&mut store, 7, 2).is_err());

        let local = instance.exports.get_function("local")?.clone();
        let other = other_instance.exports.get_function("local")?.clone();
        for (target, base) in [
            (foreign.clone(), 73),
            (no_m0.clone(), 91),
            (host.clone(), 101),
            (other, if caller_has_memory { 53 } else { 23 }),
            (local, 23),
        ] {
            // Replace both an initialized slot and one absent from the initializer.
            for slot in 0..2 {
                let value = Value::FuncRef(Some(target.clone()));
                if table_max.is_empty() {
                    instance
                        .exports
                        .get_table("table")?
                        .set(&mut store, slot as u32, value)?;
                } else {
                    // Fixed tables also keep an inline cache, updated by the Wasm setter.
                    set.call(&mut store, &[Value::I32(slot), value])?;
                }
                assert_eq!(run.call(&mut store, 7, slot)?, base + 7);
                assert_eq!(tail.call(&mut store, 7, slot)?, base + 7);
            }
        }
    }
    Ok(())
}

#[compiler_test(issues)]
fn fixed_funcref_table_external_mutations(config: crate::Config) -> Result<()> {
    if config.compiler == crate::Compiler::V8 {
        return Ok(());
    }

    let mut store = config.store();
    let owner = Module::new(
        &store,
        r#"(module
            (type $ret (func (result i32)))
            (table (export "table") 2 2 funcref)
            (func $original (result i32) i32.const 1)
            (elem (i32.const 0) $original $original)
            (func (export "call") (param i32) (result i32)
                local.get 0 call_indirect (type $ret)))"#,
    )?;
    let owner = Instance::new(&mut store, &owner, &imports! {})?;
    let table = owner.exports.get_table("table")?.clone();
    let call: TypedFunction<i32, i32> = owner.exports.get_typed_function(&store, "call")?;
    assert_eq!(call.call(&mut store, 0)?, 1);

    let replacement = Function::new_typed(&mut store, || 2i32);
    table.set(&mut store, 0, Value::FuncRef(Some(replacement)))?;
    assert_eq!(call.call(&mut store, 0)?, 2);
    Table::copy(&mut store, &table, 1, &table, 0, 1)?;
    assert_eq!(call.call(&mut store, 1)?, 2);
    table.set(&mut store, 0, Value::FuncRef(None))?;
    assert!(call.call(&mut store, 0).is_err());

    let mutator = Module::new(
        &store,
        r#"(module
            (import "env" "table" (table 2 2 funcref))
            (func $replacement (result i32) i32.const 3)
            (elem (i32.const 0) $replacement)
            (elem $passive func $replacement)
            (func (export "set")
                i32.const 0 ref.func $replacement table.set 0)
            (func (export "fill")
                i32.const 0 ref.func $replacement i32.const 2 table.fill 0)
            (func (export "copy")
                i32.const 0 i32.const 1 i32.const 1 table.copy 0 0)
            (func (export "init")
                i32.const 0 i32.const 0 i32.const 1 table.init $passive))"#,
    )?;
    let mutator = Instance::new(
        &mut store,
        &mutator,
        &imports! { "env" => { "table" => table.clone() } },
    )?;
    // Active element initialization through an import updates the owner's cache too.
    assert_eq!(call.call(&mut store, 0)?, 3);
    for operation in ["set", "fill", "copy", "init"] {
        table.set(&mut store, 0, Value::FuncRef(None))?;
        assert!(call.call(&mut store, 0).is_err());
        let mutate: TypedFunction<(), ()> =
            mutator.exports.get_typed_function(&store, operation)?;
        mutate.call(&mut store)?;
        assert_eq!(call.call(&mut store, 0)?, 3, "{operation}");
    }
    Ok(())
}

#[compiler_test(issues)]
fn nested_blocks_stack_overflow(mut config: crate::Config) -> Result<()> {
    if config.compiler == crate::Compiler::V8 {
        return Ok(());
    }

    // The test is really slow under Cranelift as it's running expensive debug_assert checks!
    #[cfg(debug_assertions)]
    {
        if config.compiler == crate::Compiler::Cranelift {
            return Ok(());
        }
    }

    const NESTED_BLOCKS: usize = 200_000;

    let mut store = config.store();
    let wat = format!(
        "(module
            (func $run (export \"run\") (result i32)
                {}
                i32.const 1
                {}
            )
        )",
        "(block (result i32)\n".repeat(NESTED_BLOCKS),
        ")".repeat(NESTED_BLOCKS),
    );

    let module = Module::new(&store, wat)?;
    let instance = Instance::new(&mut store, &module, &imports! {})?;
    let run: TypedFunction<(), i32> = instance.exports.get_typed_function(&store, "run")?;
    let result = run.call(&mut store);

    match config.compiler {
        crate::Compiler::Cranelift | crate::Compiler::LLVM => {
            // The code generated can optimize out the excessive stack usage.
            assert_eq!(result.unwrap(), 1);
        }
        crate::Compiler::Singlepass => {
            assert_eq!(
                result.unwrap_err().to_string(),
                "RuntimeError: call stack exhausted"
            );
        }
        crate::Compiler::V8 => unreachable!(),
    }

    Ok(())
}

// Walk past the maximum successful depth. Every failure must report a clean stack overflow.
fn assert_stack_exhaustion_at_recursion_limit(store: &mut Store, run: &TypedFunction<i32, ()>) {
    // Find the deepest recursion level that still completes successfully.
    let mut lo = 0i32;
    let mut hi = 1i32;
    while run.call(store, hi).is_ok() {
        lo = hi;
        hi *= 2;
    }
    while lo + 1 < hi {
        let mid = lo + (hi - lo) / 2;
        if run.call(store, mid).is_ok() {
            lo = mid;
        } else {
            hi = mid;
        }
    }

    for n in lo..lo + 2000 {
        if let Err(e) = run.call(store, n) {
            assert_eq!(
                e.to_string(),
                "RuntimeError: call stack exhausted",
                "at depth {n}"
            );
        }
    }
}

#[compiler_test(issues)]
fn multi_value_call_probe_hole(mut config: crate::Config) -> Result<()> {
    if config.compiler == crate::Compiler::V8 {
        return Ok(());
    }

    const PARAMS: usize = 200;
    const RESULTS: usize = 600;

    let wat = format!(
        "(module
            (func $sink (param {p}) (result {r})
                {push_results}
            )
            (func $rec (param i32)
                (if (i32.eqz (local.get 0))
                    (then
                        {push_args}
                        (call $sink)
                        {drops}
                    )
                    (else (call $rec (i32.sub (local.get 0) (i32.const 1))))
                )
            )
            (func (export \"run\") (param i32) (call $rec (local.get 0)))
        )",
        p = "i64 ".repeat(PARAMS),
        r = "i64 ".repeat(RESULTS),
        push_results = "(i64.const 0)\n".repeat(RESULTS),
        push_args = "(i64.const 1)\n".repeat(PARAMS),
        drops = "(drop)\n".repeat(RESULTS),
    );

    let mut store = config.store();
    let module = Module::new(&store, wat)?;
    let instance = Instance::new(&mut store, &module, &imports! {})?;
    let run: TypedFunction<i32, ()> = instance.exports.get_typed_function(&store, "run")?;

    assert_stack_exhaustion_at_recursion_limit(&mut store, &run);

    Ok(())
}

#[compiler_test(issues)]
fn all_params_static_area_probe_hole(mut config: crate::Config) -> Result<()> {
    if config.compiler == crate::Compiler::V8 {
        return Ok(());
    }

    const PARAMS: usize = 1000;

    let wat = format!(
        "(module
            (func $big (param {p}))
            (func $rec (param i32)
                (if (i32.eqz (local.get 0))
                    (then {push_args} (call $big))
                    (else (call $rec (i32.sub (local.get 0) (i32.const 1))))
                )
            )
            (func (export \"run\") (param i32) (call $rec (local.get 0)))
        )",
        p = "i64 ".repeat(PARAMS),
        push_args = "(i64.const 1)\n".repeat(PARAMS),
    );

    let mut store = config.store();
    let module = Module::new(&store, wat)?;
    let instance = Instance::new(&mut store, &module, &imports! {})?;
    let run: TypedFunction<i32, ()> = instance.exports.get_typed_function(&store, "run")?;

    assert_stack_exhaustion_at_recursion_limit(&mut store, &run);

    Ok(())
}

#[compiler_test(issues)]
fn probe_watermark_control_flow(mut config: crate::Config) -> Result<()> {
    if config.compiler == crate::Compiler::V8 {
        return Ok(());
    }

    const NEST: usize = 1000;

    let nest = format!(
        "{}(i32.const 1){}",
        "(block (result i32)\n".repeat(NEST),
        ")".repeat(NEST)
    );
    let wat = format!(
        "(module
            (func $victim (param i32)
                (if (local.get 0) (then (drop {nest})))
                (drop {nest})
            )
            (func $rec (param i32)
                (if (i32.eqz (local.get 0))
                    (then (call $victim (i32.const 0)))
                    (else (call $rec (i32.sub (local.get 0) (i32.const 1))))
                )
            )
            (func (export \"run\") (param i32) (call $rec (local.get 0)))
        )"
    );

    let mut store = config.store();
    let module = Module::new(&store, wat)?;
    let instance = Instance::new(&mut store, &module, &imports! {})?;
    let run: TypedFunction<i32, ()> = instance.exports.get_typed_function(&store, "run")?;

    assert_stack_exhaustion_at_recursion_limit(&mut store, &run);

    Ok(())
}

#[compiler_test(issues)]
fn many_locals_probe(mut config: crate::Config) -> Result<()> {
    if config.compiler == crate::Compiler::V8 {
        return Ok(());
    }
    const LOCALS: usize = 5000;
    let wat = format!(
        "(module
            (func $rec (param i32) (local {l})
                (if (i32.eqz (local.get 0))
                    (then (nop))
                    (else (call $rec (i32.sub (local.get 0) (i32.const 1))))
                )
            )
            (func (export \"run\") (param i32) (call $rec (local.get 0)))
        )",
        l = "i64 ".repeat(LOCALS)
    );
    let mut store = config.store();
    let module = Module::new(&store, wat)?;
    let instance = Instance::new(&mut store, &module, &imports! {})?;
    let run: TypedFunction<i32, ()> = instance.exports.get_typed_function(&store, "run")?;
    assert_stack_exhaustion_at_recursion_limit(&mut store, &run);
    Ok(())
}

#[compiler_test(issues)]
fn loop_block_params_probe(mut config: crate::Config) -> Result<()> {
    if config.compiler == crate::Compiler::V8 {
        return Ok(());
    }
    const N: usize = 800;
    let wat = format!(
        "(module
            (func $victim (param i32)
                {push}
                (loop (param {p}) (result {p})
                )
                {drops}
            )
            (func $rec (param i32)
                (if (i32.eqz (local.get 0))
                    (then (call $victim (i32.const 0)))
                    (else (call $rec (i32.sub (local.get 0) (i32.const 1))))
                )
            )
            (func (export \"run\") (param i32) (call $rec (local.get 0)))
        )",
        p = "i64 ".repeat(N),
        push = "(i64.const 3)\n".repeat(N),
        drops = "(drop)\n".repeat(N),
    );
    let mut store = config.store();
    let module = Module::new(&store, wat)?;
    let instance = Instance::new(&mut store, &module, &imports! {})?;
    let run: TypedFunction<i32, ()> = instance.exports.get_typed_function(&store, "run")?;
    assert_stack_exhaustion_at_recursion_limit(&mut store, &run);
    Ok(())
}

#[compiler_test(issues)]
fn many_results(mut config: crate::Config) -> Result<()> {
    const RESULTS: usize = 1000;

    let wat = format!(
        "(module
            (func (export \"many_results\") (result {result_types})
                {result_values}
            )
        )",
        result_types = "i64 ".repeat(RESULTS),
        result_values = (0..RESULTS).map(|i| format!("i64.const {i}")).join("\n"),
    );

    let mut store = config.store();
    let module = Module::new(&store, wat)?;
    let instance = Instance::new(&mut store, &module, &imports! {})?;
    let results = instance
        .exports
        .get_function("many_results")?
        .call(&mut store, &[])?;

    assert_eq!(results.len(), RESULTS);
    for (i, result) in results.iter().enumerate() {
        assert_eq!(result, &Value::I64(i as i64), "result {i}");
    }

    Ok(())
}

/// Exercise the import trampoline, rather than passing the arguments through
/// the host-to-Wasm entry trampoline.
#[compiler_test(issues)]
fn import_trampoline_with_many_arguments(mut config: crate::Config) -> Result<()> {
    for params in [1, 10, 100, 500, 1000] {
        let mut store = config.store();
        let wat = format!(
            r#"(module
                (import "host" "sum" (func $sum (param {types}) (result i64)))
                (func (export "run") (result i64)
                    {arguments}
                    call $sum))"#,
            types = "i64 ".repeat(params),
            arguments = (1..=params).map(|i| format!("i64.const {i}")).join("\n"),
        );
        let module = Module::new(&store, wat)
            .with_context(|| format!("Cannot compile import with {params} arguments"))?;
        let sum = Function::new(
            &mut store,
            FunctionType::new(vec![Type::I64; params], vec![Type::I64]),
            move |args| {
                assert_eq!(args.len(), params);
                // Check every slot: a sum alone would not detect reordered arguments.
                for (i, arg) in args.iter().enumerate() {
                    assert_eq!(arg, &Value::I64(i as i64 + 1), "argument {i} of {params}");
                }
                Ok(vec![Value::I64((1..=params as i64).sum())])
            },
        );
        let instance = Instance::new(
            &mut store,
            &module,
            &imports! { "host" => { "sum" => sum } },
        )?;
        let run: TypedFunction<(), i64> = instance.exports.get_typed_function(&store, "run")?;
        // Repeated calls also exercise stack restoration after the large call.
        for _ in 0..3 {
            assert_eq!(
                run.call(&mut store)?,
                (1..=params as i64).sum::<i64>(),
                "import with {params} arguments",
            );
        }
    }

    Ok(())
}

#[compiler_test(issues)]
fn dynamic_function_probes_large_values_array(mut config: crate::Config) -> Result<()> {
    if config.compiler == crate::Compiler::V8 {
        return Ok(());
    }

    const PARAMS: usize = 300;

    let wat = format!(
        "(module
            (import \"host\" \"large\" (func $large (param {params})))
            (func $rec (param i32)
                (if (i32.eqz (local.get 0))
                    (then {arguments} (call $large))
                    (else (call $rec (i32.sub (local.get 0) (i32.const 1))))
                )
            )
            (func (export \"run\") (param i32) (call $rec (local.get 0)))
        )",
        params = "i64 ".repeat(PARAMS),
        arguments = "(i64.const 0)\n".repeat(PARAMS),
    );

    let mut store = config.store();
    let module = Module::new(&store, wat)?;
    let large = Function::new(
        &mut store,
        FunctionType::new(vec![Type::I64; PARAMS], vec![]),
        |_| Ok(vec![]),
    );
    let instance = Instance::new(
        &mut store,
        &module,
        &imports! { "host" => { "large" => large } },
    )?;
    let run: TypedFunction<i32, ()> = instance.exports.get_typed_function(&store, "run")?;

    assert_stack_exhaustion_at_recursion_limit(&mut store, &run);

    Ok(())
}
