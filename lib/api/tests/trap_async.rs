#![cfg(all(feature = "experimental-async", not(target_arch = "wasm32")))]

//! A stack overflow is a `RuntimeError` whatever other async calls the thread
//! has started, suspended, finished or dropped in between.

use std::{cell::RefCell, sync::mpsc, thread, time::Duration};

use anyhow::Result;
use futures::{FutureExt, future::LocalBoxFuture};
use wasmer::{Function, Instance, Module, RuntimeError, Store, StoreAsync, TypedFunction, imports};
use wasmer_vm::TrapCode;

const WAT: &str = r#"
    (module
      (import "env" "wait" (func $wait))
      (import "env" "host" (func $host))
      (func $recurse
        call $recurse
        call $recurse
      )
      (func (export "wait")
        call $wait
      )
      (func (export "wait_and_overflow")
        call $wait
        call $recurse
      )
      (func (export "host_and_overflow")
        call $host
        call $recurse
      )
    )"#;

thread_local! {
    /// What the import `host` runs.
    static HOST: RefCell<Option<Box<dyn FnOnce()>>> = const { RefCell::new(None) };
}

type Call = LocalBoxFuture<'static, Result<(), RuntimeError>>;

struct Guest {
    store: StoreAsync,
    wait: TypedFunction<(), ()>,
    wait_and_overflow: TypedFunction<(), ()>,
    host_and_overflow: TypedFunction<(), ()>,
}

impl Guest {
    fn new() -> Result<Self> {
        let mut store = Store::default();
        let module = Module::new(&store, wat::parse_str(WAT)?)?;
        let imports = imports! {
            "env" => {
                "wait" => Function::new_typed_async(&mut store, async || futures::pending!()),
                "host" => Function::new_typed(&mut store, || HOST.take().unwrap()()),
            }
        };
        let instance = Instance::new(&mut store, &module, &imports)?;
        let function = |name| instance.exports.get_typed_function(&store, name);
        Ok(Self {
            wait: function("wait")?,
            wait_and_overflow: function("wait_and_overflow")?,
            host_and_overflow: function("host_and_overflow")?,
            store: store.into_async(),
        })
    }

    /// A call that its first poll suspends, and the second one resumes.
    fn wait(&self) -> Call {
        self.wait.call_async(&self.store).boxed_local()
    }

    fn wait_and_overflow(&self) -> Call {
        self.wait_and_overflow.call_async(&self.store).boxed_local()
    }

    /// A call that is not suspended. It runs `host` before the overflow.
    fn host_and_overflow(&self, host: impl FnOnce() + 'static) -> Call {
        HOST.set(Some(Box::new(host)));
        self.host_and_overflow.call_async(&self.store).boxed_local()
    }
}

fn assert_suspends(call: &mut Call) {
    assert!(call.now_or_never().is_none(), "the call is not suspended");
}

fn assert_finishes(call: &mut Call) {
    call.now_or_never()
        .expect("the call is still suspended")
        .unwrap();
}

fn assert_overflows(call: &mut Call) {
    let error = call
        .now_or_never()
        .expect("the call is still suspended")
        .unwrap_err();
    assert_eq!(error.to_trap(), Some(TrapCode::StackOverflow));
}

/// Runs `test` on a thread of its own and fails when it takes too long: a trap
/// that is not handled can hang instead of ending the process.
fn with_time_limit(test: fn() -> Result<()>) -> Result<()> {
    let (sender, receiver) = mpsc::channel();
    let worker = thread::spawn(move || {
        let result = test();
        sender.send(()).ok();
        result
    });
    if receiver.recv_timeout(Duration::from_secs(60)) == Err(mpsc::RecvTimeoutError::Timeout) {
        panic!("the test did not end in time");
    }
    worker.join().unwrap()
}

#[test]
#[cfg_attr(
    feature = "v8-default",
    ignore = "async functions are not supported by the default v8 backend"
)]
fn overflow_of_a_resumed_call() -> Result<()> {
    with_time_limit(|| {
        let guest = Guest::new()?;
        let mut call = guest.wait_and_overflow();
        assert_suspends(&mut call);
        assert_overflows(&mut call);
        Ok(())
    })
}

#[test]
#[cfg_attr(
    feature = "v8-default",
    ignore = "async functions are not supported by the default v8 backend"
)]
fn overflow_while_a_later_call_is_suspended() -> Result<()> {
    with_time_limit(|| {
        let guest = Guest::new()?;
        let mut first = guest.wait_and_overflow();
        let mut second = guest.wait_and_overflow();
        assert_suspends(&mut first);
        assert_suspends(&mut second);
        assert_overflows(&mut first);
        assert_overflows(&mut second);
        Ok(())
    })
}

#[test]
#[cfg_attr(
    feature = "v8-default",
    ignore = "async functions are not supported by the default v8 backend"
)]
fn overflow_after_an_earlier_call_finished() -> Result<()> {
    with_time_limit(|| {
        let guest = Guest::new()?;
        let mut first = guest.wait();
        let mut second = guest.wait_and_overflow();
        assert_suspends(&mut first);
        assert_suspends(&mut second);
        assert_finishes(&mut first);
        assert_overflows(&mut second);
        Ok(())
    })
}

#[test]
#[cfg_attr(
    feature = "v8-default",
    ignore = "async functions are not supported by the default v8 backend"
)]
fn overflow_after_a_suspended_call_was_dropped() -> Result<()> {
    with_time_limit(|| {
        let guest = Guest::new()?;
        let mut dropped = guest.wait();
        assert_suspends(&mut dropped);
        assert_overflows(&mut guest.host_and_overflow(move || drop(dropped)));
        Ok(())
    })
}

// The interrupt registry only knows stores whose calls end in the reverse order
// of their start, and only another store can be entered from a host function.
#[cfg(not(feature = "experimental-host-interrupt"))]
#[test]
#[cfg_attr(
    feature = "v8-default",
    ignore = "async functions are not supported by the default v8 backend"
)]
fn overflow_after_a_host_function_started_a_call() -> Result<()> {
    with_time_limit(|| {
        let (sender, receiver) = mpsc::channel();
        let guest = Guest::new()?;
        assert_overflows(&mut guest.host_and_overflow(move || {
            let mut call = Guest::new().unwrap().wait();
            assert_suspends(&mut call);
            sender.send(call).unwrap();
        }));
        assert_finishes(&mut receiver.recv()?);
        Ok(())
    })
}
