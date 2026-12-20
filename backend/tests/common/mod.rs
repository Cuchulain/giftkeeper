#![allow(dead_code)]

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use giftkeeper::{AppState, Config, build_app, db};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use tempfile::TempDir;
use tower::ServiceExt;

pub const PASSWORD: &str = "correct-horse-battery";

pub struct TestApp {
    pub router: Router,
    pub state: AppState,
    pub dir: TempDir,
}

#[derive(Clone, Debug)]
pub struct Session {
    pub cookie: String,
    pub csrf: String,
    pub user: Value,
}

impl Session {
    pub fn id(&self) -> String {
        self.user["id"].as_str().unwrap().to_string()
    }
}

pub struct Resp {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub bytes: Vec<u8>,
}

impl Resp {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.bytes)
            .unwrap_or_else(|e| panic!("not JSON ({e}): {}", String::from_utf8_lossy(&self.bytes)))
    }
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.bytes).to_string()
    }
}

pub fn today() -> jiff::civil::Date {
    giftkeeper::util::today_in("Europe/Prague")
}

impl TestApp {
    pub async fn new() -> TestApp {
        TestApp::with_config(|_| {}).await
    }

    pub async fn with_config(tweak: impl FnOnce(&mut Config)) -> TestApp {
        let dir = tempfile::tempdir().unwrap();
        let mut config = Config::for_tests(dir.path());
        tweak(&mut config);
        TestApp::from_parts(dir, config).await
    }

    pub async fn from_parts(dir: TempDir, config: Config) -> TestApp {
        let pool = db::open(&config).await.expect("open db");
        let state = AppState::new(pool, config);
        let router = build_app(state.clone());
        TestApp { router, state, dir }
    }

    /// Closes the pool and opens the same data dir again (simulated restart).
    pub async fn restart(self) -> TestApp {
        let TestApp { state, dir, router } = self;
        drop(router);
        let config = (*state.config).clone();
        state.pool.close().await;
        drop(state);
        TestApp::from_parts(dir, config).await
    }

    pub async fn raw(
        &self,
        method: Method,
        uri: &str,
        headers: &[(&str, String)],
        body: Body,
    ) -> Resp {
        let mut req = Request::builder()
            .method(method)
            .uri(uri)
            .header(header::HOST, "localhost");
        for (k, v) in headers {
            req = req.header(*k, v.as_str());
        }
        let resp = self
            .router
            .clone()
            .oneshot(req.body(body).unwrap())
            .await
            .unwrap();
        let (parts, body) = resp.into_parts();
        let bytes = body.collect().await.unwrap().to_bytes().to_vec();
        Resp {
            status: parts.status,
            headers: parts.headers,
            bytes,
        }
    }

    pub async fn send(
        &self,
        method: &str,
        uri: &str,
        session: Option<&Session>,
        body: Option<Value>,
    ) -> Resp {
        let method = Method::from_bytes(method.as_bytes()).unwrap();
        let mut headers: Vec<(&str, String)> = Vec::new();
        if let Some(s) = session {
            headers.push(("cookie", s.cookie.clone()));
            if method != Method::GET {
                headers.push(("x-csrf-token", s.csrf.clone()));
            }
        }
        let body = match body {
            Some(v) => {
                headers.push(("content-type", "application/json".into()));
                Body::from(v.to_string())
            }
            None => Body::empty(),
        };
        self.raw(method, uri, &headers, body).await
    }

    pub async fn get(&self, uri: &str, s: &Session) -> Resp {
        self.send("GET", uri, Some(s), None).await
    }
    pub async fn post(&self, uri: &str, s: &Session, body: Value) -> Resp {
        self.send("POST", uri, Some(s), Some(body)).await
    }
    pub async fn patch(&self, uri: &str, s: &Session, body: Value) -> Resp {
        self.send("PATCH", uri, Some(s), Some(body)).await
    }
    pub async fn delete(&self, uri: &str, s: &Session) -> Resp {
        self.send("DELETE", uri, Some(s), None).await
    }

    /// Like `get`/`post`... but asserts the status and returns JSON.
    pub async fn ok(
        &self,
        method: &str,
        uri: &str,
        s: &Session,
        body: Option<Value>,
        expected: u16,
    ) -> Value {
        let r = self.send(method, uri, Some(s), body).await;
        assert_eq!(r.status.as_u16(), expected, "{method} {uri}: {}", r.text());
        if r.bytes.is_empty() {
            Value::Null
        } else {
            r.json()
        }
    }

    pub fn session_from(resp: &Resp) -> Session {
        let cookie = resp
            .headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .find(|c| c.starts_with("gk_session="))
            .expect("session cookie")
            .split(';')
            .next()
            .unwrap()
            .to_string();
        let body = resp.json();
        Session {
            cookie,
            csrf: body["csrf_token"].as_str().unwrap().to_string(),
            user: body["user"].clone(),
        }
    }

    pub async fn setup_admin(&self) -> Session {
        let r = self
            .send("POST", "/api/setup", None, Some(json!({ "username": "admin", "display_name": "Admin", "password": PASSWORD, "locale": "cs" })))
            .await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        TestApp::session_from(&r)
    }

    pub async fn login(&self, username: &str, password: &str) -> Resp {
        self.send(
            "POST",
            "/api/auth/login",
            None,
            Some(json!({ "username": username, "password": password })),
        )
        .await
    }

    pub async fn login_ok(&self, username: &str) -> Session {
        let r = self.login(username, PASSWORD).await;
        assert_eq!(r.status, StatusCode::OK, "{}", r.text());
        TestApp::session_from(&r)
    }

    /// Creates a user as `admin` and returns their session.
    pub async fn make_user(
        &self,
        admin: &Session,
        username: &str,
        role: &str,
        person_id: Option<&str>,
    ) -> Session {
        let mut body = json!({ "username": username, "display_name": username, "password": PASSWORD, "role": role });
        if let Some(p) = person_id {
            body["person_id"] = json!(p);
        }
        self.ok("POST", "/api/users", admin, Some(body), 201).await;
        self.login_ok(username).await
    }

    pub async fn make_person(&self, s: &Session, name: &str) -> String {
        self.ok("POST", "/api/people", s, Some(json!({ "name": name })), 201)
            .await["id"]
            .as_str()
            .unwrap()
            .to_string()
    }

    pub async fn make_event(&self, s: &Session, name: &str, date: &str, extra: Value) -> String {
        let mut body = json!({ "name": name, "date": date });
        for (k, v) in extra.as_object().cloned().unwrap_or_default() {
            body[k] = v;
        }
        self.ok("POST", "/api/events", s, Some(body), 201).await["id"]
            .as_str()
            .unwrap()
            .to_string()
    }

    pub async fn make_gift(&self, s: &Session, body: Value) -> Value {
        self.ok("POST", "/api/gifts", s, Some(body), 201).await
    }

    pub async fn add_recipient(
        &self,
        s: &Session,
        event: &str,
        person: &str,
        budget: Option<i64>,
    ) -> Value {
        self.ok(
            "POST",
            "/api/event-recipients",
            s,
            Some(json!({ "event_id": event, "person_id": person, "budget": budget })),
            201,
        )
        .await
    }
}

pub fn ids(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap().to_string())
        .collect()
}

/// Builds a multipart/form-data body with a single `file` field.
pub fn multipart_file(field: &str, filename: &str, bytes: &[u8]) -> (String, Vec<u8>) {
    let boundary = "----gkboundary7MA4YWxkTrZu0gW";
    let mut body = Vec::new();
    body.extend_from_slice(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{filename}\"\r\nContent-Type: application/octet-stream\r\n\r\n").as_bytes());
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

impl TestApp {
    pub async fn upload(&self, uri: &str, s: &Session, filename: &str, bytes: &[u8]) -> Resp {
        let (ct, body) = multipart_file("file", filename, bytes);
        self.raw(
            Method::POST,
            uri,
            &[
                ("cookie", s.cookie.clone()),
                ("x-csrf-token", s.csrf.clone()),
                ("content-type", ct),
            ],
            Body::from(body),
        )
        .await
    }
}

/// A small valid PNG.
pub fn png(w: u32, h: u32) -> Vec<u8> {
    use image::ImageEncoder;
    let img = image::RgbImage::from_pixel(w, h, image::Rgb([200, 30, 30]));
    let mut out = Vec::new();
    image::codecs::png::PngEncoder::new(&mut out)
        .write_image(img.as_raw(), w, h, image::ExtendedColorType::Rgb8)
        .unwrap();
    out
}
