use super::*;
use std::ffi::c_void;
type Sink = extern "C" fn(*mut c_void, *const u8, usize);
unsafe extern "C" {
    fn dp_access(prompt: bool) -> i32;
    fn dp_snapshot(out: *mut c_void, cb: Sink) -> bool;
    fn dp_revision() -> u64;
    fn dp_read(
        id: *const u8,
        len: usize,
        side: i32,
        out: *mut c_void,
        cb: Sink,
        cancel: *const AtomicBool,
        check: extern "C" fn(*const AtomicBool) -> bool,
    ) -> i32;
}
extern "C" fn accept(ptr: *mut c_void, data: *const u8, len: usize) {
    if len == 0 {
        return;
    }
    // SAFETY: caller provides exclusive output and synchronous NSData bytes.
    unsafe {
        (*ptr.cast::<Vec<u8>>()).extend_from_slice(std::slice::from_raw_parts(data, len));
    }
}
pub fn authorization(prompt: bool) -> Authorization {
    // SAFETY: no borrowed pointers.
    match unsafe { dp_access(prompt) } {
        0 => Authorization::Undetermined,
        3 => Authorization::Full,
        4 => Authorization::Limited,
        _ => Authorization::Denied,
    }
}
pub fn revision() -> u64 {
    // SAFETY: reads the native observer's atomic counter.
    unsafe { dp_revision() }
}
pub fn snapshot() -> Result<String, Error> {
    let mut out = Vec::new();
    // SAFETY: dp_snapshot borrows this vector only for the synchronous call.
    if !unsafe { dp_snapshot((&raw mut out).cast(), accept) } {
        return Err(Error::Unavailable);
    }
    String::from_utf8(out).map_err(|_| Error::Decode)
}
extern "C" fn cancelled(token: *const AtomicBool) -> bool {
    // SAFETY: the read retains the Rust request until its blocking call returns.
    unsafe { (*token).load(Ordering::Acquire) }
}
pub fn cancel(_: u64) {} // The worker checks its flag and cancels through PhotoKit.
pub fn preview(id: &str, side: u32, job: &Request) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();
    // SAFETY: the function joins or cancels before returning. Its async
    // completion only owns Objective-C objects and never calls into Rust.
    let result = unsafe {
        dp_read(
            id.as_ptr(),
            id.len(),
            side as i32,
            (&raw mut out).cast(),
            accept,
            Arc::as_ptr(&job.cancelled),
            cancelled,
        )
    };
    match result {
        0 => Ok(out),
        1 => Err(Error::Missing),
        2 => Err(Error::Cancelled),
        _ => Err(Error::Unavailable),
    }
}
