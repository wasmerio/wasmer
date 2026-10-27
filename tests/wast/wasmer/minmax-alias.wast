;; On RISC-V Singlepass, the min/max result register can alias the first operand.
(module
  (func (export "f32_max") (param f32 f32) (result f32)
    local.get 0 local.get 1 f32.add
    f32.const 1 f32.max)
  (func (export "f32_min") (param f32 f32) (result f32)
    local.get 0 local.get 1 f32.add
    f32.const 100 f32.min)
  (func (export "f64_max") (param f64 f64) (result f64)
    local.get 0 local.get 1 f64.add
    f64.const 1 f64.max)
  (func (export "f64_min") (param f64 f64) (result f64)
    local.get 0 local.get 1 f64.add
    f64.const 100 f64.min)
)

(assert_return (invoke "f32_max" (f32.const 2) (f32.const 3)) (f32.const 5))
(assert_return (invoke "f32_max" (f32.const -2) (f32.const -3)) (f32.const 1))
(assert_return (invoke "f32_min" (f32.const 2) (f32.const 3)) (f32.const 5))
(assert_return (invoke "f32_min" (f32.const 100) (f32.const 100)) (f32.const 100))

(assert_return (invoke "f64_max" (f64.const 2) (f64.const 3)) (f64.const 5))
(assert_return (invoke "f64_max" (f64.const -2) (f64.const -3)) (f64.const 1))
(assert_return (invoke "f64_min" (f64.const 2) (f64.const 3)) (f64.const 5))
(assert_return (invoke "f64_min" (f64.const 100) (f64.const 100)) (f64.const 100))
