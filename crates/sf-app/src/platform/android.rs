use super::android_rules::{
    EVENT_KEY, EVENT_MOTION, Muting, Route, pressed_pointer, releases_back, route,
};
use super::{Hardware, NativeField, NativeText, PUBLIC_PLAY_URL, READY_LINE, window_size};
use crate::haptics::Buzz;
use crate::layout::Insets;
use crate::text_bridge::{decode_text, encode_fields};
use crate::touch::{TouchPoint, remember_tap};
use jni::errors::Result as JniResult;
use jni::objects::{JByteArray, JFloatArray, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use raylib::ffi;
use std::ffi::{CStr, CString, OsStr, c_char, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};

const LOCAL_REFERENCES: i32 = 8;
const GAMEPAD_BIT: i32 = 1;
const KEYBOARD_BIT: i32 = 2;
const LOG_INFO: i32 = 4;

type InputHandler = unsafe extern "C" fn(*mut AndroidApp, *mut c_void) -> i32;
type CommandHandler = unsafe extern "C" fn(*mut AndroidApp, i32);

#[repr(C)]
struct AndroidApp {
    user_data: *mut c_void,
    on_app_cmd: Option<CommandHandler>,
    on_input_event: Option<InputHandler>,
    activity: *mut NativeActivity,
}

#[repr(C)]
struct NativeActivity {
    callbacks: *mut c_void,
    vm: *mut c_void,
    env: *mut c_void,
    clazz: *mut c_void,
    internal_data_path: *const c_char,
}

struct RaylibHandlers {
    command: Option<CommandHandler>,
    input: Option<InputHandler>,
}

static RAYLIB_HANDLERS: OnceLock<RaylibHandlers> = OnceLock::new();
static BACK_PRESSED: AtomicBool = AtomicBool::new(false);
static MUTING: Mutex<Option<Muting>> = Mutex::new(None);
static TOUCH_DOWNS: Mutex<Vec<TouchPoint>> = Mutex::new(Vec::new());

unsafe extern "C" {
    fn GetAndroidApp() -> *mut AndroidApp;
    fn __android_log_write(priority: i32, tag: *const c_char, text: *const c_char) -> i32;
    fn ANativeActivity_finish(activity: *mut NativeActivity);
    fn AInputEvent_getType(event: *const c_void) -> i32;
    fn AInputEvent_getSource(event: *const c_void) -> i32;
    fn AKeyEvent_getKeyCode(event: *const c_void) -> i32;
    fn AKeyEvent_getAction(event: *const c_void) -> i32;
    fn AKeyEvent_getFlags(event: *const c_void) -> i32;
    fn AMotionEvent_getAction(event: *const c_void) -> i32;
    fn AMotionEvent_getPointerId(event: *const c_void, pointer_index: usize) -> i32;
}

fn app() -> Option<&'static AndroidApp> {
    unsafe { GetAndroidApp().as_ref() }
}

fn activity() -> Option<&'static NativeActivity> {
    unsafe { app()?.activity.as_ref() }
}

fn call<T>(run: impl FnOnce(&mut JNIEnv, &JObject) -> JniResult<T>) -> Option<T> {
    let activity = activity()?;
    let vm = unsafe { JavaVM::from_raw(activity.vm.cast()) }.ok()?;
    let mut env = vm.attach_current_thread_permanently().ok()?;
    let object = unsafe { JObject::from_raw(activity.clazz.cast()) };
    let result = env.with_local_frame(LOCAL_REFERENCES, |env| run(env, &object));
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_describe();
        let _ = env.exception_clear();
    }
    result.ok()
}

fn call_text(method: &str) -> Option<String> {
    call(|env, activity| {
        let value = env
            .call_method(activity, method, "()Ljava/lang/String;", &[])?
            .l()?;
        if value.is_null() {
            return Ok(None);
        }
        Ok(Some(env.get_string(&JString::from(value))?.into()))
    })
    .flatten()
}

fn field_focused() -> bool {
    call(|env, activity| env.call_method(activity, "fieldFocused", "()Z", &[])?.z())
        .unwrap_or(false)
}

fn touch_position(id: i32) -> Option<(f32, f32)> {
    let count = unsafe { ffi::GetTouchPointCount() };
    let index = (0..count).find(|index| unsafe { ffi::GetTouchPointId(*index) } == id)?;
    let position = unsafe { ffi::GetTouchPosition(index) };
    Some((position.x, position.y))
}

fn remember_touch_down(event: *const c_void) {
    let Some(index) = pressed_pointer(unsafe { AMotionEvent_getAction(event) }) else {
        return;
    };
    let id = unsafe { AMotionEvent_getPointerId(event, index) };
    if let Some(position) = touch_position(id) {
        let mut downs = TOUCH_DOWNS.lock().unwrap_or_else(PoisonError::into_inner);
        remember_tap(&mut downs, TouchPoint { id, position });
    }
}

pub fn take_touch_downs() -> Vec<TouchPoint> {
    std::mem::take(&mut *TOUCH_DOWNS.lock().unwrap_or_else(PoisonError::into_inner))
}

unsafe extern "C" fn handle_input(app: *mut AndroidApp, event: *mut c_void) -> i32 {
    let kind = unsafe { AInputEvent_getType(event) };
    let target = if kind == EVENT_KEY {
        let (source, keycode) =
            unsafe { (AInputEvent_getSource(event), AKeyEvent_getKeyCode(event)) };
        route(kind, source, keycode, field_focused())
    } else {
        Route::Raylib
    };
    match target {
        Route::Raylib => {
            let handled = RAYLIB_HANDLERS
                .get()
                .and_then(|handlers| handlers.input)
                .map_or(0, |handler| unsafe { handler(app, event) });
            if kind == EVENT_MOTION {
                remember_touch_down(event);
            }
            handled
        }
        Route::Views => 0,
        Route::Back => {
            let (action, flags) =
                unsafe { (AKeyEvent_getAction(event), AKeyEvent_getFlags(event)) };
            if releases_back(action, flags) {
                BACK_PRESSED.store(true, Ordering::Relaxed);
            }
            1
        }
    }
}

unsafe extern "C" fn handle_command(app: *mut AndroidApp, command: i32) {
    if let Some(handler) = RAYLIB_HANDLERS.get().and_then(|handlers| handlers.command) {
        unsafe { handler(app, command) };
    }
    if !unsafe { ffi::IsAudioDeviceReady() } {
        return;
    }
    let mut muting = MUTING.lock().unwrap_or_else(PoisonError::into_inner);
    let current = unsafe { ffi::GetMasterVolume() };
    if let Some(volume) = muting
        .get_or_insert_default()
        .volume_after(command, current)
    {
        unsafe { ffi::SetMasterVolume(volume) };
    }
}

pub fn watch_window() {
    let app = unsafe { GetAndroidApp() };
    if app.is_null() {
        return;
    }
    unsafe {
        RAYLIB_HANDLERS.get_or_init(|| RaylibHandlers {
            command: (*app).on_app_cmd,
            input: (*app).on_input_event,
        });
        (*app).on_app_cmd = Some(handle_command);
        (*app).on_input_event = Some(handle_input);
    }
}

pub fn take_back_press() -> bool {
    BACK_PRESSED.swap(false, Ordering::Relaxed)
}

fn screen_metrics() -> Option<[f32; 3]> {
    call(|env, activity| {
        let value = env
            .call_method(activity, "screenMetrics", "()[F", &[])?
            .l()?;
        let mut metrics = [0.0; 3];
        env.get_float_array_region(JFloatArray::from(value), 0, &mut metrics)?;
        Ok(metrics)
    })
}

pub fn safe_insets(_screen: (i32, i32)) -> Insets {
    let sides = call(|env, activity| {
        let value = env.call_method(activity, "safeInsets", "()[F", &[])?.l()?;
        let mut sides = [0.0; 4];
        env.get_float_array_region(JFloatArray::from(value), 0, &mut sides)?;
        Ok(sides)
    });
    sides.map_or_else(Insets::default, Insets::from_logical)
}

pub fn initial_window_size(_fallback: (i32, i32)) -> (i32, i32) {
    screen_metrics().map_or((0, 0), |[width, height, density]| {
        window_size((width as i32, height as i32), density)
    })
}

pub fn data_dir() -> Option<PathBuf> {
    let path = activity()?.internal_data_path;
    if path.is_null() {
        return None;
    }
    let bytes = unsafe { CStr::from_ptr(path) }.to_bytes();
    Some(PathBuf::from(OsStr::from_bytes(bytes)))
}

fn hardware_bits() -> i32 {
    call(|env, activity| env.call_method(activity, "hardwareBits", "()I", &[])?.i()).unwrap_or(0)
}

pub fn hardware() -> Hardware {
    let bits = hardware_bits();
    Hardware {
        gamepad: bits & GAMEPAD_BIT != 0,
        keyboard: bits & KEYBOARD_BIT != 0,
    }
}

pub fn gamepad_present(_detected: bool) -> bool {
    hardware().gamepad
}

pub fn pointer_coarse() -> bool {
    true
}

pub fn copy_text(text: &str) -> bool {
    call(|env, activity| {
        let text = env.new_string(text)?;
        env.call_method(
            activity,
            "copyText",
            "(Ljava/lang/String;)Z",
            &[JValue::Object(&text)],
        )?
        .z()
    })
    .unwrap_or(false)
}

pub fn share_base() -> Option<String> {
    Some(PUBLIC_PLAY_URL.to_string())
}

pub fn system_languages() -> Vec<String> {
    call(|env, _| {
        let locale = env
            .call_static_method(
                "java/util/Locale",
                "getDefault",
                "()Ljava/util/Locale;",
                &[],
            )?
            .l()?;
        let tag = env
            .call_method(&locale, "toLanguageTag", "()Ljava/lang/String;", &[])?
            .l()?;
        Ok(env.get_string(&JString::from(tag))?.into())
    })
    .into_iter()
    .collect()
}

pub fn take_launch_link() -> Option<String> {
    call_text("takeLaunchLink")
}

pub fn text_fields_available() -> bool {
    true
}

pub fn show_text_fields(fields: &[NativeField]) {
    let (width, height) = unsafe { (ffi::GetScreenWidth(), ffi::GetScreenHeight()) };
    call(|env, activity| {
        let fields = env.new_string(encode_fields(fields))?;
        env.call_method(
            activity,
            "showFields",
            "(Ljava/lang/String;II)V",
            &[
                JValue::Object(&fields),
                JValue::Int(width),
                JValue::Int(height),
            ],
        )?
        .v()
    });
}

pub fn hide_text_fields() {
    call(|env, activity| env.call_method(activity, "hideFields", "()V", &[])?.v());
}

pub fn read_text_fields() -> Option<NativeText> {
    decode_text(&call_text("readFields")?)
}

pub(super) fn radio_supported() -> bool {
    call(|env, activity| env.call_method(activity, "radioSupported", "()Z", &[])?.z())
        .unwrap_or(false)
}

pub(super) fn radio_execute(commands: &[u8]) -> bool {
    call(|env, activity| {
        let commands = env.byte_array_from_slice(commands)?;
        env.call_method(
            activity,
            "radioExecute",
            "([B)V",
            &[JValue::Object(&commands)],
        )?
        .v()
    })
    .is_some()
}

pub(super) fn radio_poll() -> Option<Vec<u8>> {
    call(|env, activity| {
        let value = env.call_method(activity, "radioPoll", "()[B", &[])?.l()?;
        env.convert_byte_array(JByteArray::from(value))
    })
}

pub(super) fn write_line(line: &str) {
    if let Ok(line) = CString::new(line) {
        unsafe { __android_log_write(LOG_INFO, c"sandfight".as_ptr(), line.as_ptr()) };
    }
}

pub(super) fn write_ready() {
    write_line(READY_LINE);
}

const ONE_SHOT_AMPLITUDE: i32 = -1;

fn with_vibrator<T>(run: impl FnOnce(&mut JNIEnv, &JObject) -> JniResult<T>) -> Option<T> {
    call(|env, activity| {
        let service = env.new_string("vibrator")?;
        let vibrator = env
            .call_method(
                activity,
                "getSystemService",
                "(Ljava/lang/String;)Ljava/lang/Object;",
                &[JValue::Object(&service)],
            )?
            .l()?;
        if vibrator.is_null() {
            return Ok(None);
        }
        run(env, &vibrator).map(Some)
    })
    .flatten()
}

pub fn vibration_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        with_vibrator(|env, vibrator| env.call_method(vibrator, "hasVibrator", "()Z", &[])?.z())
            .unwrap_or(false)
    })
}

pub fn vibrate(buzz: Buzz) {
    with_vibrator(|env, vibrator| {
        let effect = env
            .call_static_method(
                "android/os/VibrationEffect",
                "createOneShot",
                "(JI)Landroid/os/VibrationEffect;",
                &[
                    JValue::Long(i64::from(buzz.millis())),
                    JValue::Int(ONE_SHOT_AMPLITUDE),
                ],
            )?
            .l()?;
        env.call_method(
            vibrator,
            "vibrate",
            "(Landroid/os/VibrationEffect;)V",
            &[JValue::Object(&effect)],
        )?
        .v()
    });
}

pub fn wheel_delta(fallback: f32) -> f32 {
    fallback
}

pub fn leave() {
    let Some(app) = app() else {
        return;
    };
    if !app.activity.is_null() {
        unsafe { ANativeActivity_finish(app.activity) };
    }
}
