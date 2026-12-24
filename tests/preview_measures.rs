//! THE PREVIEW AGAINST THE PHP — `php-resumable-preview.json` holds what `ResumableService::getPreview()` of
//! blackcube/resumable gave, PHP 8.5 and GD 2.3.3, for 88 calls over 22 stored files (images under several
//! extensions, an SVG, a PDF, texts, a text named as an image) and over names nothing answers to: the MIME type, the
//! name, and the content — its length, its SHA-1, its size when it is an image — or the error raised. Each call is
//! played again here, the stored files on local filesystems as the measurement was taken.
//!
//! What is compared: the MIME type, the name and the errors as they are; a content that comes as it is stored byte
//! for byte, by its length and its SHA-1; a thumbnail by its format and its size, its pixels being the matter of
//! `blackcube-fileprovider`.

mod support;

use std::collections::BTreeSet;

use blackcube_fileprovider::{FileConfig, FileProvider, Filesystem};
use blackcube_resumablejs::{ResumableConfig, ResumableError, ResumableService};
use serde_json::Value;
use sha1::{Digest, Sha1};
use support::TestFiles;
use tokio::io::AsyncReadExt;

/// `sha1()` of the PHP.
fn sha1(contents: &[u8]) -> String {
    support::bin2hex(Sha1::digest(contents).as_slice())
}

/// The content of a kind of stored file of the measurement.
fn content(measurement: &Value, kind: &Value) -> Vec<u8> {
    let kind = kind.as_str().expect("a kind of content");

    support::hex(
        measurement["contents"][kind]
            .as_str()
            .expect("a content of the measurement"),
    )
}

/// The provider of the measurement: `@bltmp` and `@blfs` on local folders of the test, its files written.
async fn measured_provider(files: &TestFiles, measurement: &Value) -> FileProvider {
    let provider = files.create_local_provider("preview");

    for (path, kind) in measurement["files"].as_object().expect("the measurement has files") {
        provider
            .write(path, &content(measurement, kind), FileConfig::default())
            .await
            .expect("a file of the measurement is written");
    }

    provider
}

/// A configuration of the measurement, by its name: the size of its thumbnails.
fn config(measurement: &Value, name: &Value) -> ResumableConfig {
    let config = &measurement["configs"][name.as_str().expect("a configuration has a name")];
    let size = |name: &str| u32::try_from(config[name].as_u64().expect("a size")).expect("a size in pixels");

    ResumableConfig {
        thumbnail_width: size("thumbnailWidth"),
        thumbnail_height: size("thumbnailHeight"),
        ..ResumableConfig::default()
    }
}

/// The SHA-1 of the contents as they are stored.
fn untouched(measurement: &Value) -> BTreeSet<String> {
    measurement["contents"]
        .as_object()
        .expect("the measurement has contents")
        .values()
        .map(|written| sha1(&support::hex(written.as_str().expect("a content"))))
        .collect()
}

/// What a preview gave: its MIME type, its name, its content read to its end.
async fn preview(
    service: &ResumableService,
    name: &str,
    original: bool,
) -> Result<Option<(String, String, Vec<u8>)>, ResumableError> {
    match service.get_preview(name, original).await? {
        Some(mut preview) => {
            let mut contents = Vec::new();

            preview
                .stream
                .read_to_end(&mut contents)
                .await
                .expect("the stream of a preview is read to its end");

            Ok(Some((preview.mime_type, preview.filename, contents)))
        }
        None => Ok(None),
    }
}

/// What differs between a content and what the PHP measured of its own.
fn compare_content(measured: &Value, untouched: &BTreeSet<String>, contents: &[u8]) -> Vec<String> {
    let mut differences = Vec::new();
    let measured_sha1 = measured["sha1"].as_str().expect("a content has a SHA-1");

    if untouched.contains(measured_sha1) == true {
        if sha1(contents) != measured_sha1 || Some(contents.len() as u64) != measured["length"].as_u64() {
            differences.push(format!(
                "{} bytes {}, the PHP {} bytes {measured_sha1}",
                contents.len(),
                sha1(contents),
                measured["length"]
            ));
        }
    } else {
        let head = support::hex(measured["head"].as_str().expect("a content has a head"));
        let format = image::guess_format(contents).ok();

        if format.is_none() == true || format != image::guess_format(&head).ok() {
            differences.push(format!("format {format:?}, head of the PHP {}", measured["head"]));
        } else {
            let size = image::load_from_memory(contents)
                .map(|image| [u64::from(image.width()), u64::from(image.height())])
                .ok();

            if size
                != Some([
                    measured["width"].as_u64().unwrap_or(0),
                    measured["height"].as_u64().unwrap_or(0),
                ])
            {
                differences.push(format!(
                    "size {size:?}, the PHP {}x{}",
                    measured["width"], measured["height"]
                ));
            }
        }
    }

    differences
}

/// What differs between an answer and the case of the measurement.
fn compare(
    case: &Value,
    untouched: &BTreeSet<String>,
    answer: Result<Option<(String, String, Vec<u8>)>, ResumableError>,
) -> Vec<String> {
    let error = case.get("error");
    let result = case.get("result").filter(|result| result.is_null() == false);

    match (error, result, answer) {
        (Some(error), _, Err(refused)) => {
            if error["name"] == refused.name() && error["message"] == refused.message() {
                Vec::new()
            } else {
                vec![format!(
                    "error {}: {}, the PHP {error}",
                    refused.name(),
                    refused.message()
                )]
            }
        }
        (Some(error), _, Ok(_)) => vec![format!("a preview or none, the PHP raises {error}")],
        (None, _, Err(refused)) => vec![format!(
            "error {}: {}, the PHP raises none",
            refused.name(),
            refused.message()
        )],
        (None, None, Ok(None)) => Vec::new(),
        (None, None, Ok(Some((mime_type, filename, _)))) => {
            vec![format!("{mime_type} {filename:?}, the PHP gives none")]
        }
        (None, Some(measured), Ok(None)) => vec![format!("none, the PHP gives {measured}")],
        (None, Some(measured), Ok(Some((mime_type, filename, contents)))) => {
            let mut differences = compare_content(measured, untouched, &contents);

            if measured["mimeType"] != mime_type.as_str() {
                differences.push(format!("MIME type {mime_type}, the PHP {}", measured["mimeType"]));
            }
            if measured["filename"] != filename.as_str() {
                differences.push(format!("name {filename:?}, the PHP {}", measured["filename"]));
            }

            differences
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn every_preview_of_the_measurement_is_given_as_the_php_gives_it() {
    let files = support::test_files();
    let measurement = support::preview_measurement();
    let provider = measured_provider(&files, &measurement).await;
    let untouched = untouched(&measurement);
    let cases = measurement["previews"]
        .as_array()
        .expect("the measurement has previews");
    let mut differences = Vec::new();

    for (index, case) in cases.iter().enumerate() {
        let service = ResumableService::new(provider.clone(), config(&measurement, &case["config"]));
        let name = case["name"].as_str().expect("a case has a name");
        let original = case["original"]
            .as_bool()
            .expect("a case tells whether the original is asked");
        let answer = preview(&service, name, original).await;

        for difference in compare(case, &untouched, answer) {
            differences.push(format!(
                "#{index} {} {name:?} original {original}: {difference}",
                case["config"]
            ));
        }
    }

    assert_eq!(cases.len(), 88);
    assert_eq!(
        measurement["files"]
            .as_object()
            .expect("the measurement has files")
            .len(),
        22
    );
    assert!(
        differences.is_empty(),
        "{} differences with the PHP:\n{}",
        differences.len(),
        differences.join("\n")
    );
}
