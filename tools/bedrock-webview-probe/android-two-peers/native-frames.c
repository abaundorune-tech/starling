// Test-app-only JNI shim. Only bounded in-memory synthetic frames enter Rust.
#include <jni.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>

extern intptr_t starling_fixture_encode(const uint8_t *, size_t, size_t, size_t, bool, uint8_t *, size_t);
JNIEXPORT jbyteArray JNICALL Java_io_github_juanluci_starling_splitprobe_NativeFrames_encode(
    JNIEnv *env, jclass cls, jbyteArray input, jint frame, jint message, jboolean reliable) {
    (void)cls;
    if (!input || frame < 2 || frame > 1024 || message < 1 || message > 4096) return NULL;
    jsize len = (*env)->GetArrayLength(env, input);
    if (len < 0 || len > 4096) return NULL;
    uint8_t *in = malloc((size_t)len + 1), *out = malloc(8192);
    if (!in || !out) { free(in); free(out); return NULL; }
    (*env)->GetByteArrayRegion(env, input, 0, len, (jbyte *)in);
    if ((*env)->ExceptionCheck(env)) { free(in); free(out); return NULL; }
    intptr_t written = starling_fixture_encode(in, (size_t)len, (size_t)frame, (size_t)message,
                                               reliable == JNI_TRUE, out, 8192);
    free(in);
    if (written < 0 || written > 8192) { free(out); return NULL; }
    jbyteArray result = (*env)->NewByteArray(env, (jsize)written);
    if (result) (*env)->SetByteArrayRegion(env, result, 0, (jsize)written, (jbyte *)out);
    free(out);
    return result;
}

extern bool starling_fixture_settings(const uint8_t *, size_t, const uint8_t *, size_t);
JNIEXPORT jboolean JNICALL Java_io_github_juanluci_starling_splitprobe_NativeFrames_settings(
    JNIEnv *env, jclass cls, jbyteArray request, jbyteArray response) {
    (void)cls;
    if (!request || !response) return JNI_FALSE;
    jsize n = (*env)->GetArrayLength(env, request), m = (*env)->GetArrayLength(env, response);
    if (n < 0 || n > 64 || m < 0 || m > 64) return JNI_FALSE;
    uint8_t req[64], resp[64];
    (*env)->GetByteArrayRegion(env, request, 0, n, (jbyte *)req);
    (*env)->GetByteArrayRegion(env, response, 0, m, (jbyte *)resp);
    if ((*env)->ExceptionCheck(env)) return JNI_FALSE;
    return starling_fixture_settings(req, (size_t)n, resp, (size_t)m) ? JNI_TRUE : JNI_FALSE;
}

extern uint64_t starling_fixture_session_open(void);
extern intptr_t starling_fixture_session_request(uint64_t, uint8_t *, size_t);
extern bool starling_fixture_session_admit(uint64_t);
extern bool starling_fixture_session_receive(uint64_t, const uint8_t *, size_t);
extern void starling_fixture_session_close(uint64_t);
JNIEXPORT jlong JNICALL Java_io_github_juanluci_starling_splitprobe_NativeSession_open(JNIEnv *env, jclass cls) {
    (void)env; (void)cls; return (jlong)starling_fixture_session_open();
}
JNIEXPORT jbyteArray JNICALL Java_io_github_juanluci_starling_splitprobe_NativeSession_request(JNIEnv *env, jclass cls, jlong handle) {
    (void)cls; uint8_t buffer[128];
    intptr_t len = starling_fixture_session_request((uint64_t)handle, buffer, sizeof(buffer));
    if (len < 0 || len > (intptr_t)sizeof(buffer)) return NULL;
    jbyteArray out = (*env)->NewByteArray(env, (jsize)len);
    if (out) (*env)->SetByteArrayRegion(env, out, 0, (jsize)len, (jbyte *)buffer);
    return out;
}
JNIEXPORT jboolean JNICALL Java_io_github_juanluci_starling_splitprobe_NativeSession_admit(JNIEnv *env, jclass cls, jlong handle) {
    (void)env; (void)cls; return starling_fixture_session_admit((uint64_t)handle) ? JNI_TRUE : JNI_FALSE;
}
JNIEXPORT jboolean JNICALL Java_io_github_juanluci_starling_splitprobe_NativeSession_receive(JNIEnv *env, jclass cls, jlong handle, jbyteArray frame) {
    (void)cls; if (!frame) return JNI_FALSE;
    jsize len = (*env)->GetArrayLength(env, frame); if (len <= 0 || len > 128) return JNI_FALSE;
    uint8_t buffer[128]; (*env)->GetByteArrayRegion(env, frame, 0, len, (jbyte *)buffer);
    if ((*env)->ExceptionCheck(env)) return JNI_FALSE;
    return starling_fixture_session_receive((uint64_t)handle, buffer, (size_t)len) ? JNI_TRUE : JNI_FALSE;
}
JNIEXPORT void JNICALL Java_io_github_juanluci_starling_splitprobe_NativeSession_close(JNIEnv *env, jclass cls, jlong handle) {
    (void)env; (void)cls; starling_fixture_session_close((uint64_t)handle);
}

extern intptr_t starling_fixture_plain_request(uint64_t, uint8_t *, size_t);
extern bool starling_fixture_plain_admit(uint64_t);
extern bool starling_fixture_plain_receive(uint64_t, const uint8_t *, size_t);
JNIEXPORT jbyteArray JNICALL Java_io_github_juanluci_starling_splitprobe_NativeSession_plainRequest(JNIEnv *env, jclass cls, jlong handle) {
    (void)cls; uint8_t buffer[128];
    intptr_t len = starling_fixture_plain_request((uint64_t)handle, buffer, sizeof(buffer));
    if (len < 0 || len > (intptr_t)sizeof(buffer)) return NULL;
    jbyteArray out = (*env)->NewByteArray(env, (jsize)len);
    if (out) (*env)->SetByteArrayRegion(env, out, 0, (jsize)len, (jbyte *)buffer);
    return out;
}
JNIEXPORT jboolean JNICALL Java_io_github_juanluci_starling_splitprobe_NativeSession_plainAdmit(JNIEnv *env, jclass cls, jlong handle) {
    (void)env; (void)cls; return starling_fixture_plain_admit((uint64_t)handle) ? JNI_TRUE : JNI_FALSE;
}
JNIEXPORT jboolean JNICALL Java_io_github_juanluci_starling_splitprobe_NativeSession_plainReceive(JNIEnv *env, jclass cls, jlong handle, jbyteArray frame) {
    (void)cls; if (!frame) return JNI_FALSE;
    jsize len = (*env)->GetArrayLength(env, frame); if (len <= 0 || len > 128) return JNI_FALSE;
    uint8_t buffer[128]; (*env)->GetByteArrayRegion(env, frame, 0, len, (jbyte *)buffer);
    if ((*env)->ExceptionCheck(env)) return JNI_FALSE;
    return starling_fixture_plain_receive((uint64_t)handle, buffer, (size_t)len) ? JNI_TRUE : JNI_FALSE;
}
