//! THE SERVICE of blackcube/resumable — the tests of its `ResumableServiceCest`, on a provider whose temporary store
//! is the filesystem `FILESYSTEM_TYPE` tells: a real folder or a real bucket, no mock.

mod support;

use blackcube_fileprovider::{FileConfig, FileProvider, FileProviderOptions, Filesystem};
use blackcube_resumablejs::ResumableService;
use support::TestFiles;

/// `_before()` of the Cest: `@bltmp` alone, on the folder `bltmp` of the test.
fn provider(files: &TestFiles) -> FileProvider {
    let mut provider = FileProvider::new(FileProviderOptions::default()).expect("the provider is built");

    provider.add_filesystem("@bltmp", files.create_filesystem(Some("bltmp")));

    provider
}

fn service(provider: &FileProvider) -> ResumableService {
    support::service(provider)
}

#[tokio::test]
async fn assemble_joins_chunks_in_order() {
    let files = support::test_files();
    let provider = provider(&files);
    let service = service(&provider);
    let identifier = "ordered-identifier";

    support::save_chunk(&service, identifier, "ordered.txt", 1, b"FIRST-").await;
    support::save_chunk(&service, identifier, "ordered.txt", 2, b"SECOND-").await;
    support::save_chunk(&service, identifier, "ordered.txt", 10, b"TENTH").await;

    let final_filename = service
        .assemble(identifier, "ordered.txt")
        .await
        .expect("the file is assembled");

    assert_eq!(final_filename, "ordered.txt");
    assert_eq!(
        provider.read("@bltmp/ordered.txt").await.expect("the file is read"),
        b"FIRST-SECOND-TENTH"
    );
}

#[tokio::test]
async fn assemble_ignores_chunks_of_another_file() {
    let files = support::test_files();
    let provider = provider(&files);
    let service = service(&provider);
    let identifier = "shared-identifier";

    support::save_chunk(&service, identifier, "wanted.txt", 1, b"WANTED-1").await;
    support::save_chunk(&service, identifier, "wanted.txt", 2, b"WANTED-2").await;
    support::save_chunk(&service, identifier, "other.txt", 1, b"OTHER-1").await;

    let final_filename = service
        .assemble(identifier, "wanted.txt")
        .await
        .expect("the file is assembled");

    assert_eq!(final_filename, "wanted.txt");
    assert_eq!(
        provider.read("@bltmp/wanted.txt").await.expect("the file is read"),
        b"WANTED-1WANTED-2"
    );
}

#[tokio::test]
async fn file_exists_answers_on_handled_paths() {
    let files = support::test_files();
    let provider = provider(&files);
    let service = service(&provider);

    provider
        .write("@bltmp/present.txt", b"here", FileConfig::default())
        .await
        .expect("the file is written");

    assert_eq!(service.file_exists("@bltmp/present.txt").await, Ok(true));
    assert_eq!(service.file_exists("@bltmp/missing.txt").await, Ok(false));
    assert_eq!(service.file_exists("@unknown/present.txt").await, Ok(false));
}
