use std::io::Read;
use std::net::TcpStream;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex,
};
use tauri::{AppHandle, Emitter, State};

pub struct H264ClientState {
    running: Arc<AtomicBool>,
}

impl Default for H264ClientState {
    fn default() -> Self {
        Self {
            running: Arc::new(AtomicBool::new(false)),
        }
    }
}

#[tauri::command]
pub async fn start_h264_tcp_client(
    app: AppHandle,
    state: State<'_, H264ClientState>,
    host: String,
    port: u16,
) -> Result<bool, String> {
    if state.running.load(Ordering::Relaxed) {
        return Err("已在运行".to_string());
    }

    let running = state.running.clone();
    running.store(true, Ordering::Relaxed);

    std::thread::spawn(move || {
        let addr = format!("{}:{}", host, port);
        eprintln!("[H264Client] 连接: {}", addr);

        let mut stream = match TcpStream::connect(&addr) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("[H264Client] 连接失败: {}", e);
                let _ = app.emit("h264-client-error", serde_json::json!({"message": format!("连接失败: {}", e)}));
                running.store(false, Ordering::Relaxed);
                return;
            }
        };

        let _ = stream.set_nodelay(true);
        eprintln!("[H264Client] 已连接");
        let _ = app.emit("h264-client-connected", serde_json::json!({"host": host, "port": port}));

        let mut frame_count = 0u32;

        while running.load(Ordering::Relaxed) {
            let total_len = match read_le32(&mut stream) {
                Some(v) => v,
                None => break,
            };
            if total_len <= 8 {
                break;
            }
            let json_len = match read_le32(&mut stream) {
                Some(v) => v,
                None => break,
            };
            if json_len > total_len - 8 {
                break;
            }

            let mut json_buf = vec![0u8; json_len as usize];
            if !read_exact(&mut stream, &mut json_buf) {
                break;
            }
            let data_len = (total_len - 8 - json_len) as usize;
            let mut data = vec![0u8; data_len];
            if data_len > 0 && !read_exact(&mut stream, &mut data) {
                break;
            }

            let json_str = String::from_utf8_lossy(&json_buf);
            let cmd = serde_json::from_str::<serde_json::Value>(&json_str)
                .ok()
                .and_then(|v| v.get("cmd").and_then(|c| c.as_str()).map(|s| s.to_string()))
                .unwrap_or_default();

            match cmd.as_str() {
                "media-start" => {
                    eprintln!("[H264Client] media-start");
                    let _ = app.emit("h264-client-start", serde_json::json!({"frameRate": 15}));
                }
                "video-data" => {
                    if !data.is_empty() {
                        let _ = app.emit("h264-video-data", serde_json::json!({
                            "data": data,
                            "size": data.len()
                        }));
                        frame_count += 1;
                        if frame_count == 1 {
                            eprintln!("[H264Client] 首帧: {} bytes", data.len());
                            let _ = app.emit("h264-client-first-frame", serde_json::json!({}));
                        } else if frame_count % 30 == 0 {
                            eprintln!("[H264Client] 已接收 {} 帧 (最近一帧 {} bytes)", frame_count, data.len());
                        }
                    }
                }
                "media-stop" => {
                    eprintln!("[H264Client] media-stop, 共 {} 帧", frame_count);
                    break;
                }
                _ => {}
            }
        }

        running.store(false, Ordering::Relaxed);
        let _ = app.emit("h264-client-disconnected", serde_json::json!({}));
        eprintln!("[H264Client] 已断开");
    });

    Ok(true)
}

#[tauri::command]
pub async fn stop_h264_tcp_client(state: State<'_, H264ClientState>) -> Result<bool, String> {
    state.running.store(false, Ordering::Relaxed);
    Ok(true)
}

fn read_le32(stream: &mut TcpStream) -> Option<u32> {
    let mut buf = [0u8; 4];
    if !read_exact(stream, &mut buf) {
        return None;
    }
    Some(u32::from_le_bytes(buf))
}

fn read_exact(stream: &mut TcpStream, buf: &mut [u8]) -> bool {
    let mut off = 0;
    while off < buf.len() {
        match stream.read(&mut buf[off..]) {
            Ok(0) => return false,
            Ok(n) => off += n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return false,
        }
    }
    true
}
