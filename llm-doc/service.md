# blackcube-resumablejs — `ResumableService`

Files: `src/resumable_service.rs`, `src/resumable_config.rs`, `src/error.rs`, `src/lib.rs`.

## Members

| Member | Returns | Does | Ref |
|---|---|---|---|
| `ResumableService::new(file_provider: FileProvider, config: ResumableConfig)` | `ResumableService` | keeps the `FileProvider` of the application and its configuration | `src/resumable_service.rs:55-57` |
| `get_config()` | `&ResumableConfig` | the configuration the service was built with | `:61-63` |
| `chunk_exists(identifier: &str, filename: &str, chunk_number: i64)` | `Result<bool, ResumableError>` | `file_exists` of the chunk path | `:66-75` |
| `save_chunk(identifier: &str, filename: &str, chunk_number: i64, stream: &mut (dyn AsyncRead + Send + Unpin))` | `Result<(), ResumableError>` | creates the folder when missing, writes the chunk, over one already there | `:78-100` |
| `is_complete(identifier: &str, filename: &str, total_chunks: i64)` | `Result<bool, ResumableError>` | chunks 1..`total_chunks` all there; `false` for 0 | `:103-118` |
| `assemble(identifier: &str, filename: &str)` | `Result<String, ResumableError>` | chunks in the natural order of their names, one stream, folder deleted; the clean name | `:126-153` |
| `delete_tmp_file(name: &str)` | `Result<(), ResumableError>` | a name under `@bltmp/` only; missing is no error; `ResumableError::InvalidArgument` otherwise | `:156-167` |
| `file_exists(name: &str)` | `Result<bool, ResumableError>` | a file under an alias of the `FileProvider` | `:170-172` |
| `get_preview(name: &str, original: bool)` | `Result<Option<ResumablePreview>, ResumableError>` | the stream (thumbnail of an image unless `original`), the MIME type, the name; `None` when missing | `:179-203` |
| `is_image(name: &str)` / `is_svg(name: &str)` | `bool` | by the extension | `:206-213` |
| `get_tmp_prefix()` | `&str` | the temporary alias of the `FileProvider` | `:216-218` |
| `ResumableConfig::clean_filename(filename: &str)` | `String` | associated function | `src/resumable_config.rs:86-104` |

The seven members that answer a `Result` are asynchronous; the others are not. `filename` of the steps is clean: the
caller applies `ResumableConfig::clean_filename` (the handlers of `axum-resumablejs` do). `ResumableService` is
`Clone` (`src/resumable_service.rs:48`).

## Numbers

`chunk_number` and `total_chunks` are `i64`: the crate casts nothing. `resumableChunkNumber` and
`resumableTotalChunks` are strings, cast by the route — by `axum-resumablejs` as `(int)` of the PHP casts them
(`php_integer` of `blackcube-php-compat`).

| Number | Effect | Ref |
|---|---|---|
| `chunk_number` 3 | the chunk is `<filename>.part3` | `:228-233` |
| `chunk_number` 0, -1 | the chunk is `<filename>.part0`, `<filename>.part-1` | `:228-233` |
| `total_chunks` 3 | `is_complete` looks for the chunks 1, 2, 3, and stops at the first one missing | `:112-115` |
| `total_chunks` 0 or below | `is_complete` answers `Ok(false)` | `:109` |

## Configuration

| Field | Default | Getter | Ref |
|---|---|---|---|
| `chunk_size: u64` | 524288 (`DEFAULT_CHUNK_SIZE`) | `get_chunk_size() -> u64` | `src/resumable_config.rs:18`, `:7`, `:50-52` |
| `upload_endpoint: Option<String>` | `None` | `get_upload_endpoint() -> Result<&str, ResumableError>` | `:20`, `:55-57` |
| `preview_endpoint: Option<String>` | `None` | `get_preview_endpoint() -> Result<&str, ResumableError>` | `:22`, `:60-62` |
| `delete_endpoint: Option<String>` | `None` | `get_delete_endpoint() -> Result<&str, ResumableError>` | `:24`, `:65-67` |
| `filetype_icon_alias: Option<String>` | `None` — when set, a folder of the disk, with its last `/` | `get_filetype_icon_alias() -> Option<&str>` | `:25-28`, `:71-73` |
| `thumbnail_width: u32` | 200 (`DEFAULT_THUMBNAIL_SIZE`) | `get_thumbnail_width() -> u32` | `:30`, `:10`, `:75-77` |
| `thumbnail_height: u32` | 200 (`DEFAULT_THUMBNAIL_SIZE`) | `get_thumbnail_height() -> u32` | `:32`, `:79-81` |

The fields are public; `ResumableConfig::default()` gives the defaults (`:35-47`). The service reads
`thumbnail_width` and `thumbnail_height` (`src/resumable_service.rs:188`) and no other field. The getter of an
endpoint that is `None` answers `ResumableError::Runtime`: `uploadEndpoint is not configured.`,
`previewEndpoint is not configured.`, `deleteEndpoint is not configured.` (`src/resumable_config.rs:107-111`,
`src/error.rs:23-25`).

## Paths

| Element | Path | Ref |
|---|---|---|
| chunk folder | `@bltmp/<clean_filename(identifier)>` | `src/resumable_service.rs:220-226` |
| chunk | `@bltmp/<identifier>/<filename>.part<n>` | `:228-233` |
| assembled file | `@bltmp/<clean_filename(filename)>` | `:128-129`, `:273-275` |
| file of an assembly | `blackcube-resumable-<process id>-<nanoseconds>-<count>.tmp` in `std::env::temp_dir()`, removed once the assembly ends | `:282-293`, `:147` |

`@bltmp` is `FileProvider::get_temp_alias()` (`:216-218`): the `temp_alias` of the application.

## Answers

| Case | The steps of an upload answer | Ref |
|---|---|---|
| chunk saved, file incomplete | `is_complete` → `Ok(false)`: `assemble` is not called | `:103-118` |
| last chunk | `is_complete` → `Ok(true)`; `assemble` → `Ok("<clean name>")` | `:128`, `:152` |

`assemble` sorts the names of the chunks with `php_natsort` of `blackcube-php-compat` (`:141`), the `natsort()` of
the PHP: `part9` before `part10`; `part-1` before `part-2`; for `a.txt`, the chunks of a file named `a.txt.part1`
that shares its folder come in between. Without any chunk, the assembled file is empty. A name cleaned to nothing is
an error, `UnableToWriteFile`, and the chunks stay.

| Case | `delete_tmp_file` | Ref |
|---|---|---|
| `@bltmp/<name>` present, a sub-folder included (`@bltmp/sub/file.txt`, `@bltmp/sub/../sub/file.txt`) | deleted, `Ok(())` | `:159-161` |
| `@bltmp/<name>` absent, `@bltmp/`, a folder (`@bltmp/dir`) | `Ok(())`, nothing deleted | `:159` |
| another alias, an unknown alias, no alias (the default one), the alias alone (`@bltmp`), the empty string | `Err(ResumableError::InvalidArgument(_))`, `Can only delete temporary files` | `:157`, `:165`, `src/error.rs:28-30` |
| a path that climbs out of the storage (`@bltmp/../outside.txt`) | `Err(ResumableError::FileProvider(FileProviderError::PathTraversalDetected(_)))`, `Path traversal detected: ../outside.txt` | `src/resumable_service.rs:159` |

The last two rows are the `\InvalidArgumentException` and the `PathTraversalDetected` the `ResumableDeleteHandler` of
the PHP answers with a 403: `name()` gives `InvalidArgumentException` and `PathTraversalDetected`
(`src/error.rs:33-39`). The crate has no function that tells them: a route matches the two variants, as
`axum-resumablejs` does.

| Case | `get_preview` returns | Ref |
|---|---|---|
| image (`png`, `jpg`, `jpeg`, `gif`, `webp`, `avif`) that exists | `Ok(Some(ResumablePreview { stream: the thumbnail, mime_type: of the stored file, filename }))` | `src/resumable_service.rs:184-191` |
| the same with `original` | `Ok(Some(ResumablePreview { stream: the file, mime_type, filename }))` | `:192` |
| any other file that exists, an SVG included, `original` or not | `Ok(Some(ResumablePreview { stream: the file, mime_type, filename }))` | `:192` |
| no file, a name without an alias of the `FileProvider`, a directory | `Ok(None)` | `:180`, `:201` |
| a file named as an image that is not one, without `original` | `Err`: the error of `blackcube-fileprovider`, `DecoderException` | `:187-190` |
| a stored file whose MIME type cannot be told (a text without a known extension), `original` or not | `Err`: the error of `blackcube-fileprovider`, `UnableToRetrieveMetadata` | `:182` |

The extension is the one of `pathinfo()` of the PHP (`:296-310`): `@bltmp/a.png/` is an image, `@bltmp/dir.png/file`
is not, `@bltmp/photo.JPG` is, `@bltmp/a.jpg ` (a space after) is not.

`ResumablePreview` (`:29-33`): `stream` is a `FileStream` of `blackcube-fileprovider`, an `AsyncRead`; `mime_type`
and `filename` are `String`. Its `Debug` leaves the stream out (`:35-44`). It carries no length.

## Measured against the PHP

- `tests/support/php-resumable.json` (`tests/measures.rs`): the 43 names of `clean_filename`, the 26 names of
  `is_image` and `is_svg`, the 4 sets of names of the natural order, and the cases of `ResumableConfig` and of
  `ResumableService` — the defaults and the getters, the chunks saved and found, `is_complete`, `assemble`,
  `delete_tmp_file`, `file_exists` — each with the result or the error the PHP gave. Its 24 strings cast to an
  integer and the requests of its handlers are played in `axum-resumablejs`.
- `tests/support/php-resumable-preview.json` (`tests/preview_measures.rs`), 88 calls of
  `ResumableService::getPreview()` over 22 stored files: the same `mime_type`, `filename` and errors; the same bytes
  for a file as it is stored; the same format and size for a thumbnail. Its 97 answers of `ResumablePreviewHandler`
  are played in `axum-resumablejs`.

Two messages are not the ones of the PHP to their end: the one of an endpoint that is not configured stops before
`Set it in params.php under blackcube/resumable.` (`src/error.rs:21-25`); the one of `UnableToWriteFile` (a name
cleaned to nothing) ends with what the system answered, where the PHP ends with the warning of `file_put_contents()`.

`ResumableError` implements `std::error::Error` and `Display`, which writes the message (`:56-62`); it is `Debug`,
`Clone` and `PartialEq` (`:9`). `InvalidArgument` has the role and the name of the `InvalidArgumentException` the PHP
throws.
