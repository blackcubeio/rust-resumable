# blackcube-resumablejs

Server side of [Resumable.js](https://github.com/23/resumable.js) uploads: a file comes in chunks, each lands in the
temporary store (`@bltmp`) of `blackcube-fileprovider`, and once they are all there they are assembled in one file.
The Rust port of `blackcube/resumable`: the same chunks at the same paths, the same answers, the same errors under the
same names — measured against the PHP. Asynchronous, on tokio.

The routes for an axum application are **`axum-resumablejs`**. Its client side is
**`@blackcube/aurelia-bridge-resumablejs`** (the `blak-upload` attribute).

Documentation: [docs/](https://github.com/blackcubeio/rust-resumable/blob/main/docs/index.md) for developers,
[llm-doc/](https://github.com/blackcubeio/rust-resumable/blob/main/llm-doc/index.md) for LLMs — both shipped in the
crate as well.

## Installation

```toml
[dependencies]
blackcube-fileprovider = "1.1"
blackcube-resumablejs = "2.0"
```

An axum application adds `axum-resumablejs`, the three routes on this service; an application that routes otherwise
calls the service itself.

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
| Service | `ResumableService`: `chunk_exists()`, `save_chunk()`, `is_complete()`, `assemble()`, `delete_tmp_file()`, `get_preview()`, `file_exists()`, `is_image()`, `is_svg()`, `get_tmp_prefix()`, `get_config()` |
| Preview | `ResumablePreview`: `stream`, `mime_type`, `filename` — see [Preview](#preview) |
| Configuration | `ResumableConfig`: `chunk_size`, `upload_endpoint`, `preview_endpoint`, `delete_endpoint`, `filetype_icon_alias`, `thumbnail_width`, `thumbnail_height`, their getters, and `clean_filename()` |
| Order | the chunks are assembled in the natural order of PHP: `php_natsort()` of `blackcube-php-compat` |
| Errors | `ResumableError`, under the names and with the messages of the PHP |

## Preview

`get_preview(name, original)` gives the preview of a stored file — in the temporary store or under any other alias
of the provider — as a `ResumablePreview`: its content as a stream, the MIME type of the stored file and its name.

```rust
if let Some(preview) = service.get_preview("@bltmp/my_photo_1_.jpg", false).await? {
    // preview.mime_type: "image/jpeg" — preview.filename: "my_photo_1_.jpg"
    // preview.stream: the image covered to 200 × 200, the size of a thumbnail of the configuration
}
```

A file `is_image()` tells an image is covered to the size of a thumbnail (`cover()` of `blackcube-fileprovider`), in
its own format; with `original` at `true`, and for any other file, the content comes as it is stored. `None` when
the file does not exist.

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

`filetype_icon_alias` is the folder of the disk the application keeps its file type icons in (`<extension>.png`,
`file.png` for the others), written with its last `/`: the route of the preview answers one for a file that is neither
an image nor an SVG. None by default: the icons are then the ones of `blackcube-fileprovider`.

## What it answers

What `ResumableService` of the PHP was measured to answer:

- A name is cleaned before it is stored: what climbs (`../`, `..\`, `..`) is taken out, then every run of bytes that
  is neither an ASCII letter, a digit, `_`, `-` nor `.` becomes one `_` — `été.txt` is `_t_.txt`. The routes clean
  the filename; the service cleans the identifier, and the filename when it assembles.
- The chunks of a file are the files of `@bltmp/<identifier>/` whose name starts with `<filename>.part`, assembled in
  the natural order of their names (`natsort()` of PHP): `part9` before `part10`. Two files uploaded under one
  identifier whose names start alike (`a.txt` and `a.txt.part1`) are mixed: Resumable.js gives each file its
  identifier.
- A file is complete when its chunks are there from the first to the announced total; a total of zero is never
  complete. Assembling writes over a file of the same name, and deletes the directory of the chunks.
- `save_chunk()` writes over a chunk already there: a route asks `chunk_exists()` first, and the first content sent
  wins.
- `delete_tmp_file()` refuses what is not under the temporary alias (`InvalidArgumentException`, `Can only delete
  temporary files`) and a path that climbs out of the store (`PathTraversalDetected`); a file already gone, or a
  directory, is no error and nothing is deleted.
- `get_preview()` gives none for a file that does not exist, for a name no alias of the provider answers to and for
  a directory. A thumbnail has the size of the configuration, whatever the size of the image. A stored file whose MIME
  type cannot be told — a text without a known extension — is refused (`UnableToRetrieveMetadata`); a file named as
  an image that is not one is refused when its thumbnail is asked (`DecoderException`), and comes as it is with the
  original.

## From the PHP to Rust

- The `Handlers` of the PHP are not here: `axum-resumablejs` has them for an axum application.
- `getPreview()` returns an array; `get_preview()` a `ResumablePreview`, and `$original` is told.
- `get_filetype_icon_alias()` is `None` where the PHP answers the folder of the icons of its file provider
  (`CacheFile::FILETYPE_ICONS_PATH`): they are in the build of `blackcube-fileprovider`, given by
  `CacheFile::filetype_icon()`.
- The configuration is a struct with the defaults of the constructor of the PHP (`..ResumableConfig::default()`);
  `clean_filename()` is `ResumableConfig::clean_filename()`.
- The message of an endpoint that was not set stops before where the PHP says its configuration is set
  (`params.php`).
- `get_config()` gives back the configuration the service was built with: the PHP injects it beside the service.
- `assemble()` puts the chunks end to end in a file of the temporary folder of the system, as the PHP does in
  `php://temp`. A chunk that cannot be read to its end, or that file when it cannot be written, is an error
  (`UnableToReadFile`, `UnableToWriteFile`) where the PHP goes on with a short copy.

## Related packages

| Package | |
|---|---|
| [`blackcube/resumable`](https://packagist.org/packages/blackcube/resumable) ([GitHub](https://github.com/blackcubeio/resumable)) | the three actions for a Yii3 application — the reference of this crate |
| [`axum-resumablejs`](https://crates.io/crates/axum-resumablejs) ([GitHub](https://github.com/blackcubeio/axum-resumablejs)) | the three routes on this service, for an axum application |
| [`@blackcube/resumablejs`](https://www.npmjs.com/package/@blackcube/resumablejs) ([GitHub](https://github.com/blackcubeio/nodejs-resumablejs)) | the same service for a Node application |
| [`@blackcube/aurelia-bridge-resumablejs`](https://www.npmjs.com/package/@blackcube/aurelia-bridge-resumablejs) ([GitHub](https://github.com/blackcubeio/aurelia-bridge-resumablejs)) | the client, Aurelia 2 |
| [`blackcube-fileprovider`](https://crates.io/crates/blackcube-fileprovider) ([GitHub](https://github.com/blackcubeio/rust-fileprovider)) | the filesystems under aliases this crate stores its chunks in, the thumbnail of an image |
| [`blackcube-php-compat`](https://crates.io/crates/blackcube-php-compat) ([GitHub](https://github.com/blackcubeio/rust-php-compat)) | the natural order of the chunks (`php_natsort`) |

## Tests

```bash
cargo test
```

The cases of the Cests of `blackcube/resumable` — its service and its documented examples — and what the PHP
measured, in `tests/support`:

| Measurement | |
|---|---|
| `php-resumable.json` | 43 names to clean, 26 names to tell an image or an SVG from, 4 sets of names in the natural order, 67 cases of the service |
| `php-resumable-preview.json` | 88 previews of the service over 22 stored files: the MIME type, the name, the content as it is stored or the format and the size of its thumbnail, or the error |

No mock. What these measurements hold of the handlers of the PHP — chunk numbers to cast, the answers of the three
routes — is played in `axum-resumablejs`.

`FILESYSTEM_TYPE` is the one of the PHP. With `local`, the default, the temporary store of the Cests is a folder of
the disk (`FILESYSTEM_LOCAL_PATH`, see `.env.example`; the temporary folder of the build otherwise). With `s3` — and
the `FILESYSTEM_S3_*` of `.env.example` — it is a real bucket, each test under a prefix of its own, emptied when it
ends. The measurements were taken on local filesystems: their cases are played on local ones in both modes.

## License

BSD-3-Clause, see [LICENSE.md](LICENSE.md).
