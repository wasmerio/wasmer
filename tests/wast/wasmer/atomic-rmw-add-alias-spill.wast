(module
  (memory 1)
  (global $g (mut i32) (i32.const 7))

  (func $alias (param $v i32) (result i32)
    (i32.atomic.rmw.add (i32.const 16) (local.get $v)))

  ;; Store 100, then RMW add: return the old value * 1000 + the new value.
  (func (export "alias2") (param $v i32) (result i32)
    (i32.store (i32.const 16) (i32.const 100))
    (i32.add
      (i32.mul (call $alias (local.get $v)) (i32.const 1000))
      (i32.load (i32.const 16))))

  (func $spill (param $a i32) (param $v i32) (result i32)
    (local $old i32)
    ;; Keep enough values live to force register spills around the RMW.
    (global.get $g) (global.get $g) (global.get $g) (global.get $g) (global.get $g) (global.get $g)
    (global.get $g) (global.get $g) (global.get $g) (global.get $g) (global.get $g) (global.get $g)
    (global.get $g) (global.get $g) (global.get $g) (global.get $g) (global.get $g) (global.get $g)
    (local.set $old (i32.atomic.rmw.add (local.get $a) (local.get $v)))
    drop drop drop drop drop drop drop drop drop drop drop drop drop drop drop drop drop drop
    (local.get $old))

  (func (export "spill2") (param $v i32) (result i32)
    (i32.store (i32.const 32) (i32.const 100))
    (i32.add
      (i32.mul (call $spill (i32.const 32) (local.get $v)) (i32.const 1000))
      (i32.load (i32.const 32))))
)

(assert_return (invoke "alias2" (i32.const 5)) (i32.const 100105))
(assert_return (invoke "spill2" (i32.const 5)) (i32.const 100105))
