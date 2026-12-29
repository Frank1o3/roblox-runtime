// Exception boundary for direct native calls made with the Rust-owned JNI VM.
//
// Rust cannot catch a C++ exception crossing an `extern "system"` call. Keep
// this small typed trampoline so calls formerly wrapped by the C++ GameActivity
// forwarders retain their catch-and-report behavior after moving their JNI
// references to the Rust VM.

#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <exception>

namespace {
template <typename Function, typename... Args>
int invoke(void* function, char* error, std::size_t error_len, Args... args) {
    if (!function) {
        if (error && error_len) std::snprintf(error, error_len, "native function is null");
        return -1;
    }
    try {
        reinterpret_cast<Function>(function)(args...);
        return 0;
    } catch (const std::exception& exception) {
        if (error && error_len) std::snprintf(error, error_len, "%s", exception.what());
        return -1;
    } catch (...) {
        if (error && error_len) std::snprintf(error, error_len, "non-standard C++ exception");
        return -1;
    }
}
} // namespace

extern "C" {

int roblox_jni_invoke_key(void* function, void* env, void* receiver, std::uint8_t down,
                          std::int32_t scan_code, std::int32_t key_code,
                          std::uint8_t repeat, char* error, std::size_t error_len) {
    using Function = void (*)(void*, void*, std::uint8_t, std::int32_t, std::int32_t,
                              std::uint8_t);
    return invoke<Function>(function, error, error_len, env, receiver, down, scan_code,
                            key_code, repeat);
}

int roblox_jni_invoke_keyboard_size(void* function, void* env, void* receiver,
                                    std::uint8_t visible, std::int32_t x, std::int32_t y,
                                    std::int32_t width, std::int32_t height, char* error,
                                    std::size_t error_len) {
    using Function = void (*)(void*, void*, std::uint8_t, std::int32_t, std::int32_t,
                              std::int32_t, std::int32_t);
    return invoke<Function>(function, error, error_len, env, receiver, visible, x, y, width,
                            height);
}

int roblox_jni_invoke_mouse_move(void* function, void* env, void* receiver, float x, float y,
                                 float dx, float dy, char* error, std::size_t error_len) {
    using Function = void (*)(void*, void*, float, float, float, float);
    return invoke<Function>(function, error, error_len, env, receiver, x, y, dx, dy);
}

int roblox_jni_invoke_mouse_button(void* function, void* env, void* receiver, float x, float y,
                                   std::uint8_t down, std::int32_t button, char* error,
                                   std::size_t error_len) {
    using Function = void (*)(void*, void*, float, float, std::uint8_t, std::int32_t);
    return invoke<Function>(function, error, error_len, env, receiver, x, y, down, button);
}

int roblox_jni_invoke_mouse_wheel(void* function, void* env, void* receiver, float x, float y,
                                  float delta, char* error, std::size_t error_len) {
    using Function = void (*)(void*, void*, float, float, float);
    return invoke<Function>(function, error, error_len, env, receiver, x, y, delta);
}

int roblox_jni_invoke_input(void* function, void* env, void* receiver, std::int32_t pointer_id,
                            float x, float y, std::int32_t action, std::int32_t width,
                            std::int32_t height, char* error, std::size_t error_len) {
    using Function = void (*)(void*, void*, std::int32_t, float, float, std::int32_t,
                              std::int32_t, std::int32_t);
    return invoke<Function>(function, error, error_len, env, receiver, pointer_id, x, y, action,
                            width, height);
}

int roblox_jni_invoke_int1(void* function, void* env, void* receiver, std::int32_t value,
                           char* error, std::size_t error_len) {
    using Function = void (*)(void*, void*, std::int32_t);
    return invoke<Function>(function, error, error_len, env, receiver, value);
}

int roblox_jni_invoke_int2(void* function, void* env, void* receiver, std::int32_t first,
                           std::int32_t second, char* error, std::size_t error_len) {
    using Function = void (*)(void*, void*, std::int32_t, std::int32_t);
    return invoke<Function>(function, error, error_len, env, receiver, first, second);
}

int roblox_jni_invoke_int3(void* function, void* env, void* receiver, std::int32_t first,
                           std::int32_t second, std::int32_t third, char* error,
                           std::size_t error_len) {
    using Function = void (*)(void*, void*, std::int32_t, std::int32_t, std::int32_t);
    return invoke<Function>(function, error, error_len, env, receiver, first, second, third);
}

int roblox_jni_invoke_axis(void* function, void* env, void* receiver, std::int32_t id,
                           std::int32_t axis, float x, float y, float z, char* error,
                           std::size_t error_len) {
    using Function = void (*)(void*, void*, std::int32_t, std::int32_t, float, float, float);
    return invoke<Function>(function, error, error_len, env, receiver, id, axis, x, y, z);
}

int roblox_jni_invoke_supported_key(void* function, void* env, void* receiver, std::int32_t id,
                                    std::int32_t key_code, std::uint8_t supported,
                                    std::int32_t gamepad_type, char* error,
                                    std::size_t error_len) {
    using Function = void (*)(void*, void*, std::int32_t, std::int32_t, std::uint8_t,
                              std::int32_t);
    return invoke<Function>(function, error, error_len, env, receiver, id, key_code, supported,
                            gamepad_type);
}

int roblox_jni_invoke_supported_motion(void* function, void* env, void* receiver,
                                       std::int32_t id, std::int32_t axis, std::int32_t source,
                                       std::uint8_t supported, std::int32_t gamepad_type,
                                       char* error, std::size_t error_len) {
    using Function = void (*)(void*, void*, std::int32_t, std::int32_t, std::int32_t,
                              std::uint8_t, std::int32_t);
    return invoke<Function>(function, error, error_len, env, receiver, id, axis, source,
                            supported, gamepad_type);
}

int roblox_jni_invoke_object0(void* function, void* env, void* receiver, void** result,
                              char* error, std::size_t error_len) {
    if (result) *result = nullptr;
    if (!function) {
        if (error && error_len) std::snprintf(error, error_len, "native function is null");
        return -1;
    }
    try {
        using Function = void* (*)(void*, void*);
        void* returned = reinterpret_cast<Function>(function)(env, receiver);
        if (result) *result = returned;
        return 0;
    } catch (const std::exception& exception) {
        if (error && error_len) std::snprintf(error, error_len, "%s", exception.what());
        return -1;
    } catch (...) {
        if (error && error_len) std::snprintf(error, error_len, "non-standard C++ exception");
        return -1;
    }
}

int roblox_jni_invoke_string_int(void* function, void* env, void* receiver, void* text,
                                 std::int32_t cursor, char* error,
                                 std::size_t error_len) {
    using Function = void (*)(void*, void*, void*, std::int32_t);
    return invoke<Function>(function, error, error_len, env, receiver, text, cursor);
}

int roblox_jni_invoke_long_string_bool_int(void* function, void* env, void* receiver,
                                           std::int64_t handle, void* text,
                                           std::uint8_t flag, std::int32_t cursor,
                                           char* error, std::size_t error_len) {
    using Function = void (*)(void*, void*, std::int64_t, void*, std::uint8_t,
                              std::int32_t);
    return invoke<Function>(function, error, error_len, env, receiver, handle, text,
                            flag, cursor);
}

int roblox_jni_invoke_long_object(void* function, void* env, void* receiver,
                                  std::int64_t handle, void* object, char* error,
                                  std::size_t error_len) {
    using Function = void (*)(void*, void*, std::int64_t, void*);
    return invoke<Function>(function, error, error_len, env, receiver, handle, object);
}

int roblox_jni_invoke_init(void* function, void* env, void* activity, void* internal,
                           void* obb, void* external, void* assets, void* configuration,
                           std::int64_t* result, char* error, std::size_t error_len) {
    if (result) *result = 0;
    if (!function) {
        if (error && error_len) std::snprintf(error, error_len, "native function is null");
        return -1;
    }
    try {
        using Function = std::int64_t (*)(void*, void*, void*, void*, void*, void*, void*, void*);
        const std::int64_t handle = reinterpret_cast<Function>(function)(
            env, activity, internal, obb, external, assets, nullptr, configuration);
        if (result) *result = handle;
        return 0;
    } catch (const std::exception& exception) {
        if (error && error_len) std::snprintf(error, error_len, "%s", exception.what());
        return -1;
    } catch (...) {
        if (error && error_len) std::snprintf(error, error_len, "non-standard C++ exception");
        return -1;
    }
}

int roblox_jni_invoke_long(void* function, void* env, void* receiver, std::int64_t handle,
                           char* error, std::size_t error_len) {
    using Function = void (*)(void*, void*, std::int64_t);
    return invoke<Function>(function, error, error_len, env, receiver, handle);
}

int roblox_jni_invoke_long_bool(void* function, void* env, void* receiver,
                                std::int64_t handle, std::uint8_t flag, char* error,
                                std::size_t error_len) {
    using Function = void (*)(void*, void*, std::int64_t, std::uint8_t);
    return invoke<Function>(function, error, error_len, env, receiver, handle, flag);
}

int roblox_jni_invoke_surface_changed(void* function, void* env, void* receiver,
                                      std::int64_t handle, void* surface, std::int32_t format,
                                      std::int32_t width, std::int32_t height, char* error,
                                      std::size_t error_len) {
    using Function = void (*)(void*, void*, std::int64_t, void*, std::int32_t, std::int32_t,
                              std::int32_t);
    return invoke<Function>(function, error, error_len, env, receiver, handle, surface, format,
                            width, height);
}

int roblox_jni_invoke_rect(void* function, void* env, void* receiver, std::int64_t handle,
                           std::int32_t left, std::int32_t top, std::int32_t right,
                           std::int32_t bottom, char* error, std::size_t error_len) {
    using Function = void (*)(void*, void*, std::int64_t, std::int32_t, std::int32_t,
                              std::int32_t, std::int32_t);
    return invoke<Function>(function, error, error_len, env, receiver, handle, left, top, right,
                            bottom);
}

int roblox_jni_invoke_touch(void* function, void* env, void* receiver, std::int64_t handle,
                            void* event, std::int32_t pointer_count, std::int32_t history_size,
                            std::int32_t device_id, std::int32_t source, std::int32_t action,
                            std::int64_t event_time, std::int64_t down_time, std::int32_t flags,
                            std::int32_t meta_state, std::int32_t action_button,
                            std::int32_t button_state, std::int32_t classification,
                            std::int32_t edge_flags, float precision_x, float precision_y,
                            std::uint8_t* consumed, char* error, std::size_t error_len) {
    if (consumed) *consumed = 0;
    if (!function) {
        if (error && error_len) std::snprintf(error, error_len, "native function is null");
        return -1;
    }
    try {
        using Function = std::uint8_t (*)(void*, void*, std::int64_t, void*, std::int32_t,
                                          std::int32_t, std::int32_t, std::int32_t, std::int32_t,
                                          std::int64_t, std::int64_t, std::int32_t, std::int32_t,
                                          std::int32_t, std::int32_t, std::int32_t, std::int32_t,
                                          float, float);
        const std::uint8_t handled = reinterpret_cast<Function>(function)(
            env, receiver, handle, event, pointer_count, history_size, device_id, source, action,
            event_time, down_time, flags, meta_state, action_button, button_state,
            classification, edge_flags, precision_x, precision_y);
        if (consumed) *consumed = handled ? 1 : 0;
        return 0;
    } catch (const std::exception& exception) {
        if (error && error_len) std::snprintf(error, error_len, "%s", exception.what());
        return -1;
    } catch (...) {
        if (error && error_len) std::snprintf(error, error_len, "non-standard C++ exception");
        return -1;
    }
}

int roblox_jni_invoke_key_event(void* function, void* env, void* receiver,
                                std::int64_t handle, void* event, std::uint8_t* consumed,
                                char* error, std::size_t error_len) {
    if (consumed) *consumed = 0;
    if (!function) {
        if (error && error_len) std::snprintf(error, error_len, "native function is null");
        return -1;
    }
    try {
        using Function = std::uint8_t (*)(void*, void*, std::int64_t, void*);
        const std::uint8_t handled =
            reinterpret_cast<Function>(function)(env, receiver, handle, event);
        if (consumed) *consumed = handled ? 1 : 0;
        return 0;
    } catch (const std::exception& exception) {
        if (error && error_len) std::snprintf(error, error_len, "%s", exception.what());
        return -1;
    } catch (...) {
        if (error && error_len) std::snprintf(error, error_len, "non-standard C++ exception");
        return -1;
    }
}

int roblox_jni_invoke_object_void(void* function, void* env, void* receiver, void* object,
                                  char* error, std::size_t error_len) {
    using Function = void (*)(void*, void*, void*);
    return invoke<Function>(function, error, error_len, env, receiver, object);
}

int roblox_jni_invoke_string_ret_bool(void* function, void* env, void* receiver, void* text,
                                      std::uint8_t* result, char* error,
                                      std::size_t error_len) {
    if (result) *result = 0;
    if (!function) {
        if (error && error_len) std::snprintf(error, error_len, "native function is null");
        return -1;
    }
    try {
        using Function = std::uint8_t (*)(void*, void*, void*);
        const std::uint8_t value = reinterpret_cast<Function>(function)(env, receiver, text);
        if (result) *result = value ? 1 : 0;
        return 0;
    } catch (const std::exception& exception) {
        if (error && error_len) std::snprintf(error, error_len, "%s", exception.what());
        return -1;
    } catch (...) {
        if (error && error_len) std::snprintf(error, error_len, "non-standard C++ exception");
        return -1;
    }
}

int roblox_jni_invoke_string_ret_object(void* function, void* env, void* receiver, void* text,
                                        void** result, char* error, std::size_t error_len) {
    if (result) *result = nullptr;
    if (!function) {
        if (error && error_len) std::snprintf(error, error_len, "native function is null");
        return -1;
    }
    try {
        using Function = void* (*)(void*, void*, void*);
        void* returned = reinterpret_cast<Function>(function)(env, receiver, text);
        if (result) *result = returned;
        return 0;
    } catch (const std::exception& exception) {
        if (error && error_len) std::snprintf(error, error_len, "%s", exception.what());
        return -1;
    } catch (...) {
        if (error && error_len) std::snprintf(error, error_len, "non-standard C++ exception");
        return -1;
    }
}

int roblox_jni_invoke_two_strings_ret_object(void* function, void* env, void* receiver,
                                             void* first, void* second, void** result,
                                             char* error, std::size_t error_len) {
    if (result) *result = nullptr;
    if (!function) {
        if (error && error_len) std::snprintf(error, error_len, "native function is null");
        return -1;
    }
    try {
        using Function = void* (*)(void*, void*, void*, void*);
        void* returned = reinterpret_cast<Function>(function)(env, receiver, first, second);
        if (result) *result = returned;
        return 0;
    } catch (const std::exception& exception) {
        if (error && error_len) std::snprintf(error, error_len, "%s", exception.what());
        return -1;
    } catch (...) {
        if (error && error_len) std::snprintf(error, error_len, "non-standard C++ exception");
        return -1;
    }
}

int roblox_jni_invoke_void0(void* function, void* env, void* receiver, char* error,
                            std::size_t error_len) {
    using Function = void (*)(void*, void*);
    return invoke<Function>(function, error, error_len, env, receiver);
}

int roblox_jni_invoke_ret_bool0(void* function, void* env, void* receiver,
                                std::uint8_t* result, char* error, std::size_t error_len) {
    if (result) *result = 0;
    if (!function) {
        if (error && error_len) std::snprintf(error, error_len, "native function is null");
        return -1;
    }
    try {
        using Function = std::uint8_t (*)(void*, void*);
        const std::uint8_t value = reinterpret_cast<Function>(function)(env, receiver);
        if (result) *result = value ? 1 : 0;
        return 0;
    } catch (const std::exception& exception) {
        if (error && error_len) std::snprintf(error, error_len, "%s", exception.what());
        return -1;
    } catch (...) {
        if (error && error_len) std::snprintf(error, error_len, "non-standard C++ exception");
        return -1;
    }
}

int roblox_jni_invoke_object_object_void(void* function, void* env, void* receiver,
                                         void* first, void* second, char* error,
                                         std::size_t error_len) {
    using Function = void (*)(void*, void*, void*, void*);
    return invoke<Function>(function, error, error_len, env, receiver, first, second);
}

int roblox_jni_invoke_object_object_object_void(void* function, void* env, void* receiver,
                                                void* first, void* second, void* third,
                                                char* error, std::size_t error_len) {
    using Function = void (*)(void*, void*, void*, void*, void*);
    return invoke<Function>(function, error, error_len, env, receiver, first, second, third);
}

int roblox_jni_invoke_object_ret_object(void* function, void* env, void* receiver, void* arg,
                                        void** result, char* error, std::size_t error_len) {
    return roblox_jni_invoke_string_ret_object(function, env, receiver, arg, result, error,
                                               error_len);
}

int roblox_jni_invoke_bool_string_void(void* function, void* env, void* receiver,
                                       std::uint8_t flag, void* text, char* error,
                                       std::size_t error_len) {
    using Function = void (*)(void*, void*, std::uint8_t, void*);
    return invoke<Function>(function, error, error_len, env, receiver, flag, text);
}

int roblox_jni_invoke_float_void(void* function, void* env, void* receiver, float value,
                                 char* error, std::size_t error_len) {
    using Function = void (*)(void*, void*, float);
    return invoke<Function>(function, error, error_len, env, receiver, value);
}

int roblox_jni_invoke_string_int_ret_int(void* function, void* env, void* receiver, void* text,
                                         std::int32_t fallback, std::int32_t* result,
                                         char* error, std::size_t error_len) {
    if (result) *result = 0;
    if (!function) {
        if (error && error_len) std::snprintf(error, error_len, "native function is null");
        return -1;
    }
    try {
        using Function = std::int32_t (*)(void*, void*, void*, std::int32_t);
        const std::int32_t value =
            reinterpret_cast<Function>(function)(env, receiver, text, fallback);
        if (result) *result = value;
        return 0;
    } catch (const std::exception& exception) {
        if (error && error_len) std::snprintf(error, error_len, "%s", exception.what());
        return -1;
    } catch (...) {
        if (error && error_len) std::snprintf(error, error_len, "non-standard C++ exception");
        return -1;
    }
}

int roblox_jni_invoke_three_strings_ret_int(void* function, void* env, void* receiver,
                                            void* first, void* second, void* third,
                                            std::int32_t* result, char* error,
                                            std::size_t error_len) {
    if (result) *result = 0;
    if (!function) {
        if (error && error_len) std::snprintf(error, error_len, "native function is null");
        return -1;
    }
    try {
        using Function = std::int32_t (*)(void*, void*, void*, void*, void*);
        const std::int32_t value =
            reinterpret_cast<Function>(function)(env, receiver, first, second, third);
        if (result) *result = value;
        return 0;
    } catch (const std::exception& exception) {
        if (error && error_len) std::snprintf(error, error_len, "%s", exception.what());
        return -1;
    } catch (...) {
        if (error && error_len) std::snprintf(error, error_len, "non-standard C++ exception");
        return -1;
    }
}

int roblox_jni_invoke_cached_settings(void* function, void* env, void* receiver, void* bytes,
                                      void* first, void* second, void* third,
                                      std::int64_t when, std::uint8_t flag,
                                      std::int32_t* result, char* error,
                                      std::size_t error_len) {
    if (result) *result = 0;
    if (!function) {
        if (error && error_len) std::snprintf(error, error_len, "native function is null");
        return -1;
    }
    try {
        using Function = std::int32_t (*)(void*, void*, void*, void*, void*, void*, std::int64_t,
                                          std::uint8_t);
        const std::int32_t value = reinterpret_cast<Function>(function)(
            env, receiver, bytes, first, second, third, when, flag);
        if (result) *result = value;
        return 0;
    } catch (const std::exception& exception) {
        if (error && error_len) std::snprintf(error, error_len, "%s", exception.what());
        return -1;
    } catch (...) {
        if (error && error_len) std::snprintf(error, error_len, "non-standard C++ exception");
        return -1;
    }
}

} // extern "C"
