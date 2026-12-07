//! Compiled code must leave FPCR, the thread's floating-point control
//! register, as it found it. FPCR outlives the call, so anything left behind
//! changes the float results of whatever the thread runs next.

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

/// Where the result of the instruction under test goes.
#[derive(Clone, Copy, Debug)]
enum Placement {
    Register,
    /// A local that Singlepass can only reach through its scratch register.
    FarLocal,
    /// The same, with the result first spilled to the stack as well.
    SpilledToFarLocal,
}

/// An exported function that applies `instruction` to its parameters.
fn wat_func(instruction: &str, params: &[&str], result: &str, placement: Placement) -> String {
    // More locals than fit in registers plus the 256 bytes of stack that are
    // addressable directly, and more float values than there are registers to
    // hold them.
    const LOCALS: usize = 64;
    const VALUES: usize = 32;

    let far_local = params.len() + LOCALS - 1;
    let args: String = (0..params.len())
        .map(|i| format!("local.get {i} "))
        .collect();
    let body = match placement {
        Placement::Register => format!("{args}{instruction}"),
        Placement::FarLocal => {
            format!("{args}{instruction} local.set {far_local} local.get {far_local}")
        }
        Placement::SpilledToFarLocal => format!(
            "{fill}{args}{instruction} local.set {far_local} {unfill}local.get {far_local}",
            fill = format!("local.get 0 {}.neg ", params[0]).repeat(VALUES),
            unfill = "drop ".repeat(VALUES),
        ),
    };
    format!(
        "(func (export \"{instruction} {placement:?}\") (param {params}) (result {result})
           (local {locals}) {body})\n",
        params = params.join(" "),
        locals = format!("{result} ").repeat(LOCALS),
    )
}

/// Every instruction that changes FPCR while it runs, with every placement,
/// with and without NaN canonicalization: those whose NaN result is
/// canonicalized, `min` and `max`, and the trapping float-to-integer
/// truncations.
#[compiler_test(float_control)]
fn float_instructions_preserve_fpcr(config: crate::Config) -> Result<()> {
    let mut wat = String::from("(module\n");
    let mut add = |instruction: &str, params: &[&str], result: &str| {
        for placement in [
            Placement::Register,
            Placement::FarLocal,
            Placement::SpilledToFarLocal,
        ] {
            wat += &wat_func(instruction, params, result, placement);
        }
    };
    for ty in ["f32", "f64"] {
        for op in ["ceil", "floor", "trunc", "nearest", "sqrt"] {
            add(&format!("{ty}.{op}"), &[ty], ty);
        }
        for op in ["add", "sub", "mul", "div", "min", "max"] {
            add(&format!("{ty}.{op}"), &[ty, ty], ty);
        }
        for (int, sign) in iproduct!(["i32", "i64"], ["s", "u"]) {
            add(&format!("{int}.trunc_{ty}_{sign}"), &[ty], int);
        }
    }
    add("f32.demote_f64", &["f64"], "f32");
    add("f64.promote_f32", &["f32"], "f64");
    wat.push(')');

    for canonicalize_nans in [false, true] {
        let mut config = config.clone();
        config.set_nan_canonicalization(canonicalize_nans);
        let mut store = config.store();
        let module = Module::new(&store, &wat)?;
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
                    "{} left FPCR at {after:#x}, was {initial:#x} (canonicalize_nans: {canonicalize_nans})",
                    export.name()
                );
            }
        }
    }
    Ok(())
}
