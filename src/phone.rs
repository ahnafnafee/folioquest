#[path = "phone_models.rs"]
mod models;
use crate::Reader;
use models::Catalog;
use rune::{Pixels, Tx};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};

#[derive(Clone, Copy)]
pub enum Control {
    Open,
    ToggleModels,
    Start,
    Reveal,
    Hide,
    Copy,
    Stop,
    Close,
}

pub struct Phone {
    pub open: bool,
    pub allow_models: bool,
    pub session: Option<Session>,
    pub error: Option<String>,
    pub reveal_until: Option<Instant>,
    pub copied: bool,
}

impl Default for Phone {
    fn default() -> Self {
        Self {
            open: false,
            allow_models: true,
            session: None,
            error: None,
            reveal_until: None,
            copied: false,
        }
    }
}

pub struct Session {
    child: Child,
    pub models_enabled: bool,
    cancel: Option<async_channel::Sender<()>>,
    writer: mpsc::Sender<Option<String>>,
    reply: Receiver<Result<Pairing, String>>,
    pub folder: PathBuf,
    pub pairing: Option<Pairing>,
    pub stopping: bool,
}

pub struct Pairing {
    pub address: String,
    link: String,
    pub qr: Pixels,
}

impl Pairing {
    fn parse(line: &str) -> Result<Self, String> {
        let bad = || {
            "Could not connect. Check Python 3.12 or newer, Node.js 24 and your internet connection.".to_string()
        };
        let msg: serde_json::Value = serde_json::from_str(line).map_err(|_| bad())?;
        if let Some(error) = msg["error"].as_str() {
            return Err(error.to_owned());
        }
        let link = msg["link"].as_str().ok_or_else(bad)?;
        let (address, token) = link.split_once('#').ok_or_else(bad)?;
        let (route, host) = address
            .strip_prefix("https://fq-")
            .and_then(|s| s.strip_suffix(".opentunnel.xyz"))
            .and_then(|s| s.split_once('.'))
            .ok_or_else(bad)?;
        if route.len() != 24
            || !route
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
            || !(1..=63).contains(&host.len())
            || host.starts_with('-')
            || host.ends_with('-')
            || !host
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || token.len() != 43
            || !token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
        {
            return Err(bad());
        }
        let code = qrcode::QrCode::new(link.as_bytes()).map_err(|_| bad())?;
        let side = (code.width() + 8) * 8;
        let mut rgba = vec![255; side * side * 4];
        for y in 0..code.width() {
            for x in 0..code.width() {
                if code[(x, y)] == qrcode::Color::Dark {
                    for dy in 0..8 {
                        let start = (((y + 4) * 8 + dy) * side + (x + 4) * 8) * 4;
                        for pixel in rgba[start..start + 32].chunks_exact_mut(4) {
                            pixel[..3].fill(0)
                        }
                    }
                }
            }
        }
        Ok(Self {
            address: address.into(),
            link: link.into(),
            qr: Pixels::from_rgba(side as u32, side as u32, rgba),
        })
    }
}

impl Session {
    fn start(folder: &Path, models: Option<Catalog>) -> Result<Self, String> {
        let dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("Phone Library")))
            .ok_or("Cannot locate Phone Library.")?;
        #[cfg(debug_assertions)]
        let dir = if dir.exists() {
            dir
        } else {
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("bridge")
        };
        Self::launch(folder, &dir, models)
    }
    fn launch(folder: &Path, dir: &Path, models: Option<Catalog>) -> Result<Self, String> {
        if !dir.join("library.py").is_file() || !dir.join("opentunnel.mjs").is_file() {
            return Err("Reinstall the Phone Library files.".into());
        }
        if !folder.is_absolute() || !folder.is_dir() {
            return Err("Choose a valid library folder first.".into());
        }
        let folder_json =
            serde_json::to_value(folder).map_err(|_| "Cannot read the folder name.")?;
        let input = if let Some(menu) = &models {
            serde_json::json!({"folder":folder_json,"providers":menu.public()}).to_string()
        } else {
            folder_json.to_string()
        };
        if input.len() > 1_048_575 {
            return Err("The model list is too large to share.".into());
        }
        let mut command = Command::new("python.exe");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        let mut child = command
            .args(["-I", "-u", "-X", "utf8", "library.py", "--embedded"])
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| "Install Python 3.12 or newer and add python.exe to PATH.")?;
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let mut stdin = child.stdin.take().unwrap();
        let (tx, reply) = mpsc::channel();
        let (writer, queue) = mpsc::channel::<Option<String>>();
        let (cancel, cancelled) = async_channel::bounded(1);
        let session = Self {
            child,
            models_enabled: models.is_some(),
            writer: writer.clone(),
            cancel: Some(cancel),
            reply,
            folder: folder.to_owned(),
            pairing: None,
            stopping: false,
        };
        #[cfg(windows)]
        crate::windows_icon::sharing_tray::bind(Some(writer.clone()));
        // Never block Rune on a large provider menu or a slow phone.
        std::thread::spawn(move || {
            if writeln!(stdin, "{input}").is_err() {
                return;
            }
            while let Ok(Some(line)) = queue.recv() {
                if writeln!(stdin, "{line}").is_err() {
                    break;
                }
            }
        });
        std::thread::spawn(move || {
            let mut line = String::new();
            let _ = Read::by_ref(&mut stdout).take(4096).read_line(&mut line);
            if tx.send(Pairing::parse(&line)).is_err() {
                return;
            }
            if let Some(menu) = models {
                while !cancelled.is_closed() {
                    line.clear();
                    if !matches!(Read::by_ref(&mut stdout).take(2_000_000).read_line(&mut line),Ok(n) if n>0 && line.ends_with('\n'))
                    {
                        break;
                    }
                    let Some(result) = menu.respond(&line, cancelled.clone()) else {
                        break;
                    };
                    if writer.send(Some(result)).is_err() {
                        break;
                    }
                }
                let _ = writer.send(None);
            }
        });
        Ok(session)
    }
    fn stop(&mut self) {
        #[cfg(windows)]
        crate::windows_icon::sharing_tray::bind(None);
        self.stopping = true;
        self.pairing = None;
        // EOF also signals shutdown if the reader exits unexpectedly.
        self.cancel.take();
        let _ = self.writer.send(None);
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.stop();
    }
}

impl Reader {
    pub(crate) fn phone_control(&mut self, control: Control, tx: &mut Tx) {
        use Control::*;
        tx.instant();
        let phone = &mut self.phone;
        match control {
            Open => {
                phone.open = true;
                phone.copied = false;
            }
            Close => {
                phone.open = false;
                phone.allow_models = true;
                phone.reveal_until = None;
                phone.copied = false;
            }
            ToggleModels if phone.session.is_none() => {
                phone.allow_models = !phone.allow_models;
                phone.error = None;
            }
            Start if phone.session.is_none() => {
                phone.error = None;
                phone.copied = false;
                match self
                    .s
                    .library
                    .as_deref()
                    .ok_or_else(|| "Choose a library folder first.".to_string())
                    .and_then(|folder| {
                        let menu = phone
                            .allow_models
                            .then(|| Catalog::configured(&self.s.explainer))
                            .flatten();
                        Session::start(folder, menu)
                    }) {
                    Ok(session) => {
                        phone.session = Some(session);
                        phone.allow_models = true;
                        tx.wake_after(Duration::from_millis(50));
                    }
                    Err(e) => phone.error = Some(e),
                }
            }
            Reveal => phone.reveal_until = Some(Instant::now() + Duration::from_secs(60)),
            Hide => phone.reveal_until = None,
            Copy => {
                if let Some(pair) = phone.session.as_ref().and_then(|s| s.pairing.as_ref()) {
                    tx.copy(&pair.link);
                    phone.copied = true;
                }
            }
            Stop => {
                if let Some(session) = &mut phone.session {
                    session.stop();
                    phone.reveal_until = None;
                    phone.copied = false;
                }
            }
            _ => {}
        }
    }
}

impl Phone {
    pub fn poll(&mut self, tx: &mut Tx) -> bool {
        let Some(session) = &mut self.session else {
            return false;
        };
        let mut changed = false;
        if !session.stopping && session.pairing.is_none() {
            match session.reply.try_recv() {
                Ok(Ok(pair)) => {
                    session.pairing = Some(pair);
                    if self.open {
                        self.reveal_until = Some(Instant::now() + Duration::from_secs(60));
                    }
                    changed = true;
                }
                Ok(Err(error)) => {
                    self.error = Some(error);
                    session.stop();
                    changed = true;
                }
                Err(TryRecvError::Disconnected) => {
                    self.error = Some("Phone library stopped.".into());
                    session.stop();
                    changed = true;
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if self.reveal_until.is_some_and(|t| Instant::now() >= t) {
            self.reveal_until = None;
            changed = true
        }
        if !matches!(session.child.try_wait(), Ok(None)) {
            if !session.stopping && self.error.is_none() {
                self.error = Some("The connection closed. Start sharing again to reconnect.".into())
            }
            self.session = None;
            self.reveal_until = None;
            self.copied = false;
            return true;
        }
        tx.wake_after(Duration::from_millis(if session.pairing.is_some() {
            500
        } else {
            90
        }));
        changed
    }
}

#[test]
fn pairing_requires_a_private_link() {
    let address = "https://fq-0123456789abcdef01234567.example.opentunnel.xyz";
    let code = "a".repeat(43);
    let parse = |link: String| Pairing::parse(&serde_json::json!({"link":link}).to_string());
    assert!(parse(address.to_string()).is_err());
    assert!(parse(format!("{address}.example.org#{code}")).is_err());
    let pair = parse(format!("{address}#{code}")).ok().unwrap();
    assert_eq!(pair.address, address);
    assert_eq!(pair.link, format!("{address}#{code}"));
}

#[test]
#[cfg(windows)]
#[ignore = "Requires Python and Node on PATH. Uses only an isolated loopback server."]
fn inline_pairing_lifecycle() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    std::fs::write(
        root.join("library.py"),
        include_str!("../bridge/library.py").replace(
            "STATE = Path(os.environ[\"LOCALAPPDATA\"])",
            "STATE = Path(__file__).parent",
        ),
    )
    .unwrap();
    std::fs::write(
        root.join("opentunnel.mjs"),
        r#"
        import fs from "node:fs";
        fs.writeFileSync("port",process.argv[2]);
        console.log("https://fq-123456789abcdef012345678.test.opentunnel.xyz");
        process.stdin.resume();
    "#,
    )
    .unwrap();
    let mut reader = crate::sample_reader();
    reader.book = None;
    reader.panel = crate::Panel::Library;
    reader.s.library = Some(root.to_owned());
    let mock = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let mut config = crate::explain::Config::default();
    config.ports[0] = mock.local_addr().unwrap().port();
    config.models[0] = "fixture".into();
    let menu = Catalog::new(&config, vec![]).unwrap();
    reader.phone.session = Some(Session::launch(root, root, Some(menu)).unwrap());
    reader.phone.open = true;
    let mut rt = rune::Runtime::new(
        reader,
        Reader::view,
        (760., 560.),
        rune::Env {
            scale: 1.5,
            system_dark: false,
        },
    );
    rt.frame(0.);
    let wait = |rt: &mut rune::Runtime<Reader>, ready: fn(&Phone) -> bool| {
        let start = Instant::now();
        while !ready(&rt.state.phone) {
            assert!(start.elapsed() < Duration::from_secs(10), "worker timeout");
            std::thread::sleep(Duration::from_millis(50));
            rt.update(|r, tx| {
                r.phone.poll(tx);
            });
            rt.frame(0.05);
            assert!(rt.state.phone.error.is_none(), "{:?}", rt.state.phone.error);
        }
    };
    wait(&mut rt, |p| {
        p.session.as_ref().is_some_and(|s| s.pairing.is_some())
    });
    let ([x, y, w, h], _) = rt.presented("phone-qr").unwrap();
    assert!(
        w >= 200. && h == w && x >= 0. && y >= 0. && x + w <= 760. && y + h <= 560.,
        "QR bounds {x} {y} {w} {h}"
    );
    rt.update(|r, tx| r.phone_control(Control::Close, tx));
    rt.frame(0.1);
    assert!(rt.presented("phone-qr").is_none());
    assert!(rt.state.phone.session.is_some());
    rt.update(|r, tx| r.phone_control(Control::Open, tx));
    rt.frame(0.1);
    assert!(rt.presented("phone-qr").is_none());
    rt.update(|r, tx| r.phone_control(Control::Reveal, tx));
    rt.frame(0.1);
    assert!(rt.presented("phone-qr").is_some());
    // A phone supplies only an advertised ID, never a provider URL or key.
    let provider = std::thread::spawn(move || {
        let (stream, _) = mock.accept().unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let mut reader = BufReader::new(stream);
        let first = reader.by_ref().lines().next().unwrap().unwrap();
        assert!(first.starts_with("POST /v1/chat/completions "));
        let mut length = 0;
        for line in reader.by_ref().lines() {
            let line = line.unwrap();
            if line.is_empty() {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length: ") {
                length = value.parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        reader.read_exact(&mut body).unwrap();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value["model"], "fixture");
        assert!(
            value["messages"][1]["content"]
                .as_str()
                .unwrap()
                .contains("Cycling cadence")
        );
        let answer = r#"{"choices":[{"message":{"content":"A test answer."}}]}"#;
        write!(reader.get_mut(),"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",answer.len(),answer).unwrap();
    });
    let token = rt
        .state
        .phone
        .session
        .as_ref()
        .unwrap()
        .pairing
        .as_ref()
        .unwrap()
        .link
        .split_once('#')
        .unwrap()
        .1;
    let port = std::fs::read_to_string(root.join("port"))
        .unwrap()
        .parse::<u16>()
        .unwrap();
    // Closing pauses even if the Rune frame loop is suspended.
    crate::windows_icon::sharing_tray::exercise_close(|| {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let client = reqwest::Client::builder()
                    .timeout(Duration::from_secs(5))
                    .no_proxy()
                    .build()
                    .unwrap();
                wait_health(&client, port, token, 423).await;
            });
    })
    .unwrap();
    async fn wait_health(client: &reqwest::Client, port: u16, token: &str, expected: u16) {
        for _ in 0..100 {
            let health = client
                .get(format!("http://127.0.0.1:{port}/health"))
                .bearer_auth(token)
                .send()
                .await
                .unwrap();
            if health.status().as_u16() == expected {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("Did not observe expected bridge status {expected}");
    }
    let base = format!("http://127.0.0.1:{port}/v1");
    tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async{
        let client=reqwest::Client::builder().timeout(Duration::from_secs(10)).no_proxy().build().unwrap();
        wait_health(&client,port,token,200).await;
        let menu=client.get(format!("{base}/providers")).bearer_auth(token).send().await.unwrap().json::<serde_json::Value>().await.unwrap();
        assert_eq!(menu["selected"]["model"],"fixture");
        let response=client.post(format!("{base}/explain")).bearer_auth(token)
            .json(&serde_json::json!({"provider":"p0","model":"fixture","task":1,"prompt":"Cycling cadence"}))
            .send().await.unwrap().json::<serde_json::Value>().await.unwrap();
        assert_eq!(response,serde_json::json!({"answer":"A test answer."}));
    });
    provider.join().unwrap();
    rt.update(|r, tx| r.phone_control(Control::Stop, tx));
    wait(&mut rt, |p| p.session.is_none());
}
