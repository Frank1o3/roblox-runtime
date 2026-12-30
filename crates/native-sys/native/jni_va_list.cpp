// Decode JNI `Call*MethodV` arguments using the host C ABI.
//
// The JNI contract uses the platform's `va_list` representation, which Rust
// does not expose in a portable stable form. Keep this single C++ helper for
// that ABI boundary; all JNI object state lives in crates/jnivm.
//
// The declarations below are the fixed-width JNI ABI subset this file needs.
// Keeping them local avoids either a JVM header dependency or a dependency on
// the former vendored C++ VM.

#include <cstdarg>
#include <cstddef>
#include <cstdint>
#include <cstring>

namespace {
using jint = std::int32_t;
using jlong = std::int64_t;
using jbyte = std::int8_t;
using jboolean = std::uint8_t;
using jchar = std::uint16_t;
using jshort = std::int16_t;
using jfloat = float;
using jdouble = double;
using jobject = void*;

union jvalue {
    jboolean z;
    jbyte b;
    jchar c;
    jshort s;
    jint i;
    jlong j;
    jfloat f;
    jdouble d;
    jobject l;
};
} // namespace

extern "C" {

int roblox_jni_decode_va_list(const char* signature, va_list args,
                              jvalue* output, int capacity) {
    if (!signature || capacity < 0) return -1;
    const char* cursor = std::strchr(signature, '(');
    if (!cursor) return -1;
    ++cursor;
    if (*cursor == ')') return 0;
    if (!args || !output) return -2;

    va_list copied;
    va_copy(copied, args);
    int count = 0;
    while (*cursor && *cursor != ')') {
        if (count >= capacity) {
            va_end(copied);
            return -3;
        }
        jvalue value{};
        const char kind = *cursor++;
        switch (kind) {
        case 'Z': case 'B': case 'C': case 'S': case 'I': {
            // Narrow JNI primitives undergo C's default argument promotion.
            const jint promoted = va_arg(copied, jint);
            switch (kind) {
            case 'Z': value.z = static_cast<jboolean>(promoted); break;
            case 'B': value.b = static_cast<jbyte>(promoted); break;
            case 'C': value.c = static_cast<jchar>(promoted); break;
            case 'S': value.s = static_cast<jshort>(promoted); break;
            default: value.i = promoted; break;
            }
            break;
        }
        case 'J':
            value.j = va_arg(copied, jlong);
            break;
        case 'F':
            // `float` is promoted to `double` in a C variadic call.
            value.f = static_cast<jfloat>(va_arg(copied, double));
            break;
        case 'D':
            value.d = va_arg(copied, jdouble);
            break;
        case 'L': {
            const char* end = std::strchr(cursor, ';');
            if (!end) {
                va_end(copied);
                return -1;
            }
            cursor = end + 1;
            value.l = va_arg(copied, jobject);
            break;
        }
        case '[':
            while (*cursor == '[') ++cursor;
            if (*cursor == 'L') {
                const char* end = std::strchr(cursor, ';');
                if (!end) {
                    va_end(copied);
                    return -1;
                }
                cursor = end + 1;
            } else if (*cursor && std::strchr("ZBCSIJFD", *cursor)) {
                ++cursor;
            } else {
                va_end(copied);
                return -1;
            }
            value.l = va_arg(copied, jobject);
            break;
        default:
            va_end(copied);
            return -1;
        }
        output[count++] = value;
    }
    const bool complete = *cursor == ')';
    va_end(copied);
    return complete && count == capacity ? 0 : -1;
}

} // extern "C"
