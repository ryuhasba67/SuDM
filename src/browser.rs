//! The browser owns the HTTPS request. Only the selected file crosses the paired bridge.
use crate::manager::{Input, Job, Part, Shared, parse_url, update};
use anyhow::{Result, ensure};
use std::{
    fs::File,
    io::{self, Cursor, Read},
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant},
};
use tiny_http::Request;
use uuid::Uuid;

pub struct Session {
    pub url: String,
    size: u64,
    active: Mutex<Option<Upload>>,
}

struct Upload {
    attempt: String,
    offset: u64,
    tx: mpsc::SyncSender<Packet>,
}
enum Packet {
    Data(Vec<u8>),
    End,
    Failed,
}

pub fn prompt(m: &Shared, body: &str) -> (u16, String) {
    let Ok(mut input) = serde_json::from_str::<Input>(body) else {
        return (400, String::new());
    };
    let Ok(url) = parse_url(&input.url) else {
        return (400, String::new());
    };
    if url.scheme() != "https"
        || url.query().is_some()
        || input.size == 0
        || input.mode != "direct"
        || input.media(&url)
    {
        return (400, String::new());
    }
    let session = Arc::new(Session {
        url: url.to_string(),
        size: input.size,
        active: Mutex::new(None),
    });
    let id = Uuid::new_v4().simple().to_string();
    input.browser = Some(session.clone());
    let mut q = m.lock().unwrap();
    if let Err(e) = q.prompt(vec![input]) {
        return (409, e.to_string());
    }
    // Closing the dialog or removing the job releases the last strong reference.
    q.sessions.retain(|_, s| s.strong_count() > 0);
    q.sessions.insert(id.clone(), Arc::downgrade(&session));
    (202, id)
}

pub fn receive(req: &mut Request, m: &Shared) -> (u16, String) {
    let header = |key: &'static str| {
        req.headers()
            .iter()
            .find(|h| h.field.equiv(key))
            .map(|h| h.value.as_str())
            .unwrap_or("")
    };
    let session = m
        .lock()
        .unwrap()
        .sessions
        .get(header("X-SuDM-Session"))
        .and_then(|s| s.upgrade());
    let Some(session) = session else {
        return (410, String::new());
    };
    if req.url() == "/browser/poll" {
        let active = session.active.lock().unwrap();
        return match active.as_ref() {
            Some(upload) => (200, upload.attempt.clone()),
            None => (202, String::new()),
        };
    }
    let attempt = header("X-SuDM-Attempt").to_owned();
    let offset = header("X-SuDM-Offset").parse::<u64>().ok();
    let packet = match req.url() {
        "/browser/fail" => Packet::Failed,
        "/browser/end" => Packet::End,
        "/browser/data" => {
            let Some(len @ 1..=524288) = req.body_length() else {
                return (400, String::new());
            };
            let mut data = vec![0; len];
            if req.as_reader().read_exact(&mut data).is_err() {
                return (400, String::new());
            }
            Packet::Data(data)
        }
        _ => return (400, String::new()),
    };
    let mut active = session.active.lock().unwrap();
    let Some(upload) = active.as_mut().filter(|u| u.attempt == attempt) else {
        return (410, String::new());
    };
    let length = match &packet {
        Packet::Failed => 0,
        Packet::End if upload.offset == session.size && offset == Some(session.size) => 0,
        Packet::Data(data)
            if offset == Some(upload.offset)
                && data.len() as u64 <= session.size - upload.offset =>
        {
            data.len() as u64
        }
        _ => return (409, String::new()),
    };
    // Never block a bridge thread on a slow disk or a bandwidth limit.
    let code = match upload.tx.try_send(packet) {
        Ok(()) => {
            upload.offset += length;
            200
        }
        Err(mpsc::TrySendError::Full(_)) => 429,
        Err(mpsc::TrySendError::Disconnected(_)) => 410,
    };
    (code, String::new())
}

struct Body<'a> {
    job: &'a Job,
    rx: mpsc::Receiver<Packet>,
    chunk: Cursor<Vec<u8>>,
}

impl Read for Body<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let start = Instant::now();
        loop {
            let n = self.chunk.read(buf)?;
            if n > 0 || buf.is_empty() {
                return Ok(n);
            }
            if self.job.check().is_err() {
                return Err(io::Error::other(tr!("Đã tạm dừng", "Paused")));
            }
            match self.rx.recv_timeout(Duration::from_millis(150)) {
                Ok(Packet::Data(data)) => self.chunk = Cursor::new(data),
                Ok(Packet::End) => return Ok(0),
                Err(mpsc::RecvTimeoutError::Timeout)
                    if start.elapsed() < Duration::from_secs(35) => {}
                _ => {
                    return Err(io::Error::other(tr!(
                        "Mất kết nối hoặc phiên đăng nhập đã hết hạn. Mở trang nguồn và bấm tải lại trong trình duyệt.",
                        "Connection lost or session expired. Open the source page and download again in your browser."
                    )));
                }
            }
        }
    }
}

pub fn download(m: &Shared, j: &Job, session: &Session) -> Result<(PathBuf, String)> {
    let name = j
        .suggested_name
        .clone()
        .unwrap_or(crate::manager::filename(&parse_url(&j.url)?));
    let size = session.size;
    crate::space::check(j, &name, size, 0)?;
    let path = j.work().join("single");
    let out = File::create(&path)?;
    update(m, j, |x| {
        x.set_name(name.clone());
        x.lanes = 1;
        x.parts = vec![Part {
            size,
            ..Default::default()
        }];
        x.resumable = Some(false);
        x.total = size;
        x.bytes = 0;
        x.reset_speed();
    });
    let (tx, rx) = mpsc::sync_channel(2);
    {
        let mut active = session.active.lock().unwrap();
        ensure!(
            active.is_none(),
            tr!("Lượt tải đang chạy", "Download running")
        );
        *active = Some(Upload {
            attempt: Uuid::new_v4().simple().to_string(),
            offset: 0,
            tx,
        });
    }
    let body = Body {
        job: j,
        rx,
        chunk: Cursor::default(),
    };
    let result = crate::direct::copy_body(body, out, Some(size), m, j, 0);
    *session.active.lock().unwrap() = None;
    result?;
    Ok((path, name))
}
