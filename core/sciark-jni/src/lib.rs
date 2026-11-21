//! Minimal JNI bridge for the Android client.
//!
//! Kotlin side (package `com.sciark.core`):
//!
//! ```kotlin
//! package com.sciark.core
//!
//! object NativeCore {
//!     init { System.loadLibrary("sciark_jni") }
//!     external fun invoke(request: String): String
//! }
//! ```
//!
//! The library name is `sciark_jni` (the crate cdylib), which Android packages as
//! `libsciark_jni.so`. Requests and responses use exactly the same JSON envelope as the
//! Windows C ABI, so all payload handling stays in `sciark-core`.
//!
//! Build for Android (requires the NDK toolchain in `.cargo/config.toml`):
//!
//! ```text
//! cargo build --release -p sciark-jni --target aarch64-linux-android
//! ```
//!
//! The JNI bridge is not compiled by default at the workspace root; `cargo build`
//! builds `sciark-core` plus `sciark-cli`, and the Android client builds it explicitly.

use jni::objects::{JObject, JString};
use jni::sys::jstring;
use jni::JNIEnv;

/// Fallback envelope used when the Java string itself cannot be read. Static JSON so a
/// failure here cannot panic inside the JVM.
const DECODE_ERROR_JSON: &str = "{\"id\":null,\"ok\":false,\"error\":{\"code\":\
\"invalid_request\",\"message\":\"request could not be read from a Java string\"}}";

/// `NativeCore.invoke(request: String): String`
///
/// The second parameter is the receiver (`jobject`): Kotlin `object` methods are
/// instance methods on the singleton. Static callers get a `jclass`, which has the same
/// handle representation, so the symbol works for both.
#[no_mangle]
pub extern "system" fn Java_com_sciark_core_NativeCore_invoke<'local>(
    mut env: JNIEnv<'local>,
    _this: JObject<'local>,
    request: JString<'local>,
) -> jstring {
    let body = match env.get_string(&request) {
        Ok(java_string) => {
            let request_text: String = java_string.into();
            sciark_core::dispatch::invoke(&request_text).body
        }
        Err(_) => DECODE_ERROR_JSON.to_string(),
    };

    match env.new_string(body) {
        Ok(response) => response.into_raw(),
        // Returning NULL is the JNI way to signal an allocation failure; the Kotlin
        // wrapper treats null as a core failure.
        Err(_) => std::ptr::null_mut(),
    }
}
