;; f32 values loaded from globals or loop PHI slots must be NaN-boxed in FPRs.
(module $globals
  (global (export "value") f32 (f32.const 1.5))

  (func (export "add") (result f32)
    (f32.add (global.get 0) (f32.const 1)))
  (func (export "lt") (result i32)
    (f32.lt (global.get 0) (f32.const 2)))
  (func (export "trunc") (result i32)
    (i32.trunc_f32_s (global.get 0)))
)
(register "globals" $globals)

(assert_return (invoke $globals "add") (f32.const 2.5))
(assert_return (invoke $globals "lt") (i32.const 1))
(assert_return (invoke $globals "trunc") (i32.const 1))

(module $imported
  (import "globals" "value" (global f32))

  (func (export "add") (result f32)
    (f32.add (global.get 0) (f32.const 1)))
  (func (export "lt") (result i32)
    (f32.lt (global.get 0) (f32.const 2)))
  (func (export "trunc") (result i32)
    (i32.trunc_f32_s (global.get 0)))
)

(assert_return (invoke $imported "add") (f32.const 2.5))
(assert_return (invoke $imported "lt") (i32.const 1))
(assert_return (invoke $imported "trunc") (i32.const 1))

(module $loops
  (func (export "add") (param f32) (result f32)
    local.get 0
    loop (param f32) (result f32)
      f32.const 1
      f32.add
    end)
  (func (export "lt") (param f32) (result i32)
    local.get 0
    loop (param f32) (result i32)
      f32.const 2
      f32.lt
    end)
  (func (export "trunc") (param f32) (result i32)
    local.get 0
    loop (param f32) (result i32)
      i32.trunc_f32_s
    end)
)

(assert_return (invoke $loops "add" (f32.const 1.5)) (f32.const 2.5))
(assert_return (invoke $loops "lt" (f32.const 1.5)) (i32.const 1))
(assert_return (invoke $loops "trunc" (f32.const 1.5)) (i32.const 1))
