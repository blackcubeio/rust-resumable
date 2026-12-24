//! What the tests share: the filesystems of a test, under a folder or a prefix of its own —
//! `tests/Support/FlysystemHelper.php` of `blackcube/resumable` —, and the measurements taken on the PHP:
//! `php-resumable.json` (PHP 8.2: 43 names to clean, 26 names to tell an image or an SVG from, 4 sets of names in the
//! natural order, 67 cases of the service; its 24 integers to cast and its 59 answers of the handlers are played in
//! `axum-resumablejs`) and `php-resumable-preview.json` (PHP 8.5: 88 previews of the service; its 97 answers of the
//! handler are played in `axum-resumablejs`). A measurement: never edited to make a test pass. No mock: the files
//! are written on the disk, the objects in a bucket.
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
