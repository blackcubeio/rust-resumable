//! THE MEASURED ANSWERS of blackcube/resumable — what its `ResumableUploadHandler` and its `ResumableDeleteHandler`
//! were measured to answer on their edges (`requests` of `tests/support/php-resumable.json`), asked again here to
//! the two handlers on a real axum `Router`, request by request: the status, the content type and the body of each
//! answer compared with what the PHP gave. The measurement was taken on local filesystems: so are the requests
//! played. The other headers of an answer (its length) are the server's: they are not compared.

mod support;

use blackcube_fileprovider::{FileConfig, FileProvider, Filesystem};
use blackcube_php_compat::php_integer;
use serde_json::{Value, json};
use support::{Answer, TestApp};

const UPLOAD_ENDPOINT: &str = "/upload";

/// An answer as the measurement writes it.
fn written(answer: &Answer) -> Value {
    let content_type = answer.header("content-type");
    let headers = if content_type.is_empty() == true {
        json!([])
    } else {
        json!({ "content-type": content_type })
    };

    json!({ "status": answer.status.as_u16(), "headers": headers, "body": answer.body })
}

fn expect_answer(measurement: &Value, name: &str, answer: &Answer) {
    assert_eq!(written(answer), measurement["requests"][name], "{name}");
}

fn expect_result(measurement: &Value, name: &str, result: Value) {
    assert_eq!(json!({ "result": result }), measurement["requests"][name], "{name}");
}

/// The parameters of the test of a chunk.
fn test<'a>(identifier: &'a str, filename: &'a str, chunk_number: &'a str) -> Vec<(&'a str, &'a str)> {
    vec![
        ("resumableIdentifier", identifier),
        ("resumableFilename", filename),
        ("resumableChunkNumber", chunk_number),
    ]
}

/// The fields of a chunk, as the measurement posts them.
fn fields<'a>(
    identifier: &'a str,
    filename: &'a str,
    chunk_number: &'a str,
    total_chunks: &'a str,
) -> Vec<(&'a str, &'a str)> {
    support::fields(identifier, filename, chunk_number, "524288", "100", total_chunks)
}

fn without<'a>(params: Vec<(&'a str, &'a str)>, name: &str) -> Vec<(&'a str, &'a str)> {
    params.into_iter().filter(|(known, _)| *known != name).collect()
}

async fn text(provider: &FileProvider, path: &str) -> Value {
    let contents = provider.read(path).await.expect("the file is read");

    Value::String(String::from_utf8(contents).expect("a text"))
}

async fn write(provider: &FileProvider, path: &str) {
    provider
        .write(path, b"x", FileConfig::default())
        .await
        .expect("the file is written");
}

#[test]
fn chunk_numbers_are_cast_as_the_php_casts_them() {
    let measurement = support::measurement();
    let integers = measurement["integers"].as_array().expect("the integers to cast");

    assert_eq!(integers.len(), 24);

    for integer in integers {
        let value = integer["value"].as_str().expect("a value");

        assert_eq!(json!(php_integer(value)), integer["integer"], "{value:?}");
    }
}

#[tokio::test]
async fn upload_handler_answers_as_the_php_answers() {
    let measurement = support::measurement();
    let files = support::test_files();
    let provider = files.create_local_provider("requests");
    let app = TestApp::new(&provider);
    let tree = || json!(files.tree("requests"));

    for (name, params) in [
        ("testWithoutParameters", Vec::new()),
        (
            "testWithoutIdentifier",
            without(test("r-1", "test.txt", "1"), "resumableIdentifier"),
        ),
        (
            "testWithoutFilename",
            without(test("r-1", "test.txt", "1"), "resumableFilename"),
        ),
        (
            "testWithoutChunkNumber",
            without(test("r-1", "test.txt", "1"), "resumableChunkNumber"),
        ),
        // An identifier sent as a list (`resumableIdentifier[]`): no identifier.
        (
            "testIdentifierAsList",
            [
                vec![("resumableIdentifier[]", "r-1")],
                without(test("r-1", "test.txt", "1"), "resumableIdentifier"),
            ]
            .concat(),
        ),
        ("testAbsent", test("r-1", "test.txt", "1")),
    ] {
        expect_answer(&measurement, name, &app.get(UPLOAD_ENDPOINT, &params).await);
    }

    let answer = app
        .post(UPLOAD_ENDPOINT, &fields("r-1", "test.txt", "1", "2"), Some(b"FIRST-"))
        .await;
    expect_answer(&measurement, "uploadFirstOfTwo", &answer);

    for (name, params) in [
        ("testPresent", test("r-1", "test.txt", "1")),
        ("testSecondAbsent", test("r-1", "test.txt", "2")),
        ("testChunkNumberNotANumber", test("r-1", "test.txt", "abc")),
        ("testChunkNumberWithText", test("r-1", "test.txt", "1abc")),
        ("testEmptyIdentifier", test("", "test.txt", "1")),
        ("testEmptyFilename", test("r-1", "", "1")),
    ] {
        expect_answer(&measurement, name, &app.get(UPLOAD_ENDPOINT, &params).await);
    }

    let answer = app
        .post(UPLOAD_ENDPOINT, &fields("r-1", "test.txt", "1", "2"), Some(b"CHANGED"))
        .await;
    expect_answer(&measurement, "uploadFirstAgainIsIgnored", &answer);
    expect_result(
        &measurement,
        "uploadFirstAgainIsIgnoredContent",
        text(&provider, "@bltmp/r-1/test.txt.part1").await,
    );

    let answer = app
        .post(UPLOAD_ENDPOINT, &fields("r-1", "test.txt", "2", "2"), Some(b"SECOND"))
        .await;
    expect_answer(&measurement, "uploadSecondOfTwo", &answer);
    expect_result(
        &measurement,
        "uploadSecondOfTwoContent",
        text(&provider, "@bltmp/test.txt").await,
    );
    expect_result(&measurement, "uploadSecondOfTwoTree", tree());

    let answer = app
        .post(UPLOAD_ENDPOINT, &fields("r-2", "small.txt", "1", "1"), Some(b"SMALL"))
        .await;
    expect_answer(&measurement, "uploadSingle", &answer);

    let answer = app
        .post(UPLOAD_ENDPOINT, &fields("r-2", "small.txt", "1", "1"), Some(b"AGAIN"))
        .await;
    expect_answer(&measurement, "uploadSingleAgain", &answer);
    expect_result(
        &measurement,
        "uploadSingleAgainContent",
        text(&provider, "@bltmp/small.txt").await,
    );

    let answer = app
        .post(
            UPLOAD_ENDPOINT,
            &fields("r-3", "../../../etc/passwd", "1", "1"),
            Some(b"PASSWD"),
        )
        .await;
    expect_answer(&measurement, "uploadDirtyFilename", &answer);

    let answer = app
        .post(
            UPLOAD_ENDPOINT,
            &fields("r-4", "my photo (1).jpg", "1", "2"),
            Some(b"PHOTO"),
        )
        .await;
    expect_answer(&measurement, "uploadSpacedFilename", &answer);
    expect_answer(
        &measurement,
        "testSpacedFilename",
        &app.get(UPLOAD_ENDPOINT, &test("r-4", "my photo (1).jpg", "1")).await,
    );
    expect_answer(
        &measurement,
        "testSpacedFilenameClean",
        &app.get(UPLOAD_ENDPOINT, &test("r-4", "my_photo_1_.jpg", "1")).await,
    );
    expect_result(&measurement, "uploadSpacedFilenameTree", tree());

    let answer = app
        .post(UPLOAD_ENDPOINT, &fields("r-5", "test.txt", "1", "1"), None)
        .await;
    expect_answer(&measurement, "uploadWithoutFile", &answer);

    for (name, field) in [
        ("uploadWithoutIdentifier", "resumableIdentifier"),
        ("uploadWithoutFilename", "resumableFilename"),
        ("uploadWithoutChunkNumber", "resumableChunkNumber"),
        ("uploadWithoutTotalChunks", "resumableTotalChunks"),
    ] {
        let answer = app
            .post(
                UPLOAD_ENDPOINT,
                &without(fields("r-5", "test.txt", "1", "1"), field),
                Some(b"X"),
            )
            .await;
        expect_answer(&measurement, name, &answer);
    }

    let answer = app
        .post(
            UPLOAD_ENDPOINT,
            &without(fields("r-6", "nosize.txt", "1", "1"), "resumableChunkSize"),
            Some(b"NOSIZE"),
        )
        .await;
    expect_answer(&measurement, "uploadWithoutChunkSize", &answer);

    // A body PHP does not parse: one that is not a multipart one.
    let answer = app
        .post_json(UPLOAD_ENDPOINT, &fields("r-5", "test.txt", "1", "1"))
        .await;
    expect_answer(&measurement, "uploadUnparsedBody", &answer);

    let answer = app.post(UPLOAD_ENDPOINT, &[], Some(b"X")).await;
    expect_answer(&measurement, "uploadEmptyBody", &answer);

    for (name, params, contents) in [
        ("uploadTotalChunksZero", fields("r-7", "zero.txt", "1", "0"), "ZERO"),
        (
            "uploadTotalChunksNotANumber",
            fields("r-8", "nan.txt", "1", "abc"),
            "NAN",
        ),
        (
            "uploadChunkBeyondTotal",
            fields("r-9", "beyond.txt", "5", "1"),
            "BEYOND",
        ),
        (
            "uploadChunkNumberNotANumber",
            fields("r-10", "zeroth.txt", "abc", "1"),
            "ZEROTH",
        ),
        ("uploadEmptyChunk", fields("r-11", "void.txt", "1", "1"), ""),
    ] {
        let answer = app.post(UPLOAD_ENDPOINT, &params, Some(contents.as_bytes())).await;
        expect_answer(&measurement, name, &answer);
    }

    expect_result(
        &measurement,
        "uploadEmptyChunkSize",
        json!(
            provider
                .file_size("@bltmp/void.txt")
                .await
                .expect("the size of the file")
        ),
    );

    // Any method that is not GET uploads.
    let answer = app
        .send_multipart(
            "PUT",
            UPLOAD_ENDPOINT,
            &fields("r-12", "put.txt", "1", "1"),
            Some(b"PUT"),
        )
        .await;
    expect_answer(&measurement, "uploadByPut", &answer);
    expect_answer(
        &measurement,
        "uploadByDeleteWithoutBody",
        &app.delete(UPLOAD_ENDPOINT).await,
    );
    expect_result(&measurement, "uploadTree", tree());

    // A name cleaned to nothing: the PHP lets the `UnableToWriteFile` of the assembly through to the error handler
    // of the application, the handler answers a 500 here.
    let answer = app
        .post(UPLOAD_ENDPOINT, &fields("r-13", "....", "1", "1"), Some(b"NOTHING"))
        .await;
    assert_eq!(
        measurement["requests"]["uploadFilenameCleanedToNothing"]["error"]["name"],
        json!("UnableToWriteFile")
    );
    assert_eq!(answer.status.as_u16(), 500);
    assert_eq!(answer.body, "");
    expect_result(&measurement, "uploadFilenameCleanedToNothingTree", tree());
}

#[tokio::test]
async fn delete_handler_answers_as_the_php_answers() {
    let measurement = support::measurement();
    let files = support::test_files();
    let provider = files.create_local_provider("requests");
    let app = TestApp::new(&provider);
    let is_there = |path: &'static str| {
        let provider = provider.clone();

        async move { json!(provider.file_exists(path).await.expect("the file is looked for")) }
    };

    write(&provider, "@bltmp/todelete.txt").await;
    write(&provider, "@bltmp/sub/file.txt").await;
    write(&provider, "@blfs/protected.txt").await;

    expect_answer(
        &measurement,
        "deleteExisting",
        &app.delete_name("@bltmp/todelete.txt").await,
    );
    expect_result(
        &measurement,
        "deleteExistingGone",
        is_there("@bltmp/todelete.txt").await,
    );
    expect_answer(
        &measurement,
        "deleteAgain",
        &app.delete_name("@bltmp/todelete.txt").await,
    );
    expect_answer(
        &measurement,
        "deleteMissing",
        &app.delete_name("@bltmp/notfound.txt").await,
    );
    expect_answer(&measurement, "deleteWithoutName", &app.delete("/upload/delete").await);
    expect_answer(
        &measurement,
        "deleteEmptyName",
        &app.delete("/upload/delete?name=").await,
    );
    expect_answer(
        &measurement,
        "deleteOtherAlias",
        &app.delete_name("@blfs/protected.txt").await,
    );
    expect_result(
        &measurement,
        "deleteOtherAliasKept",
        is_there("@blfs/protected.txt").await,
    );

    for (name, path) in [
        ("deleteClimbingOut", "@bltmp/../outside.txt"),
        ("deleteWithoutAlias", "todelete.txt"),
        ("deleteAliasAlone", "@bltmp"),
        ("deleteUnknownAlias", "@unknown/file.txt"),
        ("deleteInSubfolder", "@bltmp/sub/file.txt"),
    ] {
        expect_answer(&measurement, name, &app.delete_name(path).await);
    }

    expect_result(
        &measurement,
        "deleteInSubfolderGone",
        is_there("@bltmp/sub/file.txt").await,
    );
}
