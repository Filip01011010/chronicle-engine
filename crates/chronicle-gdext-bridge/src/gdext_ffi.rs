//! Native Godot 4.7.2 GDExtension C-ABI FFI module (`gdext_rust_init`).
//!
//! Zero external dependencies: binds directly against Godot 4.7.2's official
//! `gdextension_interface.h` (`classdb_register_extension_class6`,
//! `classdb_register_extension_class_method`, Variant & String constructors)
//! so `libchronicle_gdext_bridge.so` compiles to ~500 KB on Linux x86_64,
//! Android `arm64-v8a`, and Android `armeabi-v7a`.
//!
//! Exposes `ChronicleWorldNode` (extends `Node`) directly into Godot's ClassDB.

#![allow(unsafe_op_in_unsafe_fn)]

use std::ffi::{c_char, c_void, CStr, CString};
use std::ptr;
use std::sync::OnceLock;

use crate::ChronicleBridge;

// --- Godot 4.7.2 GDExtension C ABI Types ---

type GDExtensionBool = u8;
type GDExtensionInt = i64;
type GDExtensionVariantType = u32;
type GDExtensionInitializationLevel = u32;
type GDExtensionCallErrorType = u32;

type GDExtensionVariantPtr = *mut c_void;
type GDExtensionConstVariantPtr = *const c_void;
type GDExtensionUninitializedVariantPtr = *mut c_void;
type GDExtensionStringNamePtr = *mut c_void;
type GDExtensionConstStringNamePtr = *const c_void;
type GDExtensionUninitializedStringNamePtr = *mut c_void;
type GDExtensionStringPtr = *mut c_void;
type GDExtensionConstStringPtr = *const c_void;
type GDExtensionUninitializedStringPtr = *mut c_void;
type GDExtensionObjectPtr = *mut c_void;
type GDExtensionTypePtr = *mut c_void;
type GDExtensionUninitializedTypePtr = *mut c_void;
type GDExtensionClassInstancePtr = *mut c_void;
type GDExtensionClassLibraryPtr = *mut c_void;

const GDEXTENSION_VARIANT_TYPE_NIL: GDExtensionVariantType = 0;
const GDEXTENSION_VARIANT_TYPE_BOOL: GDExtensionVariantType = 1;
const GDEXTENSION_VARIANT_TYPE_INT: GDExtensionVariantType = 2;
const GDEXTENSION_VARIANT_TYPE_STRING: GDExtensionVariantType = 4;
const GDEXTENSION_VARIANT_TYPE_STRING_NAME: GDExtensionVariantType = 21;

const GDEXTENSION_INITIALIZATION_SCENE: GDExtensionInitializationLevel = 2;

const GDEXTENSION_CALL_OK: GDExtensionCallErrorType = 0;
const GDEXTENSION_CALL_ERROR_INVALID_ARGUMENT: GDExtensionCallErrorType = 2;
const GDEXTENSION_CALL_ERROR_TOO_FEW_ARGUMENTS: GDExtensionCallErrorType = 4;
const GDEXTENSION_CALL_ERROR_INSTANCE_IS_NULL: GDExtensionCallErrorType = 5;

const GDEXTENSION_METHOD_FLAGS_DEFAULT: u32 = 1;
const GDEXTENSION_METHOD_ARGUMENT_METADATA_NONE: u32 = 0;

/// Exact pointer-sized storage for Godot `String` and `StringName` across 64-bit & 32-bit targets.
#[repr(C)]
struct GdString([usize; 1]);

#[repr(C)]
struct GdStringName([usize; 1]);

#[repr(C)]
struct GDExtensionCallError {
    error: GDExtensionCallErrorType,
    argument: i32,
    expected: i32,
}

#[repr(C)]
struct GDExtensionPropertyInfo {
    ty: GDExtensionVariantType,
    name: GDExtensionStringNamePtr,
    class_name: GDExtensionStringNamePtr,
    hint: u32,
    hint_string: GDExtensionStringPtr,
    usage: u32,
}

#[repr(C)]
pub struct GDExtensionInitialization {
    minimum_initialization_level: GDExtensionInitializationLevel,
    userdata: *mut c_void,
    initialize: Option<unsafe extern "C" fn(*mut c_void, GDExtensionInitializationLevel)>,
    deinitialize: Option<unsafe extern "C" fn(*mut c_void, GDExtensionInitializationLevel)>,
}

#[repr(C)]
struct GDExtensionClassCreationInfo6 {
    is_virtual: GDExtensionBool,
    is_abstract: GDExtensionBool,
    is_exposed: GDExtensionBool,
    is_runtime: GDExtensionBool,
    icon_path: GDExtensionConstStringPtr,
    set_func: *const c_void,
    get_func: *const c_void,
    get_property_list_func: *const c_void,
    free_property_list_func: *const c_void,
    property_can_revert_func: *const c_void,
    property_get_revert_func: *const c_void,
    validate_property_func: *const c_void,
    notification_func: *const c_void,
    to_string_func: *const c_void,
    reference_func: *const c_void,
    unreference_func: *const c_void,
    create_instance_func: Option<
        unsafe extern "C" fn(*mut c_void, GDExtensionBool) -> GDExtensionObjectPtr,
    >,
    free_instance_func: Option<unsafe extern "C" fn(*mut c_void, GDExtensionClassInstancePtr)>,
    recreate_instance_func: *const c_void,
    get_virtual_func: *const c_void,
    get_virtual_call_data_func: *const c_void,
    call_virtual_with_data_func: *const c_void,
    class_userdata: *mut c_void,
}

type GDExtensionClassMethodCall = unsafe extern "C" fn(
    method_userdata: *mut c_void,
    p_instance: GDExtensionClassInstancePtr,
    p_args: *const GDExtensionConstVariantPtr,
    p_argument_count: GDExtensionInt,
    r_return: GDExtensionVariantPtr,
    r_error: *mut GDExtensionCallError,
);

#[repr(C)]
struct GDExtensionClassMethodInfo {
    name: GDExtensionStringNamePtr,
    method_userdata: *mut c_void,
    call_func: Option<GDExtensionClassMethodCall>,
    ptrcall_func: *const c_void,
    method_flags: u32,
    has_return_value: GDExtensionBool,
    return_value_info: *mut GDExtensionPropertyInfo,
    return_value_metadata: u32,
    argument_count: u32,
    arguments_info: *mut GDExtensionPropertyInfo,
    arguments_metadata: *mut u32,
    default_argument_count: u32,
    default_arguments: *mut GDExtensionVariantPtr,
}

type GDExtensionInterfaceFunctionPtr = unsafe extern "C" fn();
type GDExtensionInterfaceGetProcAddress =
    unsafe extern "C" fn(p_function_name: *const c_char) -> Option<GDExtensionInterfaceFunctionPtr>;

type FnStringNameNewUtf8 =
    unsafe extern "C" fn(GDExtensionUninitializedStringNamePtr, *const c_char);
type FnStringNewUtf8Len =
    unsafe extern "C" fn(GDExtensionUninitializedStringPtr, *const c_char, GDExtensionInt);
type FnStringToUtf8 =
    unsafe extern "C" fn(GDExtensionConstStringPtr, *mut c_char, GDExtensionInt) -> GDExtensionInt;
type FnVariantGetPtrDestructor =
    unsafe extern "C" fn(GDExtensionVariantType) -> Option<unsafe extern "C" fn(GDExtensionTypePtr)>;
type FnGetVariantFromTypeCtor = unsafe extern "C" fn(
    GDExtensionVariantType,
) -> Option<
    unsafe extern "C" fn(GDExtensionUninitializedVariantPtr, GDExtensionTypePtr),
>;
type FnGetVariantToTypeCtor = unsafe extern "C" fn(
    GDExtensionVariantType,
) -> Option<
    unsafe extern "C" fn(GDExtensionUninitializedTypePtr, GDExtensionVariantPtr),
>;
type FnVariantGetType = unsafe extern "C" fn(GDExtensionConstVariantPtr) -> GDExtensionVariantType;
type FnClassdbConstructObject =
    unsafe extern "C" fn(GDExtensionConstStringNamePtr) -> GDExtensionObjectPtr;
type FnObjectSetInstance = unsafe extern "C" fn(
    GDExtensionObjectPtr,
    GDExtensionConstStringNamePtr,
    GDExtensionClassInstancePtr,
);
type FnClassdbRegisterClass6 = unsafe extern "C" fn(
    GDExtensionClassLibraryPtr,
    GDExtensionConstStringNamePtr,
    GDExtensionConstStringNamePtr,
    *const GDExtensionClassCreationInfo6,
);
type FnClassdbRegisterMethod = unsafe extern "C" fn(
    GDExtensionClassLibraryPtr,
    GDExtensionConstStringNamePtr,
    *const GDExtensionClassMethodInfo,
);
type FnClassdbUnregisterClass =
    unsafe extern "C" fn(GDExtensionClassLibraryPtr, GDExtensionConstStringNamePtr);

struct GodotApi {
    library: usize,
    string_name_new_utf8: FnStringNameNewUtf8,
    string_new_utf8_len: FnStringNewUtf8Len,
    string_to_utf8: FnStringToUtf8,
    string_dtor: unsafe extern "C" fn(GDExtensionTypePtr),
    string_name_dtor: unsafe extern "C" fn(GDExtensionTypePtr),
    variant_from_bool: unsafe extern "C" fn(GDExtensionUninitializedVariantPtr, GDExtensionTypePtr),
    variant_from_int: unsafe extern "C" fn(GDExtensionUninitializedVariantPtr, GDExtensionTypePtr),
    variant_from_string:
        unsafe extern "C" fn(GDExtensionUninitializedVariantPtr, GDExtensionTypePtr),
    string_from_variant:
        unsafe extern "C" fn(GDExtensionUninitializedTypePtr, GDExtensionVariantPtr),
    variant_get_type: FnVariantGetType,
    classdb_construct_object: FnClassdbConstructObject,
    object_set_instance: FnObjectSetInstance,
    classdb_register_class6: FnClassdbRegisterClass6,
    classdb_register_method: FnClassdbRegisterMethod,
    classdb_unregister_class: FnClassdbUnregisterClass,
}

static GODOT_API: OnceLock<GodotApi> = OnceLock::new();

unsafe fn load_proc<T>(get_proc: GDExtensionInterfaceGetProcAddress, name: &CStr) -> Option<T> {
    let raw = get_proc(name.as_ptr())?;
    Some(std::mem::transmute_copy(&raw))
}

/// Rust-owned instance bound to each Godot `ChronicleWorldNode` object.
struct ChronicleWorldInstance {
    bridge: Option<ChronicleBridge>,
    last_error: String,
}

impl ChronicleWorldInstance {
    fn new() -> Self {
        Self {
            bridge: None,
            last_error: String::new(),
        }
    }
}

// --- Safe-wrapped GDString / GDStringName RAII helpers ---

struct ScopedStringName {
    raw: GdStringName,
}

impl ScopedStringName {
    unsafe fn new(api: &GodotApi, s: &str) -> Self {
        let c = CString::new(s).unwrap_or_default();
        let mut raw = GdStringName([0]);
        (api.string_name_new_utf8)(&mut raw as *mut _ as GDExtensionUninitializedStringNamePtr, c.as_ptr());
        Self { raw }
    }

    fn as_ptr(&self) -> GDExtensionConstStringNamePtr {
        &self.raw as *const _ as GDExtensionConstStringNamePtr
    }

    fn as_mut_ptr(&mut self) -> GDExtensionStringNamePtr {
        &mut self.raw as *mut _ as GDExtensionStringNamePtr
    }
}

impl Drop for ScopedStringName {
    fn drop(&mut self) {
        if let Some(api) = GODOT_API.get() {
            unsafe {
                (api.string_name_dtor)(&mut self.raw as *mut _ as GDExtensionTypePtr);
            }
        }
    }
}

struct ScopedString {
    raw: GdString,
}

impl ScopedString {
    unsafe fn new(api: &GodotApi, s: &str) -> Self {
        let mut raw = GdString([0]);
        (api.string_new_utf8_len)(
            &mut raw as *mut _ as GDExtensionUninitializedStringPtr,
            s.as_ptr() as *const c_char,
            s.len() as GDExtensionInt,
        );
        Self { raw }
    }

    fn as_mut_ptr(&mut self) -> GDExtensionStringPtr {
        &mut self.raw as *mut _ as GDExtensionStringPtr
    }
}

impl Drop for ScopedString {
    fn drop(&mut self) {
        if let Some(api) = GODOT_API.get() {
            unsafe {
                (api.string_dtor)(&mut self.raw as *mut _ as GDExtensionTypePtr);
            }
        }
    }
}

unsafe fn variant_to_rust_string(
    api: &GodotApi,
    var_ptr: GDExtensionConstVariantPtr,
) -> Result<String, ()> {
    if (api.variant_get_type)(var_ptr) != GDEXTENSION_VARIANT_TYPE_STRING {
        return Err(());
    }
    let mut gd_str = GdString([0]);
    (api.string_from_variant)(
        &mut gd_str as *mut _ as GDExtensionUninitializedTypePtr,
        var_ptr as GDExtensionVariantPtr,
    );
    let byte_len = (api.string_to_utf8)(&gd_str as *const _ as GDExtensionConstStringPtr, ptr::null_mut(), 0);
    let mut buf = vec![0u8; byte_len.max(0) as usize];
    if byte_len > 0 {
        (api.string_to_utf8)(
            &gd_str as *const _ as GDExtensionConstStringPtr,
            buf.as_mut_ptr() as *mut c_char,
            byte_len,
        );
    }
    (api.string_dtor)(&mut gd_str as *mut _ as GDExtensionTypePtr);
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

unsafe fn write_return_string(api: &GodotApi, r_return: GDExtensionVariantPtr, s: &str) {
    let mut scoped = ScopedString::new(api, s);
    (api.variant_from_string)(r_return, scoped.as_mut_ptr() as GDExtensionTypePtr);
}

unsafe fn write_return_bool(api: &GodotApi, r_return: GDExtensionVariantPtr, val: bool) {
    let mut b: u8 = if val { 1 } else { 0 };
    (api.variant_from_bool)(r_return, &mut b as *mut u8 as GDExtensionTypePtr);
}

unsafe fn write_return_int(api: &GodotApi, r_return: GDExtensionVariantPtr, val: i64) {
    let mut n: i64 = val;
    (api.variant_from_int)(r_return, &mut n as *mut i64 as GDExtensionTypePtr);
}

// --- Class Lifecycle Callbacks ---

unsafe extern "C" fn create_chronicle_instance(
    _p_class_userdata: *mut c_void,
    _p_notify_postinitialize: GDExtensionBool,
) -> GDExtensionObjectPtr {
    let Some(api) = GODOT_API.get() else {
        return ptr::null_mut();
    };
    let parent_name = ScopedStringName::new(api, "Node");
    let class_name = ScopedStringName::new(api, "ChronicleWorldNode");
    let obj = (api.classdb_construct_object)(parent_name.as_ptr());
    if obj.is_null() {
        return ptr::null_mut();
    }
    let inst = Box::into_raw(Box::new(ChronicleWorldInstance::new())) as GDExtensionClassInstancePtr;
    (api.object_set_instance)(obj, class_name.as_ptr(), inst);
    obj
}

unsafe extern "C" fn free_chronicle_instance(
    _p_class_userdata: *mut c_void,
    p_instance: GDExtensionClassInstancePtr,
) {
    if !p_instance.is_null() {
        let _ = Box::from_raw(p_instance as *mut ChronicleWorldInstance);
    }
}

// --- Method Dispatcher ---

#[repr(usize)]
#[derive(Clone, Copy)]
enum MethodId {
    LoadWorldJson = 1,
    WorldId = 2,
    CurrentTimeSlot = 3,
    CurrentDay = 4,
    MoveToJson = 5,
    SetTimeSlot = 6,
    AdvanceTimeSlotJson = 7,
    AdvanceDayJson = 8,
    DiscoverLoreJson = 9,
    EmitActionJson = 10,
    NpcsAtCurrentLocationJson = 11,
    AvailableStoryletsJson = 12,
    ChooseStoryletJson = 13,
    StartDialogueJson = 14,
    ChooseDialogueOptionJson = 15,
    ExportSaveJson = 16,
    ImportSaveJson = 17,
    LastError = 18,
}

unsafe extern "C" fn call_chronicle_method(
    method_userdata: *mut c_void,
    p_instance: GDExtensionClassInstancePtr,
    p_args: *const GDExtensionConstVariantPtr,
    p_argument_count: GDExtensionInt,
    r_return: GDExtensionVariantPtr,
    r_error: *mut GDExtensionCallError,
) {
    let Some(api) = GODOT_API.get() else {
        return;
    };
    if p_instance.is_null() {
        if !r_error.is_null() {
            (*r_error).error = GDEXTENSION_CALL_ERROR_INSTANCE_IS_NULL;
        }
        return;
    }

    let inst = &mut *(p_instance as *mut ChronicleWorldInstance);
    if !r_error.is_null() {
        (*r_error).error = GDEXTENSION_CALL_OK;
    }

    let read_str_arg = |idx: usize| -> Result<String, ()> {
        if (idx as GDExtensionInt) >= p_argument_count {
            if !r_error.is_null() {
                (*r_error).error = GDEXTENSION_CALL_ERROR_TOO_FEW_ARGUMENTS;
                (*r_error).expected = (idx + 1) as i32;
            }
            return Err(());
        }
        let arg_var = *p_args.add(idx);
        variant_to_rust_string(api, arg_var).map_err(|_| {
            if !r_error.is_null() {
                (*r_error).error = GDEXTENSION_CALL_ERROR_INVALID_ARGUMENT;
                (*r_error).argument = idx as i32;
                (*r_error).expected = GDEXTENSION_VARIANT_TYPE_STRING as i32;
            }
        })
    };

    match method_userdata as usize {
        x if x == MethodId::LoadWorldJson as usize => {
            if let Ok(json) = read_str_arg(0) {
                match ChronicleBridge::load_world_json(&json) {
                    Ok(b) => {
                        inst.bridge = Some(b);
                        inst.last_error.clear();
                        write_return_bool(api, r_return, true);
                    }
                    Err(e) => {
                        inst.last_error = e;
                        write_return_bool(api, r_return, false);
                    }
                }
            }
        }
        x if x == MethodId::WorldId as usize => {
            let s = inst.bridge.as_ref().map(|b| b.world_id()).unwrap_or("");
            write_return_string(api, r_return, s);
        }
        x if x == MethodId::CurrentTimeSlot as usize => {
            let s = inst
                .bridge
                .as_ref()
                .map(|b| b.current_time_slot())
                .unwrap_or("");
            write_return_string(api, r_return, s);
        }
        x if x == MethodId::CurrentDay as usize => {
            let d = inst.bridge.as_ref().map(|b| b.current_day() as i64).unwrap_or(0);
            write_return_int(api, r_return, d);
        }
        x if x == MethodId::MoveToJson as usize => {
            if let Ok(loc) = read_str_arg(0) {
                let out = match inst.bridge.as_mut() {
                    Some(b) => match b.move_to_json(&loc) {
                        Ok(s) => s,
                        Err(e) => {
                            inst.last_error = e;
                            "{}".to_string()
                        }
                    },
                    None => "{}".to_string(),
                };
                write_return_string(api, r_return, &out);
            }
        }
        x if x == MethodId::SetTimeSlot as usize => {
            if let Ok(slot) = read_str_arg(0) {
                let ok = inst
                    .bridge
                    .as_mut()
                    .map(|b| b.set_time_slot(&slot))
                    .unwrap_or(false);
                write_return_bool(api, r_return, ok);
            }
        }
        x if x == MethodId::AdvanceTimeSlotJson as usize => {
            let out = inst
                .bridge
                .as_mut()
                .map(|b| b.advance_time_slot_json())
                .unwrap_or_else(|| "{}".to_string());
            write_return_string(api, r_return, &out);
        }
        x if x == MethodId::AdvanceDayJson as usize => {
            let out = inst
                .bridge
                .as_mut()
                .map(|b| b.advance_day_json())
                .unwrap_or_else(|| "{}".to_string());
            write_return_string(api, r_return, &out);
        }
        x if x == MethodId::DiscoverLoreJson as usize => {
            if let Ok(lore_id) = read_str_arg(0) {
                let out = match inst.bridge.as_mut() {
                    Some(b) => match b.discover_lore_json(&lore_id) {
                        Ok(s) => s,
                        Err(e) => {
                            inst.last_error = e;
                            "{}".to_string()
                        }
                    },
                    None => "{}".to_string(),
                };
                write_return_string(api, r_return, &out);
            }
        }
        x if x == MethodId::EmitActionJson as usize => {
            if let (Ok(verb), Ok(target), Ok(item)) =
                (read_str_arg(0), read_str_arg(1), read_str_arg(2))
            {
                let t = if target.is_empty() {
                    None
                } else {
                    Some(target.as_str())
                };
                let i = if item.is_empty() {
                    None
                } else {
                    Some(item.as_str())
                };
                let out = inst
                    .bridge
                    .as_mut()
                    .map(|b| b.emit_action_json(&verb, t, i))
                    .unwrap_or_else(|| "{}".to_string());
                write_return_string(api, r_return, &out);
            }
        }
        x if x == MethodId::NpcsAtCurrentLocationJson as usize => {
            let out = inst
                .bridge
                .as_ref()
                .map(|b| b.npcs_at_current_location_json())
                .unwrap_or_else(|| "[]".to_string());
            write_return_string(api, r_return, &out);
        }
        x if x == MethodId::AvailableStoryletsJson as usize => {
            let out = inst
                .bridge
                .as_ref()
                .map(|b| b.available_storylets_json())
                .unwrap_or_else(|| "[]".to_string());
            write_return_string(api, r_return, &out);
        }
        x if x == MethodId::ChooseStoryletJson as usize => {
            if let (Ok(st_id), Ok(ch_id)) = (read_str_arg(0), read_str_arg(1)) {
                let out = match inst.bridge.as_mut() {
                    Some(b) => match b.choose_storylet_json(&st_id, &ch_id) {
                        Ok(s) => s,
                        Err(e) => {
                            inst.last_error = e;
                            "{}".to_string()
                        }
                    },
                    None => "{}".to_string(),
                };
                write_return_string(api, r_return, &out);
            }
        }
        x if x == MethodId::StartDialogueJson as usize => {
            if let Ok(tree_id) = read_str_arg(0) {
                let out = match inst.bridge.as_mut() {
                    Some(b) => match b.start_dialogue_json(&tree_id) {
                        Ok(s) => s,
                        Err(e) => {
                            inst.last_error = e;
                            "null".to_string()
                        }
                    },
                    None => "null".to_string(),
                };
                write_return_string(api, r_return, &out);
            }
        }
        x if x == MethodId::ChooseDialogueOptionJson as usize => {
            if let Ok(opt_id) = read_str_arg(0) {
                let out = match inst.bridge.as_mut() {
                    Some(b) => match b.choose_dialogue_option_json(&opt_id) {
                        Ok(s) => s,
                        Err(e) => {
                            inst.last_error = e;
                            "{}".to_string()
                        }
                    },
                    None => "{}".to_string(),
                };
                write_return_string(api, r_return, &out);
            }
        }
        x if x == MethodId::ExportSaveJson as usize => {
            let out = inst
                .bridge
                .as_ref()
                .map(|b| b.export_save_json())
                .unwrap_or_else(|| "{}".to_string());
            write_return_string(api, r_return, &out);
        }
        x if x == MethodId::ImportSaveJson as usize => {
            if let Ok(save_json) = read_str_arg(0) {
                let ok = match inst.bridge.as_mut() {
                    Some(b) => match b.import_save_json(&save_json) {
                        Ok(()) => {
                            inst.last_error.clear();
                            true
                        }
                        Err(e) => {
                            inst.last_error = e;
                            false
                        }
                    },
                    None => false,
                };
                write_return_bool(api, r_return, ok);
            }
        }
        x if x == MethodId::LastError as usize => {
            write_return_string(api, r_return, &inst.last_error);
        }
        _ => {}
    }
}

unsafe fn register_method(
    api: &GodotApi,
    class_name: &ScopedStringName,
    name: &str,
    id: MethodId,
    ret_type: GDExtensionVariantType,
    arg_names: &[(&str, GDExtensionVariantType)],
) {
    let mut method_name = ScopedStringName::new(api, name);
    let mut empty_name = ScopedStringName::new(api, "");
    let mut empty_hint = ScopedString::new(api, "");

    let mut ret_info = GDExtensionPropertyInfo {
        ty: ret_type,
        name: empty_name.as_mut_ptr(),
        class_name: empty_name.as_mut_ptr(),
        hint: 0,
        hint_string: empty_hint.as_mut_ptr(),
        usage: 0,
    };

    let mut arg_name_holders: Vec<ScopedStringName> = arg_names
        .iter()
        .map(|(n, _)| ScopedStringName::new(api, n))
        .collect();
    let mut args_info: Vec<GDExtensionPropertyInfo> = arg_name_holders
        .iter_mut()
        .zip(arg_names.iter())
        .map(|(sn, (_, ty))| GDExtensionPropertyInfo {
            ty: *ty,
            name: sn.as_mut_ptr(),
            class_name: empty_name.as_mut_ptr(),
            hint: 0,
            hint_string: empty_hint.as_mut_ptr(),
            usage: 0,
        })
        .collect();
    let mut args_meta = vec![GDEXTENSION_METHOD_ARGUMENT_METADATA_NONE; arg_names.len()];

    let info = GDExtensionClassMethodInfo {
        name: method_name.as_mut_ptr(),
        method_userdata: id as usize as *mut c_void,
        call_func: Some(call_chronicle_method),
        ptrcall_func: ptr::null(),
        method_flags: GDEXTENSION_METHOD_FLAGS_DEFAULT,
        has_return_value: if ret_type != GDEXTENSION_VARIANT_TYPE_NIL {
            1
        } else {
            0
        },
        return_value_info: &mut ret_info,
        return_value_metadata: GDEXTENSION_METHOD_ARGUMENT_METADATA_NONE,
        argument_count: args_info.len() as u32,
        arguments_info: if args_info.is_empty() {
            ptr::null_mut()
        } else {
            args_info.as_mut_ptr()
        },
        arguments_metadata: if args_meta.is_empty() {
            ptr::null_mut()
        } else {
            args_meta.as_mut_ptr()
        },
        default_argument_count: 0,
        default_arguments: ptr::null_mut(),
    };

    (api.classdb_register_method)(
        api.library as GDExtensionClassLibraryPtr,
        class_name.as_ptr(),
        &info,
    );
}

unsafe extern "C" fn initialize_level(_userdata: *mut c_void, level: GDExtensionInitializationLevel) {
    if level != GDEXTENSION_INITIALIZATION_SCENE {
        return;
    }
    let Some(api) = GODOT_API.get() else {
        return;
    };

    let class_name = ScopedStringName::new(api, "ChronicleWorldNode");
    let parent_name = ScopedStringName::new(api, "Node");

    let creation_info = GDExtensionClassCreationInfo6 {
        is_virtual: 0,
        is_abstract: 0,
        is_exposed: 1,
        is_runtime: 0,
        icon_path: ptr::null(),
        set_func: ptr::null(),
        get_func: ptr::null(),
        get_property_list_func: ptr::null(),
        free_property_list_func: ptr::null(),
        property_can_revert_func: ptr::null(),
        property_get_revert_func: ptr::null(),
        validate_property_func: ptr::null(),
        notification_func: ptr::null(),
        to_string_func: ptr::null(),
        reference_func: ptr::null(),
        unreference_func: ptr::null(),
        create_instance_func: Some(create_chronicle_instance),
        free_instance_func: Some(free_chronicle_instance),
        recreate_instance_func: ptr::null(),
        get_virtual_func: ptr::null(),
        get_virtual_call_data_func: ptr::null(),
        call_virtual_with_data_func: ptr::null(),
        class_userdata: ptr::null_mut(),
    };

    (api.classdb_register_class6)(
        api.library as GDExtensionClassLibraryPtr,
        class_name.as_ptr(),
        parent_name.as_ptr(),
        &creation_info,
    );

    let s = GDEXTENSION_VARIANT_TYPE_STRING;
    let b = GDEXTENSION_VARIANT_TYPE_BOOL;
    let i = GDEXTENSION_VARIANT_TYPE_INT;

    register_method(api, &class_name, "load_world_json", MethodId::LoadWorldJson, b, &[("world_json", s)]);
    register_method(api, &class_name, "world_id", MethodId::WorldId, s, &[]);
    register_method(api, &class_name, "current_time_slot", MethodId::CurrentTimeSlot, s, &[]);
    register_method(api, &class_name, "current_day", MethodId::CurrentDay, i, &[]);
    register_method(api, &class_name, "move_to_json", MethodId::MoveToJson, s, &[("location_id", s)]);
    register_method(api, &class_name, "set_time_slot", MethodId::SetTimeSlot, b, &[("slot", s)]);
    register_method(api, &class_name, "advance_time_slot_json", MethodId::AdvanceTimeSlotJson, s, &[]);
    register_method(api, &class_name, "advance_day_json", MethodId::AdvanceDayJson, s, &[]);
    register_method(api, &class_name, "discover_lore_json", MethodId::DiscoverLoreJson, s, &[("lore_id", s)]);
    register_method(
        api,
        &class_name,
        "emit_action_json",
        MethodId::EmitActionJson,
        s,
        &[("verb", s), ("target", s), ("item", s)],
    );
    register_method(api, &class_name, "npcs_at_current_location_json", MethodId::NpcsAtCurrentLocationJson, s, &[]);
    register_method(api, &class_name, "available_storylets_json", MethodId::AvailableStoryletsJson, s, &[]);
    register_method(
        api,
        &class_name,
        "choose_storylet_json",
        MethodId::ChooseStoryletJson,
        s,
        &[("storylet_id", s), ("choice_id", s)],
    );
    register_method(api, &class_name, "start_dialogue_json", MethodId::StartDialogueJson, s, &[("tree_id", s)]);
    register_method(
        api,
        &class_name,
        "choose_dialogue_option_json",
        MethodId::ChooseDialogueOptionJson,
        s,
        &[("option_id", s)],
    );
    register_method(api, &class_name, "export_save_json", MethodId::ExportSaveJson, s, &[]);
    register_method(api, &class_name, "import_save_json", MethodId::ImportSaveJson, b, &[("save_json", s)]);
    register_method(api, &class_name, "last_error", MethodId::LastError, s, &[]);
}

unsafe extern "C" fn deinitialize_level(
    _userdata: *mut c_void,
    level: GDExtensionInitializationLevel,
) {
    if level != GDEXTENSION_INITIALIZATION_SCENE {
        return;
    }
    if let Some(api) = GODOT_API.get() {
        let class_name = ScopedStringName::new(api, "ChronicleWorldNode");
        (api.classdb_unregister_class)(
            api.library as GDExtensionClassLibraryPtr,
            class_name.as_ptr(),
        );
    }
}

/// Official GDExtension entry point symbol referenced in `chronicle_bridge.gdextension`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn gdext_rust_init(
    p_get_proc_address: GDExtensionInterfaceGetProcAddress,
    p_library: GDExtensionClassLibraryPtr,
    r_initialization: *mut GDExtensionInitialization,
) -> GDExtensionBool {
    if r_initialization.is_null() {
        return 0;
    }

    let init_result = (|| -> Option<GodotApi> {
        let string_name_new_utf8: FnStringNameNewUtf8 =
            load_proc(p_get_proc_address, c"string_name_new_with_utf8_chars")?;
        let string_new_utf8_len: FnStringNewUtf8Len =
            load_proc(p_get_proc_address, c"string_new_with_utf8_chars_and_len")?;
        let string_to_utf8: FnStringToUtf8 =
            load_proc(p_get_proc_address, c"string_to_utf8_chars")?;
        let get_ptr_dtor: FnVariantGetPtrDestructor =
            load_proc(p_get_proc_address, c"variant_get_ptr_destructor")?;
        let get_from_type: FnGetVariantFromTypeCtor =
            load_proc(p_get_proc_address, c"get_variant_from_type_constructor")?;
        let get_to_type: FnGetVariantToTypeCtor =
            load_proc(p_get_proc_address, c"get_variant_to_type_constructor")?;
        let variant_get_type: FnVariantGetType =
            load_proc(p_get_proc_address, c"variant_get_type")?;
        let classdb_construct_object: FnClassdbConstructObject =
            load_proc(p_get_proc_address, c"classdb_construct_object")?;
        let object_set_instance: FnObjectSetInstance =
            load_proc(p_get_proc_address, c"object_set_instance")?;
        let classdb_register_class6: FnClassdbRegisterClass6 =
            load_proc(p_get_proc_address, c"classdb_register_extension_class6")?;
        let classdb_register_method: FnClassdbRegisterMethod =
            load_proc(p_get_proc_address, c"classdb_register_extension_class_method")?;
        let classdb_unregister_class: FnClassdbUnregisterClass =
            load_proc(p_get_proc_address, c"classdb_unregister_extension_class")?;

        let string_dtor = get_ptr_dtor(GDEXTENSION_VARIANT_TYPE_STRING)?;
        let string_name_dtor = get_ptr_dtor(GDEXTENSION_VARIANT_TYPE_STRING_NAME)?;
        let variant_from_bool = get_from_type(GDEXTENSION_VARIANT_TYPE_BOOL)?;
        let variant_from_int = get_from_type(GDEXTENSION_VARIANT_TYPE_INT)?;
        let variant_from_string = get_from_type(GDEXTENSION_VARIANT_TYPE_STRING)?;
        let string_from_variant = get_to_type(GDEXTENSION_VARIANT_TYPE_STRING)?;

        Some(GodotApi {
            library: p_library as usize,
            string_name_new_utf8,
            string_new_utf8_len,
            string_to_utf8,
            string_dtor,
            string_name_dtor,
            variant_from_bool,
            variant_from_int,
            variant_from_string,
            string_from_variant,
            variant_get_type,
            classdb_construct_object,
            object_set_instance,
            classdb_register_class6,
            classdb_register_method,
            classdb_unregister_class,
        })
    })();

    let Some(api) = init_result else {
        return 0;
    };

    let _ = GODOT_API.set(api);

    (*r_initialization).minimum_initialization_level = GDEXTENSION_INITIALIZATION_SCENE;
    (*r_initialization).userdata = ptr::null_mut();
    (*r_initialization).initialize = Some(initialize_level);
    (*r_initialization).deinitialize = Some(deinitialize_level);
    1
}
