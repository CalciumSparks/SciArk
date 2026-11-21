//! C ABI tests: status codes, ownership, NULL handling and thread safety.
//!
//! The C ABI resolves its database from the process environment, so these tests set
//! `SCIARK_DB_PATH` under a mutex and never touch the user's real SciArk data.

use std::ffi::{c_char, CStr, CString};
use std::ptr;

use serde_json::Value;

use sciark_core::ffi::{
    sciark_core_free, sciark_core_invoke, sciark_core_version, STATUS_DECODE_ERROR, STATUS_OK,
};
use sciark_core::VERSION;

static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Point the core at a throwaway database for the duration of one test.
fn temp_db() -> (tempfile::TempDir, std::sync::MutexGuard<'static, ()>) {
    let guard = ENV_LOCK
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let dir = tempfile::tempdir().expect("temp dir");
    std::env::set_var("SCIARK_DB_PATH", dir.path().join("sciark.db"));
    std::env::remove_var("SCIARK_DATA_DIR");
    std::env::remove_var("SCIARK_USER_DATA");
    (dir, guard)
}

/// Invoke with a NUL-terminated request and copy the response out, freeing it.
unsafe fn invoke(request: &CStr) -> (i32, String) {
    let mut response: *mut c_char = ptr::null_mut();
    let status = sciark_core_invoke(request.as_ptr(), &mut response);
    assert!(
        !response.is_null(),
        "the core must always write a response (status {status})"
    );
    let body = CStr::from_ptr(response).to_string_lossy().into_owned();
    sciark_core_free(response);
    (status, body)
}

unsafe fn parse(body: &str) -> Value {
    serde_json::from_str(body).expect("response must be JSON")
}

#[test]
fn version_is_a_static_c_string() {
    let pointer = sciark_core_version();
    assert!(!pointer.is_null());
    let version = unsafe { CStr::from_ptr(pointer) }
        .to_str()
        .expect("version is ASCII");
    assert_eq!(version, VERSION);
}

#[test]
fn invoke_roundtrips_a_request() {
    let (_dir, _guard) = temp_db();
    let request = CString::new(r#"{"id":"ffi-1","method":"core.version","params":{}}"#).unwrap();
    let (status, body) = unsafe { invoke(&request) };
    assert_eq!(status, STATUS_OK);
    let response = unsafe { parse(&body) };
    assert_eq!(response["id"], "ffi-1");
    assert_eq!(response["ok"], true);
    assert_eq!(response["result"]["version"], VERSION);
    assert_eq!(response["result"]["contract"], 1);
}

#[test]
fn method_errors_still_use_status_zero() {
    let (_dir, _guard) = temp_db();
    let request = CString::new(r#"{"id":"ffi-2","method":"no.such.method","params":{}}"#).unwrap();
    let (status, body) = unsafe { invoke(&request) };
    assert_eq!(status, STATUS_OK);
    let response = unsafe { parse(&body) };
    assert_eq!(response["ok"], false);
    assert_eq!(response["error"]["code"], "unknown_method");
}

#[test]
fn null_and_invalid_requests_are_decode_failures() {
    let (_dir, _guard) = temp_db();

    unsafe {
        let mut response: *mut c_char = ptr::null_mut();
        let status = sciark_core_invoke(ptr::null(), &mut response);
        assert_eq!(status, STATUS_DECODE_ERROR);
        assert!(!response.is_null());
        let body = CStr::from_ptr(response).to_string_lossy().into_owned();
        sciark_core_free(response);
        let value = parse(&body);
        assert_eq!(value["error"]["code"], "invalid_request");

        let mut response: *mut c_char = ptr::null_mut();
        let invalid_utf8 = [0x7b_u8, 0xff, 0x7d, 0x00];
        let status = sciark_core_invoke(invalid_utf8.as_ptr() as *const c_char, &mut response);
        assert_eq!(status, STATUS_DECODE_ERROR);
        sciark_core_free(response);

        let mut response: *mut c_char = ptr::null_mut();
        let not_an_object = CString::new("[]").unwrap();
        let status = sciark_core_invoke(not_an_object.as_ptr(), &mut response);
        assert_eq!(status, STATUS_DECODE_ERROR);
        let body = CStr::from_ptr(response).to_string_lossy().into_owned();
        sciark_core_free(response);
        let value = parse(&body);
        assert_eq!(value["error"]["code"], "invalid_request");
    }
}

#[test]
fn null_out_pointer_and_null_free_are_safe() {
    let (_dir, _guard) = temp_db();
    let request = CString::new(r#"{"id":"ffi-3","method":"core.version","params":{}}"#).unwrap();
    unsafe {
        let status = sciark_core_invoke(request.as_ptr(), ptr::null_mut());
        assert_eq!(status, STATUS_OK);
        sciark_core_free(ptr::null_mut());
    }
}

#[test]
fn concurrent_invokes_share_the_store() {
    let (_dir, _guard) = temp_db();
    let mut handles = Vec::new();
    for index in 0..4 {
        handles.push(std::thread::spawn(move || {
            let request = CString::new(
                serde_json::json!({
                    "id": format!("t{index}"),
                    "method": "projects.create",
                    "params": { "title": format!("Thread {index}") },
                })
                .to_string(),
            )
            .unwrap();
            unsafe { invoke(&request) }
        }));
    }
    for handle in handles {
        let (status, body) = handle.join().expect("thread did not panic");
        assert_eq!(status, STATUS_OK, "{body}");
        let value = unsafe { parse(&body) };
        assert_eq!(value["ok"], true, "{value}");
    }

    let list = CString::new(r#"{"id":"list","method":"projects.list","params":{}}"#).unwrap();
    let (status, body) = unsafe { invoke(&list) };
    assert_eq!(status, STATUS_OK);
    let value = unsafe { parse(&body) };
    assert_eq!(value["result"].as_array().unwrap().len(), 4);
}

#[test]
fn created_project_is_visible_through_the_c_abi() {
    let (_dir, _guard) = temp_db();
    let create = CString::new(
        serde_json::json!({
            "id": "create",
            "method": "projects.create",
            "params": { "title": "From C", "researchType": "case" },
        })
        .to_string(),
    )
    .unwrap();
    let (status, body) = unsafe { invoke(&create) };
    assert_eq!(status, STATUS_OK);
    let created = unsafe { parse(&body) };
    assert_eq!(created["result"]["title"], "From C");
    assert_eq!(created["result"]["researchType"], "case");
    let id = created["result"]["id"].as_str().unwrap();

    let open_request = CString::new(
        serde_json::json!({
            "id": "open",
            "method": "projects.open",
            "params": { "id": id },
        })
        .to_string(),
    )
    .unwrap();
    let (status, body) = unsafe { invoke(&open_request) };
    assert_eq!(status, STATUS_OK);
    let opened = unsafe { parse(&body) };
    assert_eq!(opened["result"]["id"], id);
}
