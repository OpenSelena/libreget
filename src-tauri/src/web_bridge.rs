//! Private, newline-delimited IPC between the HTTP server and the packaged
//! relay webview. The browser never connects directly to Tauri.
use std::io;
use tauri::{State, WebviewWindow};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::unix::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::UnixStream;
use tokio::sync::Mutex;

pub struct Relay {
    reader: Mutex<BufReader<OwnedReadHalf>>,
    writer: Mutex<OwnedWriteHalf>,
}

impl Relay {
    pub async fn connect() -> io::Result<Self> {
        let socket = UnixStream::connect("/tmp/xdg/libreget.sock").await?;
        Ok(Self::new(socket))
    }

    fn new(socket: UnixStream) -> Self {
        let (reader, writer) = socket.into_split();
        Self {
            reader: Mutex::new(BufReader::new(reader)),
            writer: Mutex::new(writer),
        }
    }

    async fn receive(&self) -> io::Result<String> {
        // Account for framing and the server's request ID on top of the
        // 8 MiB HTTP body limit. Never dispatch a partial message.
        let mut line = String::new();
        let mut reader = self.reader.lock().await;
        (&mut *reader)
            .take(9 * 1024 * 1024)
            .read_line(&mut line)
            .await?;
        if !line.ends_with('\n') {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "incomplete relay request",
            ));
        }
        Ok(line)
    }

    async fn send(&self, mut packet: String) -> io::Result<()> {
        if packet.contains('\n') {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "invalid relay message",
            ));
        }
        packet.push('\n');
        self.writer.lock().await.write_all(packet.as_bytes()).await
    }
}

#[tauri::command]
pub async fn browser_queue_snapshot(
    window: WebviewWindow,
    state: State<'_, crate::AppState>,
) -> Result<Vec<crate::core::queue::QueueItemInfo>, String> {
    if window.label() != "main" {
        return Err("denied".into());
    }
    Ok(state.download_queue.lock().await.get_state())
}

#[tauri::command]
pub async fn receive_browser_call(
    window: WebviewWindow,
    relay: State<'_, Relay>,
) -> Result<String, String> {
    if window.label() != "main" {
        return Err("denied".into());
    }
    relay.receive().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn send_browser_message(
    window: WebviewWindow,
    relay: State<'_, Relay>,
    packet: String,
) -> Result<(), String> {
    if window.label() != "main" {
        return Err("denied".into());
    }
    relay.send(packet).await.map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn relay_keeps_message_boundaries_in_both_directions() {
        let (socket, mut server) = UnixStream::pair().unwrap();
        let relay = Relay::new(socket);
        server.write_all(b"1\n2\n3").await.unwrap();
        server.shutdown().await.unwrap();
        assert_eq!(relay.receive().await.unwrap(), "1\n");
        assert_eq!(relay.receive().await.unwrap(), "2\n");
        assert_eq!(
            relay.receive().await.unwrap_err().kind(),
            io::ErrorKind::UnexpectedEof
        );
        assert!(relay.send("1\n2".into()).await.is_err());
        relay.send("2".into()).await.unwrap();
        relay.send("1".into()).await.unwrap();
        let mut replies = [0; 4];
        server.read_exact(&mut replies).await.unwrap();
        assert_eq!(&replies, b"2\n1\n");
    }
}
