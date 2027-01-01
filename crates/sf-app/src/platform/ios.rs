use super::ios_rules::{
    Dismissal, IMPACT_STYLES, Injection, Key, Silence, SoftKey, Typing, impact_style, soft_key,
};
use super::{Hardware, NativeField, NativeText, PUBLIC_PLAY_URL, READY_LINE, window_size};
use crate::haptics::Buzz;
use crate::layout::{Insets, Rect};
use crate::touch::{TouchPoint, remember_tap};
use raylib::ffi;
use sdl3_sys::everything::*;
use std::ffi::{CStr, CString, OsStr, c_char, c_int, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

const SUSPENDED_PAUSE_MS: u32 = 50;
const NO_VIEW_OBJECT: u32 = 0;

static SUSPENDED: AtomicBool = AtomicBool::new(false);
static INJECTING: AtomicBool = AtomicBool::new(false);
static ENTRY: OnceLock<fn()> = OnceLock::new();
static KEYBOARD: Mutex<Option<Rect>> = Mutex::new(None);
static TYPING: Mutex<Typing> = Mutex::new(Typing::new());
static SILENCE: Mutex<Silence> = Mutex::new(Silence::new());
static DISMISSAL: Mutex<Dismissal> = Mutex::new(Dismissal::new());
static LAUNCH_LINK: Mutex<Option<String>> = Mutex::new(None);
static TYPED_TEXT: Mutex<[u8; 8]> = Mutex::new([0; 8]);
static TOUCH_DOWNS: Mutex<Vec<TouchPoint>> = Mutex::new(Vec::new());

type Message = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
type StyledMessage = unsafe extern "C" fn(*mut c_void, *mut c_void, isize) -> *mut c_void;

static GENERATORS: Mutex<[usize; IMPACT_STYLES]> = Mutex::new([0; IMPACT_STYLES]);

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> *mut c_void;
    fn sel_registerName(name: *const c_char) -> *mut c_void;
    fn objc_msgSend();
}

unsafe extern "C" {
    fn glBindFramebuffer(target: u32, framebuffer: u32);
    fn glBindRenderbuffer(target: u32, renderbuffer: u32);
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn window() -> *mut SDL_Window {
    unsafe { SDL_GL_GetCurrentWindow() }
}

fn view_object(property: *const c_char) -> u32 {
    let window = window();
    if window.is_null() {
        return NO_VIEW_OBJECT;
    }
    let number = unsafe { SDL_GetNumberProperty(SDL_GetWindowProperties(window), property, 0) };
    u32::try_from(number).unwrap_or(NO_VIEW_OBJECT)
}

#[unsafe(no_mangle)]
pub extern "C" fn sf_bind_framebuffer(target: u32, framebuffer: u32) {
    let framebuffer = if framebuffer == 0 {
        view_object(SDL_PROP_WINDOW_UIKIT_OPENGL_FRAMEBUFFER_NUMBER)
    } else {
        framebuffer
    };
    unsafe { glBindFramebuffer(target, framebuffer) };
}

#[unsafe(no_mangle)]
pub extern "C" fn sf_bind_renderbuffer(target: u32, renderbuffer: u32) {
    let renderbuffer = if renderbuffer == 0 {
        view_object(SDL_PROP_WINDOW_UIKIT_OPENGL_RENDERBUFFER_NUMBER)
    } else {
        renderbuffer
    };
    unsafe { glBindRenderbuffer(target, renderbuffer) };
}

unsafe extern "C" fn entry(_argc: c_int, _argv: *mut *mut c_char) -> c_int {
    if let Some(run) = ENTRY.get() {
        run();
    }
    0
}

pub fn launch(run: fn()) {
    ENTRY.get_or_init(|| run);
    let mut arguments: Vec<*mut c_char> = std::env::args_os()
        .filter_map(|argument| CString::new(argument.as_bytes()).ok())
        .map(CString::into_raw)
        .collect();
    let count = arguments.len() as c_int;
    arguments.push(ptr::null_mut());
    unsafe {
        SDL_RunApp(
            count,
            arguments.leak().as_mut_ptr(),
            Some(entry),
            ptr::null_mut(),
        )
    };
}

fn set_master_volume(change: impl FnOnce(&mut Silence, f32) -> Option<f32>) {
    if !unsafe { ffi::IsAudioDeviceReady() } {
        return;
    }
    let current = unsafe { ffi::GetMasterVolume() };
    if let Some(volume) = change(&mut locked(&SILENCE), current) {
        unsafe { ffi::SetMasterVolume(volume) };
    }
}

fn set_suspended(suspended: bool) {
    SUSPENDED.store(suspended, Ordering::Relaxed);
    if suspended {
        set_master_volume(Silence::suspend);
    } else {
        set_master_volume(|silence, _| silence.resume());
    }
}

fn filter_key(event: &SDL_Event) -> bool {
    if locked(&KEYBOARD).is_none() {
        return true;
    }
    let key = unsafe { event.key };
    match soft_key(key.which.0, key.scancode.0) {
        SoftKey::Pass => true,
        SoftKey::Swallow => false,
        SoftKey::Typed(typed) => {
            if key.down {
                locked(&TYPING).key(typed);
            }
            false
        }
    }
}

fn remember_touch_down(finger: SDL_TouchFingerEvent) {
    let (width, height) = unsafe { (ffi::GetScreenWidth(), ffi::GetScreenHeight()) };
    remember_tap(
        &mut locked(&TOUCH_DOWNS),
        TouchPoint {
            id: finger.fingerID.0 as i32,
            position: (finger.x * width as f32, finger.y * height as f32),
        },
    );
}

pub fn take_touch_downs() -> Vec<TouchPoint> {
    std::mem::take(&mut *locked(&TOUCH_DOWNS))
}

unsafe extern "C" fn filter(_userdata: *mut c_void, event: *mut SDL_Event) -> bool {
    let Some(event) = (unsafe { event.as_mut() }) else {
        return true;
    };
    if INJECTING.load(Ordering::Relaxed) {
        return true;
    }
    match SDL_EventType(unsafe { event.r#type } as _) {
        SDL_EVENT_WILL_ENTER_BACKGROUND | SDL_EVENT_DID_ENTER_BACKGROUND => set_suspended(true),
        SDL_EVENT_DID_ENTER_FOREGROUND => set_suspended(false),
        SDL_EVENT_SCREEN_KEYBOARD_HIDDEN => {
            let requested = locked(&KEYBOARD).is_some();
            locked(&DISMISSAL).hidden(requested);
        }
        SDL_EVENT_FINGER_DOWN => remember_touch_down(unsafe { event.tfinger }),
        SDL_EVENT_FINGER_CANCELED => event.r#type = SDL_EVENT_FINGER_UP.0 as _,
        SDL_EVENT_KEY_DOWN | SDL_EVENT_KEY_UP => return filter_key(event),
        SDL_EVENT_TEXT_INPUT => {
            let text = unsafe { event.text.text };
            if !text.is_null() {
                let text = unsafe { CStr::from_ptr(text) }.to_string_lossy();
                locked(&TYPING).text(&text);
            }
            return false;
        }
        SDL_EVENT_DROP_FILE => {
            let data = unsafe { event.drop.data };
            if !data.is_null() {
                let link = unsafe { CStr::from_ptr(data) }.to_string_lossy();
                *locked(&LAUNCH_LINK) = Some(link.into_owned());
            }
            return false;
        }
        _ => {}
    }
    true
}

fn push(mut event: SDL_Event) {
    INJECTING.store(true, Ordering::Relaxed);
    unsafe { SDL_PushEvent(&mut event) };
    INJECTING.store(false, Ordering::Relaxed);
}

fn push_text(character: char) {
    let mut text = locked(&TYPED_TEXT);
    *text = [0; 8];
    character.encode_utf8(&mut text[..]);
    let input = SDL_TextInputEvent {
        r#type: SDL_EVENT_TEXT_INPUT,
        text: text.as_ptr().cast(),
        ..Default::default()
    };
    push(SDL_Event { text: input });
}

fn push_key(key: Key, down: bool) {
    let event = SDL_KeyboardEvent {
        r#type: if down {
            SDL_EVENT_KEY_DOWN
        } else {
            SDL_EVENT_KEY_UP
        },
        scancode: match key {
            Key::Enter => SDL_SCANCODE_RETURN,
            Key::Erase => SDL_SCANCODE_BACKSPACE,
        },
        down,
        ..Default::default()
    };
    push(SDL_Event { key: event });
}

pub fn begin_frame() -> bool {
    if SUSPENDED.load(Ordering::Relaxed) {
        unsafe {
            SDL_PumpEvents();
            SDL_Delay(SUSPENDED_PAUSE_MS);
        }
        return false;
    }
    let injection = locked(&TYPING).next_injection();
    match injection {
        Some(Injection::Text(character)) => push_text(character),
        Some(Injection::Press(key)) => push_key(key, true),
        Some(Injection::Release(key)) => push_key(key, false),
        None => {}
    }
    true
}

fn start_typing(window: *mut SDL_Window) {
    unsafe {
        let properties = SDL_CreateProperties();
        SDL_SetNumberProperty(
            properties,
            SDL_PROP_TEXTINPUT_CAPITALIZATION_NUMBER,
            SDL_CAPITALIZE_NONE.0.into(),
        );
        SDL_SetBooleanProperty(properties, SDL_PROP_TEXTINPUT_AUTOCORRECT_BOOLEAN, false);
        SDL_SetBooleanProperty(properties, SDL_PROP_TEXTINPUT_MULTILINE_BOOLEAN, false);
        SDL_StartTextInputWithProperties(window, properties);
        SDL_DestroyProperties(properties);
    }
}

pub fn set_keyboard(field: Option<Rect>) {
    let previous = {
        let mut current = locked(&KEYBOARD);
        if *current == field {
            return;
        }
        std::mem::replace(&mut *current, field)
    };
    if field.is_none() || previous.is_none() {
        locked(&DISMISSAL).clear();
    }
    let window = window();
    let Some(field) = field else {
        locked(&TYPING).clear();
        unsafe { SDL_StopTextInput(window) };
        return;
    };
    let area = SDL_Rect {
        x: field.x,
        y: field.y,
        w: field.w,
        h: field.h,
    };
    unsafe { SDL_SetTextInputArea(window, &area, 0) };
    if previous.is_none() {
        start_typing(window);
    }
}

pub fn take_keyboard_dismissed() -> bool {
    locked(&DISMISSAL).take()
}

pub fn typing() -> bool {
    locked(&KEYBOARD).is_some()
}

pub fn watch_window() {
    let window = window();
    unsafe {
        SDL_SetWindowFullscreen(window, true);
        SDL_StopTextInput(window);
    }
}

pub fn initial_window_size(fallback: (i32, i32)) -> (i32, i32) {
    unsafe {
        SDL_SetHintWithPriority(
            SDL_HINT_TOUCH_MOUSE_EVENTS,
            c"1".as_ptr(),
            SDL_HINT_OVERRIDE,
        );
        SDL_SetHint(
            SDL_HINT_ORIENTATIONS,
            c"LandscapeLeft LandscapeRight".as_ptr(),
        );
        SDL_SetHint(SDL_HINT_IOS_HIDE_HOME_INDICATOR, c"1".as_ptr());
        if !SDL_Init(SDL_INIT_VIDEO) {
            return fallback;
        }
        SDL_SetEventFilter(Some(filter), ptr::null_mut());
        match SDL_GetCurrentDisplayMode(SDL_GetPrimaryDisplay()).as_ref() {
            Some(mode) => window_size((mode.w, mode.h), 1.0),
            None => fallback,
        }
    }
}

pub fn data_dir() -> Option<PathBuf> {
    let path = unsafe { SDL_GetPrefPath(ptr::null(), c"sandfight".as_ptr()) };
    if path.is_null() {
        return None;
    }
    let directory = PathBuf::from(OsStr::from_bytes(
        unsafe { CStr::from_ptr(path) }.to_bytes(),
    ));
    unsafe { SDL_free(path.cast()) };
    Some(directory)
}

pub fn hardware() -> Hardware {
    Hardware {
        gamepad: unsafe { SDL_HasGamepad() },
        keyboard: unsafe { SDL_HasKeyboard() },
    }
}

pub fn pointer_coarse() -> bool {
    true
}

pub fn copy_text(text: &str) -> bool {
    let Ok(text) = CString::new(text) else {
        return false;
    };
    unsafe { SDL_SetClipboardText(text.as_ptr()) }
}

pub fn share_base() -> Option<String> {
    Some(PUBLIC_PLAY_URL.to_string())
}

pub fn paste_text() -> Option<String> {
    let text = unsafe { SDL_GetClipboardText() };
    if text.is_null() {
        return None;
    }
    let pasted = unsafe { CStr::from_ptr(text) }
        .to_string_lossy()
        .into_owned();
    unsafe { SDL_free(text.cast()) };
    Some(pasted)
}

pub fn system_languages() -> Vec<String> {
    let mut count = 0;
    let locales = unsafe { SDL_GetPreferredLocales(&mut count) };
    if locales.is_null() {
        return Vec::new();
    }
    let tags = (0..usize::try_from(count).unwrap_or(0))
        .filter_map(|index| unsafe { (*locales.add(index)).as_ref() })
        .filter(|locale| !locale.language.is_null())
        .map(|locale| {
            unsafe { CStr::from_ptr(locale.language) }
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    unsafe { SDL_free(locales.cast()) };
    tags
}

pub fn take_launch_link() -> Option<String> {
    locked(&LAUNCH_LINK).take()
}

pub(super) fn write_line(line: &str) {
    eprintln!("{line}");
    if let Ok(line) = CString::new(line) {
        unsafe { SDL_Log(c"%s".as_ptr(), line.as_ptr()) };
    }
}

pub(super) fn write_ready() {
    let (mut width, mut height) = (0, 0);
    unsafe { SDL_GetWindowSize(window(), &mut width, &mut height) };
    write_line(&format!("sandfight:window {width}x{height}"));
    write_line(READY_LINE);
}

pub fn text_fields_available() -> bool {
    false
}

pub fn show_text_fields(_fields: &[NativeField]) {}

pub fn hide_text_fields() {}

pub fn read_text_fields() -> Option<NativeText> {
    None
}

pub fn leave() {}

pub fn safe_insets(screen: (i32, i32)) -> Insets {
    let window = window();
    let mut safe = SDL_Rect {
        x: 0,
        y: 0,
        w: 0,
        h: 0,
    };
    if window.is_null() || !unsafe { SDL_GetWindowSafeArea(window, &mut safe) } {
        return Insets::default();
    }
    Insets {
        left: safe.x,
        top: safe.y,
        right: screen.0 - safe.x - safe.w,
        bottom: screen.1 - safe.y - safe.h,
    }
}

fn new_generator(style: usize) -> *mut c_void {
    unsafe {
        let send = objc_msgSend as *const c_void;
        let message = std::mem::transmute::<*const c_void, Message>(send);
        let styled = std::mem::transmute::<*const c_void, StyledMessage>(send);
        let class = objc_getClass(c"UIImpactFeedbackGenerator".as_ptr());
        if class.is_null() {
            return ptr::null_mut();
        }
        let allocated = message(class, sel_registerName(c"alloc".as_ptr()));
        let initialise = sel_registerName(c"initWithStyle:".as_ptr());
        styled(allocated, initialise, style as isize)
    }
}

pub fn vibration_available() -> bool {
    !unsafe { SDL_IsTablet() }
}

pub fn vibrate(buzz: Buzz) {
    if SUSPENDED.load(Ordering::Relaxed) {
        return;
    }
    let style = impact_style(buzz);
    let mut generators = locked(&GENERATORS);
    if generators[style] == 0 {
        generators[style] = new_generator(style) as usize;
    }
    let generator = generators[style] as *mut c_void;
    if generator.is_null() {
        return;
    }
    unsafe {
        let message = std::mem::transmute::<*const c_void, Message>(objc_msgSend as *const c_void);
        message(generator, sel_registerName(c"impactOccurred".as_ptr()));
    }
}

pub fn wheel_delta(fallback: f32) -> f32 {
    fallback
}
