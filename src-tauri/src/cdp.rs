use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio_tungstenite::{connect_async, tungstenite::Message, MaybeTlsStream, WebSocketStream};

#[derive(Debug, Clone, Copy)]
pub struct EnsureResult {
    pub port: u16,
    pub newly_launched: bool,
}

#[derive(Default)]
pub struct ChromeInstance {
    pub port: u16,
    pub child: Option<Child>,
}

#[derive(Default)]
pub struct ChromeManager {
    pub instances: HashMap<PathBuf, ChromeInstance>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetInfo {
    pub id: String,
    #[serde(rename = "type")]
    pub target_type: String,
    pub title: String,
    pub url: String,
    pub web_socket_debugger_url: Option<String>,
}

impl ChromeManager {
    /// Returns the active CDP port if a Chrome instance for `profile_dir` is already running.
    pub async fn existing_port(&mut self, profile_dir: &Path) -> Option<u16> {
        let key = profile_dir.to_path_buf();
        if let Some(inst) = self.instances.get_mut(&key) {
            if is_cdp_alive(inst.port).await {
                return Some(inst.port);
            }
            if let Some(mut child) = inst.child.take() {
                let _ = child.try_wait();
            }
            self.instances.remove(&key);
        }

        if let Some(port) = read_devtools_active_port(profile_dir) {
            if is_cdp_alive(port).await {
                self.instances.insert(
                    key,
                    ChromeInstance {
                        port,
                        child: None,
                    },
                );
                return Some(port);
            }
        }

        None
    }

    pub fn take_child(&mut self, profile_dir: &Path) -> Option<Child> {
        self.instances
            .get_mut(&profile_dir.to_path_buf())
            .and_then(|inst| inst.child.take())
    }

    /// Ensures a Chrome instance using `profile_dir` is running with CDP enabled.
    /// Reuses an existing instance if reachable to avoid Chrome profile-lock conflicts.
    pub async fn ensure_running(
        &mut self,
        chrome_path: &str,
        profile_dir: &Path,
        initial_url: Option<&str>,
    ) -> Result<EnsureResult, String> {
        if let Some(port) = self.existing_port(profile_dir).await {
            return Ok(EnsureResult {
                port,
                newly_launched: false,
            });
        }

        std::fs::create_dir_all(profile_dir)
            .map_err(|e| format!("전용 Chrome 프로필 폴더 생성 실패: {}", e))?;

        let port = pick_free_port()?;
        let mut cmd = Command::new(chrome_path);
        cmd.arg(format!("--user-data-dir={}", profile_dir.to_string_lossy()))
            .arg(format!("--remote-debugging-port={}", port))
            .arg("--window-size=1440,960")
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--disable-blink-features=AutomationControlled")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        if let Some(url) = initial_url {
            cmd.arg(url);
        }

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("전용 Chrome 실행 실패: {}", e))?;

        for _ in 0..60 {
            if is_cdp_alive(port).await {
                self.instances.insert(
                    profile_dir.to_path_buf(),
                    ChromeInstance {
                        port,
                        child: Some(child),
                    },
                );
                return Ok(EnsureResult {
                    port,
                    newly_launched: true,
                });
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }

        let _ = child.kill();
        let _ = child.wait();
        Err("전용 Chrome 디버깅 포트가 15초 내에 준비되지 않았습니다. 이미 같은 프로필로 열린 Chrome 창이 있다면 닫고 다시 시도해 주세요.".to_string())
    }
}

/// Short-lived headless Chrome used for background checks (e.g. login verification)
/// when no visible dedicated Chrome window is currently open.
pub struct EphemeralChrome {
    pub port: u16,
    child: Child,
}

impl EphemeralChrome {
    pub async fn launch_headless(chrome_path: &str, profile_dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(profile_dir)
            .map_err(|e| format!("전용 Chrome 프로필 폴더 생성 실패: {}", e))?;

        let port = pick_free_port()?;
        let mut cmd = Command::new(chrome_path);
        cmd.arg(format!("--user-data-dir={}", profile_dir.to_string_lossy()))
            .arg(format!("--remote-debugging-port={}", port))
            .arg("--headless=new")
            .arg("--no-first-run")
            .arg("--no-default-browser-check")
            .arg("--disable-blink-features=AutomationControlled")
            .arg("about:blank")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());

        let mut child = cmd
            .spawn()
            .map_err(|e| format!("임시 확인용 Chrome 실행 실패: {}", e))?;

        for _ in 0..60 {
            if is_cdp_alive(port).await {
                return Ok(Self { port, child });
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }

        let _ = child.kill();
        let _ = child.wait();
        Err("임시 확인용 Chrome 디버깅 포트가 준비되지 않았습니다. 전용 Chrome 창이 열려 있다면 닫고 다시 시도해 주세요.".to_string())
    }

    pub async fn close(mut self) {
        if let Ok(client) = reqwest::Client::builder()
            .timeout(Duration::from_millis(1500))
            .build()
        {
            let ver_url = format!("http://127.0.0.1:{}/json/version", self.port);
            if let Ok(resp) = client.get(ver_url).send().await {
                if let Ok(json) = resp.json::<Value>().await {
                    if let Some(ws) = json.get("webSocketDebuggerUrl").and_then(Value::as_str) {
                        if let Ok(mut session) = CdpSession::connect(ws).await {
                            let _ = session.send("Browser.close", json!({})).await;
                        }
                    }
                }
            }
        }

        for _ in 0..30 {
            if let Ok(Some(_)) = self.child.try_wait() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn pick_free_port() -> Result<u16, String> {
    let listener =
        TcpListener::bind("127.0.0.1:0").map_err(|e| format!("디버깅 포트 할당 실패: {}", e))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("포트 확인 실패: {}", e))?
        .port();
    Ok(port)
}

fn read_devtools_active_port(profile_dir: &Path) -> Option<u16> {
    let content = std::fs::read_to_string(profile_dir.join("DevToolsActivePort")).ok()?;
    content.lines().next()?.trim().parse::<u16>().ok()
}

async fn is_cdp_alive(port: u16) -> bool {
    let client = match reqwest::Client::builder()
        .timeout(Duration::from_millis(800))
        .build()
    {
        Ok(c) => c,
        Err(_) => return false,
    };
    let url = format!("http://127.0.0.1:{}/json/version", port);
    matches!(client.get(url).send().await, Ok(r) if r.status().is_success())
}

pub async fn list_targets(port: u16) -> Result<Vec<TargetInfo>, String> {
    let url = format!("http://127.0.0.1:{}/json/list", port);
    reqwest::get(url)
        .await
        .map_err(|e| format!("Chrome 탭 목록 조회 실패: {}", e))?
        .json::<Vec<TargetInfo>>()
        .await
        .map_err(|e| format!("Chrome 탭 JSON 파싱 실패: {}", e))
}

pub async fn get_tab_url(port: u16, target_id: &str) -> Option<String> {
    let targets = list_targets(port).await.ok()?;
    targets
        .into_iter()
        .find(|t| t.id == target_id)
        .map(|t| t.url)
}

pub async fn new_tab(port: u16, target_url: &str) -> Result<TargetInfo, String> {
    let client = reqwest::Client::new();
    let endpoint = format!("http://127.0.0.1:{}/json/new?about:blank", port);
    let resp = client.put(&endpoint).send().await;
    let resp = match resp {
        Ok(r) if r.status().is_success() => r,
        _ => client
            .get(&endpoint)
            .send()
            .await
            .map_err(|e| format!("새 탭 열기 실패: {}", e))?,
    };

    if !resp.status().is_success() {
        return Err(format!("새 탭 열기 실패 (HTTP {})", resp.status()));
    }

    let info = resp
        .json::<TargetInfo>()
        .await
        .map_err(|e| format!("새 탭 응답 파싱 실패: {}", e))?;

    if !target_url.is_empty() && target_url != "about:blank" {
        if let Some(ws_url) = info.web_socket_debugger_url.as_deref() {
            let mut session = CdpSession::connect(ws_url).await?;
            let _ = session.send("Page.enable", json!({})).await;
            session.navigate(target_url).await?;
        }
    }

    Ok(info)
}

pub async fn activate_tab(port: u16, target_id: &str) -> Result<(), String> {
    let url = format!("http://127.0.0.1:{}/json/activate/{}", port, target_id);
    reqwest::get(url)
        .await
        .map_err(|e| format!("탭 활성화 실패: {}", e))?;
    Ok(())
}

pub async fn close_tab(port: u16, target_id: &str) -> Result<(), String> {
    let url = format!("http://127.0.0.1:{}/json/close/{}", port, target_id);
    let _ = reqwest::get(url).await;
    for _ in 0..15 {
        if get_tab_url(port, target_id).await.is_none() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    Ok(())
}

/// Ensures the Chrome browser window owning `target_id` is un-minimized and at least
/// `min_width` x `min_height` so header/publish buttons are never clipped out of viewport.
pub async fn ensure_window_min_size(
    port: u16,
    target_id: &str,
    min_width: i64,
    min_height: i64,
) {
    let Ok(client) = reqwest::Client::builder()
        .timeout(Duration::from_millis(1500))
        .build()
    else {
        return;
    };
    let ver_url = format!("http://127.0.0.1:{}/json/version", port);
    let Ok(resp) = client.get(ver_url).send().await else {
        return;
    };
    let Ok(ver) = resp.json::<Value>().await else {
        return;
    };
    let Some(ws) = ver.get("webSocketDebuggerUrl").and_then(Value::as_str) else {
        return;
    };
    let Ok(mut session) = CdpSession::connect(ws).await else {
        return;
    };
    let Ok(win) = session
        .send("Browser.getWindowForTarget", json!({ "targetId": target_id }))
        .await
    else {
        return;
    };
    let Some(window_id) = win.get("windowId").and_then(Value::as_i64) else {
        return;
    };
    let bounds = win.get("bounds");
    let width = bounds
        .and_then(|b| b.get("width"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let height = bounds
        .and_then(|b| b.get("height"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let state = bounds
        .and_then(|b| b.get("windowState"))
        .and_then(Value::as_str)
        .unwrap_or("normal");

    if state == "minimized"
        || ((state == "normal") && (width < min_width || height < min_height))
    {
        let _ = session
            .send(
                "Browser.setWindowBounds",
                json!({
                    "windowId": window_id,
                    "bounds": {
                        "width": width.max(min_width),
                        "height": height.max(min_height),
                        "windowState": "normal"
                    }
                }),
            )
            .await;
    }
}

pub struct CdpSession {
    ws: WebSocketStream<MaybeTlsStream<TcpStream>>,
    next_id: u64,
}

impl CdpSession {
    pub async fn connect(ws_url: &str) -> Result<Self, String> {
        let (ws, _) = connect_async(ws_url)
            .await
            .map_err(|e| format!("CDP WebSocket 연결 실패: {}", e))?;
        Ok(Self { ws, next_id: 1 })
    }

    pub async fn send(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let payload = json!({
            "id": id,
            "method": method,
            "params": params
        });

        self.ws
            .send(Message::Text(payload.to_string()))
            .await
            .map_err(|e| format!("CDP 명령 전송 실패 ({}): {}", method, e))?;

        let read_loop = async {
            while let Some(msg) = self.ws.next().await {
                let msg = msg.map_err(|e| format!("CDP 수신 오류 ({}): {}", method, e))?;
                let Message::Text(text) = msg else {
                    continue;
                };
                let Ok(val) = serde_json::from_str::<Value>(&text) else {
                    continue;
                };
                if val.get("id").and_then(Value::as_u64) == Some(id) {
                    if let Some(err) = val.get("error") {
                        return Err(format!("CDP 오류 ({}): {}", method, err));
                    }
                    return Ok(val.get("result").cloned().unwrap_or(Value::Null));
                }
            }
            Err(format!("CDP 연결이 종료되었습니다 ({})", method))
        };

        tokio::time::timeout(Duration::from_secs(25), read_loop)
            .await
            .map_err(|_| format!("CDP 응답 시간 초과 ({})", method))?
    }

    pub async fn eval(&mut self, expr: &str, context_id: Option<i64>) -> Result<Value, String> {
        let mut params = json!({
            "expression": expr,
            "awaitPromise": true,
            "returnByValue": true
        });
        if let Some(ctx) = context_id {
            params["contextId"] = json!(ctx);
        }
        let res = self.send("Runtime.evaluate", params).await?;
        if let Some(exc) = res.get("exceptionDetails") {
            return Err(format!("페이지 스크립트 실행 오류: {}", exc));
        }
        Ok(res
            .pointer("/result/value")
            .cloned()
            .unwrap_or(Value::Null))
    }

    pub async fn get_frame_tree(&mut self) -> Result<Value, String> {
        self.send("Page.getFrameTree", json!({})).await
    }

    pub async fn create_isolated_world(&mut self, frame_id: &str) -> Result<i64, String> {
        let res = self
            .send(
                "Page.createIsolatedWorld",
                json!({
                    "frameId": frame_id,
                    "grantUniveralAccess": true
                }),
            )
            .await?;
        res.get("executionContextId")
            .and_then(Value::as_i64)
            .ok_or_else(|| "executionContextId를 얻지 못했습니다.".to_string())
    }

    pub async fn navigate(&mut self, url: &str) -> Result<(), String> {
        self.send("Page.navigate", json!({ "url": url })).await?;
        Ok(())
    }

    pub async fn click_point(&mut self, x: f64, y: f64) -> Result<(), String> {
        self.send(
            "Input.dispatchMouseEvent",
            json!({
                "type": "mouseMoved",
                "x": x,
                "y": y
            }),
        )
        .await?;
        self.send(
            "Input.dispatchMouseEvent",
            json!({
                "type": "mousePressed",
                "x": x,
                "y": y,
                "button": "left",
                "clickCount": 1
            }),
        )
        .await?;
        self.send(
            "Input.dispatchMouseEvent",
            json!({
                "type": "mouseReleased",
                "x": x,
                "y": y,
                "button": "left",
                "clickCount": 1
            }),
        )
        .await?;
        Ok(())
    }

    pub async fn insert_text(&mut self, text: &str) -> Result<(), String> {
        self.send("Input.insertText", json!({ "text": text }))
            .await?;
        Ok(())
    }

    pub async fn dispatch_command(
        &mut self,
        cmd: &str,
        key: &str,
        code: &str,
        vk: i64,
    ) -> Result<(), String> {
        // 4 = Meta (macOS Cmd), 2 = Ctrl (Windows/Linux)
        let modifiers = if cfg!(target_os = "macos") { 4 } else { 2 };
        self.send(
            "Input.dispatchKeyEvent",
            json!({
                "type": "rawKeyDown",
                "modifiers": modifiers,
                "key": key,
                "code": code,
                "windowsVirtualKeyCode": vk,
                "commands": [cmd]
            }),
        )
        .await?;
        self.send(
            "Input.dispatchKeyEvent",
            json!({
                "type": "keyUp",
                "modifiers": modifiers,
                "key": key,
                "code": code,
                "windowsVirtualKeyCode": vk
            }),
        )
        .await?;
        Ok(())
    }

    pub async fn select_all(&mut self) -> Result<(), String> {
        self.dispatch_command("selectAll", "a", "KeyA", 65).await
    }

    pub async fn copy(&mut self) -> Result<(), String> {
        self.dispatch_command("copy", "c", "KeyC", 67).await
    }

    pub async fn paste(&mut self) -> Result<(), String> {
        self.dispatch_command("paste", "v", "KeyV", 86).await
    }

    /// Moves the caret to the very end of the focused editor so Enter/paste never lands mid-sentence.
    pub async fn move_to_document_end(&mut self) -> Result<(), String> {
        if cfg!(target_os = "macos") {
            self.dispatch_command("moveToEndOfDocument", "ArrowDown", "ArrowDown", 40)
                .await
        } else {
            self.dispatch_command("moveToEndOfDocument", "End", "End", 35)
                .await
        }
    }

    pub async fn press_enter(&mut self) -> Result<(), String> {
        self.send(
            "Input.dispatchKeyEvent",
            json!({
                "type": "rawKeyDown",
                "key": "Enter",
                "code": "Enter",
                "windowsVirtualKeyCode": 13,
                "text": "\r"
            }),
        )
        .await?;
        self.send(
            "Input.dispatchKeyEvent",
            json!({
                "type": "keyUp",
                "key": "Enter",
                "code": "Enter",
                "windowsVirtualKeyCode": 13
            }),
        )
        .await?;
        Ok(())
    }

    /// Locates a DOM `<input type="file">` via `selector_js` (an expression returning the Element)
    /// and attaches `files` using Chrome DevTools Protocol `DOM.setFileInputFiles`.
    pub async fn set_file_input_files(
        &mut self,
        selector_js: &str,
        files: &[String],
    ) -> Result<(), String> {
        if files.is_empty() {
            return Err("첨부할 파일 목록이 비어 있습니다.".to_string());
        }
        let _ = self.send("DOM.enable", json!({})).await;
        let _ = self
            .send("DOM.getDocument", json!({ "depth": -1, "pierce": true }))
            .await;

        let eval_res = self
            .send(
                "Runtime.evaluate",
                json!({
                    "expression": selector_js,
                    "returnByValue": false,
                    "awaitPromise": false
                }),
            )
            .await?;
        if let Some(exc) = eval_res.get("exceptionDetails") {
            return Err(format!("파일 입력 요소 조회 스크립트 오류: {}", exc));
        }
        let object_id = eval_res
            .pointer("/result/objectId")
            .and_then(Value::as_str)
            .ok_or_else(|| "파일 업로드 입력 요소(<input type=\"file\">)를 찾지 못했습니다.".to_string())?
            .to_string();

        let node_res = self
            .send("DOM.requestNode", json!({ "objectId": object_id }))
            .await?;
        let node_id = node_res
            .get("nodeId")
            .and_then(Value::as_i64)
            .filter(|&id| id > 0)
            .ok_or_else(|| "파일 업로드 입력 요소의 DOM nodeId를 얻지 못했습니다.".to_string())?;

        self.send(
            "DOM.setFileInputFiles",
            json!({
                "nodeId": node_id,
                "files": files
            }),
        )
        .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "live Chrome CDP test"]
    async fn live_ephemeral_and_manager_login_check_hygiene() {
        let env = crate::env_check::check_environment();
        let chrome_path = env.chrome.path.expect("Chrome must be installed");
        let tmp_prof = std::env::temp_dir().join(format!(
            "bp_cdp_hygiene_{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));

        // 1. Two back-to-back EphemeralChrome headless login checks must succeed with zero leftover process/lock.
        for attempt in 1..=2 {
            let eph = EphemeralChrome::launch_headless(&chrome_path, &tmp_prof)
                .await
                .unwrap_or_else(|e| panic!("ephemeral launch #{} failed: {}", attempt, e));
            let status = crate::platforms::naver::check_naver_login(eph.port)
                .await
                .unwrap_or_else(|e| panic!("check_naver_login #{} failed: {}", attempt, e));
            assert!(
                !status.logged_in,
                "fresh temp profile should not be logged into Naver"
            );
            eph.close().await;
        }

        // 2. ChromeManager open_login_browser + two consecutive check_naver_login calls must leave only 1 page tab.
        struct CleanupGuard {
            child: Option<Child>,
            prof: std::path::PathBuf,
        }
        impl Drop for CleanupGuard {
            fn drop(&mut self) {
                if let Some(mut c) = self.child.take() {
                    let _ = c.kill();
                    let _ = c.wait();
                }
                let _ = std::fs::remove_dir_all(&self.prof);
            }
        }

        let mut mgr = ChromeManager::default();
        assert!(mgr.existing_port(&tmp_prof).await.is_none());
        let ensured = mgr
            .ensure_running(&chrome_path, &tmp_prof, Some("https://example.com"))
            .await
            .expect("ensure_running should launch");
        assert!(ensured.newly_launched);
        let _guard = CleanupGuard {
            child: mgr.take_child(&tmp_prof),
            prof: tmp_prof.clone(),
        };

        for attempt in 1..=2 {
            let status = crate::platforms::naver::check_naver_login(ensured.port)
                .await
                .unwrap_or_else(|e| panic!("reuse check #{} failed: {}", attempt, e));
            assert!(!status.logged_in);
        }

        let page_tabs: Vec<_> = list_targets(ensured.port)
            .await
            .expect("list_targets")
            .into_iter()
            .filter(|t| t.target_type == "page")
            .collect();
        assert_eq!(
            page_tabs.len(),
            1,
            "Expected only 1 tab remaining, got: {:?}",
            page_tabs
        );

        ensure_window_min_size(ensured.port, &page_tabs[0].id, 1440, 960).await;
    }
}
