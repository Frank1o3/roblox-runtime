// Rust constructors and registrations for InitParams, StartAppParams,
// PlatformParams, DeviceParams, DisplayMetrics, ArrayList/List, and Activity
// getters formerly defined in init_params.cpp.

fn set_field(
    vm: &Vm,
    class: jnivm::ClassId,
    object: jnivm::ObjectId,
    name: &str,
    descriptor: &str,
    value: JniValue,
) -> Result<(), String> {
    let field = vm
        .resolve_field(class, name, descriptor, false)
        .map_err(|error| error.to_string())?;
    vm.set_field_value(field, Some(object), value)
        .map_err(|error| error.to_string())
}

fn get_field(
    vm: &Vm,
    class_name: &str,
    receiver: Option<jnivm::ObjectId>,
    name: &str,
    descriptor: &str,
) -> JniValue {
    let Some(object) = receiver else {
        return JniValue::Object(None);
    };
    let Ok(class) = vm.find_class(class_name) else {
        return JniValue::Object(None);
    };
    let Ok(field) = vm.find_field(class, name, descriptor, false) else {
        return JniValue::Object(None);
    };
    vm.field_value(field, Some(object))
        .unwrap_or(JniValue::Object(None))
}

fn new_local_string(vm: &Vm, env: &ThreadEnv, value: &str) -> Result<jnivm::ObjectId, String> {
    let class = vm
        .find_or_define_class("java/lang/String")
        .map_err(|error| error.to_string())?;
    vm.new_local_object(env, class, ObjectValue::String(value.encode_utf16().collect()))
        .map_err(|error| error.to_string())
}

fn empty_list_ctor(
    vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    new_opaque_local(vm, "java/util/ArrayList")
}

fn empty_list_size(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Int(0)
}

fn empty_list_empty(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    JniValue::Boolean(true)
}

fn empty_list_get(_vm: &Vm, _receiver: Option<jnivm::ObjectId>, _args: &[JniValue]) -> JniValue {
    JniValue::Object(None)
}

macro_rules! field_getter {
    ($fn_name:ident, $class:literal, $field:literal, $desc:literal) => {
        fn $fn_name(
            vm: &Vm,
            receiver: Option<jnivm::ObjectId>,
            _args: &[JniValue],
        ) -> JniValue {
            get_field(vm, $class, receiver, $field, $desc)
        }
    };
}

field_getter!(init_get_base_url, "com/roblox/engine/jni/autovalue/InitParams", "baseURL", "Ljava/lang/String;");
field_getter!(init_get_build_variant, "com/roblox/engine/jni/autovalue/InitParams", "buildVariant", "Ljava/lang/String;");
field_getter!(init_get_user_agent, "com/roblox/engine/jni/autovalue/InitParams", "userAgent", "Ljava/lang/String;");
field_getter!(init_get_device_params, "com/roblox/engine/jni/autovalue/InitParams", "deviceParams", "Lcom/roblox/engine/jni/model/DeviceParams;");
field_getter!(init_get_platform_params, "com/roblox/engine/jni/autovalue/InitParams", "platformParams", "Lcom/roblox/engine/jni/model/PlatformParams;");
field_getter!(init_get_vr_context, "com/roblox/engine/jni/autovalue/InitParams", "vrContext", "Landroid/app/Activity;");
field_getter!(init_get_is_potato, "com/roblox/engine/jni/autovalue/InitParams", "isPotato", "Z");
field_getter!(init_get_is_tablet, "com/roblox/engine/jni/autovalue/InitParams", "isTablet", "Z");
field_getter!(init_get_is_vr_device, "com/roblox/engine/jni/autovalue/InitParams", "isVrDevice", "Z");

fn init_get_pioneer_place_id(
    _vm: &Vm,
    _receiver: Option<jnivm::ObjectId>,
    _args: &[JniValue],
) -> JniValue {
    // The desktop launcher has no Android Pioneer attribution flow. Android's
    // optional place ID is represented by zero when no Pioneer launch exists.
    JniValue::Long(0)
}

field_getter!(start_get_starter_place, "com/roblox/engine/jni/autovalue/StartAppParams", "appStarterPlace", "Ljava/lang/String;");
field_getter!(start_get_starter_script, "com/roblox/engine/jni/autovalue/StartAppParams", "appStarterScript", "Ljava/lang/String;");
field_getter!(start_get_selected_theme, "com/roblox/engine/jni/autovalue/StartAppParams", "selectedTheme", "Ljava/lang/String;");
field_getter!(start_get_username, "com/roblox/engine/jni/autovalue/StartAppParams", "username", "Ljava/lang/String;");
field_getter!(start_get_platform_params, "com/roblox/engine/jni/autovalue/StartAppParams", "platformParams", "Lcom/roblox/engine/jni/model/PlatformParams;");
field_getter!(start_get_surface, "com/roblox/engine/jni/autovalue/StartAppParams", "surface", "Landroid/view/Surface;");
field_getter!(start_get_vr_context, "com/roblox/engine/jni/autovalue/StartAppParams", "vrContext", "Landroid/app/Activity;");
field_getter!(start_get_app_user_id, "com/roblox/engine/jni/autovalue/StartAppParams", "appUserId", "J");
field_getter!(start_get_is_under13, "com/roblox/engine/jni/autovalue/StartAppParams", "isUnder13", "Z");
field_getter!(start_get_membership_type, "com/roblox/engine/jni/autovalue/StartAppParams", "membershipType", "I");

fn install_init_params_classes(vm: &Vm) -> Result<(), String> {
    let display_metrics = vm
        .find_or_define_class("android/util/DisplayMetrics")
        .map_err(|error| error.to_string())?;
    for (name, descriptor) in [
        ("density", "F"),
        ("scaledDensity", "F"),
        ("xdpi", "F"),
        ("ydpi", "F"),
        ("densityDpi", "I"),
        ("widthPixels", "I"),
        ("heightPixels", "I"),
    ] {
        vm.register_field(display_metrics, name, descriptor, false)
            .map_err(|error| error.to_string())?;
    }

    let array_list = vm
        .register_class("java/util/ArrayList")
        .map_err(|error| error.to_string())?;
    install_builtin(
        vm,
        array_list,
        "<init>",
        "()Ljava/util/ArrayList;",
        empty_list_ctor,
    )?;
    let list = vm
        .register_class("java/util/List")
        .map_err(|error| error.to_string())?;
    for class in [array_list, list] {
        install_instance_builtin(vm, class, "size", "()I", empty_list_size)?;
        install_instance_builtin(vm, class, "isEmpty", "()Z", empty_list_empty)?;
        install_instance_builtin(vm, class, "get", "(I)Ljava/lang/Object;", empty_list_get)?;
    }

    let device_params = vm
        .register_class("com/roblox/engine/jni/model/DeviceParams")
        .map_err(|error| error.to_string())?;
    for (name, descriptor) in [
        ("appBuildVariant", "Ljava/lang/String;"),
        ("appVersion", "Ljava/lang/String;"),
        ("country", "Ljava/lang/String;"),
        ("deviceName", "Ljava/lang/String;"),
        ("deviceSku", "Ljava/lang/String;"),
        ("displayResolution", "Ljava/lang/String;"),
        ("manufacturer", "Ljava/lang/String;"),
        ("networkType", "Ljava/lang/String;"),
        ("osVersion", "Ljava/lang/String;"),
        ("socModel", "Ljava/lang/String;"),
        ("testDeviceName", "Ljava/lang/String;"),
        ("cpu64Bit", "Z"),
        ("isChrome", "Z"),
        ("isLowRamDevice", "Z"),
        ("deviceTotalMemoryMB", "I"),
        ("displayPhysicalWidthPixels", "I"),
        ("displayPhysicalHeightPixels", "I"),
        ("largeMemoryClass", "I"),
        ("memoryClass", "I"),
        ("lowMemoryKillerBackgroundAppThreshold", "J"),
        ("lowMemoryKillerForegroundAppThreshold", "J"),
    ] {
        vm.register_field(device_params, name, descriptor, false)
            .map_err(|error| error.to_string())?;
    }

    let platform_params = vm
        .register_class("com/roblox/engine/jni/model/PlatformParams")
        .map_err(|error| error.to_string())?;
    for (name, descriptor) in [
        ("assetFolderPath", "Ljava/lang/String;"),
        ("dpiScale", "F"),
        ("isKeyboardDevice", "Z"),
        ("isMouseDevice", "Z"),
        ("isTouchDevice", "Z"),
        ("viewportWidthMm", "I"),
        ("viewportHeightMm", "I"),
    ] {
        vm.register_field(platform_params, name, descriptor, false)
            .map_err(|error| error.to_string())?;
    }

    let init_params = vm
        .register_class("com/roblox/engine/jni/autovalue/InitParams")
        .map_err(|error| error.to_string())?;
    for (name, descriptor, getter) in [
        ("baseURL", "Ljava/lang/String;", init_get_base_url as jnivm::MethodHandler),
        ("buildVariant", "Ljava/lang/String;", init_get_build_variant),
        ("userAgent", "Ljava/lang/String;", init_get_user_agent),
        ("deviceParams", "Lcom/roblox/engine/jni/model/DeviceParams;", init_get_device_params),
        ("platformParams", "Lcom/roblox/engine/jni/model/PlatformParams;", init_get_platform_params),
        ("vrContext", "Landroid/app/Activity;", init_get_vr_context),
        ("isPotato", "Z", init_get_is_potato),
        ("isTablet", "Z", init_get_is_tablet),
        ("isVrDevice", "Z", init_get_is_vr_device),
    ] {
        vm.register_field(init_params, name, descriptor, false)
            .map_err(|error| error.to_string())?;
        install_instance_builtin(vm, init_params, name, &format!("(){descriptor}"), getter)?;
    }
    install_instance_builtin(
        vm,
        init_params,
        "pioneerPlaceId",
        "()J",
        init_get_pioneer_place_id,
    )?;

    let start_params = vm
        .register_class("com/roblox/engine/jni/autovalue/StartAppParams")
        .map_err(|error| error.to_string())?;
    for (name, descriptor, getter) in [
        ("appStarterPlace", "Ljava/lang/String;", start_get_starter_place as jnivm::MethodHandler),
        ("appStarterScript", "Ljava/lang/String;", start_get_starter_script),
        ("selectedTheme", "Ljava/lang/String;", start_get_selected_theme),
        ("username", "Ljava/lang/String;", start_get_username),
        ("platformParams", "Lcom/roblox/engine/jni/model/PlatformParams;", start_get_platform_params),
        ("surface", "Landroid/view/Surface;", start_get_surface),
        ("vrContext", "Landroid/app/Activity;", start_get_vr_context),
        ("appUserId", "J", start_get_app_user_id),
        ("isUnder13", "Z", start_get_is_under13),
        ("membershipType", "I", start_get_membership_type),
    ] {
        vm.register_field(start_params, name, descriptor, false)
            .map_err(|error| error.to_string())?;
        install_instance_builtin(vm, start_params, name, &format!("(){descriptor}"), getter)?;
    }

    Ok(())
}

pub(crate) fn new_device_params(
    vm: &Vm,
    env: &ThreadEnv,
    width: i32,
    height: i32,
) -> Result<jnivm::ObjectId, String> {
    let class = vm
        .find_or_define_class("com/roblox/engine/jni/model/DeviceParams")
        .map_err(|error| error.to_string())?;
    let object = vm
        .new_local_object(env, class, ObjectValue::Opaque)
        .map_err(|error| error.to_string())?;
    let resolution = format!("{width}x{height}");
    for (name, value) in [
        ("appBuildVariant", "release"),
        ("appVersion", ""),
        ("country", "US"),
        ("deviceName", "roblox-runtime"),
        ("deviceSku", "roblox-runtime"),
        ("displayResolution", resolution.as_str()),
        ("manufacturer", "roblox-runtime"),
        ("networkType", "WIFI"),
        ("osVersion", "33"),
        ("socModel", "roblox-runtime"),
        ("testDeviceName", ""),
    ] {
        let string = new_local_string(vm, env, value)?;
        set_field(
            vm,
            class,
            object,
            name,
            "Ljava/lang/String;",
            JniValue::Object(Some(string)),
        )?;
    }
    for (name, descriptor, value) in [
        ("cpu64Bit", "Z", JniValue::Boolean(true)),
        ("isChrome", "Z", JniValue::Boolean(false)),
        ("isLowRamDevice", "Z", JniValue::Boolean(false)),
        ("deviceTotalMemoryMB", "I", JniValue::Int(8192)),
        ("displayPhysicalWidthPixels", "I", JniValue::Int(width)),
        ("displayPhysicalHeightPixels", "I", JniValue::Int(height)),
        ("largeMemoryClass", "I", JniValue::Int(512)),
        ("memoryClass", "I", JniValue::Int(256)),
        ("lowMemoryKillerBackgroundAppThreshold", "J", JniValue::Long(0)),
        ("lowMemoryKillerForegroundAppThreshold", "J", JniValue::Long(0)),
    ] {
        set_field(vm, class, object, name, descriptor, value)?;
    }
    Ok(object)
}

fn configured_dpi_scale() -> f32 {
    let Ok(raw) = std::env::var("RBX_RUNTIME_DPI_SCALE") else {
        return 1.0;
    };
    if raw.is_empty() {
        return 1.0;
    }
    match raw.parse::<f32>() {
        Ok(parsed) if parsed > 0.0 && parsed <= 8.0 => parsed,
        _ => {
            eprintln!(
                "[android] RBX_RUNTIME_DPI_SCALE={raw} is not a scale between 0 and 8; using 1.0"
            );
            1.0
        }
    }
}

pub(crate) fn new_platform_params(
    vm: &Vm,
    env: &ThreadEnv,
    assets: &str,
    width: i32,
    height: i32,
) -> Result<jnivm::ObjectId, String> {
    let class = vm
        .find_or_define_class("com/roblox/engine/jni/model/PlatformParams")
        .map_err(|error| error.to_string())?;
    let object = vm
        .new_local_object(env, class, ObjectValue::Opaque)
        .map_err(|error| error.to_string())?;
    let assets_ref = new_local_string(vm, env, assets)?;
    set_field(
        vm,
        class,
        object,
        "assetFolderPath",
        "Ljava/lang/String;",
        JniValue::Object(Some(assets_ref)),
    )?;
    for (name, descriptor, value) in [
        ("dpiScale", "F", JniValue::Float(configured_dpi_scale())),
        ("isKeyboardDevice", "Z", JniValue::Boolean(true)),
        ("isMouseDevice", "Z", JniValue::Boolean(true)),
        ("isTouchDevice", "Z", JniValue::Boolean(host_has_touchscreen())),
        ("viewportWidthMm", "I", JniValue::Int((width as f64 * 25.4 / 96.0) as i32)),
        ("viewportHeightMm", "I", JniValue::Int((height as f64 * 25.4 / 96.0) as i32)),
    ] {
        set_field(vm, class, object, name, descriptor, value)?;
    }
    Ok(object)
}

pub(crate) fn new_init_params(
    vm: &Vm,
    env: &ThreadEnv,
    assets: &str,
    width: i32,
    height: i32,
) -> Result<jnivm::ObjectId, String> {
    let class = vm
        .find_or_define_class("com/roblox/engine/jni/autovalue/InitParams")
        .map_err(|error| error.to_string())?;
    let object = vm
        .new_local_object(env, class, ObjectValue::Opaque)
        .map_err(|error| error.to_string())?;
    let user_agent = build_user_agent();
    let is_tablet = device_identity() == DeviceIdentity::AndroidTablet;
    let platform = std::env::var("RBX_RUNTIME_PLATFORM_NAME")
        .unwrap_or_else(|_| device_platform_name().to_owned());
    eprintln!(
        "[runtime] device identity: {} (isTablet={}, platform={}, User-Agent: {user_agent})",
        device_identity_label(),
        is_tablet,
        platform
    );
    let base_url = new_local_string(vm, env, "https://www.roblox.com")?;
    let variant = new_local_string(vm, env, "release")?;
    let ua = new_local_string(vm, env, &user_agent)?;
    let device_params = new_device_params(vm, env, width, height)?;
    let platform_params = new_platform_params(vm, env, assets, width, height)?;
    let activity_class = vm
        .find_or_define_class("android/app/Activity")
        .map_err(|error| error.to_string())?;
    let activity = vm
        .new_local_object(env, activity_class, ObjectValue::Opaque)
        .map_err(|error| error.to_string())?;
    for (name, descriptor, value) in [
        ("baseURL", "Ljava/lang/String;", JniValue::Object(Some(base_url))),
        ("buildVariant", "Ljava/lang/String;", JniValue::Object(Some(variant))),
        ("userAgent", "Ljava/lang/String;", JniValue::Object(Some(ua))),
        ("deviceParams", "Lcom/roblox/engine/jni/model/DeviceParams;", JniValue::Object(Some(device_params))),
        ("platformParams", "Lcom/roblox/engine/jni/model/PlatformParams;", JniValue::Object(Some(platform_params))),
        ("vrContext", "Landroid/app/Activity;", JniValue::Object(Some(activity))),
        ("isPotato", "Z", JniValue::Boolean(false)),
        ("isTablet", "Z", JniValue::Boolean(is_tablet)),
        ("isVrDevice", "Z", JniValue::Boolean(false)),
    ] {
        set_field(vm, class, object, name, descriptor, value)?;
    }
    Ok(object)
}

pub(crate) fn new_start_app_params(
    vm: &Vm,
    env: &ThreadEnv,
    assets: &str,
    width: i32,
    height: i32,
    surface: jnivm::ObjectId,
) -> Result<jnivm::ObjectId, String> {
    let class = vm
        .find_or_define_class("com/roblox/engine/jni/autovalue/StartAppParams")
        .map_err(|error| error.to_string())?;
    let object = vm
        .new_local_object(env, class, ObjectValue::Opaque)
        .map_err(|error| error.to_string())?;
    let identity = identity_snapshot();
    eprintln!(
        "[runtime] app start as {}",
        if identity.known {
            "a signed-in user"
        } else {
            "nobody signed in"
        }
    );
    let empty = new_local_string(vm, env, "")?;
    let empty_script = new_local_string(vm, env, "")?;
    let theme = new_local_string(vm, env, "Dark")?;
    let username = new_local_string(vm, env, &identity.username)?;
    let platform_params = new_platform_params(vm, env, assets, width, height)?;
    let activity_class = vm
        .find_or_define_class("android/app/Activity")
        .map_err(|error| error.to_string())?;
    let activity = vm
        .new_local_object(env, activity_class, ObjectValue::Opaque)
        .map_err(|error| error.to_string())?;
    for (name, descriptor, value) in [
        ("appStarterPlace", "Ljava/lang/String;", JniValue::Object(Some(empty))),
        ("appStarterScript", "Ljava/lang/String;", JniValue::Object(Some(empty_script))),
        ("selectedTheme", "Ljava/lang/String;", JniValue::Object(Some(theme))),
        ("username", "Ljava/lang/String;", JniValue::Object(Some(username))),
        ("platformParams", "Lcom/roblox/engine/jni/model/PlatformParams;", JniValue::Object(Some(platform_params))),
        ("surface", "Landroid/view/Surface;", JniValue::Object(Some(surface))),
        ("vrContext", "Landroid/app/Activity;", JniValue::Object(Some(activity))),
        ("appUserId", "J", JniValue::Long(identity.user_id)),
        ("isUnder13", "Z", JniValue::Boolean(identity.is_under13)),
        ("membershipType", "I", JniValue::Int(identity.membership_type)),
    ] {
        set_field(vm, class, object, name, descriptor, value)?;
    }
    Ok(object)
}
