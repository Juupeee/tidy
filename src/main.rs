mod api;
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
use tao::event::{Event, StartCause, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::window::WindowBuilder;
use wry::WebViewBuilder;

#[cfg(target_os = "macos")]
use tao::platform::macos::WindowBuilderExtMacOS;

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
            *control_flow = ControlFlow::WaitUntil(Instant::now() + Duration::from_millis(500));
        } else {
            *control_flow = ControlFlow::Wait;
        }
        match event {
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
                while let Ok(menu) = tray_icon::menu::MenuEvent::receiver().try_recv() {
                    match tray.as_ref().and_then(|_| tray::Tray::action(&menu)) {
                        Some(tray::Action::Open) => {
                            window.set_visible(true);
                            window.set_focus();
                        }
                        Some(tray::Action::Scan) => {
                            window.set_visible(true);
                            window.set_focus();
                            let _ = webview.evaluate_script(
                                "window.__tidyView && window.__tidyView('cleanup')",
                            );
                        }
                        Some(tray::Action::Update) => {
                            window.set_visible(true);
                            window.set_focus();
                            let _ = webview
                                .evaluate_script("window.__tidyUpdate && window.__tidyUpdate()");
                        }
                        Some(tray::Action::Quit) => std::process::exit(0),
                        None => {}
                    }
                }
                if let Some(tray) = tray.as_mut() {
                    if last_tick.elapsed() >= Duration::from_secs(1) {
                        tray.tick();
                        last_tick = Instant::now();
                    }
                }
            }
            Event::NewEvents(StartCause::Init) => {
                if let Some(tray) = tray.as_mut() {
                    tray.tick();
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
                    if on && tray.is_none() {
                        match tray::Tray::new() {
                            Ok(mut created) => {
                                created.tick();
                                tray = Some(created);
                            }
                            Err(error) => eprintln!("tray: {error}"),
                        }
                    } else if !on {
                        tray = None;
                    }
                    let payload = json!({"ok": true, "data": {}});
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
