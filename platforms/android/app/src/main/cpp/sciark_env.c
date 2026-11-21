/*
 * SciArk Android data-directory bootstrap.
 *
 * The Rust core resolves its data directory from the process environment
 * (SCIARK_DATA_DIR / SCIARK_USER_DATA) and otherwise falls back to a
 * desktop-style default that is not writable inside an Android app sandbox.
 * Java/Kotlin cannot portably mutate the process environment, so this tiny
 * JNI shim sets the variable before libsciark_jni.so is loaded.
 *
 * Compiled manually with the NDK (see platforms/android/README.md) because the
 * project intentionally has no CMake/ndkBuild build step:
 *
 *   $NDK/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang \
 *     -shared -fPIC -o app/src/main/jniLibs/arm64-v8a/libsciark_env.so \
 *     app/src/main/cpp/sciark_env.c
 */
#include <jni.h>
#include <stdlib.h>
#include <string.h>

JNIEXPORT jint JNICALL
Java_com_sciark_core_NativeCore_setDataDir(JNIEnv *env, jobject thiz, jstring path) {
    (void) thiz;
    if (path == NULL) {
        return -1;
    }
    const char *chars = (*env)->GetStringUTFChars(env, path, NULL);
    if (chars == NULL) {
        return -1;
    }
    int rc = setenv("SCIARK_DATA_DIR", chars, 1);
    (*env)->ReleaseStringUTFChars(env, path, chars);
    return rc;
}
