//! THE DELETE ROUTE of blackcube/resumable — the tests of its `ResumableDeleteCest`, on the application of the
//! functional tests: `resumable_delete_handler` on a real axum `Router`, the temporary store on the filesystem
//! `FILESYSTEM_TYPE` tells. No mock.
//!
//! Where the Cest asks the preview route whether a file is there (`200` before the deletion, `404` after), the file
//! is looked for in the temporary store here: the preview route comes with the preview.

mod support;

use axum::http::StatusCode;
use blackcube_fileprovider::{FileProvider, Filesystem};
use support::TestApp;

const UPLOAD_ENDPOINT: &str = "/upload";
const DELETE_ENDPOINT: &str = "/upload/delete";

/// Helper to upload a file and get its final filename.
async fn upload_file(app: &TestApp, test_file: &[u8], filename: &str) -> String {
    let identifier = support::uniqid("delete-");
    let answer = app
        .post(
            UPLOAD_ENDPOINT,
            &support::fields(&identifier, filename, "1", "524288", &test_file.len().to_string(), "1"),
            Some(test_file),
        )
        .await;

    answer.json()["finalFilename"]
        .as_str()
        .expect("the final filename")
        .to_string()
}

async fn is_there(provider: &FileProvider, final_filename: &str) -> bool {
    provider
        .file_exists(&format!("@bltmp/{final_filename}"))
        .await
        .expect("the file is looked for")
}

/// Delete temporary file from @bltmp.
#[tokio::test]
async fn delete_tmp_file() {
    let files = support::test_files();
    let provider = files.create_provider();
    let app = TestApp::new(&provider);
    let test_file = support::random_bytes(100);
    let final_filename = upload_file(&app, &test_file, "todelete.txt").await;

    assert!(is_there(&provider, &final_filename).await == true);

    let answer = app.delete_name(&format!("@bltmp/{final_filename}")).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);

    assert!(is_there(&provider, &final_filename).await == false);
}

/// Cannot delete @blfs files (forbidden).
#[tokio::test]
async fn cannot_delete_fs_file() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());

    let answer = app.delete_name("@blfs/protected.txt").await;

    assert_eq!(answer.status, StatusCode::FORBIDDEN);
}

/// Delete non-existent file returns 204 (idempotent).
#[tokio::test]
async fn delete_non_existent() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());

    let answer = app.delete_name("@bltmp/notfound.txt").await;

    assert_eq!(answer.status, StatusCode::NO_CONTENT);
}

/// Delete without name parameter returns 400.
#[tokio::test]
async fn delete_missing_param() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());

    let answer = app.delete(DELETE_ENDPOINT).await;

    assert_eq!(answer.status, StatusCode::BAD_REQUEST);
}

/// Delete with empty name returns 400.
#[tokio::test]
async fn delete_empty_name() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());

    let answer = app.delete(&format!("{DELETE_ENDPOINT}?name=")).await;

    assert_eq!(answer.status, StatusCode::BAD_REQUEST);
}

/// Path traversal is blocked.
#[tokio::test]
async fn delete_path_traversal() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());

    let answer = app.delete_name("@bltmp/../outside.txt").await;

    assert_eq!(answer.status, StatusCode::FORBIDDEN);
}

/// Delete image file. The Cest draws a PNG: what the file holds matters to the preview alone, its name makes it an
/// image here.
#[tokio::test]
async fn delete_image_file() {
    let files = support::test_files();
    let provider = files.create_provider();
    let app = TestApp::new(&provider);
    let image = support::random_bytes(300);
    let final_filename = upload_file(&app, &image, "photo.png").await;

    assert!(is_there(&provider, &final_filename).await == true);

    let answer = app.delete_name(&format!("@bltmp/{final_filename}")).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);

    assert!(is_there(&provider, &final_filename).await == false);
}

/// Multiple deletes of same file (idempotent).
#[tokio::test]
async fn delete_multiple_times() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let test_file = support::random_bytes(50);
    let final_filename = upload_file(&app, &test_file, "multi.txt").await;
    let name = format!("@bltmp/{final_filename}");

    let answer = app.delete_name(&name).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);

    let answer = app.delete_name(&name).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);

    let answer = app.delete_name(&name).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);
}
