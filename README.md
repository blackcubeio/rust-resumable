# blackcube-resumablejs

Server side of [Resumable.js](https://github.com/23/resumable.js) uploads: a file comes in chunks, each lands in the
temporary store (`@bltmp`) of `blackcube-fileprovider`, and once they are all there they are assembled in one file.
The Rust port of `blackcube/resumable`: the same chunks at the same paths, the same answers, the same errors under the
same names — measured against the PHP. Asynchronous, on tokio; the two routes for an axum application come with the
feature `axum`.

Its client side is **`@blackcube/aurelia-bridge-resumablejs`** (the `blak-upload` attribute).

## Installation

```toml
[dependencies]
blackcube-fileprovider = "1.0"
blackcube-resumablejs = "1.0"
```

The handlers of the routes come with the feature `axum`, off by default — an application that routes otherwise
calls the service itself:

```toml
[dependencies]
blackcube-resumablejs = { version = "1.0", features = ["axum"] }
```

## Usage

The service is built on a `FileProvider` that has a temporary store, and on a configuration:

```rust
use blackcube_fileprovider::{FileProvider, FileProviderOptions, FilesystemConfig};
use blackcube_resumablejs::{ResumableConfig, ResumableService};

let provider = FileProvider::new(FileProviderOptions {
    filesystems: vec![
        ("@bltmp".to_string(), FilesystemConfig::Local { path: "/var/app/tmp".to_string() }),
        ("@blfs".to_string(), FilesystemConfig::Local { path: "/var/app/storage".to_string() }),
    ],
    ..FileProviderOptions::default()
})?;
let service = ResumableService::new(provider, ResumableConfig::default());
```

A chunk is saved under `@bltmp/<identifier>/<filename>.part<number>`; the file is assembled when its last chunk is
in:

```rust
let filename = ResumableConfig::clean_filename("my photo (1).jpg"); // my_photo_1_.jpg

if service.chunk_exists(identifier, &filename, chunk_number).await? == false {
    service.save_chunk(identifier, &filename, chunk_number, &mut stream).await?;
}

if service.is_complete(identifier, &filename, total_chunks).await? == true {
    let final_filename = service.assemble(identifier, &filename).await?; // the file is @bltmp/<final_filename>
}

service.delete_tmp_file("@bltmp/my_photo_1_.jpg").await?; // a file of the temporary store, and no other
```

An uploaded file is named `@bltmp/<final_filename>`: that is the value the form posts. Moving it out of the temporary
store is the application's job (`move_file()` of `blackcube-fileprovider`).

| Topic | |
|---|---|
| Service | `ResumableService`: `chunk_exists()`, `save_chunk()`, `is_complete()`, `assemble()`, `delete_tmp_file()`, `file_exists()`, `is_image()`, `is_svg()`, `get_tmp_prefix()`, `get_config()` |
| Configuration | `ResumableConfig`: `chunk_size`, `upload_endpoint`, `preview_endpoint`, `delete_endpoint`, `filetype_icon_alias`, `thumbnail_width`, `thumbnail_height`, their getters, and `clean_filename()` |
| Routes | `resumable_upload_handler`, `resumable_delete_handler` — feature `axum` |
| Order | the chunks are assembled in the natural order of PHP: `php_natsort()` of `blackcube-php-compat` |
| Errors | `ResumableError`, under the names and with the messages of the PHP |

## Configuration

```rust
let config = ResumableConfig {
    chunk_size: 524_288,                                   // bytes
    upload_endpoint: Some("/upload".to_string()),          // the routes below, read back with the getters
    preview_endpoint: Some("/upload/preview".to_string()),
    delete_endpoint: Some("/upload/delete".to_string()),
    ..ResumableConfig::default()
};
```

The defaults are those of the PHP: chunks of 524288 bytes, thumbnails of 200 × 200, no endpoint. The getter of an
endpoint that was not set refuses (`RuntimeException`, `uploadEndpoint is not configured.`): the application sets the
routes it mounts, and reads them back where it renders the upload field.

## Routes

With the feature `axum`, the application mounts the handlers itself — one route each, any path, behind the layers it
wants:

```rust
use std::sync::Arc;

use axum::Router;
use axum::routing::{delete, get};
use blackcube_resumablejs::{resumable_delete_handler, resumable_upload_handler};

let router = Router::new()
    .route("/upload", get(resumable_upload_handler).post(resumable_upload_handler))
    .route("/upload/delete", delete(resumable_delete_handler))
    .with_state(Arc::new(service));
```

The state is an `Arc<ResumableService>`, or the state of the application when it gives one (`FromRef`).

| Handler | Request | Answer |
|---|---|---|
| `resumable_upload_handler` | `GET` with `resumableIdentifier`, `resumableFilename`, `resumableChunkNumber`: is this chunk already there? | `200` present, `204` absent, `400` missing parameter |
| | any other method, multipart: the `resumable*` fields of Resumable.js and the chunk as `file` | JSON `{"complete": bool, "finalFilename": string\|null}`; `finalFilename` is set once the last chunk is in and the file is assembled; `400` when a field or the chunk is missing, or when the body is not a multipart one |
| `resumable_delete_handler` | `DELETE ?name=@bltmp/<file>` | `204`, the file being there or not; `403` for anything outside the temporary store or a path traversal; `400` without `name` |

A chunk is read in memory before it is saved. axum limits a body to 2 MiB (`DefaultBodyLimit`): an application that
sets chunks larger than that raises the limit on the upload route.

## What it answers

What `ResumableService` and the handlers of the PHP were measured to answer:

- A name is cleaned before it is stored: what climbs (`../`, `..\`, `..`) is taken out, then every run of bytes that
  is neither an ASCII letter, a digit, `_`, `-` nor `.` becomes one `_` — `été.txt` is `_t_.txt`. The handlers clean
  the filename; the service cleans the identifier, and the filename when it assembles.
- The chunks of a file are the files of `@bltmp/<identifier>/` whose name starts with `<filename>.part`, assembled in
  the natural order of their names (`natsort()` of PHP): `part9` before `part10`. Two files uploaded under one
  identifier whose names start alike (`a.txt` and `a.txt.part1`) are mixed: Resumable.js gives each file its
  identifier.
- A file is complete when its chunks are there from the first to the announced total; a total of zero is never
  complete. Assembling writes over a file of the same name, and deletes the directory of the chunks.
- A chunk already there is not written again by the upload route: the first content sent wins.
- A chunk number and a total are cast as `(int)` casts them: `1abc` is 1, `abc` is 0.
- `delete_tmp_file()` refuses what is not under the temporary alias (`InvalidArgumentException`, `Can only delete
  temporary files`) and a path that climbs out of the store (`PathTraversalDetected`); a file already gone, or a
  directory, is no error and nothing is deleted.

## From the PHP to Rust

- The preview (`ResumablePreviewHandler`, `getPreview()`) is not here yet: it comes with the thumbnails of
  `blackcube-fileprovider`. `preview_endpoint`, `filetype_icon_alias` and the size of a thumbnail are already part of
  the configuration; the default of `filetype_icon_alias` — the icons shipped by the file provider — comes with it.
- The configuration is a struct with the defaults of the constructor of the PHP (`..ResumableConfig::default()`);
  `clean_filename()` is `ResumableConfig::clean_filename()`.
- The message of an endpoint that was not set stops before where the PHP says its configuration is set
  (`params.php`).
- `get_config()` gives back the configuration the service was built with: the PHP injects it beside the service.
- `assemble()` puts the chunks end to end in a file of the temporary folder of the system, as the PHP does in
  `php://temp`. A chunk that cannot be read to its end, or that file when it cannot be written, is an error
  (`UnableToReadFile`, `UnableToWriteFile`) where the PHP goes on with a short copy.
- The PHP lets the errors of the file provider through to the error handler of the application; a handler answers
  `500` and writes the error in the log (`tracing`). The deletion refused is logged as a warning, as the PHP logs it.
- The PHP routes `GET` and `POST` to the upload action, which takes any method that is not `GET` as an upload; here
  the methods are the ones the application routes to the handler.

## Related packages

| Package | |
|---|---|
| [`blackcube/resumable`](https://packagist.org/packages/blackcube/resumable) ([GitHub](https://github.com/blackcubeio/resumable)) | the three actions for a Yii3 application — the reference of this crate |
| [`@blackcube/resumablejs`](https://www.npmjs.com/package/@blackcube/resumablejs) ([GitHub](https://github.com/blackcubeio/nodejs-resumablejs)) | the same answers for a Node application, without the preview |
| [`@blackcube/aurelia-bridge-resumablejs`](https://www.npmjs.com/package/@blackcube/aurelia-bridge-resumablejs) ([GitHub](https://github.com/blackcubeio/aurelia-bridge-resumablejs)) | the client, Aurelia 2 |
| [`blackcube-fileprovider`](https://crates.io/crates/blackcube-fileprovider) ([GitHub](https://github.com/blackcubeio/rust-fileprovider)) | the filesystems under aliases this crate stores its chunks in |
| [`blackcube-php-compat`](https://crates.io/crates/blackcube-php-compat) ([GitHub](https://github.com/blackcubeio/rust-php-compat)) | the natural order of the chunks (`php_natsort`) and the cast of a chunk number (`php_integer`) |

## Tests

```bash
cargo test --all-features
```

The cases of the Cests of `blackcube/resumable` — its service, its documented examples, and its upload, delete and
flow scenarios asked to the two handlers on a real axum `Router` — and what the PHP measured:
`tests/support/php-resumable.json`, 43 names to clean, 24 chunk numbers to cast, 26 names to tell an image or an SVG
from, 4 sets of names in the natural order, 67 cases of the service and 59 answers of the handlers. No mock. Where a
Cest asks the preview route whether a file is there, the file is looked for in the temporary store; the cases of the
preview come with it.

`FILESYSTEM_TYPE` is the one of the PHP. With `local`, the default, the temporary store of the Cests is a folder of
the disk (`FILESYSTEM_LOCAL_PATH`, see `.env.example`; the temporary folder of the build otherwise). With `s3` — and
the `FILESYSTEM_S3_*` of `.env.example` — it is a real bucket, each test under a prefix of its own, emptied when it
ends. The measurement was taken on local filesystems: its cases are played on local ones in both modes.

## License

BSD-3-Clause, see [LICENSE.md](LICENSE.md).
