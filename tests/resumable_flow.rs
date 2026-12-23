//! THE COMPLETE FLOWS of blackcube/resumable — the tests of its `ResumableFlowCest`, on the application of the
//! functional tests: the two routes on a real axum `Router`, the temporary store on the filesystem `FILESYSTEM_TYPE`
//! tells. No mock.
//!
//! Where the Cest asks the preview route whether a file is there, the file is looked for in the temporary store
//! here; its case `uploadAndPreviewSvg` comes with the preview.

mod support;

use axum::http::StatusCode;
use blackcube_fileprovider::{FileProvider, Filesystem};
use serde_json::json;
use support::TestApp;

const UPLOAD_ENDPOINT: &str = "/upload";

async fn is_there(provider: &FileProvider, final_filename: &str) -> bool {
    provider
        .file_exists(&format!("@bltmp/{final_filename}"))
        .await
        .expect("the file is looked for")
}

/// Complete flow: upload → the file is there → delete.
#[tokio::test]
async fn full_upload_flow() {
    let files = support::test_files();
    let provider = files.create_provider();
    let app = TestApp::new(&provider);
    let test_file = support::random_bytes(450);
    let identifier = support::uniqid("flow-");

    let answer = app
        .post(
            UPLOAD_ENDPOINT,
            &support::fields(
                &identifier,
                "photo.png",
                "1",
                "524288",
                &test_file.len().to_string(),
                "1",
            ),
            Some(&test_file),
        )
        .await;

    assert_eq!(answer.status, StatusCode::OK);
    let response = answer.json();
    assert_eq!(response["complete"], json!(true));

    let final_filename = response["finalFilename"].as_str().expect("the final filename");
    assert!(final_filename.is_empty() == false);

    assert!(is_there(&provider, final_filename).await == true);
    assert_eq!(
        provider
            .read(&format!("@bltmp/{final_filename}"))
            .await
            .expect("the file is read"),
        test_file
    );

    let answer = app.delete_name(&format!("@bltmp/{final_filename}")).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);

    assert!(is_there(&provider, final_filename).await == false);
}

/// Multi-chunk upload flow.
#[tokio::test]
async fn multi_chunk_upload_flow() {
    let files = support::test_files();
    let provider = files.create_provider();
    let app = TestApp::new(&provider);
    let chunk_size = 500;
    let total_size = 1200;
    let test_file = support::random_bytes(total_size);
    let identifier = support::uniqid("multi-flow-");
    let chunks = test_file.chunks(chunk_size).collect::<Vec<&[u8]>>();
    let num_chunks = chunks.len();
    let mut final_filename = None;

    for (index, chunk) in chunks.iter().enumerate() {
        let answer = app
            .post(
                UPLOAD_ENDPOINT,
                &support::fields(
                    &identifier,
                    "largefile.bin",
                    &(index + 1).to_string(),
                    &chunk_size.to_string(),
                    &total_size.to_string(),
                    &num_chunks.to_string(),
                ),
                Some(chunk),
            )
            .await;

        assert_eq!(answer.status, StatusCode::OK);

        let response = answer.json();
        if response["complete"] == json!(true) {
            final_filename = response["finalFilename"].as_str().map(str::to_string);
        }
    }

    let final_filename = final_filename.expect("Upload should be complete");

    assert!(is_there(&provider, &final_filename).await == true);
    assert_eq!(
        provider
            .read(&format!("@bltmp/{final_filename}"))
            .await
            .expect("the file is read"),
        test_file
    );

    let answer = app.delete_name(&format!("@bltmp/{final_filename}")).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);
}

/// Resume interrupted upload (test chunk existence via GET).
#[tokio::test]
async fn resume_interrupted_upload() {
    let files = support::test_files();
    let app = TestApp::new(&files.create_provider());
    let chunk_size = 400;
    let total_size = 1000;
    let test_file = support::random_bytes(total_size);
    let identifier = support::uniqid("resume-flow-");
    let chunks = test_file.chunks(chunk_size).collect::<Vec<&[u8]>>();
    let num_chunks = chunks.len().to_string();
    let chunk_size = chunk_size.to_string();
    let total_size = total_size.to_string();
    let test = |chunk_number: &'static str| {
        vec![
            ("resumableIdentifier", identifier.as_str()),
            ("resumableFilename", "resume.bin"),
            ("resumableChunkNumber", chunk_number),
        ]
    };

    let answer = app
        .post(
            UPLOAD_ENDPOINT,
            &support::fields(&identifier, "resume.bin", "1", &chunk_size, &total_size, &num_chunks),
            Some(chunks[0]),
        )
        .await;
    assert_eq!(answer.status, StatusCode::OK);
    assert_eq!(answer.json()["complete"], json!(false));

    let answer = app.get(UPLOAD_ENDPOINT, &test("1")).await;
    assert_eq!(answer.status, StatusCode::OK);

    let answer = app.get(UPLOAD_ENDPOINT, &test("2")).await;
    assert_eq!(answer.status, StatusCode::NO_CONTENT);

    let mut response = json!(null);

    for (index, chunk) in chunks.iter().enumerate().skip(1) {
        let answer = app
            .post(
                UPLOAD_ENDPOINT,
                &support::fields(
                    &identifier,
                    "resume.bin",
                    &(index + 1).to_string(),
                    &chunk_size,
                    &total_size,
                    &num_chunks,
                ),
                Some(chunk),
            )
            .await;
        assert_eq!(answer.status, StatusCode::OK);

        response = answer.json();
    }

    assert_eq!(response["complete"], json!(true));
    assert!(
        response["finalFilename"]
            .as_str()
            .is_some_and(|name| name.is_empty() == false)
            == true
    );
}

/// Upload multiple files sequentially.
#[tokio::test]
async fn upload_multiple_files() {
    let files = support::test_files();
    let provider = files.create_provider();
    let app = TestApp::new(&provider);
    let mut uploaded_files = Vec::new();

    for name in ["image1.png", "document.txt", "image2.jpg"] {
        let identifier = support::uniqid("multi-");
        let test_file = support::random_bytes(200);

        let answer = app
            .post(
                UPLOAD_ENDPOINT,
                &support::fields(&identifier, name, "1", "524288", &test_file.len().to_string(), "1"),
                Some(&test_file),
            )
            .await;

        assert_eq!(answer.status, StatusCode::OK);
        let response = answer.json();
        assert_eq!(response["complete"], json!(true));

        uploaded_files.push(
            response["finalFilename"]
                .as_str()
                .expect("the final filename")
                .to_string(),
        );
    }

    for filename in &uploaded_files {
        assert!(is_there(&provider, filename).await == true);
    }

    for filename in &uploaded_files {
        let answer = app.delete_name(&format!("@bltmp/{filename}")).await;
        assert_eq!(answer.status, StatusCode::NO_CONTENT);
    }
}
