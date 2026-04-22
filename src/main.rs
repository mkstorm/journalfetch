use axum::response::IntoResponse;
use axum::{
    Json, Router,
    extract::Query,
    response::Html,
    routing::{get, post},
};
use chrono::{DateTime, Local};
//use prometheus::{Encoder, IntCounterVec, Registry, TextEncoder, opts};
use serde::Deserialize;
use serde_json::json;
use std::error::Error;
use systemctl;
use systemd::journal::OpenOptions;

#[derive(Deserialize)]
struct Params {
    services: Option<String>,
}

#[derive(Deserialize)]
struct Input {
    text: String,
}

#[tokio::main]
async fn main() {
    let app = Router::new()
        .route("/api", get(api_params))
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
                    margin: 40px auto;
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
                    padding: 15px;
                    overflow-y: scroll;
                    font-family: monospace;
                    font-size: 14px;
                    white-space: pre-wrap;
                    box-shadow: 0 0 10px rgba(0,0,0,0.5);
                }

                h1 {
                    margin-bottom: 20px;
                }
            </style>
        </head>
        <body>
            <div class="container">
                <h1>Systemd Log Viewer</h1>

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

                <div id="output" class="output">Logs will appear here...</div>
            </div>

            <script>
                async function handleClick() {
                    const input = document.getElementById('inputBox').value;
                    const output = document.getElementById('output');

                    output.textContent = "Loading...";

                    try {
                        const res = await fetch('/process', {
                            method: 'POST',
                            headers: {
                                'Content-Type': 'application/json'
                            },
                            body: JSON.stringify({ text: input })
                        });

                        const data = await res.text();
                        output.textContent = data;

                        // Auto-scroll to bottom
                        output.scrollTop = output.scrollHeight;
                    } catch (err) {
                        output.textContent = "Error: " + err;
                    }
                }
                async function handleClickCont() {
                    const input = document.getElementById('inputBoxCont').value;
                    const output = document.getElementById('output');

                    output.textContent = "Loading...";

                    try {
                        const res = await fetch('/processcont', {
                            method: 'POST',
                            headers: {
                                'Content-Type': 'application/json'
                            },
                            body: JSON.stringify({ text: input })
                        });

                        const data = await res.text();
                        output.textContent = data;

                        // Auto-scroll to bottom
                        output.scrollTop = output.scrollHeight;
                    } catch (err) {
                        output.textContent = "Error: " + err;
                    }
                }
                async function handleClickKern() {
                    const output = document.getElementById('output');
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

async fn process(Json(payload): Json<Input>) -> impl IntoResponse {
    let result = check_logs(payload.text).await.into_response();
    //let result = format!("Server processed: {}", payload.text);

    result
}

async fn processcont(Json(payload): Json<Input>) -> impl IntoResponse {
    let result = check_logs_container(payload.text).await.into_response();
    //let result = format!("Server processed: {}", payload.text);

    result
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

async fn check_logs(service: String) -> impl IntoResponse {
    let mut entry = String::new();
    if service.ends_with(".service") {
        entry = service.clone();
    } else {
        entry = format!("{}.service", service);
    };
    match last_n_logs_for_unit(&entry, 50) {
        Ok(logs) => {
            if logs.is_empty() {
                format!("No logs found for '{}'", service)
            } else {
                logs.join("\n")
            }
        }
        Err(e) => format!("Error fetching logs: {}", e),
    }
}

async fn check_logs_container(name: String) -> impl IntoResponse {
    match last_n_logs_for_cont(&name, 50) {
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
