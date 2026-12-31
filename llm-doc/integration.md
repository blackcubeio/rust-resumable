# blackcube-resumablejs — Integration

## Split

- Crate: `ResumableService`, `ResumableConfig`, `ResumablePreview`, `ResumableError`. No route, no web framework.
- `blackcube-fileprovider`: the temporary filesystem (`@bltmp`), local or S3; the thumbnails (`cover()`).
- `blackcube-php-compat`: the order of the chunks (`php_natsort`).
- `axum-resumablejs`: for axum, the three handlers of the four requests; the cast of the numbers (`php_integer` of
  `blackcube-php-compat`), the file type icons (`CacheFile::filetype_icon()` of `blackcube-fileprovider`) and the
  statuses are there.
- Application: builds one `FileProvider` and one `ResumableService` on it and shares it (the state of its routes: an
  `Arc<ResumableService>` for the handlers of `axum-resumablejs`); writes the routes — paths, middlewares, validation,
  statuses, multipart — or mounts those handlers; answers a refused deletion with a 403; moves the files it keeps out
  of `@bltmp`.

## Installation

```toml
[dependencies]
blackcube-fileprovider = "1.1"
blackcube-resumablejs = "2.0"
```

Dependencies, built with the crate: `blackcube-fileprovider` 1.1, `blackcube-php-compat` 1.1, `tokio` 1 with `fs` and
`io-util` (`Cargo.toml:16-21`). The application names `blackcube-fileprovider` too, to build the `FileProvider`: the
crate does not export it again (`src/lib.rs:20-22`). The `POST` needs a multipart parser: under axum,
`axum-resumablejs` reads the body with the `multipart` feature of axum. The thumbnails need nothing more:
`blackcube-fileprovider` is required with its default features (`Cargo.toml:18`). The published crate holds `src/`,
`tests/*.rs`, `tests/support/`, `docs/`, `llm-doc/`, `README.md`, `CHANGELOG.md` and `LICENSE.md` (`Cargo.toml:14`).

## What the application provides

```rust
use blackcube_fileprovider::{FileProvider, FileProviderError, FileProviderOptions, FilesystemConfig};
use blackcube_resumablejs::{ResumableConfig, ResumableService};

fn resumable_service() -> Result<ResumableService, FileProviderError> {
    let file_provider = FileProvider::new(FileProviderOptions {
        filesystems: vec![
            ("@blfs".to_string(), FilesystemConfig::Local { path: "/srv/app/files".to_string() }),
            ("@bltmp".to_string(), FilesystemConfig::Local { path: "/srv/app/tmp".to_string() }),
        ],
        ..FileProviderOptions::default()
    })?;
    let config = ResumableConfig {
        thumbnail_width: 200,
        thumbnail_height: 200,
        ..ResumableConfig::default()
    };

    Ok(ResumableService::new(file_provider, config))
}
```

| Element | Note |
|---|---|
| the `FileProvider` | with the temporary alias among its filesystems |
| the `ResumableService` | `ResumableService::new(file_provider, config)`, built once and shared; under axum, `.with_state(Arc::new(service))` on the routes of `axum-resumablejs` |
| the configuration | `thumbnail_width`, `thumbnail_height` (200), read by the service; `chunk_size` (524288), the three endpoints and `filetype_icon_alias` (a folder with its last `/`), read back by the application: all with a default |
| the input of the routes | the four values the service takes — `identifier` and `filename` as `&str`, `chunk_number` and `total_chunks` as `i64` —, the five other fields accepted |
| `GET` | `chunk_exists`, 200 or 204 |
| `POST` | the chunk as `file`, given as a stream: `chunk_exists`, `save_chunk` when missing, `is_complete`, `assemble` when complete; the JSON `{"complete", "finalFilename"}` |
| `GET` preview | `name` checked (400), `get_preview(name, original)`; `None` → 404; else the stream with `Content-Type: mime_type`, `Content-Disposition: inline; filename="<filename>"` |
| `DELETE` | `delete_tmp_file(name)`, 204; `ResumableError::InvalidArgument` and `FileProviderError::PathTraversalDetected` answered 403, any other error not |
| the move | `move_file("@bltmp/<name>", …, FileConfig::default())` of the `FileProvider` when the form is posted |

The move, with the trait `Filesystem` of `blackcube-fileprovider` in scope:

```rust
use blackcube_fileprovider::{FileConfig, FileProvider, FileProviderError, Filesystem};

async fn keep(file_provider: &FileProvider, final_filename: &str) -> Result<(), FileProviderError> {
    file_provider
        .move_file(
            &format!("@bltmp/{final_filename}"),
            &format!("@blfs/uploads/{final_filename}"),
            FileConfig::default(),
        )
        .await
}
```

## Build

| Command | Does |
|---|---|
| `cargo build` | the library; no feature and no build script (`Cargo.toml`) |
| `cargo test` | the tests below |
| `cargo fmt --check`, `cargo clippy --all-features --all-targets -- -D warnings`, `cargo test --all-features` | what the CI runs (`.gitlab-ci.yml:27-29`); lines of 120 characters (`rustfmt.toml`), `bool_comparison` allowed (`Cargo.toml:33-35`) |

## Tests

- `tests/resumable_service.rs`: the tests of the `ResumableServiceCest` of the PHP, on a real `FileProvider` whose
  temporary filesystem is a real folder or a real bucket (`FILESYSTEM_TYPE`, below). No mock. 3 tests.
- `tests/resumable_doc.rs`: the tests of its `ResumableDocCest`, the documented examples of the PHP. 12 tests.
- `tests/measures.rs`: the crate against `tests/support/php-resumable.json`, measured on `ResumableConfig` and
  `ResumableService` of the PHP — `clean_filename` (43 names), `is_image` and `is_svg` (26 names), the natural order
  (4 sets), the cases of the configuration, of the chunks, of `is_complete`, of `assemble`, of `delete_tmp_file` and
  of `file_exists`, each with the result or the error the PHP gave. Not played: the cast of the numbers (24 strings)
  and the requests of the handlers, played over HTTP by `axum-resumablejs`. 8 tests.
- `tests/preview_measures.rs`: the preview against `tests/support/php-resumable-preview.json`, measured on the PHP
  8.5 with GD — 88 calls of `ResumableService::getPreview()` played on `get_preview`, over 22 stored files. Not
  played: its 97 answers of `ResumablePreviewHandler`, played by `axum-resumablejs`. 1 test.
- On 2026-12-31: 24 passed.
- `FILESYSTEM_TYPE` (`tests/support/mod.rs`) is `local`, the default, or `s3`: the temporary filesystem of the tests
  of the Cests is then a real bucket (`FILESYSTEM_S3_*`), each test under a prefix of its own, emptied when it ends.
  The measurements are played on local filesystems in both cases.
- The client side: `@blackcube/aurelia-bridge-resumablejs` runs its browser tests against the PHP
  `blackcube/resumable`, not against this crate.

## Differences of form with the PHP package

| PHP | Here |
|---|---|
| `ResumableService` found through the container, its handlers given | `ResumableService::new(file_provider, config)`; the routes are the application's, or the handlers of `axum-resumablejs` |
| `ResumableConfig`, the arguments of its constructor | a struct with public fields, under the same defaults: `..ResumableConfig::default()` (`src/resumable_config.rs:12-47`) |
| `ResumableConfig` injected beside the service | `get_config()` on the service (`src/resumable_service.rs:59-63`) |
| `ResumableConfig::cleanFilename()` | `ResumableConfig::clean_filename()` (`src/resumable_config.rs:86-104`) |
| `\RuntimeException` of an endpoint that is not configured, `… is not configured. Set it in params.php under blackcube/resumable.` | `ResumableError::Runtime`, `… is not configured.` (`src/error.rs:21-25`) |
| `InvalidArgumentException` in `deleteTmpFile` | `ResumableError::InvalidArgument`, `name()` `InvalidArgumentException` (`:28-39`) |
| `PathTraversalDetected` of Flysystem, thrown as it is | `ResumableError::FileProvider(FileProviderError::PathTraversalDetected(_))`, `name()` `PathTraversalDetected` (`:16-17`, `:37`) |
| `catch (\InvalidArgumentException\|PathTraversalDetected)` in `ResumableDeleteHandler` | not in the crate: a route matches the two variants, as `axum-resumablejs` does |
| `ResumablePreviewHandler` | not in the crate: `resumable_preview_handler` of `axum-resumablejs`, on `is_svg`, `is_image`, `get_preview` and `file_exists` |
| `filetypeIconAlias`, an alias of Yii | a folder of the disk; `None` by default, where the PHP answers the folder of the icons of its file provider (`src/resumable_config.rs:25-28`, `:69-73`) |
| 404 when the folder of the icons has neither the icon nor `file.png` | not in the crate: `axum-resumablejs` answers the icon of `blackcube-fileprovider` |
| `getPreview()` returns an array with a PHP stream; `$original` is `false` by default | `Option<ResumablePreview>` with a `FileStream`; `original` is told (`src/resumable_service.rs:27-33`, `:174-179`) |
| `assemble()` copies the chunks into `php://temp`, and goes on with a short copy | a file of `std::env::temp_dir()`; a chunk that cannot be read to its end, or that file when it cannot be written, is an error: `UnableToReadFile`, `UnableToWriteFile` (`:235-278`) |
