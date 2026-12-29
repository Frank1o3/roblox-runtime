#include <cassert>
#include <cstddef>
#include <cstdint>
#include <stdexcept>
#include <string>

extern "C" int roblox_jni_invoke_int1(void* function, void* env, void* receiver,
                                      std::int32_t value, char* error,
                                      std::size_t error_len);
extern "C" int roblox_jni_invoke_object0(void* function, void* env, void* receiver,
                                         void** result, char* error,
                                         std::size_t error_len);
extern "C" int roblox_jni_invoke_long_object(void* function, void* env, void* receiver,
                                             std::int64_t handle, void* object,
                                             char* error, std::size_t error_len);
extern "C" int roblox_jni_invoke_init(void* function, void* env, void* activity, void* internal,
                                      void* obb, void* external, void* assets,
                                      void* configuration, std::int64_t* result, char* error,
                                      std::size_t error_len);
extern "C" int roblox_jni_invoke_touch(void* function, void* env, void* receiver,
                                       std::int64_t handle, void* event,
                                       std::int32_t pointer_count, std::int32_t history_size,
                                       std::int32_t device_id, std::int32_t source,
                                       std::int32_t action, std::int64_t event_time,
                                       std::int64_t down_time, std::int32_t flags,
                                       std::int32_t meta_state, std::int32_t action_button,
                                       std::int32_t button_state, std::int32_t classification,
                                       std::int32_t edge_flags, float precision_x,
                                       float precision_y, std::uint8_t* consumed, char* error,
                                       std::size_t error_len);
extern "C" int roblox_jni_invoke_key_event(void* function, void* env, void* receiver,
                                           std::int64_t handle, void* event,
                                           std::uint8_t* consumed, char* error,
                                           std::size_t error_len);
extern "C" int roblox_jni_invoke_string_ret_bool(void* function, void* env, void* receiver,
                                                 void* text, std::uint8_t* result, char* error,
                                                 std::size_t error_len);
extern "C" int roblox_jni_invoke_two_strings_ret_object(void* function, void* env,
                                                        void* receiver, void* first,
                                                        void* second, void** result,
                                                        char* error, std::size_t error_len);

namespace {
int called_value = 0;
std::int64_t called_handle = 0;
void* called_object = nullptr;

void returns_normally(void*, void*, std::int32_t value) { called_value = value; }
void throws_standard(void*, void*, std::int32_t) { throw std::runtime_error("expected failure"); }
void throws_unknown(void*, void*, std::int32_t) { throw 17; }
void* returns_receiver(void*, void* receiver) { return receiver; }
void* throws_from_object(void*, void*) { throw std::runtime_error("object failure"); }
void receives_long_object(void*, void*, std::int64_t handle, void* object) {
    called_handle = handle;
    called_object = object;
}
std::int64_t fake_init(void*, void*, void*, void*, void*, void*, void* saved_state, void*) {
    assert(saved_state == nullptr);
    return 77;
}
std::uint8_t fake_touch(void*, void*, std::int64_t handle, void* event, std::int32_t count,
                        std::int32_t, std::int32_t, std::int32_t, std::int32_t action,
                        std::int64_t, std::int64_t, std::int32_t, std::int32_t, std::int32_t,
                        std::int32_t, std::int32_t, std::int32_t, float, float) {
    called_handle = handle;
    called_object = event;
    called_value = count + action;
    return 3;
}
std::uint8_t fake_key_throws(void*, void*, std::int64_t, void*) {
    throw std::runtime_error("key failure");
}
std::uint8_t fake_string_bool(void*, void*, void* text) {
    return text != nullptr ? 2 : 0;
}
void* fake_two_strings_object(void*, void*, void*, void* second) {
    return second;
}
} // namespace

int main() {
    char error[128]{};
    assert(roblox_jni_invoke_int1(reinterpret_cast<void*>(&returns_normally), nullptr, nullptr,
                                  42, error, sizeof(error)) == 0);
    assert(called_value == 42);

    assert(roblox_jni_invoke_int1(reinterpret_cast<void*>(&throws_standard), nullptr, nullptr,
                                  0, error, sizeof(error)) == -1);
    assert(std::string(error) == "expected failure");

    assert(roblox_jni_invoke_int1(reinterpret_cast<void*>(&throws_unknown), nullptr, nullptr,
                                  0, error, sizeof(error)) == -1);
    assert(std::string(error) == "non-standard C++ exception");

    void* result = nullptr;
    void* receiver = reinterpret_cast<void*>(0x1234);
    assert(roblox_jni_invoke_object0(reinterpret_cast<void*>(&returns_receiver), nullptr,
                                     receiver, &result, error, sizeof(error)) == 0);
    assert(result == receiver);
    assert(roblox_jni_invoke_object0(reinterpret_cast<void*>(&throws_from_object), nullptr,
                                     receiver, &result, error, sizeof(error)) == -1);
    assert(result == nullptr);
    assert(std::string(error) == "object failure");

    void* object = reinterpret_cast<void*>(0x5678);
    assert(roblox_jni_invoke_long_object(reinterpret_cast<void*>(&receives_long_object), nullptr,
                                         receiver, 99, object, error, sizeof(error)) == 0);
    assert(called_handle == 99);
    assert(called_object == object);

    std::int64_t handle = 0;
    assert(roblox_jni_invoke_init(reinterpret_cast<void*>(&fake_init), nullptr, receiver,
                                  nullptr, nullptr, nullptr, nullptr, nullptr, &handle, error,
                                  sizeof(error)) == 0);
    assert(handle == 77);

    std::uint8_t consumed = 0;
    assert(roblox_jni_invoke_touch(reinterpret_cast<void*>(&fake_touch), nullptr, receiver, 11,
                                   object, 2, 0, 1, 0, 5, 10, 20, 0, 0, 0, 0, 0, 0, 1.0f, 1.0f,
                                   &consumed, error, sizeof(error)) == 0);
    assert(consumed == 1);
    assert(called_handle == 11);
    assert(called_object == object);
    assert(called_value == 7);

    assert(roblox_jni_invoke_key_event(reinterpret_cast<void*>(&fake_key_throws), nullptr,
                                       receiver, 11, object, &consumed, error,
                                       sizeof(error)) == -1);
    assert(consumed == 0);
    assert(std::string(error) == "key failure");

    std::uint8_t flag = 0;
    assert(roblox_jni_invoke_string_ret_bool(reinterpret_cast<void*>(&fake_string_bool), nullptr,
                                             receiver, object, &flag, error,
                                             sizeof(error)) == 0);
    assert(flag == 1);

    assert(roblox_jni_invoke_two_strings_ret_object(
               reinterpret_cast<void*>(&fake_two_strings_object), nullptr, receiver, receiver,
               object, &result, error, sizeof(error)) == 0);
    assert(result == object);
    return 0;
}
