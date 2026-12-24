//! JNI entry points.
//!
//! Every function takes and returns scalars, so nothing here ever touches JNIEnv. That is why the
//! crate needs no `jni` dependency.
//!
//! Names must match `app/src/main/kotlin/app/aaps/rust/RustSmbBridge.kt`: Kotlin mangles
//! `object RustSmbBridge` methods to `Java_app_aaps_rust_RustSmbBridge_<method>`.

// The `no_mangle` attribute is the one piece of `unsafe` in the crate: it is what keeps the exported
// symbols named the way Kotlin expects. No `unsafe` block, no pointer dereference, no FFI call
// happens below, which is why the crate keeps `deny(unsafe_code)` and allows it only here.
#![allow(unsafe_code)]

use std::os::raw::c_void;

use crate::{
    clamp_rate, enable_smb_flag, expected_delta, temp_code, zero_temp_minutes, ABI_VERSION,
};

type JDouble = f64;
type JInt = i32;
type JBoolean = u8;

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_aaps_rust_RustSmbBridge_nativeAbiVersion(
    _env: *mut c_void,
    _this: *mut c_void,
) -> JInt {
    ABI_VERSION
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_aaps_rust_RustSmbBridge_nativeClampRate(
    _env: *mut c_void,
    _this: *mut c_void,
    requested_rate: JDouble,
    max_basal: JDouble,
    max_daily_basal: JDouble,
    max_daily_safety_multiplier: JDouble,
    current_basal_safety_multiplier: JDouble,
    current_basal: JDouble,
) -> JDouble {
    clamp_rate(
        requested_rate,
        max_basal,
        max_daily_basal,
        max_daily_safety_multiplier,
        current_basal_safety_multiplier,
        current_basal,
    )
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_aaps_rust_RustSmbBridge_nativeTempCode(
    _env: *mut c_void,
    _this: *mut c_void,
    requested_rate: JDouble,
    duration: JInt,
    max_basal: JDouble,
    max_daily_basal: JDouble,
    max_daily_safety_multiplier: JDouble,
    current_basal_safety_multiplier: JDouble,
    current_basal: JDouble,
    skip_neutral_temps: JBoolean,
    current_temp_rate: JDouble,
    current_temp_duration: JInt,
) -> JInt {
    temp_code(
        requested_rate,
        duration,
        max_basal,
        max_daily_basal,
        max_daily_safety_multiplier,
        current_basal_safety_multiplier,
        current_basal,
        skip_neutral_temps != 0,
        current_temp_rate,
        current_temp_duration,
    )
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_aaps_rust_RustSmbBridge_nativeEnableSmb(
    _env: *mut c_void,
    _this: *mut c_void,
    micro_bolus_allowed: JBoolean,
    allow_smb_with_high_temptarget: JBoolean,
    temptarget_set: JBoolean,
    target_bg: JDouble,
    enable_smb_always: JBoolean,
    enable_smb_with_cob: JBoolean,
    meal_cob: JDouble,
    enable_smb_after_carbs: JBoolean,
    carbs: JDouble,
    enable_smb_with_temptarget: JBoolean,
) -> JBoolean {
    u8::from(enable_smb_flag(
        micro_bolus_allowed != 0,
        allow_smb_with_high_temptarget != 0,
        temptarget_set != 0,
        target_bg,
        enable_smb_always != 0,
        enable_smb_with_cob != 0,
        meal_cob,
        enable_smb_after_carbs != 0,
        carbs,
        enable_smb_with_temptarget != 0,
    ))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_aaps_rust_RustSmbBridge_nativeZeroTempMinutes(
    _env: *mut c_void,
    _this: *mut c_void,
    worst_case_insulin_req: JDouble,
    current_basal: JDouble,
) -> JInt {
    zero_temp_minutes(worst_case_insulin_req, current_basal)
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_aaps_rust_RustSmbBridge_nativeExpectedDelta(
    _env: *mut c_void,
    _this: *mut c_void,
    target_bg: JDouble,
    eventual_bg: JDouble,
    bgi: JDouble,
) -> JDouble {
    expected_delta(target_bg, eventual_bg, bgi)
}
