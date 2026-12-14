mod api;
mod brew;
mod cli;
mod helper;
mod metrics;
mod perf;
mod protect;
mod scan;
mod tray;
mod update;
mod util;

use serde_json::{json, Value};
use std::borrow::Cow;
use std::thread;
use std::time::{Duration, Instant};
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

#[cfg(target_os = "macos")]
use tao::platform::macos::{WindowBuilderExtMacOS, WindowExtMacOS};

const INDEX: &str = include_str!("../ui/index.html");
const STYLE: &str = include_str!("../ui/style.css");
const APP: &str = include_str!("../ui/app.js");

enum UserEvent {
    Ipc(String),
    Run(String),
}

fn serve(request: http::Request<Vec<u8>>) -> http::Response<Cow<'static, [u8]>> {
    let path = request.uri().path();
    let (body, mime) = match path {
        "/" | "/index.html" => (INDEX, "text/html; charset=utf-8"),
        "/style.css" => (STYLE, "text/css; charset=utf-8"),
        "/app.js" => (APP, "text/javascript; charset=utf-8"),
        _ => ("not found", "text/plain; charset=utf-8"),
    };
    http::Response::builder()
        .header("Content-Type", mime)
        .header("Cache-Control", "no-store")
        .body(Cow::Borrowed(body.as_bytes()))
        .unwrap()
}

fn gui_lock(path: &std::path::Path) -> std::io::Result<Option<std::fs::File>> {
    let file = std::fs::File::options()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(err)) => Err(err),
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    if argv.len() > 1 {
        // A JSON argument means the internal command form the window uses.
        let json_form = argv.get(2).map(|s| s.starts_with('{')).unwrap_or(false);
        if !json_form {
            if let Some(code) = cli::run(&argv[1..]) {
                std::process::exit(code);
            }
        }
        let args: Value = argv
            .get(2)
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or(Value::Null);
        match api::dispatch(&argv[1], &args, &|_| {}) {
            Ok(v) => println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default()),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1);
            }
        }
        return;
    }

    // Keep the descriptor open for the GUI lifetime. The OS unlocks it even on a crash.
    let _lock = match gui_lock(&util::support_dir().join("gui.lock")) {
        Ok(Some(lock)) => lock,
        Ok(None) => {
            unsafe { tidy_request_reopen() };
            return;
        }
        Err(err) => {
            eprintln!("Could not lock Tidy's application folder: {err}");
            std::process::exit(1);
        }
    };
    unsafe extern "C" {
        fn tidy_request_reopen();
        fn tidy_listen_reopen(window: *mut std::ffi::c_void);
        fn tidy_show_window(window: *mut std::ffi::c_void);
    }
    let mut builder = EventLoopBuilder::<UserEvent>::with_user_event();
    let event_loop = builder.build();
    let proxy = event_loop.create_proxy();

    let want_tray = api::settings()["menu_bar"].as_bool().unwrap_or(false)
        || std::env::var("TIDY_TRAY").is_ok();
    let mut tray = if want_tray {
        match tray::Tray::new() {
            Ok(tray) => Some(tray),
            Err(error) => {
                eprintln!("tray: {error}");
                None
            }
        }
    } else {
        None
    };

    let mut window_builder = WindowBuilder::new()
        .with_title("Tidy")
        .with_inner_size(LogicalSize::new(1180.0, 800.0))
        .with_min_inner_size(LogicalSize::new(1000.0, 680.0));
    #[cfg(target_os = "macos")]
    {
        window_builder = window_builder
            .with_titlebar_transparent(true)
            .with_title_hidden(true)
            .with_fullsize_content_view(true);
    }
    let window = window_builder.build(&event_loop).unwrap();
    unsafe { tidy_listen_reopen(window.ns_window()) };
    let start_view = std::env::var("TIDY_VIEW").unwrap_or_default();
    let url = if start_view.is_empty() {
        "tidy://localhost/".to_string()
    } else {
        format!("tidy://localhost/?view={start_view}")
    };

    let ipc_proxy = proxy.clone();
    let webview = WebViewBuilder::new()
        .with_custom_protocol("tidy".into(), |_id, request| serve(request))
        .with_initialization_script(
            "window.addEventListener('error', function (e) {
               window.ipc && window.ipc.postMessage(JSON.stringify({id:0,cmd:'jsError',args:{msg:String(e.message)+' @'+e.filename+':'+e.lineno}}));
             });
             window.addEventListener('unhandledrejection', function (e) {
               window.ipc && window.ipc.postMessage(JSON.stringify({id:0,cmd:'jsError',args:{msg:'promise: '+String(e.reason)}}));
             });",
        )
        .with_ipc_handler(move |request| {
            let _ = ipc_proxy.send_event(UserEvent::Ipc(request.body().to_string()));
        })
        .with_url(&url)
        .with_devtools(cfg!(debug_assertions))
        .build(&window)
        .unwrap();

    let mut last_tick = Instant::now();
    event_loop.run(move |event, _, control_flow| {
        if tray.is_some() {
            *control_flow = ControlFlow::WaitUntil(last_tick + Duration::from_secs(1));
        } else {
            *control_flow = ControlFlow::Wait;
        }
        match event {
            Event::Reopen { .. } => unsafe { tidy_show_window(window.ns_window()) },
            Event::WindowEvent {
                event: WindowEvent::CloseRequested,
                ..
            } => {
                if tray.is_some() {
                    window.set_visible(false);
                } else {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::MainEventsCleared => {
                if let Some(tray) = tray.as_mut() {
                    if let Some(action) = tray.action() {
                        let script = match action {
                            tray::Action::Open => None,
                            tray::Action::Scan => Some("window.__tidyScan && window.__tidyScan()"),
                            tray::Action::Update => {
                                Some("window.__tidyUpdate && window.__tidyUpdate()")
                            }
                            tray::Action::Quit => std::process::exit(0),
                        };
                        unsafe { tidy_show_window(window.ns_window()) };
                        if let Some(script) = script {
                            let _ = webview.evaluate_script(script);
                        }
                    }
                    if last_tick.elapsed() >= Duration::from_secs(1) {
                        tray.tick();
                        last_tick = Instant::now();
                    }
                }
            }
            Event::UserEvent(UserEvent::Run(script)) => {
                let _ = webview.evaluate_script(&script);
            }
            Event::UserEvent(UserEvent::Ipc(body)) => {
                let request: Value = match serde_json::from_str(&body) {
                    Ok(v) => v,
                    Err(_) => return,
                };
                let id = request["id"].as_u64().unwrap_or(0);
                let cmd = request["cmd"].as_str().unwrap_or("").to_string();
                if cmd == "jsError" {
                    eprintln!(
                        "JS ERROR: {}",
                        request["args"]["msg"].as_str().unwrap_or("")
                    );
                    return;
                }
                if cmd == "drag" {
                    let _ = window.drag_window();
                    return;
                }
                let args = request["args"].clone();
                if cmd == "tray" {
                    let on = args["on"].as_bool().unwrap_or(false);
                    let mut payload = json!({"ok": true, "data": {}});
                    if on && tray.is_none() {
                        match tray::Tray::new() {
                            Ok(created) => {
                                last_tick = Instant::now();
                                tray = Some(created);
                            }
                            Err(error) => payload = json!({"ok": false, "error": error}),
                        }
                    } else if !on {
                        tray = None;
                    }
                    let _ = webview.evaluate_script(&format!(
                        "window.__ipc && window.__ipc.resolve({id}, {payload});"
                    ));
                    return;
                }
                let proxy = proxy.clone();
                thread::spawn(move || {
                    let emit_proxy = proxy.clone();
                    let emit = move |value: Value| {
                        let script =
                            format!("window.__ipc && window.__ipc.progress({id}, {value});");
                        let _ = emit_proxy.send_event(UserEvent::Run(script));
                    };
                    let payload = match api::dispatch(&cmd, &args, &emit) {
                        Ok(data) => json!({"ok": true, "data": data}),
                        Err(error) => json!({"ok": false, "error": error}),
                    };
                    let script = format!("window.__ipc && window.__ipc.resolve({id}, {payload});");
                    let _ = proxy.send_event(UserEvent::Run(script));
                });
            }
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_one_gui_until_the_first_exits() {
        let path = std::env::temp_dir().join(format!("tidy-gui-{}.lock", std::process::id()));
        let first = super::gui_lock(&path).unwrap().unwrap();
        assert!(super::gui_lock(&path).unwrap().is_none());
        drop(first);
        assert!(super::gui_lock(&path).unwrap().is_some());
        std::fs::remove_file(path).unwrap();
    }
}
