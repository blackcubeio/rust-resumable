//! THE DOCUMENTED EXAMPLES of blackcube/resumable — the tests of its `ResumableDocCest` (the examples of
//! `docs/api-resumable.md`), on the provider of the Cest: `@bltmp` and `@blfs` on the filesystem `FILESYSTEM_TYPE`
//! tells. Where the Cest writes its `tests/data/test-image.jpg`, the JPEG of the measurement of the preview
//! (`php-resumable-preview.json`) is written.

mod support;

use blackcube_fileprovider::{FileConfig, Filesystem};
use blackcube_resumablejs::{ResumableConfig, ResumableError, ResumableService};
use tokio::io::AsyncReadExt;

#[test]
fn resumable_config_constructor() {
    let config = ResumableConfig {
        chunk_size: 524_288,
        upload_endpoint: Some("/upload".to_string()),
        preview_endpoint: Some("/upload/preview".to_string()),
        delete_endpoint: Some("/upload/delete".to_string()),
        filetype_icon_alias: None,
        thumbnail_width: 200,
        thumbnail_height: 200,
    };

    assert_eq!(config.filetype_icon_alias, None);
}

#[test]
fn resumable_config_getters() {
    let config = ResumableConfig {
        chunk_size: 524_288,
        upload_endpoint: Some("/upload".to_string()),
        preview_endpoint: Some("/upload/preview".to_string()),
        delete_endpoint: Some("/upload/delete".to_string()),
        ..ResumableConfig::default()
    };

    assert_eq!(config.get_chunk_size(), 524_288);
    assert_eq!(config.get_upload_endpoint(), Ok("/upload"));
    assert_eq!(config.get_preview_endpoint(), Ok("/upload/preview"));
    assert_eq!(config.get_delete_endpoint(), Ok("/upload/delete"));
    assert_eq!(config.get_thumbnail_width(), 200);
    assert_eq!(config.get_thumbnail_height(), 200);
}

#[test]
fn resumable_config_endpoint_throws_when_null() {
    let config = ResumableConfig {
        upload_endpoint: None,
        ..ResumableConfig::default()
    };

    let error = config
        .get_upload_endpoint()
        .expect_err("the endpoint is not configured");

    assert_eq!(error.name(), "RuntimeException");
}

#[test]
fn clean_filename() {
    let safe = ResumableConfig::clean_filename("../../../etc/passwd");
    assert!(safe.contains("..") == false);

    let safe = ResumableConfig::clean_filename("my photo (1).jpg");
    assert_eq!(safe, "my_photo_1_.jpg");
}

#[test]
fn resumable_service_constructor() {
    let files = support::test_files();
    let provider = files.create_provider();
    let config = ResumableConfig {
        upload_endpoint: Some("/upload".to_string()),
        preview_endpoint: Some("/upload/preview".to_string()),
        delete_endpoint: Some("/upload/delete".to_string()),
        ..ResumableConfig::default()
    };

    let service = ResumableService::new(provider, config.clone());

    assert_eq!(service.get_config(), &config);
}

#[test]
fn get_tmp_prefix() {
    let files = support::test_files();
    let service = support::service(&files.create_provider());

    assert_eq!(service.get_tmp_prefix(), "@bltmp");
}

#[tokio::test]
async fn chunk_workflow() {
    let files = support::test_files();
    let service = support::service(&files.create_provider());
    let identifier = support::uniqid("test-upload-");
    let filename = "test-file.txt";

    assert_eq!(service.chunk_exists(&identifier, filename, 1).await, Ok(false));

    let mut stream: &[u8] = b"chunk content";
    service
        .save_chunk(&identifier, filename, 1, &mut stream)
        .await
        .expect("the chunk is saved");

    assert_eq!(service.chunk_exists(&identifier, filename, 1).await, Ok(true));

    assert_eq!(service.is_complete(&identifier, filename, 1).await, Ok(true));

    let assembled_filename = service
        .assemble(&identifier, filename)
        .await
        .expect("the file is assembled");
    assert!(assembled_filename.is_empty() == false);
}

#[tokio::test]
async fn delete_tmp_file() {
    let files = support::test_files();
    let provider = files.create_provider();
    let service = support::service(&provider);

    provider
        .write("@bltmp/to-delete.txt", b"content", FileConfig::default())
        .await
        .expect("the file is written");
    service
        .delete_tmp_file("@bltmp/to-delete.txt")
        .await
        .expect("the file is deleted");

    assert_eq!(provider.file_exists("@bltmp/to-delete.txt").await, Ok(false));
}

#[tokio::test]
async fn delete_tmp_file_rejects_non_tmp_path() {
    let files = support::test_files();
    let service = support::service(&files.create_provider());

    let error = service
        .delete_tmp_file("@blfs/important.txt")
        .await
        .expect_err("a file outside the temporary store is not deleted");

    assert_eq!(error.name(), "InvalidArgumentException");
    assert_eq!(error, ResumableError::not_temporary());
}

#[test]
fn is_image_and_is_svg() {
    let files = support::test_files();
    let service = support::service(&files.create_provider());

    assert!(service.is_image("@bltmp/photo.jpg") == true);
    assert!(service.is_image("@bltmp/photo.png") == true);
    assert!(service.is_image("@bltmp/photo.webp") == true);
    assert!(service.is_image("@bltmp/doc.pdf") == false);

    assert!(service.is_svg("@bltmp/icon.svg") == true);
    assert!(service.is_svg("@bltmp/photo.jpg") == false);
}

#[tokio::test]
async fn get_preview() {
    let files = support::test_files();
    let provider = files.create_provider();
    let service = ResumableService::new(provider.clone(), ResumableConfig::default());
    let measurement = support::preview_measurement();
    let image = support::hex(
        measurement["contents"]["jpg"]
            .as_str()
            .expect("the JPEG of the measurement"),
    );

    provider
        .write("@bltmp/preview-test.jpg", &image, FileConfig::default())
        .await
        .expect("the file is written");

    let preview = service
        .get_preview("@bltmp/preview-test.jpg", false)
        .await
        .expect("the preview is given");
    let mut preview = preview.expect("the file has a preview");
    let mut contents = Vec::new();

    preview
        .stream
        .read_to_end(&mut contents)
        .await
        .expect("the stream is read");

    assert!(contents.is_empty() == false);
    assert_eq!(preview.mime_type, "image/jpeg");
    assert_eq!(preview.filename, "preview-test.jpg");
}

#[tokio::test]
async fn get_preview_returns_null_for_missing() {
    let files = support::test_files();
    let service = ResumableService::new(files.create_provider(), ResumableConfig::default());

    let preview = service
        .get_preview("@bltmp/nonexistent.jpg", false)
        .await
        .expect("a missing file is no error");

    assert!(preview.is_none() == true);
}
