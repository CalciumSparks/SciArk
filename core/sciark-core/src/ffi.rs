//! C ABI surface for native hosts (`sciark_core.dll`, `libsciark_core.so`).
//!
//! ```c
//! int32_t sciark_core_invoke(const char *request_utf8, char **response_utf8_out);
//! void    sciark_core_free(char *response_utf8);
//! const char *sciark_core_version(void);
//! ```
//!
//! Return values:
//! - `0` — a JSON response was written (including `ok: false` method errors),
//! - `1` — the request envelope could not be decoded (response carries `invalid_request`),
//! - `2` — the core panicked (response carries `internal_error`).
//!
//! Every non-null response must be released with [`sciark_core_free`]. Passing `NULL`
//! to either function is safe.

use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr;

use serde_json::Value;

use crate::dispatch::{self, DispatchOutcome};
use crate::error::{CoreError, ErrorCode};

/// A contract-shaped JSON response was written to `response_utf8_out`.
pub const STATUS_OK: i32 = 0;
/// The request was not a UTF-8 JSON object with a string `method`.
pub const STATUS_DECODE_ERROR: i32 = 1;
/// The core panicked; the response carries `internal_error`.
pub const STATUS_PANIC: i32 = 2;

/// Dispatch one UTF-8 JSON request and hand back a heap-allocated UTF-8 JSON response.
///
/// # Safety
///
/// `request_utf8` must be `NULL` or a valid NUL-terminated C string. `response_utf8_out`
/// must be `NULL` or a valid, writable pointer to a `char *`; when non-null it is set to
/// `NULL` first and then to a string owned by the core (release with
/// [`sciark_core_free`]).
#[no_mangle]
pub unsafe extern "C" fn sciark_core_invoke(
    request_utf8: *const c_char,
    response_utf8_out: *mut *mut c_char,
) -> i32 {
    if !response_utf8_out.is_null() {
        // Make the contract obvious for callers that forget to check the status.
        unsafe { *response_utf8_out = ptr::null_mut() };
    }

    let outcome = catch_unwind(AssertUnwindSafe(|| unsafe {
        dispatch_request(request_utf8)
    }))
    .unwrap_or_else(|_| DispatchOutcome {
        status: STATUS_PANIC,
        body: dispatch::error_body_with_code(
            Value::Null,
            ErrorCode::InternalError,
            "core panicked while handling the request",
        ),
    });

    unsafe { write_response(response_utf8_out, outcome.body) };
    outcome.status
}

unsafe fn dispatch_request(request_utf8: *const c_char) -> DispatchOutcome {
    if request_utf8.is_null() {
        return DispatchOutcome {
            status: STATUS_DECODE_ERROR,
            body: dispatch::error_body(
                Value::Null,
                &CoreError::invalid_request("request pointer is null"),
            ),
        };
    }
    // SAFETY: the caller guarantees a NUL-terminated C string.
    let bytes = unsafe { CStr::from_ptr(request_utf8) }.to_bytes();
    match std::str::from_utf8(bytes) {
        Ok(text) => dispatch::invoke(text),
        Err(_) => DispatchOutcome {
            status: STATUS_DECODE_ERROR,
            body: dispatch::error_body(
                Value::Null,
                &CoreError::invalid_request("request is not valid UTF-8"),
            ),
        },
    }
}

unsafe fn write_response(response_utf8_out: *mut *mut c_char, body: String) {
    if response_utf8_out.is_null() {
        return;
    }
    // JSON produced by serde_json never contains a literal NUL byte (it is escaped),
    // so this fallback only guards against programmer error.
    let c_string = CString::new(body).unwrap_or_else(|_| {
        CString::new(
            "{\"id\":null,\"ok\":false,\"error\":{\"code\":\"internal_error\",\
             \"message\":\"response contained a NUL byte\"}}",
        )
        .expect("static fallback is a valid C string")
    });
    unsafe { *response_utf8_out = c_string.into_raw() };
}

/// Release a response returned by [`sciark_core_invoke`]. `NULL` is ignored.
///
/// # Safety
///
/// `response_utf8` must be `NULL` or a pointer previously returned by
/// [`sciark_core_invoke`] that has not been freed yet.
#[no_mangle]
pub unsafe extern "C" fn sciark_core_free(response_utf8: *mut c_char) {
    if response_utf8.is_null() {
        return;
    }
    // SAFETY: the pointer came from `CString::into_raw` above.
    drop(unsafe { CString::from_raw(response_utf8) });
}

/// Crate version, as a static NUL-terminated string that must not be freed.
#[no_mangle]
pub extern "C" fn sciark_core_version() -> *const c_char {
    const VERSION_NUL: &str = concat!(env!("CARGO_PKG_VERSION"), "\0");
    VERSION_NUL.as_ptr() as *const c_char
}
