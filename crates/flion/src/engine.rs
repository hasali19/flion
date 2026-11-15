use std::cell::Cell;
use std::collections::BTreeMap;
use std::ffi::{CStr, CString, c_char, c_void};
use std::mem::ManuallyDrop;
use std::path::Path;
use std::rc::Rc;
use std::str::FromStr;
use std::sync::Arc;
use std::thread::{self, ThreadId};
use std::{mem, ptr};

use bitflags::bitflags;
use eyre::{Context, bail, eyre};
use flutter_embedder::{
    FlutterAddViewInfo, FlutterAddViewResult, FlutterBackingStore, FlutterBackingStoreConfig,
    FlutterCustomTaskRunners, FlutterEngineAOTData, FlutterEngineAOTDataSource,
    FlutterEngineAOTDataSource__bindgen_ty_1,
    FlutterEngineAOTDataSourceType_kFlutterEngineAOTDataSourceTypeElfPath, FlutterEngineAddView,
    FlutterEngineCollectAOTData, FlutterEngineCreateAOTData, FlutterEngineGetCurrentTime,
    FlutterEngineInitialize, FlutterEngineResult_kSuccess, FlutterEngineRunInitialized,
    FlutterEngineRunTask, FlutterEngineRunsAOTCompiledDartCode, FlutterEngineSendKeyEvent,
    FlutterEngineSendPlatformMessage, FlutterEngineSendPlatformMessageResponse,
    FlutterEngineSendPointerEvent, FlutterEngineSendWindowMetricsEvent, FlutterEngineShutdown,
    FlutterKeyEvent, FlutterKeyEventDeviceType_kFlutterKeyEventDeviceTypeKeyboard,
    FlutterKeyEventType_kFlutterKeyEventTypeDown, FlutterKeyEventType_kFlutterKeyEventTypeRepeat,
    FlutterKeyEventType_kFlutterKeyEventTypeUp, FlutterLayer, FlutterOpenGLRendererConfig,
    FlutterPlatformMessage, FlutterPlatformMessageCreateResponseHandle,
    FlutterPlatformMessageReleaseResponseHandle, FlutterPlatformMessageResponseHandle,
    FlutterPointerDeviceKind, FlutterPointerDeviceKind_kFlutterPointerDeviceKindMouse,
    FlutterPointerDeviceKind_kFlutterPointerDeviceKindStylus,
    FlutterPointerDeviceKind_kFlutterPointerDeviceKindTouch,
    FlutterPointerDeviceKind_kFlutterPointerDeviceKindTrackpad, FlutterPointerEvent,
    FlutterPointerMouseButtons, FlutterPointerMouseButtons_kFlutterPointerButtonMouseBack,
    FlutterPointerMouseButtons_kFlutterPointerButtonMouseForward,
    FlutterPointerMouseButtons_kFlutterPointerButtonMouseMiddle,
    FlutterPointerMouseButtons_kFlutterPointerButtonMousePrimary,
    FlutterPointerMouseButtons_kFlutterPointerButtonMouseSecondary, FlutterPointerPhase,
    FlutterPointerPhase_kAdd, FlutterPointerPhase_kCancel, FlutterPointerPhase_kDown,
    FlutterPointerPhase_kHover, FlutterPointerPhase_kMove, FlutterPointerPhase_kRemove,
    FlutterPointerPhase_kUp, FlutterPointerSignalKind_kFlutterPointerSignalKindNone,
    FlutterPointerSignalKind_kFlutterPointerSignalKindScroll, FlutterPresentViewInfo,
    FlutterProjectArgs, FlutterRendererConfig, FlutterRendererConfig__bindgen_ty_1,
    FlutterRendererType_kOpenGL, FlutterTaskRunnerDescription, FlutterWindowMetricsEvent,
};
use parking_lot::Mutex;
use smol_str::SmolStr;
use tracing::debug;

use crate::codec::EncodableValue;
use crate::standard_method_channel::{StandardMethodHandler, StandardMethodReply};
use crate::text_input::{TextInputHandler, TextInputState};

const FLUTTER_ENGINE_VERSION: usize = flutter_embedder::FLUTTER_ENGINE_VERSION as usize;

pub struct FlutterEngineConfig<'a, C, P> {
    pub assets_path: &'a str,
    pub aot_library_path: Option<&'a str>,
    pub compositor: C,
    pub platform: P,
    pub platform_task_handler: Box<dyn Fn(FlutterTask) + Send + Sync>,
    pub platform_message_handlers: Vec<(&'a str, Box<dyn BinaryMessageHandler + 'static>)>,
}

pub trait FlutterPlatform {
    fn get_keyboard_state(&self) -> BTreeMap<u64, u64>;

    fn activate_system_cursor(&self, cursor: SystemMouseCursor);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemMouseCursor {
    None,
    Basic,
    Click,
    Forbidden,
    Wait,
    Progress,
    ContextMenu,
    Help,
    Text,
    VerticalText,
    Cell,
    Precise,
    Move,
    Grab,
    Grabbing,
    NoDrop,
    Alias,
    Copy,
    AllScroll,
    ResizeLeftRight,
    ResizeUpDown,
    ResizeUpLeftDownRight,
    ResizeUpRightDownLeft,
    ResizeUp,
    ResizeDown,
    ResizeLeft,
    ResizeRight,
    ResizeUpLeft,
    ResizeUpRight,
    ResizeDownLeft,
    ResizeDownRight,
    ResizeColumn,
    ResizeRow,
    ZoomIn,
    ZoomOut,
}

impl SystemMouseCursor {
    pub fn from_kind(kind: &str) -> Option<SystemMouseCursor> {
        Some(match kind {
            "none" => SystemMouseCursor::None,
            "basic" => SystemMouseCursor::Basic,
            "click" => SystemMouseCursor::Click,
            "forbidden" => SystemMouseCursor::Forbidden,
            "wait" => SystemMouseCursor::Wait,
            "progress" => SystemMouseCursor::Progress,
            "contextMenu" => SystemMouseCursor::ContextMenu,
            "help" => SystemMouseCursor::Help,
            "text" => SystemMouseCursor::Text,
            "verticalText" => SystemMouseCursor::VerticalText,
            "cell" => SystemMouseCursor::Cell,
            "precise" => SystemMouseCursor::Precise,
            "move" => SystemMouseCursor::Move,
            "grab" => SystemMouseCursor::Grab,
            "grabbing" => SystemMouseCursor::Grabbing,
            "noDrop" => SystemMouseCursor::NoDrop,
            "alias" => SystemMouseCursor::Alias,
            "copy" => SystemMouseCursor::Copy,
            "allScroll" => SystemMouseCursor::AllScroll,
            "resizeLeftRight" => SystemMouseCursor::ResizeLeftRight,
            "resizeUpDown" => SystemMouseCursor::ResizeUpDown,
            "resizeUpLeftDownRight" => SystemMouseCursor::ResizeUpLeftDownRight,
            "resizeUpRightDownLeft" => SystemMouseCursor::ResizeUpRightDownLeft,
            "resizeUp" => SystemMouseCursor::ResizeUp,
            "resizeDown" => SystemMouseCursor::ResizeDown,
            "resizeLeft" => SystemMouseCursor::ResizeLeft,
            "resizeRight" => SystemMouseCursor::ResizeRight,
            "resizeUpLeft" => SystemMouseCursor::ResizeUpLeft,
            "resizeUpRight" => SystemMouseCursor::ResizeUpRight,
            "resizeDownLeft" => SystemMouseCursor::ResizeDownLeft,
            "resizeDownRight" => SystemMouseCursor::ResizeDownRight,
            "resizeColumn" => SystemMouseCursor::ResizeColumn,
            "resizeRow" => SystemMouseCursor::ResizeRow,
            "zoomIn" => SystemMouseCursor::ZoomIn,
            "zoomOut" => SystemMouseCursor::ZoomOut,
            _ => return None,
        })
    }
}

pub trait FlutterCompositor {
    const AVOID_BACKING_STORE_CACHE: bool;
}

pub trait FlutterOpenGLCompositor: Send + Sync + 'static {
    fn make_current(&self) -> eyre::Result<()>;

    fn make_resource_current(&self) -> eyre::Result<()>;

    fn clear_current(&self) -> eyre::Result<()>;

    fn get_proc_address(&self, name: &str) -> Option<extern "system" fn()>;

    fn create_backing_store(
        &self,
        config: &FlutterBackingStoreConfig,
        backing_store: &mut FlutterBackingStore,
    ) -> eyre::Result<()>;

    fn release_backing_store(&self, backing_store: &FlutterBackingStore) -> eyre::Result<()>;

    fn present_view(&self, view_id: i64, layers: &[&FlutterLayer]) -> eyre::Result<()>;
}

#[derive(Clone, Copy, Default)]
#[repr(u32)]
pub enum PointerDeviceKind {
    #[default]
    Unknown = 0,
    Mouse = FlutterPointerDeviceKind_kFlutterPointerDeviceKindMouse,
    Touch = FlutterPointerDeviceKind_kFlutterPointerDeviceKindTouch,
    #[expect(unused)]
    Stylus = FlutterPointerDeviceKind_kFlutterPointerDeviceKindStylus,
    #[expect(unused)]
    Trackpad = FlutterPointerDeviceKind_kFlutterPointerDeviceKindTrackpad,
}

#[derive(Clone, Copy, Default, Debug)]
#[repr(u32)]
pub enum PointerPhase {
    #[default]
    Cancel = FlutterPointerPhase_kCancel,
    Up = FlutterPointerPhase_kUp,
    Down = FlutterPointerPhase_kDown,
    Add = FlutterPointerPhase_kAdd,
    Remove = FlutterPointerPhase_kRemove,
    Hover = FlutterPointerPhase_kHover,
    Move = FlutterPointerPhase_kMove,
}

bitflags! {
    #[derive(Clone, Copy, Default)]
    pub struct PointerButtons: FlutterPointerMouseButtons {
        const PRIMARY = FlutterPointerMouseButtons_kFlutterPointerButtonMousePrimary;
        const SECONDARY = FlutterPointerMouseButtons_kFlutterPointerButtonMouseSecondary;
        const MIDDLE = FlutterPointerMouseButtons_kFlutterPointerButtonMouseMiddle;
        const BACK = FlutterPointerMouseButtons_kFlutterPointerButtonMouseBack;
        const FORWARD = FlutterPointerMouseButtons_kFlutterPointerButtonMouseForward;
    }
}

#[derive(Clone, Copy, Default)]
pub enum PointerSignal {
    #[default]
    None,
    Scroll {
        delta_x: f64,
        delta_y: f64,
    },
}

#[derive(Default)]
pub struct PointerEvent {
    pub view_id: i64,
    pub device_kind: PointerDeviceKind,
    pub device_id: i32,
    pub phase: PointerPhase,
    pub x: f64,
    pub y: f64,
    pub buttons: PointerButtons,
    pub signal: PointerSignal,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum KeyEventType {
    Up = FlutterKeyEventType_kFlutterKeyEventTypeUp,
    Down = FlutterKeyEventType_kFlutterKeyEventTypeDown,
    Repeat = FlutterKeyEventType_kFlutterKeyEventTypeRepeat,
}

#[derive(Clone)]
pub struct KeyEvent {
    pub event_type: KeyEventType,
    pub synthesized: bool,
    pub character: Option<SmolStr>,
    pub logical: Option<u64>,
    pub physical: Option<u64>,
    /// Platform-specific data for the legacy `flutter/keyevent` channel.
    pub raw_event: Option<RawKeyEventData>,
}

/// TODO: Remove once the framework no longer requires this
/// https://github.com/flutter/flutter/issues/136419
#[derive(Clone, Copy, Debug, serde::Serialize)]
#[serde(
    tag = "keymap",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum RawKeyEventData {
    LinuxGtk {
        scan_code: u32,
        key_code: u32,
        modifiers: u32,
        unicode_scalar_values: u32,
    },
    Windows {
        character_code_point: u32,
        key_code: u32,
        scan_code: u32,
        modifiers: u32,
    },
}

#[derive(serde::Serialize)]
struct RawKeyMessage {
    #[serde(rename = "type")]
    event_type: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    toolkit: Option<&'static str>,
    #[serde(flatten)]
    data: RawKeyEventData,
}

impl RawKeyMessage {
    fn new(event_type: KeyEventType, data: RawKeyEventData) -> RawKeyMessage {
        RawKeyMessage {
            event_type: match event_type {
                KeyEventType::Up => "keyup",
                KeyEventType::Down | KeyEventType::Repeat => "keydown",
            },
            toolkit: match data {
                RawKeyEventData::LinuxGtk { .. } => Some("gtk"),
                RawKeyEventData::Windows { .. } => None,
            },
            data,
        }
    }
}

struct FlutterEngineState {
    handle: flutter_embedder::FlutterEngine,
    is_running: Arc<Mutex<bool>>,
    compositor: Box<dyn FlutterOpenGLCompositor>,
    platform_message_handlers: Mutex<BTreeMap<String, Box<dyn BinaryMessageHandler + 'static>>>,
    aot_data: FlutterEngineAOTData,
    // These must only be accessed from the platform thread
    platform: Box<dyn FlutterPlatform>,
    text_input: TextInputState,
}

pub struct FlutterEngine {
    inner: *mut FlutterEngineState,
}

impl FlutterEngine {
    pub fn run<C, P>(config: FlutterEngineConfig<'_, C, P>) -> eyre::Result<FlutterEngine>
    where
        C: FlutterCompositor + FlutterOpenGLCompositor,
        P: FlutterPlatform + 'static,
    {
        let platform_runner = Arc::new(FlutterTaskRunner::new(move |task| {
            (config.platform_task_handler)(task)
        }));

        let renderer_config = FlutterRendererConfig {
            type_: FlutterRendererType_kOpenGL,
            __bindgen_anon_1: FlutterRendererConfig__bindgen_ty_1 {
                open_gl: FlutterOpenGLRendererConfig {
                    struct_size: mem::size_of::<FlutterOpenGLRendererConfig>(),
                    make_current: Some(gl_make_current),
                    make_resource_current: Some(gl_make_resource_current),
                    clear_current: Some(gl_clear_current),
                    present: Some(gl_present),
                    fbo_callback: Some(gl_fbo_callback),
                    fbo_reset_after_present: true,
                    gl_proc_resolver: Some(gl_get_proc_address),
                    // surface_transformation: Some(gl_get_surface_transformation),
                    ..Default::default()
                },
            },
        };

        let compositor = Box::new(config.compositor);

        let platform_message_handlers = BTreeMap::from_iter(
            config
                .platform_message_handlers
                .into_iter()
                .map(|(channel, handler)| (channel.to_owned(), handler)),
        );

        let assets_path = CString::new(config.assets_path)?;
        let aot_data = load_aot_data(config.aot_library_path)?;

        let engine_state = Box::into_raw(Box::new(FlutterEngineState {
            handle: ptr::null_mut(),
            is_running: Arc::new(Mutex::new(false)),
            compositor,
            platform: Box::new(config.platform),
            text_input: TextInputState::default(),
            platform_message_handlers: Mutex::new(platform_message_handlers),
            aot_data,
        }));

        let project_args = FlutterProjectArgs {
            struct_size: mem::size_of::<FlutterProjectArgs>(),
            assets_path: assets_path.as_ptr(),
            icu_data_path: c"icudtl.dat".as_ptr(),
            aot_data,
            custom_task_runners: &FlutterCustomTaskRunners {
                struct_size: mem::size_of::<FlutterCustomTaskRunners>(),
                platform_task_runner: &create_task_runner(1, platform_runner.clone()),
                render_task_runner: ptr::null(),
                ui_task_runner: &create_task_runner(1, platform_runner),
                thread_priority_setter: None,
            },
            compositor: &flutter_embedder::FlutterCompositor {
                struct_size: mem::size_of::<flutter_embedder::FlutterCompositor>(),
                avoid_backing_store_cache: C::AVOID_BACKING_STORE_CACHE,
                create_backing_store_callback: Some(compositor_create_backing_store),
                collect_backing_store_callback: Some(compositor_collect_backing_store),
                present_layers_callback: None,
                present_view_callback: Some(compositor_present_view),
                user_data: engine_state.cast(),
            },
            platform_message_callback: Some(platform_message_callback),
            log_message_callback: Some(log_message),
            shutdown_dart_vm_when_done: true,
            ..Default::default()
        };

        let engine = unsafe {
            let mut engine_ptr = ptr::null_mut();

            let result = FlutterEngineInitialize(
                FLUTTER_ENGINE_VERSION,
                &renderer_config,
                &project_args,
                engine_state.cast(),
                &mut engine_ptr,
            );

            if result != FlutterEngineResult_kSuccess || engine_ptr.is_null() {
                bail!("Failed to initialize flutter engine");
            }

            engine_ptr
        };

        unsafe {
            *(*engine_state).is_running.lock() = true;
            (*engine_state).handle = engine;

            if FlutterEngineRunInitialized(engine) != FlutterEngineResult_kSuccess {
                *(*engine_state).is_running.lock() = false;
                bail!("Failed to run flutter engine");
            }
        }

        Ok(FlutterEngine {
            inner: engine_state,
        })
    }

    pub fn add_view<F: FnOnce(bool) + Send>(
        &self,
        view_id: i64,
        width: usize,
        height: usize,
        pixel_ratio: f64,
        callback: F,
    ) -> eyre::Result<()> {
        let callback = Box::into_raw(Box::new(callback));

        extern "C" fn trampoline<F: FnOnce(bool) + Send>(result: *const FlutterAddViewResult) {
            let success = unsafe { (*result).added };
            let callback = unsafe { Box::from_raw((*result).user_data.cast::<F>()) };
            callback(success);
        }

        let result = unsafe {
            FlutterEngineAddView(
                self.engine(),
                &FlutterAddViewInfo {
                    struct_size: mem::size_of::<FlutterAddViewInfo>(),
                    view_id,
                    view_metrics: &FlutterWindowMetricsEvent {
                        struct_size: mem::size_of::<FlutterWindowMetricsEvent>(),
                        view_id,
                        width,
                        height,
                        pixel_ratio,
                        ..Default::default()
                    },
                    user_data: callback.cast(),
                    add_view_callback: Some(trampoline::<F>),
                },
            )
        };

        if result != FlutterEngineResult_kSuccess {
            unsafe { drop(Box::from_raw(callback)) };
            return Err(eyre!("Failed to add view"));
        }

        Ok(())
    }

    pub fn send_window_metrics_event(
        &self,
        view_id: i64,
        width: usize,
        height: usize,
        pixel_ratio: f64,
    ) -> eyre::Result<()> {
        let result = unsafe {
            FlutterEngineSendWindowMetricsEvent(
                self.engine(),
                &FlutterWindowMetricsEvent {
                    struct_size: mem::size_of::<FlutterWindowMetricsEvent>(),
                    view_id,
                    width,
                    height,
                    pixel_ratio,
                    ..Default::default()
                },
            )
        };

        if result != FlutterEngineResult_kSuccess {
            bail!("failed to send window metrics event: {result}");
        }

        Ok(())
    }

    pub fn run_task(&self, task: &FlutterTask) -> eyre::Result<()> {
        let result = unsafe { FlutterEngineRunTask(self.engine(), &raw const task.task) };

        if result != FlutterEngineResult_kSuccess {
            bail!("failed to run task: {result}");
        }

        Ok(())
    }

    pub fn send_pointer_event(&self, event: &PointerEvent) -> eyre::Result<()> {
        self.send_pointer_events(std::slice::from_ref(event))
    }

    pub fn send_pointer_events(&self, events: &[PointerEvent]) -> eyre::Result<()> {
        let timestamp = unsafe { FlutterEngineGetCurrentTime() as usize };

        let events: Vec<FlutterPointerEvent> = events
            .iter()
            .map(|event| {
                let (signal_kind, scroll_delta_x, scroll_delta_y) = match event.signal {
                    PointerSignal::None => (
                        FlutterPointerSignalKind_kFlutterPointerSignalKindNone,
                        0.0,
                        0.0,
                    ),
                    PointerSignal::Scroll { delta_x, delta_y } => (
                        FlutterPointerSignalKind_kFlutterPointerSignalKindScroll,
                        delta_x,
                        delta_y,
                    ),
                };

                FlutterPointerEvent {
                    struct_size: mem::size_of::<FlutterPointerEvent>(),
                    view_id: event.view_id,
                    device_kind: event.device_kind as FlutterPointerDeviceKind,
                    device: event.device_id,
                    phase: event.phase as FlutterPointerPhase,
                    x: event.x,
                    y: event.y,
                    buttons: event.buttons.bits() as i64,
                    signal_kind,
                    scroll_delta_x,
                    scroll_delta_y,
                    timestamp,
                    ..Default::default()
                }
            })
            .collect();

        let result =
            unsafe { FlutterEngineSendPointerEvent(self.engine(), events.as_ptr(), events.len()) };

        if result != FlutterEngineResult_kSuccess {
            bail!("failed to send pointer event: {result}");
        }

        Ok(())
    }

    pub fn send_key_event(&self, event: &KeyEvent) -> eyre::Result<()> {
        // This thing is necessary because we need the callback to be invoked after both the embedder API
        // and the keyevent channel have sent a response.
        struct KeyResponses<F: FnOnce(bool)> {
            handled: Cell<bool>,
            on_unhandled: ManuallyDrop<F>,
        }

        impl<F: FnOnce(bool)> KeyResponses<F> {
            fn new(on_unhandled: F) -> Rc<KeyResponses<F>> {
                Rc::new(KeyResponses {
                    handled: Cell::new(false),
                    on_unhandled: ManuallyDrop::new(on_unhandled),
                })
            }

            fn handle(self: &Rc<Self>) -> KeyResponseHandle<F> {
                KeyResponseHandle(self.clone())
            }
        }

        impl<F: FnOnce(bool)> Drop for KeyResponses<F> {
            fn drop(&mut self) {
                // SAFETY: on_unhandled is not used after this
                unsafe { ManuallyDrop::take(&mut self.on_unhandled)(self.handled.get()) };
            }
        }

        struct KeyResponseHandle<F: FnOnce(bool)>(Rc<KeyResponses<F>>);

        impl<F: FnOnce(bool)> KeyResponseHandle<F> {
            fn respond(self, handled: bool) {
                if handled {
                    self.0.handled.set(true);
                }
            }
        }

        let callback = {
            let text_input = unsafe { &raw mut (*self.inner).text_input };
            let messenger = self.messenger();
            let event = event.clone();
            move |handled: bool| {
                if !handled && !event.synthesized {
                    // SAFETY: text_input is only accessed on the platform thread, no other reference
                    // to it is live during this call, and the engine state outlives every key event
                    // callback (it is freed only after `FlutterEngineShutdown`).
                    unsafe { (*text_input).handle_key_event(&messenger, &event) };
                }
            }
        };

        let responses = KeyResponses::new(callback);

        let embedder_result = {
            let responder = responses.handle();
            self.send_embedder_key_event(event, move |handled| responder.respond(handled))
        };

        let channel_result = match event.raw_event {
            Some(data) => {
                let responder = responses.handle();
                self.send_channel_key_event(event.event_type, data, move |handled| {
                    responder.respond(handled)
                })
            }
            None => Ok(()),
        };

        embedder_result.and(channel_result)
    }

    fn send_channel_key_event(
        &self,
        event_type: KeyEventType,
        data: RawKeyEventData,
        callback: impl FnOnce(bool) + 'static,
    ) -> eyre::Result<()> {
        #[derive(serde::Deserialize)]
        struct Response {
            handled: bool,
        }

        let message = serde_json::to_vec(&RawKeyMessage::new(event_type, data))
            .wrap_err("failed to serialize key event message")?;

        self.messenger().send_platform_message_with_reply(
            c"flutter/keyevent",
            &message,
            move |reply| match serde_json::from_slice::<Response>(reply) {
                Ok(reply) => callback(reply.handled),
                Err(e) => tracing::error!("invalid response from flutter/keyevent: {e:?}"),
            },
        )
    }

    fn send_embedder_key_event<F>(&self, event: &KeyEvent, callback: F) -> eyre::Result<()>
    where
        F: FnOnce(bool) + 'static,
    {
        unsafe extern "C" fn _callback<F: FnOnce(bool)>(
            handled: bool,
            user_data: *mut ::std::os::raw::c_void,
        ) {
            unsafe { Box::from_raw(user_data.cast::<F>())(handled) };
        }

        // This is freed above when the calback invoked.
        let reply = Box::into_raw(Box::new(callback));

        let character = event
            .character
            .as_deref()
            .and_then(|c| CString::new(c).ok());

        let event = FlutterKeyEvent {
            struct_size: mem::size_of::<FlutterKeyEvent>(),
            timestamp: unsafe { FlutterEngineGetCurrentTime() as f64 },
            type_: event.event_type as u32,
            character: character
                .as_deref()
                .map(|c| c.as_ptr())
                .unwrap_or(ptr::null()),
            synthesized: event.synthesized,
            logical: event.logical.unwrap_or(0),
            physical: event.physical.unwrap_or(0),
            device_type: FlutterKeyEventDeviceType_kFlutterKeyEventDeviceTypeKeyboard,
        };

        unsafe {
            let result = FlutterEngineSendKeyEvent(
                self.engine(),
                &event,
                Some(_callback::<F>),
                reply.cast(),
            );

            if result != FlutterEngineResult_kSuccess {
                drop(Box::from_raw(reply));
                bail!("failed to send key event: {result}");
            }
        }

        Ok(())
    }

    pub fn set_platform_message_handler(
        &self,
        name: impl Into<String>,
        handler: impl BinaryMessageHandler + 'static,
    ) {
        unsafe {
            (*self.inner)
                .platform_message_handlers
                .lock()
                .insert(name.into(), Box::new(handler));
        }
    }

    pub fn messenger(&self) -> BinaryMessenger {
        BinaryMessenger {
            engine: unsafe { (*self.inner).handle },
            engine_is_running: unsafe { (*self.inner).is_running.clone() },
        }
    }

    unsafe fn engine(&self) -> flutter_embedder::FlutterEngine {
        unsafe { (*self.inner).handle }
    }
}

impl Drop for FlutterEngine {
    fn drop(&mut self) {
        unsafe {
            debug!("shutting down engine");

            *(*self.inner).is_running.lock() = false;

            let engine = self.engine();

            if !engine.is_null() {
                let result = FlutterEngineShutdown(engine);
                if result != FlutterEngineResult_kSuccess {
                    tracing::error!("failed to shut down flutter engine: {result}");
                }
            }

            if FlutterEngineCollectAOTData((*self.inner).aot_data) != FlutterEngineResult_kSuccess {
                tracing::error!("failed to collect AOT data");
            }

            drop(Box::from_raw(self.inner));
        }
    }
}

fn load_aot_data(path: Option<&str>) -> eyre::Result<FlutterEngineAOTData> {
    if !unsafe { FlutterEngineRunsAOTCompiledDartCode() } {
        tracing::debug!("Engine does not support AOT dart code");
        return Ok(ptr::null_mut());
    }

    let Some(path) = path else {
        bail!("No AOT library path was provided");
    };

    if !Path::new(path).exists() {
        bail!("AOT library not found at {path}");
    }

    let c_path = CString::from_str(path)?;
    let source = FlutterEngineAOTDataSource {
        type_: FlutterEngineAOTDataSourceType_kFlutterEngineAOTDataSourceTypeElfPath,
        __bindgen_anon_1: FlutterEngineAOTDataSource__bindgen_ty_1 {
            elf_path: c_path.as_ptr(),
        },
    };

    let mut aot_data = ptr::null_mut();
    if unsafe { FlutterEngineCreateAOTData(&source, &mut aot_data) } != FlutterEngineResult_kSuccess
    {
        bail!("Failed to load AOT data from {path}");
    }

    tracing::info!("Loaded AOT data from {path}");

    Ok(aot_data)
}

fn create_task_runner<F: Fn(FlutterTask) + Send + Sync + 'static>(
    id: usize,
    runner: Arc<FlutterTaskRunner<F>>,
) -> FlutterTaskRunnerDescription {
    unsafe extern "C" fn runs_tasks_on_current_thread<F>(task_runner: *mut c_void) -> bool {
        unsafe { task_runner.cast::<FlutterTaskRunner<F>>().as_ref().unwrap() }
            .runs_tasks_on_current_thread()
    }

    unsafe extern "C" fn post_task_callback<F: Fn(FlutterTask)>(
        task: flutter_embedder::FlutterTask,
        target_time_nanos: u64,
        user_data: *mut c_void,
    ) {
        let runner = unsafe { user_data.cast::<FlutterTaskRunner<F>>().as_ref().unwrap() };
        runner.post_task(task, target_time_nanos);
    }

    unsafe extern "C" fn destruction_callback<F: Fn(FlutterTask)>(user_data: *mut c_void) {
        unsafe { drop(Arc::from_raw(user_data.cast::<FlutterTaskRunner<F>>())) };
    }

    let runner = Arc::into_raw(runner).cast_mut();

    FlutterTaskRunnerDescription {
        struct_size: mem::size_of::<FlutterTaskRunnerDescription>(),
        identifier: id,
        user_data: runner.cast(),
        runs_task_on_current_thread_callback: Some(runs_tasks_on_current_thread::<F>),
        post_task_callback: Some(post_task_callback::<F>),
        destruction_callback: Some(destruction_callback::<F>),
    }
}

#[derive(Debug)]
pub struct FlutterTask {
    target_time: u64,
    task: flutter_embedder::FlutterTask,
}

// SAFETY: The `flutter_embedder::FlutterTask` is basically an opaque task handle from our
// perspective. The engine expects it to be sent between threads.
unsafe impl Send for FlutterTask {}

impl FlutterTask {
    pub fn target_time_nanos(&self) -> u64 {
        self.target_time
    }
}

pub struct FlutterTaskRunner<F> {
    main_thread_id: ThreadId,
    handler: F,
}

impl<F> FlutterTaskRunner<F> {
    pub fn new(handler: F) -> FlutterTaskRunner<F> {
        FlutterTaskRunner {
            main_thread_id: thread::current().id(),
            handler,
        }
    }

    pub fn runs_tasks_on_current_thread(&self) -> bool {
        self.main_thread_id == thread::current().id()
    }
}

impl<F> FlutterTaskRunner<F>
where
    F: Fn(FlutterTask),
{
    pub fn post_task(&self, task: flutter_embedder::FlutterTask, target_time_nanos: u64) {
        (self.handler)(FlutterTask {
            target_time: target_time_nanos,
            task,
        });
    }
}

#[derive(Clone)]
pub struct BinaryMessenger {
    engine: flutter_embedder::FlutterEngine,
    engine_is_running: Arc<Mutex<bool>>,
}

impl BinaryMessenger {
    pub fn send_platform_message(&self, channel: &CStr, message: &[u8]) -> eyre::Result<()> {
        if *self.engine_is_running.lock() {
            unsafe {
                let result = FlutterEngineSendPlatformMessage(
                    self.engine,
                    &FlutterPlatformMessage {
                        struct_size: mem::size_of::<FlutterPlatformMessage>(),
                        channel: channel.as_ptr(),
                        message: message.as_ptr(),
                        message_size: message.len(),
                        response_handle: ptr::null_mut(),
                    },
                );

                if result != FlutterEngineResult_kSuccess {
                    bail!("failed to send platform message: {result}");
                }

                Ok(())
            }
        } else {
            bail!("engine is not running");
        }
    }

    pub fn send_platform_message_with_reply<F>(
        &self,
        channel: &CStr,
        message: &[u8],
        reply_handler: F,
    ) -> eyre::Result<()>
    where
        F: FnOnce(&[u8]) + 'static,
    {
        unsafe extern "C" fn callback<F: FnOnce(&[u8])>(
            data: *const u8,
            size: usize,
            user_data: *mut ::std::os::raw::c_void,
        ) {
            let reply_handler = unsafe { Box::from_raw(user_data.cast::<F>()) };
            if data.is_null() {
                tracing::warn!("null reply from platform message");
            } else {
                reply_handler(unsafe { std::slice::from_raw_parts(data, size) });
            }
        }

        if *self.engine_is_running.lock() {
            let mut response_handle = ptr::null_mut();

            // This is freed by the callback above, when invoked.
            let reply = Box::into_raw(Box::new(reply_handler));
            let result = unsafe {
                FlutterPlatformMessageCreateResponseHandle(
                    self.engine,
                    Some(callback::<F>),
                    reply.cast(),
                    &mut response_handle,
                )
            };

            if result != FlutterEngineResult_kSuccess {
                drop(unsafe { Box::from_raw(reply) });
                bail!("failed to create response handle: {result}");
            }

            let result = unsafe {
                FlutterEngineSendPlatformMessage(
                    self.engine,
                    &FlutterPlatformMessage {
                        struct_size: mem::size_of::<FlutterPlatformMessage>(),
                        channel: channel.as_ptr(),
                        message: message.as_ptr(),
                        message_size: message.len(),
                        response_handle,
                    },
                )
            };

            if result != FlutterEngineResult_kSuccess {
                unsafe {
                    FlutterPlatformMessageReleaseResponseHandle(self.engine, response_handle);
                    drop(Box::from_raw(reply));
                }
                bail!("failed to send platform message: {result}");
            }

            let result = unsafe {
                FlutterPlatformMessageReleaseResponseHandle(self.engine, response_handle)
            };

            if result != FlutterEngineResult_kSuccess {
                bail!("failed to release response handle: {result}");
            }

            Ok(())
        } else {
            bail!("engine is not running");
        }
    }
}

pub trait BinaryMessageHandler {
    fn handle(&mut self, message: &[u8], reply: BinaryMessageReply);
}

pub struct BinaryMessageReply {
    engine: flutter_embedder::FlutterEngine,
    engine_is_running: Arc<Mutex<bool>>,
    response_handle: *const FlutterPlatformMessageResponseHandle,
    is_sent: bool,
}

// SAFETY: Docs don't mention whether we can send a response from a different thread, but I'm
// pretty sure we can...
unsafe impl Send for BinaryMessageReply {}

impl BinaryMessageReply {
    pub(crate) fn new(
        engine: flutter_embedder::FlutterEngine,
        engine_is_running: Arc<Mutex<bool>>,
        response_handle: *const FlutterPlatformMessageResponseHandle,
    ) -> BinaryMessageReply {
        BinaryMessageReply {
            engine,
            engine_is_running,
            response_handle,
            is_sent: false,
        }
    }

    pub fn send(mut self, message: &[u8]) {
        self.send_raw(message.as_ptr(), message.len());
    }

    pub fn not_implemented(mut self) {
        self.send_raw(ptr::null(), 0);
    }

    fn send_raw(&mut self, data: *const u8, length: usize) {
        self.is_sent = true;
        if *self.engine_is_running.lock() {
            unsafe {
                FlutterEngineSendPlatformMessageResponse(
                    self.engine,
                    self.response_handle,
                    data,
                    length,
                );
            }
        } else {
            tracing::error!("send called on a stopped engine");
        }
    }
}

impl Drop for BinaryMessageReply {
    fn drop(&mut self) {
        if !self.is_sent && *self.engine_is_running.lock() {
            self.send_raw(ptr::null(), 0);
        }
    }
}

unsafe extern "C" fn platform_message_callback(
    message: *const FlutterPlatformMessage,
    user_data: *mut c_void,
) {
    let state = user_data.cast::<FlutterEngineState>();
    let message = unsafe { message.as_ref().unwrap() };

    let reply = BinaryMessageReply::new(
        unsafe { (*state).handle },
        unsafe { (*state).is_running.clone() },
        message.response_handle,
    );

    let channel = unsafe { CStr::from_ptr(message.channel) };
    let Ok(channel) = channel.to_str() else {
        tracing::error!("invalid channel name: {channel:?}");
        reply.not_implemented();
        return;
    };

    if message.message.is_null() {
        tracing::error!(channel, "message is null");
        reply.not_implemented();
        return;
    }

    let bytes = unsafe { std::slice::from_raw_parts(message.message, message.message_size) };

    match channel {
        "flutter/keyboard" => {
            let platform = unsafe { (*state).platform.as_mut() };
            BinaryMessageHandler::handle(&mut KeyboardChannelHandler(platform), bytes, reply);
        }
        "flutter/mousecursor" => {
            let platform = unsafe { (*state).platform.as_ref() };
            BinaryMessageHandler::handle(&mut MouseCursorChannelHandler(platform), bytes, reply);
        }
        "flutter/textinput" => {
            let text_input = unsafe { &mut (*state).text_input };
            TextInputHandler(text_input).handle(bytes, reply);
        }
        _ => {
            let mut handlers = unsafe { (*state).platform_message_handlers.lock() };
            let Some(handler) = handlers.get_mut(channel) else {
                tracing::warn!(channel, "unimplemented");
                reply.not_implemented();
                return;
            };

            handler.handle(bytes, reply);
        }
    }
}

struct KeyboardChannelHandler<'a>(&'a dyn FlutterPlatform);

impl StandardMethodHandler for KeyboardChannelHandler<'_> {
    fn handle(&mut self, method: &str, _args: EncodableValue, reply: StandardMethodReply) {
        match method {
            "getKeyboardState" => {
                let pressed = self
                    .0
                    .get_keyboard_state()
                    .into_iter()
                    .map(|(physical, logical)| {
                        (
                            EncodableValue::I64(physical as i64),
                            EncodableValue::I64(logical as i64),
                        )
                    })
                    .collect();

                reply.success(&EncodableValue::Map(pressed));
            }
            _ => reply.not_implemented(),
        }
    }
}

struct MouseCursorChannelHandler<'a>(&'a dyn FlutterPlatform);

impl StandardMethodHandler for MouseCursorChannelHandler<'_> {
    fn handle(&mut self, method: &str, args: EncodableValue, reply: StandardMethodReply) {
        match method {
            "activateSystemCursor" => {
                let kind = args
                    .as_map()
                    .and_then(|args| args.get(&EncodableValue::Str("kind")))
                    .and_then(|kind| kind.as_string());

                let Some(kind) = kind else {
                    tracing::error!("activateSystemCursor: missing cursor kind");
                    // TODO: Error reply
                    reply.success(&EncodableValue::Null);
                    return;
                };

                let cursor = SystemMouseCursor::from_kind(kind).unwrap_or_else(|| {
                    tracing::warn!(kind, "unknown system cursor kind");
                    SystemMouseCursor::Basic
                });

                self.0.activate_system_cursor(cursor);

                reply.success(&EncodableValue::Null);
            }
            _ => {
                tracing::warn!(method, "unimplemented");
                reply.not_implemented();
            }
        }
    }
}

extern "C" fn log_message(tag: *const c_char, message: *const c_char, _: *mut c_void) {
    unsafe {
        let tag = CStr::from_ptr(tag).to_string_lossy();
        let message = CStr::from_ptr(message).to_string_lossy();
        eprintln!("{tag}: {message}");
    }
}

extern "C" fn gl_make_current(user_data: *mut c_void) -> bool {
    let engine = user_data.cast::<FlutterEngineState>();
    let compositor = unsafe { (*engine).compositor.as_ref() };

    if let Err(e) = compositor.make_current() {
        tracing::error!("failed to make context current: {e}");
        return false;
    }

    true
}

extern "C" fn gl_make_resource_current(user_data: *mut c_void) -> bool {
    let engine = user_data.cast::<FlutterEngineState>();
    let compositor = unsafe { (*engine).compositor.as_ref() };

    if let Err(e) = compositor.make_resource_current() {
        tracing::error!("failed to make resource context current: {e}");
        return false;
    }

    true
}

extern "C" fn gl_clear_current(user_data: *mut c_void) -> bool {
    let engine = user_data.cast::<FlutterEngineState>();
    let compositor = unsafe { (*engine).compositor.as_ref() };

    if let Err(e) = compositor.clear_current() {
        tracing::error!("failed to clear context: {e}");
        return false;
    }

    true
}

extern "C" fn gl_present(_user_data: *mut c_void) -> bool {
    false
}

extern "C" fn gl_fbo_callback(_user_data: *mut c_void) -> u32 {
    0
}

extern "C" fn gl_get_proc_address(user_data: *mut c_void, name: *const c_char) -> *mut c_void {
    let engine = user_data.cast::<FlutterEngineState>();
    let compositor = unsafe { (*engine).compositor.as_ref() };

    let name = unsafe { CStr::from_ptr(name) };
    let Ok(name) = name.to_str() else {
        tracing::error!("invalid proc name: {name:?}");
        return ptr::null_mut();
    };

    compositor
        .get_proc_address(name)
        .map(|f| f as *mut c_void)
        .unwrap_or_else(ptr::null_mut)
}

extern "C" fn compositor_create_backing_store(
    config: *const FlutterBackingStoreConfig,
    out: *mut FlutterBackingStore,
    user_data: *mut c_void,
) -> bool {
    let engine = user_data.cast::<FlutterEngineState>();
    let compositor = unsafe { (*engine).compositor.as_ref() };

    let config = unsafe { &*config };
    let backing_store = unsafe { &mut *out };

    assert_eq!(
        config.struct_size,
        mem::size_of::<FlutterBackingStoreConfig>()
    );

    assert_eq!(
        backing_store.struct_size,
        mem::size_of::<FlutterBackingStore>()
    );

    if let Err(e) = compositor.create_backing_store(config, backing_store) {
        tracing::error!("{e:?}");
        return false;
    }

    true
}

extern "C" fn compositor_collect_backing_store(
    backing_store: *const FlutterBackingStore,
    user_data: *mut c_void,
) -> bool {
    let engine = user_data.cast::<FlutterEngineState>();
    let compositor = unsafe { (*engine).compositor.as_ref() };
    let backing_store = unsafe { &*backing_store };

    assert_eq!(
        backing_store.struct_size,
        mem::size_of::<FlutterBackingStore>()
    );

    if let Err(e) = compositor.release_backing_store(backing_store) {
        tracing::error!("{e:?}");
        return false;
    }

    true
}

extern "C" fn compositor_present_view(info: *const FlutterPresentViewInfo) -> bool {
    let info = unsafe { &*info };

    assert_eq!(info.struct_size, mem::size_of::<FlutterPresentViewInfo>());

    let engine = info.user_data.cast::<FlutterEngineState>();
    let compositor = unsafe { (*engine).compositor.as_ref() };

    if info.layers.is_null() {
        tracing::error!("layers is null");
        return false;
    }

    let layers = unsafe {
        std::slice::from_raw_parts(info.layers.cast::<&FlutterLayer>(), info.layers_count)
    };

    if let Err(e) = compositor
        .present_view(info.view_id, layers)
        .wrap_err("Failed to present view")
    {
        tracing::error!("{e:?}");
        return false;
    };

    true
}
