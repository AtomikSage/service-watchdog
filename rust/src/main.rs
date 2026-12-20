#![windows_subsystem = "windows"]
// Service Watchdog (Rust) — мониторинг служб Windows с автоперезапуском.
// Веб-интерфейс: http://localhost:5024
// Закрыли вкладку — процесс сам завершается через ~15 секунд (heartbeat).
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const PORT: u16 = 5024;
static LAST_BEAT: AtomicU64 = AtomicU64::new(0);

#[cfg(windows)]
use std::os::windows::process::CommandExt;
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x08000000;

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
fn touch() { LAST_BEAT.store(now_secs(), Ordering::SeqCst); }

fn ps(script: &str) -> String {
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-Command",
              &format!("[Console]::OutputEncoding=[Text.Encoding]::UTF8; {}", script)]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).to_string(),
        Err(_) => String::new(),
    }
}

fn sc(args: &[&str]) -> String {
    let mut cmd = Command::new("sc");
    cmd.args(args);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    match cmd.output() {
        Ok(o) => String::from_utf8_lossy(&[o.stdout, o.stderr].concat()).to_string(),
        Err(e) => e.to_string(),
    }
}

#[derive(Clone)]
struct Watched { name: String, display: String, status: String }

struct State {
    watching: Vec<Watched>,
    log: Vec<String>,
}

fn watch_file() -> PathBuf {
    let exe_dir = std::env::current_exe().ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."));
    exe_dir.join("watchdog_services.txt")
}

// формат: name \t display
fn load_watch() -> Vec<(String, String)> {
    let data = match std::fs::read_to_string(watch_file()) { Ok(d) => d, Err(_) => return Vec::new() };
    data.lines().filter_map(|l| {
        let p: Vec<&str> = l.splitn(2, '\t').collect();
        if !p.is_empty() && !p[0].is_empty() {
            Some((p[0].to_string(), p.get(1).unwrap_or(&"").to_string()))
        } else { None }
    }).collect()
}

fn save_watch(items: &[(String, String)]) {
    let text: String = items.iter().map(|(a, b)| format!("{}\t{}\n", a, b)).collect();
    let _ = std::fs::write(watch_file(), text);
}

fn log_line(state: &Arc<Mutex<State>>, msg: String) {
    let mut s = state.lock().unwrap();
    let secs = now_secs() % 86400;
    let stamp = format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60);
    s.log.push(format!("[{}] {}", stamp, msg));
    if s.log.len() > 400 { s.log.remove(0); }
}

fn service_status(name: &str) -> String {
    let out = ps(&format!("(Get-Service -Name '{}' -ErrorAction SilentlyContinue).Status", name));
    out.trim().lines().last().unwrap_or("").trim().to_string()
}

fn service_display(name: &str) -> String {
    let out = ps(&format!("(Get-Service -Name '{}' -ErrorAction SilentlyContinue).DisplayName", name));
    out.trim().lines().last().unwrap_or("").trim().to_string()
}

fn search_services(q: &str) -> Vec<(String, String, String)> {
    let q = q.replace('\'', "");
    let out = ps(&format!(
        "Get-Service | Where-Object {{$_.Name -like '*{0}*' -or $_.DisplayName -like '*{0}*'}} | \
         Select-Object -First 30 | ForEach-Object {{ \"$($_.Name)`t$($_.DisplayName)`t$($_.Status)\" }}", q));
    out.lines().filter_map(|l| {
        let p: Vec<&str> = l.splitn(3, '\t').collect();
        if p.len() == 3 && !p[0].trim().is_empty() {
            Some((p[0].trim().into(), p[1].trim().into(), p[2].trim().into()))
        } else { None }
    }).collect()
}

fn service_action(name: &str, action: &str) -> (bool, String) {
    let out = match action {
        "start" => sc(&["start", name]),
        "stop" => sc(&["stop", name]),
        "restart" => {
            sc(&["stop", name]);
            thread::sleep(Duration::from_secs(1));
            sc(&["start", name])
        }
        _ => return (false, "Неизвестное действие".into()),
    };
    let low = out.to_lowercase();
    if low.contains("start_pending") || low.contains("running") || low.contains("stop_pending")
        || low.contains("stopped") || low.contains("1073") == false && low.contains("state") {
        (true, format!("{}: {} — ок", action, name))
    } else if low.contains("access is denied") || low.contains("отказано") {
        (false, "Отказано в доступе — нужны права администратора".into())
    } else {
        (false, format!("sc {}: {}", action, out.trim().chars().take(200).collect::<String>()))
    }
}

fn watchdog_loop(state: Arc<Mutex<State>>) {
    log_line(&state, "Сторожевой поток запущен (проверка каждые 5 сек)".into());
    loop {
        for (name, display) in load_watch() {
            let status = service_status(&name);
            {
                let mut s = state.lock().unwrap();
                if let Some(w) = s.watching.iter_mut().find(|w| w.name == name) {
                    w.status = status.clone();
                }
            }
            if !status.is_empty() && status != "Running" {
                log_line(&state, format!("⚠ {}: статус {} — перезапускаю...", name, status));
                let (ok, msg) = service_action(&name, "start");
                log_line(&state, format!("{} {}", if ok { "✔" } else { "✖" }, msg));
            }
        }
        {
            let mut s = state.lock().unwrap();
            s.watching = load_watch().into_iter().map(|(n, d)| Watched {
                status: s.watching.iter().find(|w| w.name == n)
                    .map(|w| w.status.clone()).unwrap_or_default(),
                name: n, display: d,
            }).collect();
        }
        thread::sleep(Duration::from_secs(5));
    }
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

fn read_request(stream: &mut TcpStream) -> (String, String, Vec<u8>) {
    let mut buf = Vec::new();
    let mut tmp = [0u8; 8192];
    let mut headers_end = None;
    loop {
        match stream.read(&mut tmp) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&tmp[..n]);
                if headers_end.is_none() {
                    if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") { headers_end = Some(pos); }
                }
                if let Some(pos) = headers_end {
                    let head = String::from_utf8_lossy(&buf[..pos]).to_string();
                    let clen: usize = head.lines()
                        .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:")
                            .and_then(|v| v.trim().parse().ok()))
                        .unwrap_or(0);
                    if buf.len() >= pos + 4 + clen {
                        let line = head.lines().next().unwrap_or("").to_string();
                        let mut p = line.split_whitespace();
                        return (p.next().unwrap_or("").into(), p.next().unwrap_or("/").into(),
                                buf[pos + 4..pos + 4 + clen].to_vec());
                    }
                }
            }
            Err(_) => break,
        }
    }
    (String::new(), String::new(), Vec::new())
}

fn send(stream: &mut TcpStream, ctype: &str, body: &[u8]) {
    let head = format!("HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\r\n",
                       ctype, body.len());
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body);
}

fn json_get(body: &[u8], key: &str) -> String {
    let s = String::from_utf8_lossy(body);
    let pat = format!("\"{}\":\"", key);
    if let Some(pos) = s.find(&pat) {
        let rest = &s[pos + pat.len()..];
        if let Some(end) = rest.find('"') { return rest[..end].to_string(); }
    }
    String::new()
}

const HTML: &str = include_str!("index.html");

fn main() {
    touch();
    #[cfg(windows)]
    unsafe {
        extern "system" {
            fn GetConsoleWindow() -> *mut core::ffi::c_void;
            fn ShowWindow(hwnd: *mut core::ffi::c_void, cmd: i32) -> i32;
        }
        let w = GetConsoleWindow();
        if !w.is_null() { ShowWindow(w, 0); }
    }
    thread::spawn(|| {
        thread::sleep(Duration::from_millis(400));
        let _ = Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", &format!("http://localhost:{}", PORT)])
            .spawn();
    });
    thread::spawn(|| loop {
        thread::sleep(Duration::from_secs(3));
        // фоновые вкладки Chrome стучатся реже — даём запас 120 сек
        if now_secs().saturating_sub(LAST_BEAT.load(Ordering::SeqCst)) > 120 {
            std::process::exit(0);
        }
    });

    let state = Arc::new(Mutex::new(State {
        watching: load_watch().into_iter().map(|(n, d)| Watched { name: n, display: d, status: String::new() }).collect(),
        log: vec!["Готов к работе.".into()],
    }));
    {
        let state = Arc::clone(&state);
        thread::spawn(move || watchdog_loop(state));
    }

    let listener = TcpListener::bind(("127.0.0.1", PORT)).expect("bind");
    for stream in listener.incoming() {
        let mut stream = match stream { Ok(s) => s, Err(_) => continue };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
        let state = Arc::clone(&state);
        thread::spawn(move || {
            let (method, path, body) = read_request(&mut stream);
            let path = path.split('?').next().unwrap_or("/").to_string();
            match (method.as_str(), path.as_str()) {
                ("GET", "/") => { touch(); send(&mut stream, "text/html; charset=utf-8", HTML.as_bytes()); }
                ("GET", "/api/heartbeat") => { touch(); send(&mut stream, "application/json", b"{\"ok\":true}"); }
                ("GET", "/api/status") => {
                    let s = state.lock().unwrap();
                    let w: Vec<String> = s.watching.iter().map(|x| format!(
                        "{{\"name\":\"{}\",\"display\":\"{}\",\"status\":\"{}\"}}",
                        esc(&x.name), esc(&x.display), esc(&x.status))).collect();
                    let l: Vec<String> = s.log.iter().map(|x| format!("\"{}\"", esc(x))).collect();
                    send(&mut stream, "application/json; charset=utf-8",
                         format!("{{\"watching\":[{}],\"log\":[{}]}}", w.join(","), l.join(",")).as_bytes());
                }
                ("POST", "/api/search") => {
                    let q = json_get(&body, "q");
                    let svcs: Vec<String> = if q.is_empty() { Vec::new() } else {
                        search_services(&q).iter().map(|(n, d, st)| format!(
                            "{{\"name\":\"{}\",\"display\":\"{}\",\"status\":\"{}\"}}",
                            esc(n), esc(d), esc(st))).collect()
                    };
                    send(&mut stream, "application/json; charset=utf-8",
                         format!("{{\"services\":[{}]}}", svcs.join(",")).as_bytes());
                }
                ("POST", "/api/watch/add") => {
                    let name = json_get(&body, "name");
                    if !name.is_empty() {
                        let mut items = load_watch();
                        if !items.iter().any(|(n, _)| n == &name) {
                            items.push((name.clone(), service_display(&name)));
                            save_watch(&items);
                            log_line(&state, format!("Добавлена под наблюдение: {}", name));
                        }
                        let mut s = state.lock().unwrap();
                        s.watching = items.into_iter().map(|(n, d)| Watched {
                            name: n, display: d, status: String::new() }).collect();
                    }
                    send(&mut stream, "application/json", b"{\"ok\":true}");
                }
                ("POST", "/api/watch/remove") => {
                    let name = json_get(&body, "name");
                    let items: Vec<(String, String)> = load_watch().into_iter()
                        .filter(|(n, _)| n != &name).collect();
                    save_watch(&items);
                    log_line(&state, format!("Снята с наблюдения: {}", name));
                    let mut s = state.lock().unwrap();
                    s.watching = items.into_iter().map(|(n, d)| Watched {
                        name: n, display: d, status: String::new() }).collect();
                    send(&mut stream, "application/json", b"{\"ok\":true}");
                }
                ("POST", "/api/service/action") => {
                    let name = json_get(&body, "name");
                    let action = json_get(&body, "action");
                    let (ok, msg) = service_action(&name, &action);
                    log_line(&state, format!("{} {}", if ok { "✔" } else { "✖" }, msg));
                    send(&mut stream, "application/json; charset=utf-8",
                         format!("{{\"ok\":{},\"message\":\"{}\"}}", ok, esc(&msg)).as_bytes());
                }
                _ => { let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n"); }
            }
        });
    }
}
