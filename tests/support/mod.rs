//! What the tests share: the filesystems of a test, under a folder or a prefix of its own —
//! `tests/Support/FlysystemHelper.php` of `blackcube/resumable` —, the application of the functional tests
//! (`tests/_app/public/index.php`: the two routes on a real axum `Router`), and the measurement taken on the PHP 8.2
//! (`php-resumable.json`: 43 names to clean, 24 integers to cast, 26 names to tell an image or an SVG from, 4 sets of
//! names in the natural order, 67 cases of the service, 59 answers of the handlers). A measurement: never edited to
//! make a test pass. No mock: the files are written on the disk, the objects in a bucket.
//!
//! `FILESYSTEM_TYPE` of `.env` is the one of the PHP: `local` (the default) or `s3`. It tells which filesystem
//! `create_filesystem()` builds. The measurement was taken on local filesystems: its cases are played on local ones,
//! whatever `FILESYSTEM_TYPE` tells.

#![allow(dead_code, unused_imports)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use blackcube_fileprovider::{
    FileProvider, FileProviderOptions, Filesystem, LocalFilesystem, S3Filesystem, S3FilesystemOptions,
};
use blackcube_resumablejs::{ResumableConfig, ResumableService};
use serde_json::Value;

static TEST_COUNT: AtomicU64 = AtomicU64::new(0);

/// The folder and the prefix of one test, emptied when the test ends.
pub struct TestFiles {
    test_id: String,
    base_path: String,
    is_s3_used: AtomicBool,
}

fn env(name: &str) -> Option<String> {
    let _ = dotenvy::dotenv();

    std::env::var(name).ok().filter(|value| value.is_empty() == false)
}

fn nanoseconds() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default()
}

/// `uniqid($prefix)` of the PHP: an id no other test has.
pub fn uniqid(prefix: &str) -> String {
    format!(
        "{prefix}{:x}-{}-{}",
        nanoseconds(),
        std::process::id(),
        TEST_COUNT.fetch_add(1, Ordering::SeqCst)
    )
}

/// `FlysystemHelper::getType()`.
pub fn filesystem_type() -> String {
    env("FILESYSTEM_TYPE").unwrap_or_else(|| "local".to_string())
}

/// `FlysystemHelper::isS3()`.
pub fn is_s3() -> bool {
    filesystem_type() == "s3"
}

/// The folder of a test: under `FILESYSTEM_LOCAL_PATH` of `.env` when it is set, under the temporary folder of the
/// build otherwise, with an id of its own — `FlysystemHelper::getTestId()` —, its prefix in the bucket.
pub fn test_files() -> TestFiles {
    let local_path = env("FILESYSTEM_LOCAL_PATH").unwrap_or_else(|| env!("CARGO_TARGET_TMPDIR").to_string());
    let test_id = uniqid("test-");

    TestFiles {
        base_path: format!("{local_path}/{test_id}"),
        test_id,
        is_s3_used: AtomicBool::new(false),
    }
}

impl TestFiles {
    /// The folder of the test, the one under it when `sub_path` is given.
    pub fn path(&self, sub_path: Option<&str>) -> String {
        match sub_path {
            Some(sub_path) => format!("{}/{sub_path}", self.base_path),
            None => self.base_path.clone(),
        }
    }

    /// The prefix of the test in the bucket, the one under it when `sub_path` is given.
    pub fn prefix(&self, sub_path: Option<&str>) -> String {
        match sub_path {
            Some(sub_path) => format!("{}/{sub_path}", self.test_id),
            None => self.test_id.clone(),
        }
    }

    /// `FlysystemHelper::createLocalFilesystem()`.
    pub fn create_local_filesystem(&self, sub_path: Option<&str>) -> LocalFilesystem {
        LocalFilesystem::new(&self.path(sub_path)).expect("the folder of the test is created")
    }

    /// `FlysystemHelper::createS3Filesystem()`; the prefix of the test is emptied when the test ends.
    pub fn create_s3_filesystem(&self, sub_path: Option<&str>) -> S3Filesystem {
        self.is_s3_used.store(true, Ordering::SeqCst);

        S3Filesystem::new(s3_options(&self.prefix(sub_path))).expect("the S3 filesystem is built")
    }

    /// `FlysystemHelper::createFilesystem()`: the filesystem `FILESYSTEM_TYPE` tells.
    pub fn create_filesystem(&self, sub_path: Option<&str>) -> Arc<dyn Filesystem> {
        let filesystem: Arc<dyn Filesystem> = if is_s3() == true {
            Arc::new(self.create_s3_filesystem(sub_path))
        } else {
            Arc::new(self.create_local_filesystem(sub_path))
        };

        filesystem
    }

    /// The provider of the Cests: `@bltmp` on the folder `tmp`, `@blfs` on the folder `storage`, each on the
    /// filesystem `FILESYSTEM_TYPE` tells.
    pub fn create_provider(&self) -> FileProvider {
        let mut provider = FileProvider::new(FileProviderOptions::default()).expect("the provider is built");

        provider.add_filesystem("@bltmp", self.create_filesystem(Some("tmp")));
        provider.add_filesystem("@blfs", self.create_filesystem(Some("storage")));

        provider
    }

    /// The provider of a group of cases of the measurement: `@bltmp` and `@blfs` on two local folders of the group.
    pub fn create_local_provider(&self, group: &str) -> FileProvider {
        let mut provider = FileProvider::new(FileProviderOptions::default()).expect("the provider is built");

        provider.add_filesystem(
            "@bltmp",
            Arc::new(self.create_local_filesystem(Some(&format!("{group}/bltmp")))),
        );
        provider.add_filesystem(
            "@blfs",
            Arc::new(self.create_local_filesystem(Some(&format!("{group}/blfs")))),
        );

        provider
    }

    /// The files and the folders (followed by `/`) of the `@bltmp` of a group of cases, sorted as the measurement
    /// sorts them.
    pub fn tree(&self, group: &str) -> Vec<String> {
        let mut entries = Vec::new();

        collect_tree(&self.path(Some(&format!("{group}/bltmp"))), "", &mut entries);
        entries.sort();

        entries
    }
}

fn collect_tree(root: &str, relative: &str, entries: &mut Vec<String>) {
    let folder = std::fs::read_dir(format!("{root}/{relative}")).expect("the folder is read");

    for entry in folder {
        let entry = entry.expect("an entry of the folder");
        let name = entry.file_name().to_string_lossy().to_string();
        let path = if relative.is_empty() == true {
            name
        } else {
            format!("{relative}/{name}")
        };

        if entry.path().is_dir() == true {
            entries.push(format!("{path}/"));
            collect_tree(root, &path, entries);
        } else {
            entries.push(path);
        }
    }
}

impl Drop for TestFiles {
    /// `FlysystemHelper::cleanup()`: the folder of the test, and every object under its prefix.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base_path);

        if self.is_s3_used.load(Ordering::SeqCst) == true {
            let prefix = self.test_id.clone();
            let cleaned = std::thread::spawn(move || {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .expect("a runtime to clean the bucket")
                    .block_on(cleanup_s3(&prefix));
            });

            let _ = cleaned.join();
        }
    }
}

/// The S3 of the tests, as `.env` tells it — the settings of `FlysystemHelper::createS3Filesystem()`.
fn s3_options(prefix: &str) -> S3FilesystemOptions {
    S3FilesystemOptions {
        bucket: env("FILESYSTEM_S3_BUCKET").unwrap_or_else(|| "testing".to_string()),
        key: Some(env("FILESYSTEM_S3_KEY").unwrap_or_default()),
        secret: Some(env("FILESYSTEM_S3_SECRET").unwrap_or_default()),
        region: Some(env("FILESYSTEM_S3_REGION").unwrap_or_else(|| "eu-east-1".to_string())),
        endpoint: env("FILESYSTEM_S3_ENDPOINT"),
        prefix: prefix.to_string(),
        path_style_endpoint: env("FILESYSTEM_S3_PATH_STYLE").is_some_and(|value| value != "0"),
    }
}

/// `FlysystemHelper::cleanupS3()`: the files under the prefix of the test, then its directories, the deepest first.
async fn cleanup_s3(prefix: &str) {
    if let Ok(filesystem) = S3Filesystem::new(s3_options(prefix)) {
        let entries = filesystem.list_contents("", true).await.unwrap_or_default();
        let mut directories = entries
            .iter()
            .filter(|entry| entry.is_dir() == true)
            .map(|entry| entry.path.clone())
            .collect::<Vec<String>>();

        for entry in entries.iter().filter(|entry| entry.is_file() == true) {
            let _ = filesystem.delete(&entry.path).await;
        }

        directories.sort();
        directories.reverse();

        for directory in directories {
            let _ = filesystem.delete_directory(&directory).await;
        }
    }
}

/// The service of the tests, on a provider, with the configuration of the PHP by default.
pub fn service(provider: &FileProvider) -> ResumableService {
    ResumableService::new(provider.clone(), ResumableConfig::default())
}

/// `writeChunk()` of the Cests: a chunk saved from its contents.
pub async fn save_chunk(
    service: &ResumableService,
    identifier: &str,
    filename: &str,
    chunk_number: i64,
    contents: &[u8],
) {
    let mut stream = contents;

    service
        .save_chunk(identifier, filename, chunk_number, &mut stream)
        .await
        .expect("the chunk is saved");
}

/// The measurement taken on the PHP.
pub fn measurement() -> Value {
    serde_json::from_str(include_str!("php-resumable.json")).expect("the measurement is a JSON")
}

/// The measurement taken on the preview of the PHP — PHP 8.5, GD 2.3.3: `php-resumable-preview.json`, 22 stored
/// files (`files`, their contents in hexadecimal under `contents`), what `ResumableService::getPreview()` gives for
/// 88 calls (`previews`) and what `ResumablePreviewHandler` answers to 97 requests (`requests`).
pub fn preview_measurement() -> Value {
    serde_json::from_str(include_str!("php-resumable-preview.json")).expect("the measurement is a JSON")
}

/// A content the measurement writes in hexadecimal.
pub fn hex(written: &str) -> Vec<u8> {
    (0..written.len())
        .step_by(2)
        .map(|position| u8::from_str_radix(&written[position..position + 2], 16).expect("two hexadecimal digits"))
        .collect()
}

/// `bin2hex()` of the PHP.
pub fn bin2hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The strings of a list of the measurement.
pub fn strings(list: &Value) -> Vec<String> {
    list.as_array()
        .expect("a list")
        .iter()
        .map(|item| item.as_str().expect("a string").to_string())
        .collect()
}

/// `random_bytes()` of the PHP, for a content no test knows beforehand: bytes drawn from the clock.
pub fn random_bytes(length: usize) -> Vec<u8> {
    let mut state = (nanoseconds() as u64) ^ (u64::from(std::process::id()) << 32) | 1;

    (0..length)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;

            (state >> 24) as u8
        })
        .collect()
}

/// `urlencode()` of the PHP.
pub fn urlencode(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b'.' => char::from(byte).to_string(),
            b' ' => "+".to_string(),
            _ => format!("%{byte:02X}"),
        })
        .collect()
}

#[cfg(feature = "axum")]
pub use app::{Answer, TestApp, fields};

/// The application of the functional tests — `tests/_app/public/index.php`: the upload and the deletion routed as
/// the README routes them, on a provider of the test.
#[cfg(feature = "axum")]
mod app {
    use std::sync::Arc;

    use axum::Router;
    use axum::body::{Body, to_bytes};
    use axum::http::{HeaderMap, Request, StatusCode};
    use axum::routing::{delete, get};
    use blackcube_fileprovider::FileProvider;
    use blackcube_resumablejs::{
        ResumableConfig, ResumableService, resumable_delete_handler, resumable_upload_handler,
    };
    use serde_json::Value;
    use tower::ServiceExt;

    use super::urlencode;

    const BOUNDARY: &str = "----blackcube-resumable-tests";

    pub const UPLOAD_ENDPOINT: &str = "/upload";
    pub const DELETE_ENDPOINT: &str = "/upload/delete";

    pub struct TestApp {
        router: Router,
    }

    /// What the application answered.
    pub struct Answer {
        pub status: StatusCode,
        pub headers: HeaderMap,
        pub body: String,
    }

    impl Answer {
        /// The body of the answer, read as a JSON.
        pub fn json(&self) -> Value {
            serde_json::from_str(&self.body).expect("the answer is a JSON")
        }

        /// A header of the answer; empty when it is not there.
        pub fn header(&self, name: &str) -> String {
            self.headers
                .get(name)
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default()
                .to_string()
        }
    }

    /// The fields Resumable.js posts with a chunk.
    pub fn fields<'a>(
        identifier: &'a str,
        filename: &'a str,
        chunk_number: &'a str,
        chunk_size: &'a str,
        total_size: &'a str,
        total_chunks: &'a str,
    ) -> Vec<(&'a str, &'a str)> {
        vec![
            ("resumableIdentifier", identifier),
            ("resumableFilename", filename),
            ("resumableChunkNumber", chunk_number),
            ("resumableChunkSize", chunk_size),
            ("resumableTotalSize", total_size),
            ("resumableTotalChunks", total_chunks),
        ]
    }

    impl TestApp {
        pub fn new(provider: &FileProvider) -> TestApp {
            let config = ResumableConfig {
                upload_endpoint: Some(UPLOAD_ENDPOINT.to_string()),
                preview_endpoint: Some("/upload/preview".to_string()),
                delete_endpoint: Some(DELETE_ENDPOINT.to_string()),
                ..ResumableConfig::default()
            };
            let service = Arc::new(ResumableService::new(provider.clone(), config));
            let router = Router::new()
                .route(
                    UPLOAD_ENDPOINT,
                    get(resumable_upload_handler)
                        .post(resumable_upload_handler)
                        .put(resumable_upload_handler)
                        .delete(resumable_upload_handler),
                )
                .route(DELETE_ENDPOINT, delete(resumable_delete_handler))
                .with_state(service);

            TestApp { router }
        }

        /// `$I->sendGet($endpoint, $params)`.
        pub async fn get(&self, endpoint: &str, params: &[(&str, &str)]) -> Answer {
            let request = Request::get(with_query(endpoint, params))
                .body(Body::empty())
                .expect("a request");

            self.send(request).await
        }

        /// `$I->sendPost($endpoint, $params, ['file' => $file])`: a multipart body, the chunk as `file`.
        pub async fn post(&self, endpoint: &str, params: &[(&str, &str)], file: Option<&[u8]>) -> Answer {
            self.send_multipart("POST", endpoint, params, file).await
        }

        pub async fn send_multipart(
            &self,
            method: &str,
            endpoint: &str,
            params: &[(&str, &str)],
            file: Option<&[u8]>,
        ) -> Answer {
            let request = Request::builder()
                .method(method)
                .uri(endpoint)
                .header("content-type", format!("multipart/form-data; boundary={BOUNDARY}"))
                .body(Body::from(multipart(params, file)))
                .expect("a request");

            self.send(request).await
        }

        /// A `POST` whose body is not a multipart one: the fields as a JSON, under its content type.
        pub async fn post_json(&self, endpoint: &str, params: &[(&str, &str)]) -> Answer {
            let body = params
                .iter()
                .map(|(name, value)| (name.to_string(), Value::String(value.to_string())))
                .collect::<serde_json::Map<String, Value>>();
            let request = Request::post(endpoint)
                .header("content-type", "application/json")
                .body(Body::from(Value::Object(body).to_string()))
                .expect("a request");

            self.send(request).await
        }

        /// `$I->sendDelete($uri)`.
        pub async fn delete(&self, uri: &str) -> Answer {
            let request = Request::delete(uri).body(Body::empty()).expect("a request");

            self.send(request).await
        }

        /// The deletion of a file by its name, as the Cests ask for it.
        pub async fn delete_name(&self, name: &str) -> Answer {
            self.delete(&format!("{DELETE_ENDPOINT}?name={}", urlencode(name)))
                .await
        }

        async fn send(&self, request: Request<Body>) -> Answer {
            let response = self.router.clone().oneshot(request).await.expect("an answer");
            let status = response.status();
            let headers = response.headers().clone();
            let bytes = to_bytes(response.into_body(), usize::MAX)
                .await
                .expect("the body of the answer");

            Answer {
                status,
                headers,
                body: String::from_utf8_lossy(&bytes).to_string(),
            }
        }
    }

    fn with_query(endpoint: &str, params: &[(&str, &str)]) -> String {
        let query = params
            .iter()
            .map(|(name, value)| format!("{}={}", urlencode(name), urlencode(value)))
            .collect::<Vec<String>>()
            .join("&");

        if query.is_empty() == true {
            endpoint.to_string()
        } else {
            format!("{endpoint}?{query}")
        }
    }

    fn multipart(params: &[(&str, &str)], file: Option<&[u8]>) -> Vec<u8> {
        let mut body = Vec::new();

        for (name, value) in params {
            body.extend(format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n").bytes());
            body.extend(value.bytes());
            body.extend(b"\r\n");
        }

        if let Some(contents) = file {
            body.extend(
                format!(
                    "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"blob\"\r\n\
                     Content-Type: application/octet-stream\r\n\r\n"
                )
                .bytes(),
            );
            body.extend(contents);
            body.extend(b"\r\n");
        }

        body.extend(format!("--{BOUNDARY}--\r\n").bytes());

        body
    }
}
