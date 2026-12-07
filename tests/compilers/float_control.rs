//! Compiled code must leave the thread's floating-point control state as it
//! found it. That state outlives the call, so anything left behind changes the
//! float results of whatever the thread runs next.

use anyhow::Result;
use wasmer::*;

/// On aarch64, Singlepass computes `f64.max` in default-NaN mode, and
/// `f32.demote_f64` keeps a NaN's payload only outside that mode.
///
/// NaN canonicalization stays off: it would replace the payload either way.
#[compiler_test(float_control)]
fn float_result_does_not_depend_on_earlier_calls(config: crate::Config) -> Result<()> {
    let mut store = config.store();
    let wat = r#"
    (module
      (func (export "demote") (param f64) (result f32)
        local.get 0
        f32.demote_f64)
      (func (export "max") (param f64 f64) (result f64)
        local.get 0
        local.get 1
        f64.max))
    "#;
    let module = Module::new(&store, wat)?;
    let instance = Instance::new(&mut store, &module, &imports! {})?;
    let demote = instance.exports.get_function("demote")?;
    let max = instance.exports.get_function("max")?;
    let nan_with_payload = [Value::F64(f64::from_bits(0xFFFB_6A69_0184_0FC0))];

    let before = demote.call(&mut store, &nan_with_payload)?[0].unwrap_f32();
    max.call(&mut store, &[Value::F64(1.0), Value::F64(2.0)])?;
    let after = demote.call(&mut store, &nan_with_payload)?[0].unwrap_f32();

    assert_eq!(
        before.to_bits(),
        after.to_bits(),
        "f32.demote_f64 of the same NaN changed after an unrelated f64.max"
    );
    Ok(())
}

#[cfg(target_arch = "aarch64")]
mod fpcr {
    use std::arch::asm;

    use anyhow::Result;
    use itertools::iproduct;
    use wasmer::*;

    fn read_fpcr() -> u64 {
        let value: u64;
        unsafe {
            asm!("mrs {}, fpcr", out(reg) value, options(nomem, nostack, preserves_flags));
        }
        value
    }

    fn write_fpcr(value: u64) {
        unsafe {
            asm!("msr fpcr, {}", in(reg) value, options(nomem, nostack, preserves_flags));
        }
    }

    /// An exported function that applies `instruction` to its parameters.
    fn wat_func(instruction: &str, params: &[&str], result: &str) -> String {
        let args: String = (0..params.len())
            .map(|i| format!("local.get {i} "))
            .collect();
        format!(
            "(func (export \"{instruction}\") (param {}) (result {result}) {args}{instruction})\n",
            params.join(" ")
        )
    }

    /// Calls every exported function of `wat` and checks that FPCR is the same
    /// before and after.
    fn assert_exports_preserve_fpcr(mut config: crate::Config, wat: &str) -> Result<()> {
        config.set_nan_canonicalization(true);
        let mut store = config.store();
        let module = Module::new(&store, wat)?;
        let instance = Instance::new(&mut store, &module, &imports! {})?;

        for export in module.exports().functions() {
            let function = instance.exports.get_function(export.name())?;
            let args: Vec<Value> = export
                .ty()
                .params()
                .iter()
                .map(|ty| match ty {
                    Type::F32 => Value::F32(1.5),
                    Type::F64 => Value::F64(1.5),
                    other => panic!("unexpected parameter type {other:?}"),
                })
                .collect();
            // The default, then DN and a rounding mode set: clearing FPCR is
            // not restoring it.
            for initial in [0, (1 << 25) | (0b11 << 22)] {
                let saved = read_fpcr();
                write_fpcr(initial);
                let result = function.call(&mut store, &args);
                let after = read_fpcr();
                // A corrupted FPCR can enable float traps, which would kill
                // the test process: put the thread's own value back first.
                write_fpcr(saved);
                result?;
                assert_eq!(
                    after,
                    initial,
                    "{} left FPCR at {after:#x}, was {initial:#x}",
                    export.name()
                );
            }
        }
        Ok(())
    }

    /// The instructions that change FPCR while they run: those whose NaN
    /// result is canonicalized, and the float-to-integer truncations.
    #[compiler_test(float_control)]
    fn float_instructions_preserve_fpcr(config: crate::Config) -> Result<()> {
        let mut wat = String::from("(module\n");
        for ty in ["f32", "f64"] {
            for op in ["ceil", "floor", "trunc", "nearest", "sqrt"] {
                wat += &wat_func(&format!("{ty}.{op}"), &[ty], ty);
            }
            for op in ["add", "sub", "mul", "div", "min", "max"] {
                wat += &wat_func(&format!("{ty}.{op}"), &[ty, ty], ty);
            }
            for (int, op, sign) in iproduct!(["i32", "i64"], ["trunc", "trunc_sat"], ["s", "u"]) {
                wat += &wat_func(&format!("{int}.{op}_{ty}_{sign}"), &[ty], int);
            }
        }
        wat += &wat_func("f32.demote_f64", &["f64"], "f32");
        wat += &wat_func("f64.promote_f32", &["f32"], "f64");
        wat.push(')');

        assert_exports_preserve_fpcr(config, &wat)
    }

    /// The same, with the result written to a stack slot that Singlepass can
    /// only reach through its scratch register.
    #[compiler_test(float_control)]
    fn far_stack_slots_preserve_fpcr(config: crate::Config) -> Result<()> {
        // More locals than fit in registers plus the 256 bytes of stack that
        // are addressable directly. The parameter is local 0.
        const LAST_LOCAL: usize = 63;
        let locals = "f64 ".repeat(LAST_LOCAL);

        let mut wat = String::from("(module\n");
        // With more float values below it than there are registers to hold
        // them, the result is first spilled to the stack as well.
        for (op, values_below) in [("add", 0), ("add", 32), ("min", 32), ("max", 32)] {
            let fill = "local.get 0 f64.neg ".repeat(values_below);
            let unfill = "drop ".repeat(values_below);
            wat += &format!(
                "(func (export \"f64.{op} above {values_below} values\") (param f64) (result f64)
                   (local {locals})
                   {fill}
                   local.get 0
                   local.get 0
                   f64.{op}
                   local.set {LAST_LOCAL}
                   {unfill}
                   local.get {LAST_LOCAL})\n"
            );
        }
        wat.push(')');

        assert_exports_preserve_fpcr(config, &wat)
    }
}
