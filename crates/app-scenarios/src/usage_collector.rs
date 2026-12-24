//! A stand-in for Yori's usage collector, on this machine: it keeps every
//! report sent to it, and answers as the story has it. The real one is
//! never contacted: a harness build of the app takes only an address on
//! this machine.

use anyhow::{Context as _, Result, bail};
use serde_json::Value;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// Where reports are posted.
const PATH: &str = "/v2/report";

/// How the collector answers a report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// It takes it: 204.
    Taken,
    /// It is too busy: 503.
    Refused,
    /// Not until told to answer otherwise.
    Withheld,
}

/// A request as it came.
#[derive(Debug, Clone)]
pub struct Request {
    /// Its request line and headers, in lower case.
    pub head: String,
    /// The report.
    pub report: Value,
}

/// The stand-in, listening until it is dropped.
pub struct UsageCollector {
    address: String,
    heard: Arc<Mutex<Vec<Request>>>,
    answer: watch::Sender<Answer>,
    listening: JoinHandle<()>,
}

impl UsageCollector {
    /// Listen on a free port of this machine's loopback.
    pub async fn starts() -> Result<UsageCollector> {
        let listener = TcpListener::bind("127.0.0.1:0").await.context("the usage collector's port")?;
        let address = format!("http://{}{PATH}", listener.local_addr()?);
        let heard = Arc::new(Mutex::new(Vec::new()));
        let (answer, answers) = watch::channel(Answer::Taken);
        let kept = heard.clone();
        let listening = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                tokio::spawn(serve(stream, kept.clone(), answers.clone()));
            }
        });
        Ok(UsageCollector { address, heard, answer, listening })
    }

    /// Where it takes reports.
    pub fn address(&self) -> &str {
        &self.address
    }

    /// Answer so from now on, a report still waiting for its answer too.
    pub fn answers(&self, answer: Answer) {
        self.answer.send_replace(answer);
    }

    /// Every request so far, in the order they came.
    pub fn requests(&self) -> Vec<Request> {
        self.heard.lock().unwrap().clone()
    }
}

impl Drop for UsageCollector {
    fn drop(&mut self) {
        self.listening.abort();
    }
}

/// Keep the request on `stream` and answer it.
async fn serve(stream: TcpStream, heard: Arc<Mutex<Vec<Request>>>, mut answers: watch::Receiver<Answer>) -> Result<()> {
    let mut stream = BufReader::new(stream);
    let request = read(&mut stream).await?;
    heard.lock().unwrap().push(request);
    let answer = *answers.wait_for(|answer| *answer != Answer::Withheld).await?;
    let status = if answer == Answer::Taken { "204 No Content" } else { "503 Service Unavailable" };
    let reply = format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    stream.write_all(reply.as_bytes()).await?;
    Ok(())
}

async fn read(stream: &mut BufReader<TcpStream>) -> Result<Request> {
    let mut head = String::new();
    while !head.ends_with("\r\n\r\n") {
        if stream.read_line(&mut head).await? == 0 {
            bail!("a request cut short");
        }
    }
    let head = head.to_ascii_lowercase();
    let length = head.lines().find_map(|line| line.strip_prefix("content-length: ")).context("no length")?;
    let mut body = vec![0; length.parse()?];
    stream.read_exact(&mut body).await?;
    Ok(Request { head, report: serde_json::from_slice(&body)? })
}
