;; RISC-V Singlepass rounding must preserve an aliased input and must not
;; exhaust the scratch FP pool when both input and output are spilled.
(module
  (global $f32_one f32 (f32.const 1))
  (global $f64_one f64 (f64.const 1))

  ;; Multiplication puts the input in a value register that rounding reuses.
  (func (export "f32_alias") (param $x f32) (result f32 f32 f32 f32)
    local.get $x f32.const 1 f32.mul f32.trunc
    local.get $x f32.const 1 f32.mul f32.ceil
    local.get $x f32.const 1 f32.mul f32.floor
    local.get $x f32.const 1 f32.mul f32.nearest)
  (func (export "f64_alias") (param $x f64) (result f64 f64 f64 f64)
    local.get $x f64.const 1 f64.mul f64.trunc
    local.get $x f64.const 1 f64.mul f64.ceil
    local.get $x f64.const 1 f64.mul f64.floor
    local.get $x f64.const 1 f64.mul f64.nearest)

  ;; Eight live FP values fill Singlepass's RISC-V value-register pool.
  ;; Each multiplication and rounding below therefore has a spilled result.
  ;; With an unconditional input copy, rounding needs five scratch FP registers.
  (func (export "f32_spill") (param $x f32) (result f32 f32 f32 f32)
    (local $trunc f32) (local $ceil f32) (local $floor f32) (local $nearest f32)
    global.get $f32_one global.get $f32_one
    global.get $f32_one global.get $f32_one
    global.get $f32_one global.get $f32_one
    global.get $f32_one global.get $f32_one
    local.get $x f32.const 1 f32.mul f32.trunc
    local.get $x f32.const 1 f32.mul f32.ceil
    local.get $x f32.const 1 f32.mul f32.floor
    local.get $x f32.const 1 f32.mul f32.nearest
    local.set $nearest local.set $floor local.set $ceil local.set $trunc
    drop drop drop drop drop drop drop drop
    local.get $trunc local.get $ceil local.get $floor local.get $nearest)
  (func (export "f64_spill") (param $x f64) (result f64 f64 f64 f64)
    (local $trunc f64) (local $ceil f64) (local $floor f64) (local $nearest f64)
    global.get $f64_one global.get $f64_one
    global.get $f64_one global.get $f64_one
    global.get $f64_one global.get $f64_one
    global.get $f64_one global.get $f64_one
    local.get $x f64.const 1 f64.mul f64.trunc
    local.get $x f64.const 1 f64.mul f64.ceil
    local.get $x f64.const 1 f64.mul f64.floor
    local.get $x f64.const 1 f64.mul f64.nearest
    local.set $nearest local.set $floor local.set $ceil local.set $trunc
    drop drop drop drop drop drop drop drop
    local.get $trunc local.get $ceil local.get $floor local.get $nearest)
)

(assert_return (invoke "f32_alias" (f32.const 1.5))
  (f32.const 1) (f32.const 2) (f32.const 1) (f32.const 2))
(assert_return (invoke "f32_alias" (f32.const -2.5))
  (f32.const -2) (f32.const -2) (f32.const -3) (f32.const -2))
(assert_return (invoke "f32_alias" (f32.const -0.25))
  (f32.const -0) (f32.const -0) (f32.const -1) (f32.const -0))
(assert_return (invoke "f64_alias" (f64.const 1.5))
  (f64.const 1) (f64.const 2) (f64.const 1) (f64.const 2))
(assert_return (invoke "f64_alias" (f64.const -2.5))
  (f64.const -2) (f64.const -2) (f64.const -3) (f64.const -2))
(assert_return (invoke "f64_alias" (f64.const -0.25))
  (f64.const -0) (f64.const -0) (f64.const -1) (f64.const -0))

(assert_return (invoke "f32_spill" (f32.const 1.5))
  (f32.const 1) (f32.const 2) (f32.const 1) (f32.const 2))
(assert_return (invoke "f32_spill" (f32.const -2.5))
  (f32.const -2) (f32.const -2) (f32.const -3) (f32.const -2))
(assert_return (invoke "f32_spill" (f32.const -0.25))
  (f32.const -0) (f32.const -0) (f32.const -1) (f32.const -0))
(assert_return (invoke "f64_spill" (f64.const 1.5))
  (f64.const 1) (f64.const 2) (f64.const 1) (f64.const 2))
(assert_return (invoke "f64_spill" (f64.const -2.5))
  (f64.const -2) (f64.const -2) (f64.const -3) (f64.const -2))
(assert_return (invoke "f64_spill" (f64.const -0.25))
  (f64.const -0) (f64.const -0) (f64.const -1) (f64.const -0))

;; Large inputs and NaNs take rounding's early-exit paths.
(assert_return (invoke "f32_spill" (f32.const 0x1p+24))
  (f32.const 0x1p+24) (f32.const 0x1p+24) (f32.const 0x1p+24) (f32.const 0x1p+24))
(assert_return (invoke "f64_spill" (f64.const 0x1p+52))
  (f64.const 0x1p+52) (f64.const 0x1p+52) (f64.const 0x1p+52) (f64.const 0x1p+52))
(assert_return (invoke "f32_spill" (f32.const nan))
  (f32.const nan:arithmetic) (f32.const nan:arithmetic)
  (f32.const nan:arithmetic) (f32.const nan:arithmetic))
(assert_return (invoke "f64_spill" (f64.const nan))
  (f64.const nan:arithmetic) (f64.const nan:arithmetic)
  (f64.const nan:arithmetic) (f64.const nan:arithmetic))
