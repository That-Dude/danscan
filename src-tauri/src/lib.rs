pub mod interfaces;
pub mod net;
pub mod ports;
pub mod public_ip;
pub mod scan;
pub mod vendor;

use std::{net::Ipv4Addr, sync::Mutex};

use tauri::{ipc::Channel, State};
use tokio_util::sync::CancellationToken;

use interfaces::InterfaceInfo;
use ports::{PortEvent, PortSelection};
use public_ip::PublicIp;
use scan::{IpRange, ScanEvent};

/// One running job of a kind. Starting another cancels the previous one.
#[derive(Default)]
struct Job(Mutex<CancellationToken>);

impl Job {
    fn start(&self) -> CancellationToken {
        let token = CancellationToken::new();
        let previous = std::mem::replace(&mut *self.0.lock().unwrap(), token.clone());
        previous.cancel();
        token
    }

    fn cancel(&self) {
        self.0.lock().unwrap().cancel();
    }
}

#[derive(Default)]
struct Jobs {
    scan: Job,
    ports: Job,
}

#[tauri::command]
async fn list_interfaces() -> Result<Vec<InterfaceInfo>, String> {
    tokio::task::spawn_blocking(interfaces::list)
        .await
        .map_err(|e| e.to_string())
}

/// Runs until the scan completes or is cancelled. Returns `true` if it completed.
#[tauri::command]
async fn start_scan(
    jobs: State<'_, Jobs>,
    interface: String,
    from: Ipv4Addr,
    to: Ipv4Addr,
    on_event: Channel<ScanEvent>,
) -> Result<bool, String> {
    let range = IpRange::new(from, to)?;
    let token = jobs.scan.start();
    let work = scan::run(&interface, range, move |event| {
        let _ = on_event.send(event);
    });
    match token.run_until_cancelled(work).await {
        Some(result) => result.map(|()| true),
        None => Ok(false),
    }
}

#[tauri::command]
fn stop_scan(jobs: State<'_, Jobs>) {
    jobs.scan.cancel();
}

/// Same contract as [`start_scan`], for the TCP ports of one host.
#[tauri::command]
async fn start_port_scan(
    jobs: State<'_, Jobs>,
    ip: Ipv4Addr,
    selection: PortSelection,
    on_event: Channel<PortEvent>,
) -> Result<bool, String> {
    let token = jobs.ports.start();
    let work = ports::scan(ip, selection, move |event| {
        let _ = on_event.send(event);
    });
    match token.run_until_cancelled(work).await {
        Some(result) => result.map(|()| true),
        None => Ok(false),
    }
}

#[tauri::command]
fn stop_port_scan(jobs: State<'_, Jobs>) {
    jobs.ports.cancel();
}

#[tauri::command]
async fn lookup_public_ip() -> Result<PublicIp, String> {
    public_ip::lookup().await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(Jobs::default())
        .invoke_handler(tauri::generate_handler![
            list_interfaces,
            start_scan,
            stop_scan,
            start_port_scan,
            stop_port_scan,
            lookup_public_ip,
        ])
        .run(tauri::generate_context!())
        .expect("error while running DanScan");
}
