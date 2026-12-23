//! THE UPLOAD ROUTE of blackcube/resumable — the tests of its `ResumableUploadCest`, on the application of the
//! functional tests: `resumable_upload_handler` on a real axum `Router`, the temporary store on the filesystem
//! `FILESYSTEM_TYPE` tells. No mock.

mod support;

use axum::http::StatusCode;
use serde_json::{Value, json};
use support::TestApp;

const ENDPOINT: &str = "/upload";

/// Upload small file (single chunk).
#[tokio::test]
async fn upload_single_chunk() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let test_file = support::random_bytes(1024);
    let identifier = support::uniqid("test-");

    let answer = app
        .post(
            ENDPOINT,
            &support::fields(&identifier, "small.txt", "1", "524288", "1024", "1"),
            Some(&test_file),
        )
        .await;

    assert_eq!(answer.status, StatusCode::OK);
    let response = answer.json();
    assert_eq!(response["complete"], json!(true));
    assert!(response["complete"].is_boolean() == true);
    assert!(response["finalFilename"].is_string() == true);
}

/// Upload large file (multiple chunks).
#[tokio::test]
async fn upload_multiple_chunks() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let chunk_size = 512;
    let total_size = 1500;
    let test_file = support::random_bytes(total_size);
    let identifier = support::uniqid("multi-");
    let chunks = test_file.chunks(chunk_size).collect::<Vec<&[u8]>>();
    let num_chunks = chunks.len();

    for (index, chunk) in chunks.iter().enumerate() {
        let answer = app
            .post(
                ENDPOINT,
                &support::fields(
                    &identifier,
                    "large.bin",
                    &(index + 1).to_string(),
                    &chunk_size.to_string(),
                    &total_size.to_string(),
                    &num_chunks.to_string(),
                ),
                Some(chunk),
            )
            .await;

        assert_eq!(answer.status, StatusCode::OK);
        assert_eq!(answer.json()["complete"], json!(index + 1 == num_chunks));
    }
}

/// Test chunk existence check (GET for resume), with an incomplete multi-chunk upload.
#[tokio::test]
async fn test_chunk_exists() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let identifier = support::uniqid("resume-");
    let chunk_size = 400;
    let total_size = 1000;
    let test = |chunk_number: &'static str| {
        vec![
            ("resumableIdentifier", identifier.as_str()),
            ("resumableFilename", "test.txt"),
            ("resumableChunkNumber", chunk_number),
        ]
    };

    let answer = app.get(ENDPOINT, &test("1")).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);

    let test_file = support::random_bytes(total_size);
    let chunks = test_file.chunks(chunk_size).collect::<Vec<&[u8]>>();

    let answer = app
        .post(
            ENDPOINT,
            &support::fields(
                &identifier,
                "test.txt",
                "1",
                &chunk_size.to_string(),
                &total_size.to_string(),
                &chunks.len().to_string(),
            ),
            Some(chunks[0]),
        )
        .await;
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.json()["complete"], json!(false));

    let answer = app.get(ENDPOINT, &test("1")).await;
    assert_eq!(answer.status, StatusCode::OK);

    let answer = app.get(ENDPOINT, &test("2")).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);
}

/// Test missing parameters return 400.
#[tokio::test]
async fn upload_missing_params() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());

    let answer = app.get(ENDPOINT, &[]).await;

    assert_eq!(answer.status, StatusCode::BAD_REQUEST);
}

/// Test filename sanitization (path traversal in filename).
#[tokio::test]
async fn upload_sanitizes_filename() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let test_file = support::random_bytes(100);
    let identifier = support::uniqid("sanitize-");

    let answer = app
        .post(
            ENDPOINT,
            &support::fields(&identifier, "../../../etc/passwd", "1", "524288", "100", "1"),
            Some(&test_file),
        )
        .await;

    assert_eq!(answer.status, StatusCode::OK);
    let response = answer.json();
    let final_filename = response["finalFilename"]
        .as_str()
        .expect("Response should have finalFilename");

    assert!(final_filename.contains("..") == false);
    assert!(final_filename.contains('/') == false);
}

/// Test upload without file returns 400.
#[tokio::test]
async fn upload_without_file() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let identifier = support::uniqid("nofile-");

    let answer = app
        .post(
            ENDPOINT,
            &support::fields(&identifier, "test.txt", "1", "524288", "100", "1"),
            None,
        )
        .await;

    assert_eq!(answer.status, StatusCode::BAD_REQUEST);
}

/// Test duplicate chunk is ignored.
#[tokio::test]
async fn upload_duplicate_chunk_ignored() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let test_file = support::random_bytes(100);
    let identifier = support::uniqid("dup-");
    let fields = support::fields(&identifier, "dup.txt", "1", "524288", "100", "1");

    let answer = app.post(ENDPOINT, &fields, Some(&test_file)).await;
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.json()["complete"], Value::Bool(true));

    let answer = app.post(ENDPOINT, &fields, Some(&test_file)).await;
    assert_eq!(answer.status, StatusCode::OK);
}

/// Test a body that is not a multipart one returns 400 instead of failing.
#[tokio::test]
async fn upload_unparsable_body() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let identifier = support::uniqid("json-");

    let answer = app
        .post_json(
            ENDPOINT,
            &support::fields(&identifier, "test.txt", "1", "524288", "100", "1"),
        )
        .await;

    assert_eq!(answer.status, StatusCode::BAD_REQUEST);
}
