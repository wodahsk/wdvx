//! NativeActivity entry point and calls into Android's document picker.

use crate::library::Result;
use eframe::egui;
use jni::{
    JNIEnv, JavaVM,
    objects::{GlobalRef, JObject, JObjectArray, JString, JValue},
};
use std::{
    ffi::CString,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, OnceLock, mpsc},
    thread::{self, JoinHandle},
    time::Duration,
};
use winit::platform::android::activity::AndroidApp;

static FFMPEG: OnceLock<PathBuf> = OnceLock::new();
static ACTIVITY: Mutex<Option<Arc<Activity>>> = Mutex::new(None);

struct Activity {
    vm: JavaVM,
    object: GlobalRef,
}

#[link(name = "log")]
unsafe extern "C" {
    fn __android_log_write(
        level: i32,
        tag: *const std::ffi::c_char,
        text: *const std::ffi::c_char,
    ) -> i32;
}

pub fn report(error: impl std::fmt::Display) {
    if let Ok(text) = CString::new(error.to_string()) {
        // SAFETY: both pointers refer to live, NUL-terminated strings.
        unsafe { __android_log_write(6, c"wdvx".as_ptr(), text.as_ptr()) };
    }
}

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    std::panic::set_hook(Box::new(|info| report(info)));
    if let Err(error) = run(app) {
        report(error);
    }
    ACTIVITY.lock().unwrap().take();
}

fn run(app: AndroidApp) -> Result<()> {
    // SAFETY: android-activity's pointers are valid for the duration of android_main.
    let vm = unsafe { JavaVM::from_raw(app.vm_as_ptr().cast()) }?;
    let object = unsafe { JObject::from_raw(app.activity_as_ptr().cast()) };
    let object = vm.attach_current_thread()?.new_global_ref(object)?;
    *ACTIVITY.lock().unwrap() = Some(Arc::new(Activity { vm, object }));
    let files = app
        .internal_data_path()
        .ok_or("Android did not provide a data directory")?;
    let dir = files.join("wdvx-rust");
    std::fs::create_dir_all(&dir)?;
    let cache = activity(|env, activity| {
        let cache = env
            .call_method(activity, "cachePath", "()Ljava/lang/String;", &[])?
            .l()?;
        text(env, cache)
    })?;
    let _ = tempfile::env::override_temp_dir(Path::new(&cache));
    let ffmpeg = activity(|env, activity| {
        let path = env
            .call_method(activity, "ffmpegPath", "()Ljava/lang/String;", &[])?
            .l()?;
        text(env, path)
    })?;
    let _ = FFMPEG.set(ffmpeg.into());
    eframe::run_native(
        if cfg!(feature = "complete") {
            "wdvx"
        } else {
            "wdvx Lite"
        },
        eframe::NativeOptions {
            android_app: Some(app),
            ..Default::default()
        },
        Box::new(move |context| {
            Ok(Box::new(Screen::new(crate::ui::App::new(
                context,
                dir,
                Vec::new(),
            ))))
        }),
    )
    .map_err(|error| -> Box<dyn std::error::Error + Send + Sync> { error.to_string().into() })
}

pub fn ffmpeg() -> PathBuf {
    FFMPEG.get().cloned().expect("Android app initialized")
}

struct Screen {
    app: Arc<Mutex<crate::ui::App>>,
    worker: Option<(mpsc::Sender<()>, JoinHandle<()>)>,
    dark_bars: Option<bool>,
}

impl Screen {
    fn new(app: crate::ui::App) -> Self {
        let app = Arc::new(Mutex::new(app));
        let player = app.clone();
        let (stop, stopped) = mpsc::channel();
        // A stopped Android surface cannot run egui frames. Keep advancing the same
        // queue and servicing media controls even when the screen is off.
        let worker = thread::spawn(move || {
            let mut interval = Duration::from_millis(100);
            while stopped.recv_timeout(interval) == Err(mpsc::RecvTimeoutError::Timeout) {
                let mut app = player.lock().unwrap();
                interval = app.tick_background();
            }
        });
        Self {
            app,
            worker: Some((stop, worker)),
            dark_bars: None,
        }
    }
}

impl eframe::App for Screen {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.app.lock().unwrap().update(ctx, frame);
        let dark = ctx.style().visuals.dark_mode;
        if self.dark_bars != Some(dark) {
            let _ = activity(|env, activity| {
                env.call_method(
                    activity,
                    "systemBarTheme",
                    "(Z)V",
                    &[JValue::Bool(dark.into())],
                )?;
                Ok(())
            });
            self.dark_bars = Some(dark);
        }
    }

    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.app.lock().unwrap().clear_color(visuals)
    }

    fn raw_input_hook(&mut self, ctx: &egui::Context, raw: &mut egui::RawInput) {
        input(ctx, raw);
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.stop_worker();
        self.app.lock().unwrap().on_exit(gl);
    }
}

impl Screen {
    fn stop_worker(&mut self) {
        if let Some((stop, worker)) = self.worker.take() {
            let _ = stop.send(());
            let _ = worker.join();
        }
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.stop_worker();
    }
}

pub fn activity<T>(
    call: impl FnOnce(&mut JNIEnv<'_>, &JObject<'_>) -> jni::errors::Result<T>,
) -> Result<T> {
    let activity = ACTIVITY
        .lock()
        .unwrap()
        .clone()
        .ok_or("Android activity closed")?;
    let mut env = activity.vm.attach_current_thread()?;
    env.with_local_frame(24, |env| match call(env, activity.object.as_obj()) {
        Ok(result) => Ok(result),
        Err(error) if env.exception_check()? => {
            let thrown = env.exception_occurred()?;
            env.exception_clear()?;
            let message = env
                .call_method(thrown, "toString", "()Ljava/lang/String;", &[])?
                .l()?;
            Err(text(env, message)
                .unwrap_or_else(|_| error.to_string())
                .into())
        }
        Err(error) => Err(error.into()),
    })
}

pub fn text(env: &mut JNIEnv<'_>, value: JObject<'_>) -> jni::errors::Result<String> {
    let value = JString::from(value);
    Ok(env.get_string(&value)?.into())
}

pub fn choose(
    kind: i32,
    extensions: &[&str],
    source: Option<&Path>,
) -> Result<Option<Vec<PathBuf>>> {
    let source = source
        .map(|path| path.to_string_lossy())
        .unwrap_or_default();
    activity(|env, activity| {
        let extensions = env.new_string(extensions.join(","))?;
        let source = env.new_string(source)?;
        let picked = env
            .call_method(
                activity,
                "choose",
                "(ILjava/lang/String;Ljava/lang/String;)[Ljava/lang/String;",
                &[
                    JValue::Int(kind),
                    JValue::Object(&extensions),
                    JValue::Object(&source),
                ],
            )?
            .l()?;
        if picked.is_null() {
            return Ok(None);
        }
        let picked = JObjectArray::from(picked);
        let mut paths = Vec::new();
        for index in 0..env.get_array_length(&picked)? {
            let path = JString::from(env.get_object_array_element(&picked, index)?);
            let value: String = env.get_string(&path)?.into();
            env.delete_local_ref(path)?;
            paths.push(PathBuf::from(value));
        }
        Ok(Some(paths))
    })
}

pub fn refresh(folder: &Path) -> Result<()> {
    activity(|env, activity| {
        let folder = env.new_string(folder.to_string_lossy())?;
        env.call_method(
            activity,
            "refreshFolder",
            "(Ljava/lang/String;)V",
            &[JValue::Object(&folder)],
        )?;
        Ok(())
    })
}

pub fn export_folder(folder: &Path, file: &Path) -> Result<()> {
    activity(|env, activity| {
        let folder = env.new_string(folder.to_string_lossy())?;
        let file = env.new_string(file.to_string_lossy())?;
        env.call_method(
            activity,
            "exportToFolder",
            "(Ljava/lang/String;Ljava/lang/String;)V",
            &[JValue::Object(&folder), JValue::Object(&file)],
        )?;
        Ok(())
    })
}

pub fn input(ctx: &egui::Context, raw: &mut egui::RawInput) {
    if let Ok(values) = activity(|env, activity| {
        let array = env
            .call_method(activity, "screenInsets", "()[I", &[])?
            .l()?;
        let mut values = [0; 5];
        env.get_int_array_region(&jni::objects::JIntArray::from(array), 0, &mut values)?;
        Ok(values)
    }) {
        let [left, top, right, bottom, dark] = values;
        let scale = raw.viewport().native_pixels_per_point.unwrap_or(1.0) * ctx.zoom_factor();
        raw.safe_area_insets = Some(egui::SafeAreaInsets(egui::epaint::MarginF32 {
            left: left as f32 / scale,
            right: right as f32 / scale,
            top: top as f32 / scale,
            bottom: bottom as f32 / scale,
        }));
        raw.system_theme = Some(if dark != 0 {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        });
    }
}

pub fn take_back() -> bool {
    activity(|env, activity| env.call_method(activity, "takeBack", "()Z", &[])?.z())
        .unwrap_or(false)
}

pub fn background_app() {
    let _ = activity(|env, activity| {
        env.call_method(activity, "backgroundApp", "()V", &[])?;
        Ok(())
    });
}
