use axum::response::IntoResponse;
use axum::{
    Json, Router,
    extract::Query,
    response::Html,
    routing::{get, post},
};
use bollard::Docker;
use bollard::query_parameters::ListContainersOptions;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::error::Error;
use systemctl;
use systemd::journal::OpenOptions;
use tokio::fs::read_to_string;
use tokio::process::Command;

#[derive(Deserialize)]
struct Params {
    services: Option<String>,
}

#[derive(Deserialize)]
struct Input {
    text: String,
}

#[derive(Serialize)]
struct SystemMetrics {
    cpu: f32,
    memory: f32,
    login_ssh: String,
    login_auth: String,
    disk: u8,
    network: String,
    uptime: String,
    io: String,
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/api", get(api_params))
        .route("/api/system", get(api_system))
        .route("/log", get(page))
        .route("/process", post(process))
        .route("/processkern", post(processkern))
        .route("/processcont", post(processcont));

    let listener = tokio::net::TcpListener::bind("0.0.0.0:3000").await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn page() -> Html<&'static str> {
    Html(
        r#"
        <!DOCTYPE html>
        <html>
        <head>
            <title>Log Viewer</title>
            <style>
                body {
                    margin: 0;
                    background-color: #1e1e1e;
                    font-family: sans-serif;
                    color: #ddd;
                }

                .container {
                    max-width: 1500px;
                    margin: 0px auto;
                    padding: 20px;
                }

                .input-row {
                    display: flex;
                    gap: 10px;
                    margin-bottom: 20px;
                }

                .input-wrapper {
                    position: relative;
                    flex: 1;
                    min-width: 250px;
                }

                .input-wrapper input {
                    width: 100%;
                    height: 44px;
                    padding: 0 100px 0 12px; /* space for button */
                    box-sizing: border-box;
                    border-radius: 6px;
                    border: none;
                }

                .inline-btn {
                    position: absolute;
                    top: 4px;
                    right: 4px;
                    height: 36px;
                    padding: 0 12px; /* override big padding */
                    font-size: 14px;
                    border-radius: 4px;
                }

                .input-wrapper input:disabled {
                    background-color: #2a2a2a;   
                    color: #ccc;                
                    opacity: 1;                 
                    cursor: default;
                }

                input {
                    flex: 1;
                    padding: 12px;
                    font-size: 16px;
                    border: none;
                    border-radius: 6px;
                    #max-width: 200px;
                }

                button {
                    padding: 12px 20px;
                    font-size: 16px;
                    background-color: #4CAF50;
                    color: white;
                    border: none;
                    border-radius: 6px;
                    cursor: pointer;
                }

                button:hover {
                    background-color: #45a049;
                }

                .output {
                    width: 100%;
                    height: 800px;
                    background-color: #111;
                    border-radius: 8px;
                    overflow-y: auto;
                    font-family: monospace;
                    font-size: 14px;
                    box-shadow: 0 0 10px rgba(0,0,0,0.5);
                }

                /* sticky status header */
                .status-bar {
                    position: sticky;
                    top: 0;
                    z-index: 10;

                    background: #222;
                    color: #ddd;
                    padding: 10px 12px;
                    border-bottom: 1px solid #333;
                    font-weight: bold;
                }

                /* logs area */
                .logs {
                    margin: 0;
                    padding: 15px;
                    overflow-y: auto;
                    height: 750px;

                }

                .system-info {
                    display: grid;
                    grid-template-columns: 1fr 1fr 1fr 1fr 1fr 1fr 1fr 1fr;
                    gap: 10px;
                    margin-bottom: 20px;
                }

                .info-card {
                    background: #2a2a2a;
                    border-radius: 8px;
                    padding: 10px;
                    border: 1px solid #3a3a3a;
                    box-shadow: 0 2px 6px rgba(0, 0, 0, 0.3);
                }

                .info-card .label {
                    color: #999;
                    font-size: 13px;
                    text-transform: uppercase;
                    letter-spacing: 0.5px;
                    margin-bottom: 8px;
                }

                .info-card .value {
                    color: #fff;
                    font-size: 16px;
                    font-weight: 600;
                }

                /* Optional: stack into one column on smaller screens */
                @media (max-width: 768px) {
                    .system-info {
                        grid-template-columns: 1fr;
                    }
                }

                h1 {
                    margin-bottom: 20px;
                }
            </style>
        </head>
        <body>
            <div class="container">
                <h1>Log Viewer</h1>

                <div class="input-wrapper">
                    <input disabled placeholder="System Metrics" />
                    <button class="inline-btn" onclick="refreshSystemMetrics()">Refresh</button>
                </div>

            <br>

            <div class="system-info"> 
                <div class="info-card">
                    <div class="label">CPU Usage</div>
                    <div id="cpuUsage" class="value">-- %</div>
                </div>

                <div class="info-card">
                    <div class="label">Memory Usage</div>
                    <div id="memUsage" class="value">-- %</div>
                </div>

                <div class="info-card">
                    <div class="label">Disk Usage</div>
                    <div id="diskUsage" class="value">-- %</div>
                </div>

                <div class="info-card">
                    <div class="label">Disk I/O 5m</div>
                    <div id="disk_io" class="value">--</div>
                </div>

                <div class="info-card">
                    <div class="label">Network D/U 5m</div>
                    <div id="networkUsage" class="value">--</div>
                </div>

                <div class="info-card">
                    <div class="label">SSH last 24hr</div>
                    <div id="login_ssh" class="value">--</div>
                </div>

                <div class="info-card">
                    <div class="label">Authelia last 24hr</div>
                    <div id="login_auth" class="value">--</div>
                </div>

                <div class="info-card">
                    <div class="label">Uptime</div>
                    <div id="uptime" class="value">--</div>
                </div>
            </div>

            <div class="input-row">
                <div class="input-wrapper">
                <input disabled placeholder="Kernel Logs" />
                <button class="inline-btn" onclick="handleClickKern()">Fetch</button>
            </div>

                <div class="input-wrapper">
                    <input id="inputBox" type="text" placeholder="Enter Service Name" />
                    <button class="inline-btn" onclick="handleClick()">Fetch</button>
                </div>

                <div class="input-wrapper">
                    <input id="inputBoxCont" type="text" placeholder="Enter Container Name" />
                    <button class="inline-btn" onclick="handleClickCont()">Fetch</button>
                </div>
            </div>

            <div class="output">
                <div id="statusBar" class="status-bar"></div>
                <pre id="logs" class="logs">
Logs Will Appear Here
                </pre>
            </div>
        </div>

            <script>
                document.addEventListener("DOMContentLoaded", () => {
                    refreshSystemMetrics();
                });

                async function handleClick() {
                    const input = document.getElementById('inputBox').value;
                    const statusBar = document.getElementById('statusBar');
                    const logs = document.getElementById('logs');

                    logs.textContent = "Loading...";

                    try {
                        const res = await fetch('/process', {
                            method: 'POST',
                            headers: {
                                'Content-Type': 'application/json'
                            },
                            body: JSON.stringify({ text: input })
                        });

                        const data = await res.json();

                        const service = data.service;
                        const state = data.state;
                        const serviceLogs = data.logs;

                        logs.textContent = serviceLogs;

                        statusBar.textContent =
                            `${service} is running: ${state}`;

                        logs.scrollTop = logs.scrollHeight;

                    } catch (err) {
                           statusBar.textContent = "Error";
                            logs.textContent = String(err);
                    }
                }

                async function refreshSystemMetrics() {
                    try {
                        const res = await fetch("/api/system");

                    if (!res.ok) {
                        throw new Error(`HTTP error! status: ${res.status}`);
                    }

                    const data = await res.json();

                    document.getElementById("cpuUsage").textContent =
                        `${data.cpu.toFixed(1)} %`;
                    document.getElementById("memUsage").textContent =
                        `${data.memory.toFixed(1)} %`;
                    document.getElementById("login_ssh").textContent =
                        data.login_ssh;
                    document.getElementById("login_auth").textContent =
                        data.login_auth;
                    document.getElementById("diskUsage").textContent =
                        `${data.disk} %`;
                    document.getElementById("networkUsage").textContent =
                        data.network;
                    document.getElementById("uptime").textContent =
                        data.uptime;
                    document.getElementById("disk_io").textContent =
                        data.io;

                    } catch (err) {
                        console.error("Failed to fetch system metrics:", err);

                        document.getElementById("cpuUsage").textContent = "ERR";
                        document.getElementById("memUsage").textContent = "ERR";
                        document.getElementById("login_ssh").textContent = "ERR";
                        document.getElementById("diskUsage").textContent = "ERR";
                        document.getElementById("networkUsage").textContent = "ERR";
                        document.getElementById("uptime").textContent = "ERR";
                        document.getElementById("disk_io").textContent = "ERR";
                        document.getElementById("login_auth").textContent = "ERR";
                    }
                }
                async function handleClickCont() {
                    const input = document.getElementById('inputBoxCont').value;
                    const statusBar = document.getElementById('statusBar');
                    const logs = document.getElementById('logs');

                    logs.textContent = "Loading...";

                    try {
                        const res = await fetch('/processcont', {
                            method: 'POST',
                            headers: {
                                'Content-Type': 'application/json'
                            },
                            body: JSON.stringify({ text: input })
                        });

                        const data = await res.json();

                        const service = data.service;
                        const state = data.state;
                        const serviceLogs = data.logs;

                        logs.textContent = serviceLogs;

                        statusBar.textContent =
                            `${service} is running: ${state}`;

                        // Auto-scroll to bottom
                        logs.scrollTop = logs.scrollHeight;
                    } catch (err) {
                           statusBar.textContent = "Error";
                           logs.textContent = String(err);
                    }
                }
                async function handleClickKern() {
                    const output = document.getElementById('logs');
                    const statusBar = document.getElementById('statusBar');

                    statusBar.textContent = "";
                    output.textContent = "Loading...";

                    try {
                        const res = await fetch('/processkern', {
                            method: 'POST',
                        });

                        const data = await res.text();
                        output.textContent = data;

                        // Auto-scroll to bottom
                        output.scrollTop = output.scrollHeight;
                    } catch (err) {
                        output.textContent = "Error: " + err;
                    }
                }
            </script>
        </body>
        </html>
    "#,
    )
}

async fn process(Json(payload): Json<Input>) -> Json<serde_json::Value> {
    let result = check_logs(payload.text).await;
    //println!("{}", serde_json::to_string_pretty(&result).unwrap());
    //let result = format!("Server processed: {}", payload.text);

    Json(result)
}

async fn processcont(Json(payload): Json<Input>) -> Json<serde_json::Value> {
    let result = check_logs_container(payload.text).await;
    //println!("{}", serde_json::to_string_pretty(&result).unwrap());
    //let result = format!("Server processed: {}", payload.text);

    Json(result)
}

async fn processkern() -> impl IntoResponse {
    let result = check_logs_kernel().await.into_response();
    //let result = format!("Server processed: {}", payload.text);

    result
}

async fn api_params(Query(params): Query<Params>) -> Json<serde_json::Value> {
    let systemctl = systemctl::SystemCtl::default();

    if let Some(services) = params.services {
        return check_services(systemctl, services).await;
    }

    Json(serde_json::json!({
        "error": "No valid query parameter provided"
    }))
}

fn split_services(list: String) -> Vec<String> {
    let services: Vec<String> = list.split(',').map(|s| s.to_string()).collect();
    let mut service_list = Vec::new();
    for entry in services {
        if entry.ends_with(".service") {
            service_list.push(entry.clone())
        } else {
            service_list.push(format!("{}.service", entry))
        };
    }
    service_list
}

async fn check_services(
    systemctl: systemctl::SystemCtl,
    service_list: String,
) -> Json<serde_json::Value> {
    let services = split_services(service_list);

    let entries: Vec<_> = services
        .into_iter()
        .map(|entry| {
            let running = systemctl
                .is_active(&entry)
                .map(|s| s.to_string())
                .unwrap_or_else(|_| "false".to_string());

            json!({
                "service": entry,
                "running": running,
            })
        })
        .collect();
    Json(json!(entries))
}

async fn check_logs(service: String) -> serde_json::Value {
    let mut entry = String::new();
    if service.ends_with(".service") {
        entry = service.clone();
    } else {
        entry = format!("{}.service", service);
    };
    let systemctl = systemctl::SystemCtl::default();
    let service_check = check_services(systemctl, entry.clone()).await;
    let json_service = service_check
        .0
        .get(0)
        .and_then(|v| v.get("service"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");

    //println!("{}", json_service);

    let json_state = service_check
        .0
        .get(0)
        .and_then(|v| v.get("running"))
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");

    //println!("{}", json_state);

    match last_n_logs_for_unit(&entry, 50) {
        Ok(logs) => {
            if logs.is_empty() {
                json!({
                    "service": json_service,
                    "state": json_state,
                    "logs": format!("No logs found for '{}'", service),
                })
            } else {
                json!({
                    "service": json_service,
                    "state": json_state,
                    "logs": logs.join("\n"),
                })
            }
        }
        Err(e) => {
            json!({
                "service": json_service,
                "state": json_state,
                "logs": format!("Error fetching logs: {}", e),

            })
        }
    }
}

async fn check_logs_container(name: String) -> serde_json::Value {
    let docker = Docker::connect_with_local_defaults().unwrap();

    let mut filters = HashMap::new();
    filters.insert("name".to_string(), vec![name.clone()]);

    let options = ListContainersOptions {
        all: false, // only running containers
        filters: Some(filters),
        ..Default::default()
    };

    let result: bool = match docker.list_containers(Some(options)).await {
        Ok(containers) => !containers.is_empty(),
        Err(_) => false,
    };

    match last_n_logs_for_cont(&name, 50) {
        Ok(logs) => {
            if logs.is_empty() {
                json!({
                    "service": name,
                    "state": result.to_string(),
                    "logs": format!("No logs found for '{}'", name),
                })
            } else {
                json!({
                    "service": name,
                    "state": result.to_string(),
                    "logs": logs.join("\n"),
                })
            }
        }
        Err(e) => {
            json!({
                "service": name,
                "state": result.to_string(),
                "logs": format!("Error fetching logs: {}", e),
            })
        }
    }
}

pub fn last_n_logs_for_unit(unit: &str, n: usize) -> Result<Vec<String>, Box<dyn Error>> {
    let mut journal = OpenOptions::default()
        .system(true)
        .current_user(true)
        .open()
        .unwrap();

    journal.seek_tail()?;

    journal.match_add("_SYSTEMD_UNIT", unit)?;
    journal.match_or()?;
    journal.match_add("UNIT", unit)?;
    journal.match_or()?;
    journal.match_add("OBJECT_SYSTEMD_UNIT", unit)?;
    journal.match_or()?;
    journal.match_add("SYSLOG_IDENTIFIER", unit)?;

    let mut logs = Vec::new();

    while logs.len() < n {
        match journal.previous_entry()? {
            Some(entry) => {
                if let Some(msg) = entry.get("MESSAGE") {
                    let ts = journal.timestamp()?; // SystemTime
                    let datetime: DateTime<Local> = ts.into();

                    logs.push(format!("{} {}", datetime.format("%Y-%m-%d %H:%M:%S"), msg));
                    //logs.push(msg.to_owned());
                }
            }
            None => break,
        }
    }

    logs.reverse();
    Ok(logs)
}

pub fn last_n_logs_for_cont(unit: &str, n: usize) -> Result<Vec<String>, Box<dyn Error>> {
    let mut journal = OpenOptions::default()
        .system(true)
        .current_user(true)
        .open()
        .unwrap();

    journal.seek_tail()?;

    journal.match_add("CONTAINER_NAME", unit)?;
    journal.match_or()?;
    journal.match_add("SYSLOG_IDENTIFIER", unit)?;
    journal.match_or()?;
    journal.match_add("SYSLOG_IDENTIFIER", unit)?;

    let mut logs = Vec::new();

    while logs.len() < n {
        match journal.previous_entry()? {
            Some(entry) => {
                if let Some(msg) = entry.get("MESSAGE") {
                    let ts = journal.timestamp()?; // SystemTime
                    let datetime: DateTime<Local> = ts.into();

                    logs.push(format!("{} {}", datetime.format("%Y-%m-%d %H:%M:%S"), msg));
                    //logs.push(msg.to_owned());
                }
            }
            None => break,
        }
    }

    logs.reverse();
    Ok(logs)
}

pub fn last_n_kernel_logs(n: usize) -> Result<Vec<String>, Box<dyn Error>> {
    let mut journal = OpenOptions::default().system(true).open()?;

    // Only kernel messages (equivalent to journalctl -k)
    journal.match_add("_TRANSPORT", "kernel")?;

    journal.seek_tail()?;

    let mut logs = Vec::new();

    while logs.len() < n {
        match journal.previous_entry()? {
            Some(entry) => {
                if let Some(msg) = entry.get("MESSAGE") {
                    let ts = journal.timestamp()?; // SystemTime
                    let datetime: DateTime<Local> = ts.into();

                    logs.push(format!("{} {}", datetime.format("%Y-%m-%d %H:%M:%S"), msg));
                }
            }
            None => break,
        }
    }

    logs.reverse();
    Ok(logs)
}

async fn check_logs_kernel() -> impl IntoResponse {
    match last_n_kernel_logs(50) {
        Ok(logs) => {
            if logs.is_empty() {
                format!("No logs found")
            } else {
                logs.join("\n")
            }
        }
        Err(e) => format!("Error fetching logs: {}", e),
    }
}

async fn api_system() -> Json<SystemMetrics> {
    Json(SystemMetrics {
        cpu: get_cpu().await,
        memory: get_memory().await,
        login_ssh: get_login_ssh().await,
        login_auth: get_login_auth().await,
        disk: get_disk().await,
        network: get_network().await,
        io: get_disk_io().await,
        uptime: get_uptime().await,
    })
}

async fn get_uptime() -> String {
    let data = read_to_string("/proc/uptime").await.unwrap();
    let seconds: f64 = data.split_whitespace().next().unwrap().parse().unwrap();

    let mins = (seconds / 60.0) as u64;
    let hours = mins / 60;
    let days = hours / 24;

    format!("{}d {}h {}m", days, hours % 24, mins % 60)
}
async fn get_cpu() -> f32 {
    let stat = read_to_string("/proc/stat").await.unwrap();

    let line = stat.lines().next().unwrap();
    let parts: Vec<f32> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|v| v.parse::<f32>().ok())
        .collect();

    let idle = parts[3];
    let total: f32 = parts.iter().sum();

    let usage = (1.0 - idle / total) * 100.0;
    usage
}
async fn get_memory() -> f32 {
    let meminfo = read_to_string("/proc/meminfo").await.unwrap();

    let mut total = 0.0;
    let mut available = 0.0;

    for line in meminfo.lines() {
        if line.starts_with("MemTotal:") {
            total = line.split_whitespace().nth(1).unwrap().parse().unwrap();
        }
        if line.starts_with("MemAvailable:") {
            available = line.split_whitespace().nth(1).unwrap().parse().unwrap();
        }
    }

    ((total - available) / total) * 100.0
}
async fn get_network() -> String {
    let interface = "wlan0";
    let output = match Command::new("sar").args(["-n", "DEV"]).output().await {
        Ok(o) => o,
        Err(_) => return "Net: n/a".into(),
    };

    let stdout = String::from_utf8_lossy(&output.stdout);

    let mut samples = Vec::new();

    for line in stdout.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();

        if cols.len() < 6 {
            continue;
        }

        // skip headers
        if cols[0] == "IFACE" || cols[0] == "Linux" || cols[0] == "Average:" {
            continue;
        }

        // SAR formats:
        // time AM iface rxpck/s txpck/s rxkB/s txkB/s
        // OR:
        // time iface rxpck/s txpck/s rxkB/s txkB/s

        let iface_index = if cols.len() == 7 { 2 } else { 1 };

        let iface = cols.get(iface_index).unwrap_or(&"");
        if iface != &interface {
            continue;
        }

        let rx_kb = cols
            .get(iface_index + 3)
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0);

        let tx_kb = cols
            .get(iface_index + 4)
            .and_then(|v| v.parse::<f64>().ok())
            .unwrap_or(0.0);

        samples.push((rx_kb, tx_kb));
    }

    if samples.is_empty() {
        return "Net: n/a".into();
    }

    let recent = samples.iter().rev().take(5);

    let mut rx = 0.0;
    let mut tx = 0.0;
    let mut n = 0.0;

    for (r, t) in recent {
        rx += r;
        tx += t;
        n += 1.0;
    }

    format!("Net: ↓ {} ↑ {}", human_rate(rx / n), human_rate(tx / n))
}

fn human_rate(kb_s: f64) -> String {
    if kb_s >= 1024.0 * 1024.0 {
        format!("{:.1}G", kb_s / 1024.0 / 1024.0)
    } else if kb_s >= 1024.0 {
        format!("{:.1}M", kb_s / 1024.0)
    } else {
        format!("{:.0}K", kb_s)
    }
}

async fn get_login_ssh() -> String {
    let output = match Command::new("journalctl")
        .args([
            "--since",
            "24 hours ago",
            "-u",
            "ssh",
            "--no-pager",
            "-o",
            "cat",
        ])
        .output()
        .await
    {
        Ok(o) => o,
        Err(_) => return "SSH: n/a".into(),
    };

    let logs = String::from_utf8_lossy(&output.stdout);

    let accepted = logs
        .lines()
        .filter(|line| line.contains("Accepted"))
        .count();

    let failed = logs
        .lines()
        .filter(|line| line.contains("Failed password"))
        .count();

    format!("SSH: {}✓ {}✗", accepted, failed)
}

async fn get_login_auth() -> String {
    let output = match Command::new("journalctl")
        .args([
            "CONTAINER_NAME=authelia",
            "--since",
            "24 hours ago",
            "--no-pager",
            "-o",
            "cat",
        ])
        .output()
        .await
    {
        Ok(o) => o,
        Err(_) => return "Authelia: n/a".into(),
    };

    let logs = String::from_utf8_lossy(&output.stdout);

    let mut successful = 0;
    let mut failed = 0;

    for line in logs.lines() {
        if line.contains("Successful 1FA authentication") {
            successful += 1;
        } else if line.contains("Unsuccessful 1FA authentication") {
            failed += 1;
        }
    }

    format!("Auth: {}✓ {}✗", successful, failed)
}

async fn get_disk_io() -> String {
    let output = match Command::new("sar").args(["-b"]).output().await {
        Ok(output) => output,
        Err(_) => return "Disk: n/a".into(),
    };

    let stdout = String::from_utf8_lossy(&output.stdout);

    let mut samples: Vec<(f64, f64)> = Vec::new();

    for line in stdout.lines() {
        let cols: Vec<&str> = line.split_whitespace().collect();

        // Typical:
        // 12:00:01 AM 12.34 0.00 4567.89 1234.56 ...
        if cols.len() < 6 {
            continue;
        }

        if cols[0] == "Average:" {
            continue;
        }

        let bread_s = cols[4].parse::<f64>().unwrap_or(0.0);
        let bwrtn_s = cols[5].parse::<f64>().unwrap_or(0.0);

        samples.push((bread_s, bwrtn_s));
    }

    if samples.is_empty() {
        return "Disk: n/a".into();
    }

    let recent = samples.iter().rev().take(5);

    let mut read_sum = 0.0;
    let mut write_sum = 0.0;
    let mut count = 0;

    for (r, w) in recent {
        read_sum += r;
        write_sum += w;
        count += 1;
    }

    let read_avg = read_sum / count as f64;
    let write_avg = write_sum / count as f64;

    // SAR reports blocks/s; Linux block size is typically 512 bytes.
    let read_bps = read_avg * 512.0;
    let write_bps = write_avg * 512.0;

    format!(
        "Disk: ↓ {} ↑ {}",
        human_rate_disk(read_bps),
        human_rate_disk(write_bps)
    )
}

fn human_rate_disk(bytes_per_sec: f64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;

    if bytes_per_sec >= GB {
        format!("{:.1}G", bytes_per_sec / GB)
    } else if bytes_per_sec >= MB {
        format!("{:.1}M", bytes_per_sec / MB)
    } else if bytes_per_sec >= KB {
        format!("{:.1}K", bytes_per_sec / KB)
    } else {
        format!("{:.0}B", bytes_per_sec)
    }
}

async fn get_disk() -> u8 {
    let output = Command::new("df").args(["-h", "/"]).output().await.unwrap();

    let stdout = String::from_utf8_lossy(&output.stdout);
    let line = stdout.lines().nth(1).unwrap();

    let usage_str = line.split_whitespace().nth(4).unwrap(); // "63%"

    usage_str.trim_end_matches('%').parse().unwrap_or(0)
}
