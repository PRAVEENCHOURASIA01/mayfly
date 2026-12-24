use std::ffi::c_void;
use std::ptr;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::SyncSender;
use std::thread;

use super::stop_before_sleep;
use crate::session::supervisor::{Event, Power};

const CAN_SYSTEM_SLEEP: u32 = 0xe000_0270;
const SYSTEM_WILL_SLEEP: u32 = 0xe000_0280;

type Callback = extern "C" fn(*mut c_void, u32, u32, *mut c_void);

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IORegisterForSystemPower(
        context: *mut c_void,
        port: *mut *mut c_void,
        callback: Callback,
        notifier: *mut u32,
    ) -> u32;
    fn IOAllowPowerChange(kernel_port: u32, notification: isize) -> i32;
    fn IONotificationPortGetRunLoopSource(port: *mut c_void) -> *mut c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    static kCFRunLoopCommonModes: *const c_void;
    fn CFRunLoopGetCurrent() -> *mut c_void;
    fn CFRunLoopAddSource(run_loop: *mut c_void, source: *mut c_void, mode: *const c_void);
    fn CFRunLoopRun();
}

struct Watch {
    events: SyncSender<Event>,
    kernel_port: AtomicU32,
}

pub fn watch(events: SyncSender<Event>) {
    thread::spawn(move || {
        let watch: &'static Watch = Box::leak(Box::new(Watch {
            events,
            kernel_port: AtomicU32::new(0),
        }));
        let mut port = ptr::null_mut();
        let mut notifier = 0;
        unsafe {
            let kernel_port = IORegisterForSystemPower(
                ptr::from_ref(watch).cast_mut().cast(),
                &mut port,
                power_changed,
                &mut notifier,
            );
            if kernel_port == 0 || port.is_null() {
                watch.events.send(Event::Power(Power::Unannounced)).ok();
                return;
            }
            watch.kernel_port.store(kernel_port, Ordering::Release);
            CFRunLoopAddSource(
                CFRunLoopGetCurrent(),
                IONotificationPortGetRunLoopSource(port),
                kCFRunLoopCommonModes,
            );
            CFRunLoopRun();
        }
    });
}

extern "C" fn power_changed(context: *mut c_void, _: u32, message: u32, argument: *mut c_void) {
    let watch = unsafe { &*context.cast::<Watch>() };
    if message == SYSTEM_WILL_SLEEP {
        stop_before_sleep(&watch.events);
    }
    if matches!(message, SYSTEM_WILL_SLEEP | CAN_SYSTEM_SLEEP) {
        let kernel_port = watch.kernel_port.load(Ordering::Acquire);
        unsafe { IOAllowPowerChange(kernel_port, argument as isize) };
    }
}
