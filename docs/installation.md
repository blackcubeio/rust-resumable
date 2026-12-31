# Installation

## Cargo

```toml
[dependencies]
blackcube-fileprovider = "1.1"
blackcube-resumablejs = "2.0"
```

`blackcube-fileprovider` `1.1` is a dependency of the application too: it builds the `FileProvider` the service is
given. `blackcube-php-compat` `1.1` and `tokio` `1` come with the crate. The methods of the service that read or write
are asynchronous and run on the tokio runtime of the application. The upload route reads a multipart body: under axum,
`axum-resumablejs` reads it.

The thumbnails of the preview are made by `cover()` of `blackcube-fileprovider`, required with its default features:
nothing more is installed.

## Build the service

One `FileProvider` with a temporary filesystem (`@bltmp` by default), one `ResumableService` on it:

```rust
use blackcube_fileprovider::{FileProvider, FileProviderError, FileProviderOptions, FilesystemConfig};
use blackcube_resumablejs::{ResumableConfig, ResumableService};

fn resumable_service() -> Result<ResumableService, FileProviderError> {
    let file_provider = FileProvider::new(FileProviderOptions {
        filesystems: vec![
            ("@blfs".to_string(), FilesystemConfig::Local { path: "/var/app/files".to_string() }),
            ("@bltmp".to_string(), FilesystemConfig::Local { path: "/var/app/runtime".to_string() }),
        ],
        ..FileProviderOptions::default()
    })?;

    Ok(ResumableService::new(file_provider, ResumableConfig::default()))
}
```

See `blackcube-fileprovider` for S3 and the other options.

The configuration has seven fields, all with a default:

```rust
use blackcube_resumablejs::ResumableConfig;

fn config() -> ResumableConfig {
    ResumableConfig {
        chunk_size: 1_048_576,                                // 524288 by default
        upload_endpoint: Some("/upload".to_string()),         // None by default
        preview_endpoint: Some("/upload/preview".to_string()), // None by default
        delete_endpoint: Some("/upload/delete".to_string()),  // None by default
        filetype_icon_alias: Some("/var/app/resources/filetypes/".to_string()), // None by default
        thumbnail_width: 320,                                 // 200 by default
        thumbnail_height: 240,                                // 200 by default
    }
}
```

`..ResumableConfig::default()` fills the fields that are left out.

The service reads `thumbnail_width` and `thumbnail_height`. The other fields are read back by the application, with
`get_config()` and the getters of the configuration:

- `chunk_size` and the three endpoints are what the application gives the client where it renders the upload field.
  The getter of an endpoint that was not set answers an error: `RuntimeException`, `uploadEndpoint is not
  configured.`.
- `filetype_icon_alias` is a folder of the disk, written with its last `/`: `<extension>.png` for each file type the
  application draws, `file.png` for the others. It is read by the route of the preview, not by the service.

## Under axum

`axum-resumablejs` gives three handlers for the four requests — `resumable_upload_handler` (the test of a chunk and
its upload), `resumable_preview_handler`, `resumable_delete_handler`: the application mounts each one under its path
and behind its layers, with an `Arc<ResumableService>` as their state, and writes nothing below.

```toml
[dependencies]
axum = "0.8"
axum-resumablejs = "1.0"
```

```rust
use std::sync::Arc;

use axum::Router;
use axum::routing::{delete, get};
use axum_resumablejs::{resumable_delete_handler, resumable_preview_handler, resumable_upload_handler};
use blackcube_resumablejs::ResumableService;

fn routes(resumable_service: ResumableService) -> Router {
    Router::new()
        .route("/upload", get(resumable_upload_handler).post(resumable_upload_handler))
        .route("/upload/preview", get(resumable_preview_handler))
        .route("/upload/delete", delete(resumable_delete_handler))
        .with_state(Arc::new(resumable_service))
}
```

An application that writes its own routes builds the service itself, once, and shares it: `ResumableService` is
`Clone`, and a clone shares the filesystems of its original.

An application that already has its `FileProvider` keeps that one: the service is built on a clone of it.

## Write the routes

What each route calls, without a web framework: the route reads the request, makes the call and answers. `filename`
is the name as Resumable.js sent it; `chunk_number` and `total_chunks` are already integers.

```rust
use blackcube_fileprovider::FileProviderError;
use blackcube_resumablejs::{ResumableConfig, ResumableError, ResumablePreview, ResumableService};
use tokio::io::AsyncRead;

/// Resumable tests a chunk before sending it: 200 when it is already there, 204 otherwise.
async fn test_chunk(
    service: &ResumableService,
    identifier: &str,
    filename: &str,
    chunk_number: i64,
) -> Result<bool, ResumableError> {
    let filename = ResumableConfig::clean_filename(filename);

    service.chunk_exists(identifier, &filename, chunk_number).await
}

/// The name of the assembled file once the last chunk is in, `None` until then.
async fn upload_chunk(
    service: &ResumableService,
    identifier: &str,
    filename: &str,
    chunk_number: i64,
    total_chunks: i64,
    stream: &mut (dyn AsyncRead + Send + Unpin),
) -> Result<Option<String>, ResumableError> {
    let filename = ResumableConfig::clean_filename(filename);

    if service.chunk_exists(identifier, &filename, chunk_number).await? == false {
        service
            .save_chunk(identifier, &filename, chunk_number, stream)
            .await?;
    }

    let mut final_filename = None;

    if service.is_complete(identifier, &filename, total_chunks).await? == true {
        final_filename = Some(service.assemble(identifier, &filename).await?);
    }

    Ok(final_filename)
}

/// The preview of a file, `@bltmp/…`: `None` when the file does not exist, a 404.
async fn preview(
    service: &ResumableService,
    name: &str,
    original: bool,
) -> Result<Option<ResumablePreview>, ResumableError> {
    service.get_preview(name, original).await
}

/// The full name, `@bltmp/…`: `false` outside the temporary storage and for a path that climbs out of it, a 403.
async fn delete(service: &ResumableService, name: &str) -> Result<bool, ResumableError> {
    match service.delete_tmp_file(name).await {
        Ok(()) => Ok(true),
        Err(ResumableError::InvalidArgument(_)) => Ok(false),
        Err(ResumableError::FileProvider(FileProviderError::PathTraversalDetected(_))) => Ok(false),
        Err(error) => Err(error),
    }
}
```

The route of the upload answers the client `{"complete": bool, "finalFilename": string|null}`: `true` and the name
`upload_chunk()` returns, `false` and `null` until then (see [routes.md](routes.md)).

Resumable.js sends more `resumable*` fields than the four the routes give the service (see
[protocol.md](protocol.md)): a validation that refuses unknown fields must declare them or let them through.

## Verifying the installation

With the routes of `axum-resumablejs` mounted as above and `@blackcube/aurelia-bridge-resumablejs` on the page,
`endpoint: /upload`, `preview-endpoint: /upload/preview?name=__name__` and
`delete-endpoint: /upload/delete?name=__name__`: a file dropped ends in the folder of `@bltmp` under its clean name,
the `<identifier>` folder of its chunks gone, the value of the field reads `@bltmp/<name>`, and the list shows its
thumbnail — or the icon of its type.
