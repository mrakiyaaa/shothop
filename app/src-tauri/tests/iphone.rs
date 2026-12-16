//! Integration tests for receiving from an iPhone: the real HTTP server on
//! a random local port, a raw HTTP client sending what the shortcut sends,
//! and a pipeline with an in-memory clipboard.

// Inside a `cfg(test)` module so clippy treats the helpers as test code
// (`allow-unwrap-in-tests` in clippy.toml).
#[cfg(test)]
mod iphone {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use serde_json::Value;
    use shothop_lib::adb::{Device, DeviceState, Transport};
    use shothop_lib::iphone::{
        IphoneReceiver, IphoneState, IphoneStatus, PingInfo, PipelineDelivery,
    };
    use shothop_lib::screenshot::sim::{MemoryClipboard, SimulatedSource, tagged_png};
    use shothop_lib::screenshot::{DEFAULT_FOLDERS, Pipeline, PipelineConfig, PipelineEvent};
    use shothop_lib::settings::MemoryJsonStore;

    type TestPipeline = Pipeline<SimulatedSource, MemoryClipboard>;
    type TestReceiver =
        IphoneReceiver<PipelineDelivery<SimulatedSource, MemoryClipboard>, MemoryJsonStore>;

    struct Rig {
        pipeline: Arc<TestPipeline>,
        android: SimulatedSource,
        clipboard: MemoryClipboard,
        events: Arc<Mutex<Vec<PipelineEvent>>>,
        receiver: TestReceiver,
        delivery: PipelineDelivery<SimulatedSource, MemoryClipboard>,
        store: MemoryJsonStore,
        statuses: Arc<Mutex<Vec<IphoneStatus>>>,
        save_dir: PathBuf,
        port: u16,
        _dir: tempfile::TempDir,
    }

    impl Rig {
        async fn new() -> Self {
            let dir = tempfile::tempdir().unwrap();
            let temp_root = dir.path().join("temp");
            std::fs::create_dir_all(&temp_root).unwrap();
            let save_dir = dir.path().join("ShotHop");
            let config = PipelineConfig {
                stable_interval: Duration::ZERO,
                temp_root: Some(temp_root),
                history_dir: Some(dir.path().join("recent")),
                ..PipelineConfig::new(Some(save_dir.clone()))
            };
            let android = SimulatedSource::new();
            let clipboard = MemoryClipboard::new();
            let events = Arc::new(Mutex::new(Vec::new()));
            let sink = events.clone();
            let pipeline = Arc::new(Pipeline::new(
                android.clone(),
                clipboard.clone(),
                config,
                move |e: &PipelineEvent| sink.lock().unwrap().push(e.clone()),
            ));
            let delivery = PipelineDelivery::new(pipeline.clone());
            let store = MemoryJsonStore::new(None);
            let statuses = Arc::new(Mutex::new(Vec::new()));
            let seen = statuses.clone();
            let receiver = IphoneReceiver::new(
                delivery.clone(),
                store.clone(),
                PingInfo {
                    app: "ShotHop".into(),
                    version: "1.0.0".into(),
                    pc_name: "TEST-PC".into(),
                },
                move |s: &IphoneStatus| seen.lock().unwrap().push(s.clone()),
            );
            let status = receiver.apply(true, 0).await;
            assert_eq!(status.state, IphoneState::Listening, "{status:?}");
            let port = status.port.unwrap();
            Self {
                pipeline,
                android,
                clipboard,
                events,
                receiver,
                delivery,
                store,
                statuses,
                save_dir,
                port,
                _dir: dir,
            }
        }

        fn token(&self) -> String {
            self.store.value().unwrap()["token"]
                .as_str()
                .unwrap()
                .to_owned()
        }

        fn bearer(&self) -> String {
            format!("Bearer {}", self.token())
        }

        async fn send(&self, req: Req) -> Reply {
            let port = self.port;
            tokio::task::spawn_blocking(move || send(port, &req))
                .await
                .unwrap()
        }

        fn errors(&self) -> Vec<String> {
            self.events
                .lock()
                .unwrap()
                .iter()
                .filter_map(|e| match e {
                    PipelineEvent::Error(e) => Some(e.message.clone()),
                    _ => None,
                })
                .collect()
        }
    }

    #[derive(Clone)]
    struct Req {
        method: &'static str,
        path: &'static str,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    }

    impl Req {
        fn get(path: &'static str) -> Self {
            Self {
                method: "GET",
                path,
                headers: Vec::new(),
                body: Vec::new(),
            }
        }

        fn post(body: Vec<u8>, content_type: &str) -> Self {
            Self {
                method: "POST",
                path: "/v1/screenshots",
                headers: vec![("Content-Type".into(), content_type.into())],
                body,
            }
        }

        fn header(mut self, name: &str, value: &str) -> Self {
            self.headers.push((name.into(), value.into()));
            self
        }
    }

    #[derive(Debug)]
    struct Reply {
        status: u16,
        headers: String,
        json: Value,
    }

    /// A plain HTTP/1.1 request, the way Shortcuts' Get Contents of URL
    /// sends one. The answer is read while the body is still being sent:
    /// the server may refuse (and close) before reading all of it.
    fn send(port: u16, req: &Req) -> Reply {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        stream
            .set_read_timeout(Some(Duration::from_secs(30)))
            .unwrap();
        let mut reader = stream.try_clone().unwrap();
        let read = std::thread::spawn(move || {
            let mut raw = Vec::new();
            let mut buf = [0u8; 8192];
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                raw.extend_from_slice(&buf[..n]);
            }
            raw
        });
        let mut head = format!(
            "{} {} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n",
            req.method, req.path
        );
        let mut has_length = false;
        let mut chunked = false;
        for (name, value) in &req.headers {
            has_length |= name.eq_ignore_ascii_case("content-length");
            chunked |= name.eq_ignore_ascii_case("transfer-encoding");
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        if !has_length && !chunked {
            head.push_str(&format!("Content-Length: {}\r\n", req.body.len()));
        }
        head.push_str("\r\n");
        let _ = stream.write_all(head.as_bytes());
        if chunked {
            for chunk in req.body.chunks(64 * 1024) {
                let mut piece = format!("{:x}\r\n", chunk.len()).into_bytes();
                piece.extend_from_slice(chunk);
                piece.extend_from_slice(b"\r\n");
                if stream.write_all(&piece).is_err() {
                    break;
                }
            }
            let _ = stream.write_all(b"0\r\n\r\n");
        } else {
            let _ = stream.write_all(&req.body);
        }
        let raw = read.join().unwrap();
        let text = String::from_utf8_lossy(&raw).into_owned();
        let (head, body) = text
            .split_once("\r\n\r\n")
            .unwrap_or_else(|| panic!("no answer: {text:?}"));
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        Reply {
            status,
            headers: head.to_ascii_lowercase(),
            json: serde_json::from_str(body).unwrap_or(Value::Null),
        }
    }

    fn multipart(png: &[u8]) -> Vec<u8> {
        let mut body = Vec::new();
        body.extend_from_slice(b"--ShortcutsBoundary\r\nContent-Disposition: form-data; name=\"file\"; filename=\"Screenshot.png\"\r\nContent-Type: image/png\r\n\r\n");
        body.extend_from_slice(png);
        body.extend_from_slice(b"\r\n--ShortcutsBoundary--\r\n");
        body
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn ping_needs_the_token() {
        let rig = Rig::new().await;
        let ok = rig
            .send(Req::get("/v1/ping").header("Authorization", &rig.bearer()))
            .await;
        assert_eq!(ok.status, 200);
        assert_eq!(ok.json["ok"], true);
        assert_eq!(ok.json["app"], "ShotHop");
        assert_eq!(ok.json["version"], "1.0.0");
        assert_eq!(ok.json["name"], "TEST-PC");
        assert!(rig.receiver.status().last_contact.is_some());

        let bad = rig
            .send(Req::get("/v1/ping").header("Authorization", "Bearer not-the-token"))
            .await;
        assert_eq!(bad.status, 401);
        assert_eq!(bad.json["error"], "pair_again");
        let missing = rig.send(Req::get("/v1/ping")).await;
        assert_eq!(missing.status, 401);
        assert_eq!(missing.json["error"], "pair_again");
        // The token itself never appears in an answer.
        assert!(!bad.json.to_string().contains(&rig.token()));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_real_png_reaches_the_clipboard_history_and_save_folder() {
        let rig = Rig::new().await;
        let png = tagged_png(64, 48, 7);
        let reply = rig
            .send(
                Req::post(png.clone(), "image/png")
                    .header("Authorization", &rig.bearer())
                    .header("X-ShotHop-Device", "Test iPhone 14 Pro"),
            )
            .await;
        assert_eq!(reply.status, 200, "{reply:?}");
        assert_eq!(reply.json["ok"], true);
        assert!(reply.json["ms"].is_u64());

        let images = rig.clipboard.images();
        assert_eq!(images.len(), 1);
        assert_eq!((images[0].width, images[0].height), (64, 48));
        let history = rig.pipeline.history();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].device, "Test iPhone 14 Pro");
        assert!(history[0].file.starts_with("iPhone_") && history[0].file.ends_with(".png"));
        assert!(history[0].thumbnail.is_some());
        // The saved copy is the PNG that was sent, byte for byte.
        let saved = PathBuf::from(history[0].local_path.as_ref().unwrap());
        assert!(saved.starts_with(&rig.save_dir));
        assert_eq!(std::fs::read(saved).unwrap(), png);
        // The pipeline told the window, and the receiver's status follows.
        assert!(
            rig.events
                .lock()
                .unwrap()
                .iter()
                .any(|e| matches!(e, PipelineEvent::Copied(c) if c.device == "Test iPhone 14 Pro"))
        );
        let last = rig.receiver.status().last_received.unwrap();
        assert_eq!(last.phone, "Test iPhone 14 Pro");
        assert!(
            rig.statuses
                .lock()
                .unwrap()
                .iter()
                .any(|s| s.last_received.is_some())
        );
        // Nothing waits in the inbox afterwards.
        assert!(rig.delivery.source().is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn multipart_and_jpeg_uploads_work() {
        let rig = Rig::new().await;
        let reply = rig
            .send(
                Req::post(
                    multipart(&tagged_png(10, 20, 1)),
                    "multipart/form-data; boundary=ShortcutsBoundary",
                )
                .header("Authorization", &rig.bearer()),
            )
            .await;
        assert_eq!(reply.status, 200, "{reply:?}");
        assert_eq!(rig.pipeline.history()[0].device, "iPhone");

        tokio::time::sleep(Duration::from_millis(1100)).await;
        let mut jpeg = Vec::new();
        image::DynamicImage::ImageRgb8(image::RgbImage::new(30, 10))
            .write_to(
                &mut std::io::Cursor::new(&mut jpeg),
                image::ImageFormat::Jpeg,
            )
            .unwrap();
        let reply = rig
            .send(Req::post(jpeg, "image/jpeg").header("Authorization", &rig.bearer()))
            .await;
        assert_eq!(reply.status, 200, "{reply:?}");
        let images = rig.clipboard.images();
        assert_eq!((images[1].width, images[1].height), (30, 10));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn bad_uploads_get_clear_json_errors() {
        let rig = Rig::new().await;
        let auth = rig.bearer();
        let cases: [(Req, u16, &str); 5] = [
            (
                Req::post(b"hello".to_vec(), "text/plain"),
                415,
                "unsupported_type",
            ),
            (
                Req::post(b"\0\0\0\x18ftypheic\0\0\0\0".to_vec(), "image/heic"),
                415,
                "heic",
            ),
            (
                Req::post(b"GIF89a....".to_vec(), "image/png"),
                415,
                "not_an_image",
            ),
            (
                Req::post(tagged_png(4, 4, 1), "image/png")
                    .header("Content-Length", &(26 * 1024 * 1024).to_string()),
                413,
                "too_large",
            ),
            (Req::post(Vec::new(), "image/png"), 415, "not_an_image"),
        ];
        for (req, status, code) in cases {
            // One per window, so the rate limit doesn't get in the way.
            tokio::time::sleep(Duration::from_millis(550)).await;
            let reply = rig.send(req.header("Authorization", &auth)).await;
            assert_eq!(reply.status, status, "{code}: {reply:?}");
            assert_eq!(reply.json["ok"], false);
            assert_eq!(reply.json["error"], code);
            assert!(
                reply.json["message"]
                    .as_str()
                    .is_some_and(|m| !m.is_empty())
            );
            assert!(reply.headers.contains("content-type: application/json"));
            assert!(!reply.headers.contains("access-control-allow-origin"));
        }
        assert!(rig.clipboard.images().is_empty());
        assert!(rig.delivery.source().is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_body_larger_than_25_mb_is_refused_even_without_a_true_length() {
        let rig = Rig::new().await;
        let mut body = tagged_png(4, 4, 1);
        body.resize(25 * 1024 * 1024 + 1, 0);
        let reply = rig
            .send(
                Req::post(body, "image/png")
                    .header("Authorization", &rig.bearer())
                    .header("Transfer-Encoding", "chunked"),
            )
            .await;
        assert_eq!(reply.status, 413);
        assert_eq!(reply.json["error"], "too_large");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn more_than_two_uploads_a_second_are_refused() {
        let rig = Rig::new().await;
        let auth = rig.bearer();
        let mut statuses = Vec::new();
        for i in 0..3 {
            let reply = rig
                .send(Req::post(tagged_png(4, 4, i), "image/png").header("Authorization", &auth))
                .await;
            statuses.push((reply.status, reply.json["error"].clone()));
        }
        assert_eq!(statuses[0].0, 200);
        assert_eq!(statuses[1].0, 200);
        assert_eq!(statuses[2].0, 429);
        assert_eq!(statuses[2].1, "too_many_requests");
        tokio::time::sleep(Duration::from_millis(1100)).await;
        let reply = rig
            .send(Req::post(tagged_png(4, 4, 9), "image/png").header("Authorization", &auth))
            .await;
        assert_eq!(reply.status, 200);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_bad_token_upload_gets_pair_again_and_copies_nothing() {
        let rig = Rig::new().await;
        let reply = rig
            .send(Req::post(tagged_png(4, 4, 1), "image/png").header("Authorization", "Bearer x"))
            .await;
        assert_eq!(reply.status, 401);
        assert_eq!(reply.json["error"], "pair_again");
        assert!(rig.clipboard.images().is_empty());
        assert!(rig.receiver.status().last_contact.is_none());
    }

    /// Regression: a refusal is sent before the body is read. When the body
    /// arrived after the server had closed, the close became a reset that
    /// wiped the 401 from the phone's buffer (flaky "no answer").
    #[tokio::test(flavor = "multi_thread")]
    async fn a_refusal_survives_a_body_that_arrives_after_the_answer() {
        let rig = Rig::new().await;
        let port = rig.port;
        let body = tagged_png(4, 4, 1);
        let raw = tokio::task::spawn_blocking(move || {
            let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            let head = format!(
                "POST /v1/screenshots HTTP/1.1
Host: 127.0.0.1:{port}
Authorization: Bearer x
Content-Type: image/png
Content-Length: {}

",
                body.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            // The server answers 401 on the headers alone...
            std::thread::sleep(Duration::from_millis(300));
            // ...then the body arrives, and only then does the phone read.
            let _ = stream.write_all(&body);
            std::thread::sleep(Duration::from_millis(300));
            let mut raw = Vec::new();
            let _ = stream.read_to_end(&mut raw);
            raw
        })
        .await
        .unwrap();
        let text = String::from_utf8_lossy(&raw);
        assert!(text.starts_with("HTTP/1.1 401"), "answer lost: {text:?}");
        assert!(text.contains("pair_again"), "{text}");
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn paused_copying_tells_the_phone() {
        let rig = Rig::new().await;
        rig.pipeline.set_paused(true);
        let reply = rig
            .send(
                Req::post(tagged_png(4, 4, 1), "image/png").header("Authorization", &rig.bearer()),
            )
            .await;
        assert_eq!(reply.status, 409);
        assert_eq!(reply.json["error"], "paused");
        assert!(rig.clipboard.images().is_empty());
        assert!(rig.delivery.source().is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_corrupt_image_is_reported_and_not_kept() {
        let rig = Rig::new().await;
        let mut broken = tagged_png(8, 8, 1);
        broken.truncate(30);
        let reply = rig
            .send(Req::post(broken, "image/png").header("Authorization", &rig.bearer()))
            .await;
        assert_eq!(reply.status, 500);
        assert_eq!(reply.json["error"], "copy_failed");
        assert_eq!(rig.errors().len(), 1);
        assert!(rig.delivery.source().is_empty());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn resetting_the_pairing_makes_old_phones_pair_again() {
        let rig = Rig::new().await;
        let old = rig.bearer();
        assert_eq!(
            rig.send(Req::get("/v1/ping").header("Authorization", &old))
                .await
                .status,
            200
        );
        let status = rig.receiver.reset_pairing().await.unwrap();
        assert!(status.last_contact.is_none());
        let new = rig.bearer();
        assert_ne!(old, new);

        let reply = rig
            .send(Req::get("/v1/ping").header("Authorization", &old))
            .await;
        assert_eq!(reply.status, 401);
        assert_eq!(reply.json["error"], "pair_again");
        let reply = rig
            .send(Req::get("/v1/ping").header("Authorization", &new))
            .await;
        assert_eq!(reply.status, 200);
        // The new pairing data carries the new token.
        let pairing = rig.receiver.pairing().await.unwrap();
        assert!(pairing.payload.contains(&rig.token()));
        assert_eq!(pairing.port, rig.port);
        assert!(pairing.qr_svg.contains("<svg"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_token_survives_turning_off_and_on() {
        let rig = Rig::new().await;
        let token = rig.token();
        rig.receiver.apply(false, 0).await;
        let status = rig.receiver.apply(true, 0).await;
        assert_eq!(status.state, IphoneState::Listening);
        assert_eq!(rig.token(), token);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn turning_it_off_closes_the_port() {
        let rig = Rig::new().await;
        let status = rig.receiver.apply(false, 0).await;
        assert_eq!(status.state, IphoneState::Off);
        assert_eq!(status.port, None);
        let port = rig.port;
        let refused = tokio::task::spawn_blocking(move || {
            TcpStream::connect_timeout(
                &format!("127.0.0.1:{port}").parse().unwrap(),
                Duration::from_secs(2),
            )
            .is_err()
        })
        .await
        .unwrap();
        assert!(refused, "nothing may listen once the receiver is off");
        // The port is free for anyone again, on IPv4 and IPv6.
        assert!(std::net::TcpListener::bind(("0.0.0.0", port)).is_ok());
        assert!(rig.receiver.pairing().await.is_err());
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn unknown_paths_and_methods() {
        let rig = Rig::new().await;
        let auth = rig.bearer();
        let reply = rig.send(Req::get("/").header("Authorization", &auth)).await;
        assert_eq!(reply.status, 404);
        let reply = rig
            .send(Req::get("/v1/screenshots").header("Authorization", &auth))
            .await;
        assert_eq!(reply.status, 405);
        let mut options = Req::get("/v1/screenshots").header("Origin", "http://example.com");
        options.method = "OPTIONS";
        let reply = rig.send(options).await;
        assert_eq!(reply.status, 405);
        assert!(!reply.headers.contains("access-control"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn android_and_iphone_work_at_the_same_time() {
        let rig = Rig::new().await;
        let phone = Device {
            serial: "usb-1".into(),
            state: DeviceState::Device,
            transport: Transport::Usb,
            model: Some("Pixel 8".into()),
            product: None,
        };
        // First look at the Android phone's folders.
        rig.pipeline.tick(Some(&phone)).await;
        rig.android.add(
            &format!("{}/Screenshot_1.png", DEFAULT_FOLDERS[0]),
            tagged_png(5, 5, 1),
        );
        let (android, iphone) = tokio::join!(
            rig.pipeline.tick(Some(&phone)),
            rig.send(
                Req::post(tagged_png(6, 6, 2), "image/png")
                    .header("Authorization", &rig.bearer())
                    .header("X-ShotHop-Device", "iPhone 14 Pro"),
            )
        );
        assert_eq!(android.len(), 1);
        assert_eq!(iphone.status, 200);
        let devices: Vec<String> = rig
            .pipeline
            .history()
            .into_iter()
            .map(|c| c.device)
            .collect();
        assert_eq!(devices.len(), 2);
        assert!(devices.contains(&"Pixel 8".to_owned()));
        assert!(devices.contains(&"iPhone 14 Pro".to_owned()));
        assert_eq!(rig.clipboard.images().len(), 2);
    }
}
