#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use std::fs;
use std::io;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use tauri::{Builder, Manager, State};
use url::Url;
use uuid::Uuid;

mod upload_service;
use upload_service::UploadService;

struct ProcessEntry {
    name: String,
    child: Child,
}

struct AppState {
    processes: Mutex<Vec<ProcessEntry>>,
    hook_url: Mutex<Option<String>>,
    errors: Mutex<Vec<String>>,
}

impl AppState {
    fn new() -> Self {
        Self {
            processes: Mutex::new(Vec::new()),
            hook_url: Mutex::new(None),
            errors: Mutex::new(Vec::new()),
        }
    }

    fn spawn_process(&self, name: &str, program: PathBuf, args: &[&str]) -> io::Result<()> {
        let current_dir = std::env::current_dir()?;
        let child = Command::new(program)
            .args(args)
            .current_dir(current_dir)
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()?;

        let mut guard = self.processes.lock().unwrap();
        guard.push(ProcessEntry {
            name: name.to_string(),
            child,
        });
        Ok(())
    }

    fn statuses(&self) -> Vec<ProcessStatus> {
        let mut guard = self.processes.lock().unwrap();
        guard
            .iter_mut()
            .map(|entry| {
                let exit_status = entry.child.try_wait().ok().flatten();
                let running = exit_status.is_none();
                ProcessStatus {
                    name: entry.name.clone(),
                    running,
                    exit_code: exit_status.and_then(|status| status.code()),
                }
            })
            .collect()
    }

    fn record_error(&self, message: String) {
        let mut guard = self.errors.lock().unwrap();
        guard.push(message);
    }

    fn collect_errors(&self) -> Option<String> {
        let guard = self.errors.lock().unwrap();
        if guard.is_empty() {
            None
        } else {
            Some(guard.join("\n"))
        }
    }
}

#[derive(Serialize)]
struct ProcessStatus {
    name: String,
    running: bool,
    exit_code: Option<i32>,
}

#[derive(Serialize)]
struct StatusResponse {
    hook_url: Option<String>,
    processes: Vec<ProcessStatus>,
    errors: Option<String>,
}

#[tauri::command]
fn get_status(state: State<'_, AppState>) -> StatusResponse {
    let hook_url = state.hook_url.lock().unwrap().clone();
    StatusResponse {
        hook_url,
        processes: state.statuses(),
        errors: state.collect_errors(),
    }
}

fn ensure_hook_token() -> Result<Url, String> {
    let current_dir = std::env::current_dir().map_err(|err| err.to_string())?;
    let bot_ini = current_dir.join("bot.ini");
    let content = fs::read_to_string(&bot_ini).map_err(|err| err.to_string())?;
    let mut lines: Vec<String> = content
        .lines()
        .map(|line| line.trim_end_matches('\r').to_string())
        .collect();
    let hook_index = lines
        .iter()
        .position(|line| line.trim_start().starts_with("hook="))
        .ok_or_else(|| "bot.ini 缺少 hook 配置".to_string())?;

    let hook_value = lines[hook_index]
        .splitn(2, '=')
        .nth(1)
        .map(|value| value.trim())
        .unwrap_or_default();

    let mut url = Url::parse(hook_value).map_err(|err| format!("hook 地址解析失败: {err}"))?;

    if url.query_pairs().any(|(key, _)| key == "token") {
        return Ok(url);
    }

    let token = Uuid::new_v4().to_string();
    url.query_pairs_mut().append_pair("token", &token);
    lines[hook_index] = format!("hook={}", url.as_str());
    fs::write(&bot_ini, lines.join("\n")).map_err(|err| err.to_string())?;
    Ok(url)
}

fn start_services(state: &AppState) -> Result<(), String> {
    let hook_url = ensure_hook_token()?;
    let hook_string = hook_url.clone().to_string();
    *state.hook_url.lock().unwrap() = Some(hook_string);
    let current_dir = std::env::current_dir().map_err(|err| err.to_string())?;
    let qwbot = current_dir.join("qwbot.exe");
    state
        .spawn_process("企微挂机", qwbot, &[])
        .map_err(|err| err.to_string())?;
    UploadService::start(hook_url);
    Ok(())
}

fn main() {
    Builder::default()
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![get_status])
        .setup(|app| {
            let state = app.state::<AppState>();
            if let Err(err) = start_services(state.inner()) {
                state.record_error(err);
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run tauri app");
}
