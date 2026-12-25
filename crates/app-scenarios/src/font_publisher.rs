//! A stand-in for the publisher of the font Yori offers a system that has
//! none for Japanese, on this machine. The real one is never contacted: a
//! harness build of the app takes only an address on this machine, and only
//! this font.

use anyhow::{Context as _, Result};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::io::{AsyncBufReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;

/// The app's fixture font: あ, ア, 直, 骨 and 、.
const FONT: &[u8] = include_bytes!("../../app/tests/fixtures/fonts/variable-japanese.ttf");

/// The stand-in, listening until it is dropped. It can't be reached until
/// [`FontPublisher::comes_online`].
pub struct FontPublisher {
    address: String,
    online: Arc<AtomicBool>,
    listening: JoinHandle<()>,
}

impl FontPublisher {
    /// Listen on a free port of this machine's loopback.
    pub async fn starts() -> Result<FontPublisher> {
        let listener = TcpListener::bind("127.0.0.1:0").await.context("the font publisher's port")?;
        let address = format!("http://{}", listener.local_addr()?);
        let online = Arc::new(AtomicBool::new(false));
        let answers = online.clone();
        let listening = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                if answers.load(Ordering::SeqCst) {
                    tokio::spawn(serve(stream));
                }
            }
        });
        Ok(FontPublisher { address, online, listening })
    }

    /// Where it serves the font.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Answer from now on.
    pub fn comes_online(&self) {
        self.online.store(true, Ordering::SeqCst);
    }
}

impl Drop for FontPublisher {
    fn drop(&mut self) {
        self.listening.abort();
    }
}

/// Answer the request on `stream` with the font.
async fn serve(stream: TcpStream) -> Result<()> {
    let mut stream = BufReader::new(stream);
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") && stream.read_line(&mut head).await? > 0 {}
    let answer = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", FONT.len());
    stream.write_all(answer.as_bytes()).await?;
    stream.write_all(FONT).await?;
    stream.flush().await?;
    Ok(())
}
