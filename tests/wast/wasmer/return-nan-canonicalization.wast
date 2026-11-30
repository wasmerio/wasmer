;; Canonicalizing the first result must not clobber the already populated
;; integer return registers.
(module
  (func (export "f32") (result f32 i32 i32 i32 i32 i32 i32 i32)
    f32.const nan:0x400001 f32.const 1 f32.add
    i32.const 11 i32.const 12 i32.const 13 i32.const 14
    i32.const 15 i32.const 16 i32.const 17)
  (func (export "f64") (result f64 i64 i64 i64 i64 i64 i64 i64)
    f64.const nan:0x8000000000001 f64.const 1 f64.add
    i64.const 11 i64.const 12 i64.const 13 i64.const 14
    i64.const 15 i64.const 16 i64.const 17)
)

(assert_return (invoke "f32")
  (f32.const nan:canonical)
  (i32.const 11) (i32.const 12) (i32.const 13) (i32.const 14)
  (i32.const 15) (i32.const 16) (i32.const 17))
(assert_return (invoke "f64")
  (f64.const nan:canonical)
  (i64.const 11) (i64.const 12) (i64.const 13) (i64.const 14)
  (i64.const 15) (i64.const 16) (i64.const 17))
