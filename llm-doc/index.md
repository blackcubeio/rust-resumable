# blackcube-resumablejs — LLM index

**Role:** the port of `blackcube/resumable` (PHP) to Rust, without the HTTP and without a web framework:
`ResumableService` tests, saves and assembles the chunks of Resumable.js in the temporary storage of
`blackcube-fileprovider` (`@bltmp/<identifier>/<name>.part<n>`, then `@bltmp/<clean name>`), previews a stored file (a
thumbnail, the file), and deletes a temporary file. The routes are the application's: they call the service and
answer — `axum-resumablejs` gives them for axum. The client is `@blackcube/aurelia-bridge-resumablejs`. The PHP is the
reference: the service is tested against what it was measured to answer.

## Crate card

| | |
|---|---|
| Crate | `blackcube-resumablejs` 2.0.0 (`Cargo.toml:2-3`) |
| Entry | the root of the crate only; 6 exports: 4 types, 2 constants (`src/lib.rs:20-22`) |
| Service | `ResumableService`, built with a `FileProvider` and a `ResumableConfig` (`src/resumable_service.rs:48-279`) |
| Errors | `ResumableError`: `Runtime`, `InvalidArgument`, `FileProvider` (`src/error.rs:9-18`); `name()` and `message()`, the name and the message the PHP gives (`:33-47`) |
| Constants | `DEFAULT_CHUNK_SIZE`, `DEFAULT_THUMBNAIL_SIZE` (`src/resumable_config.rs:7-10`); private: `IMAGE_EXTENSIONS`, `SVG_EXTENSIONS`, `CHUNK_SUFFIX` (`src/resumable_service.rs:19-23`) |
| Function | `ResumableConfig::clean_filename(filename)` (`src/resumable_config.rs:86-104`) |
| Types | `ResumableConfig { chunk_size, upload_endpoint, preview_endpoint, delete_endpoint, filetype_icon_alias, thumbnail_width, thumbnail_height }` (`:15-33`), `ResumablePreview { stream, mime_type, filename }` (`src/resumable_service.rs:29-33`) |
| Requires | `blackcube-fileprovider` 1.1, `blackcube-php-compat` 1.1, `tokio` 1 with `fs` and `io-util` (`Cargo.toml:16-21`) |
| PHP counterpart | `blackcube/resumable` (`src/ResumableService.php`, `src/ResumableConfig.php`); its `ResumableUploadHandler`, `ResumablePreviewHandler` and `ResumableDeleteHandler` are ported in `axum-resumablejs` |
| Routes for axum | `axum-resumablejs` (`resumable_upload_handler`, `resumable_preview_handler`, `resumable_delete_handler`) |
| Client | `@blackcube/aurelia-bridge-resumablejs` (`blak-upload`, `AbstractUpload`) |
| License | BSD-3-Clause |

## Rules

- The service receives its `FileProvider` and its `ResumableConfig` in `ResumableService::new()`
  (`src/resumable_service.rs:55-57`): the application builds both; under axum, the service is the state of the
  handlers of `axum-resumablejs`, in an `Arc`. `ResumableService` is `Clone`, a clone shares the filesystems of its
  original (`:46-48`); `get_config()` gives the configuration back (`:61-63`).
- Configuration, a struct with public fields and `Default` (`src/resumable_config.rs:15-47`): `chunk_size` (524288,
  `:7`), `upload_endpoint`, `preview_endpoint`, `delete_endpoint` (`None`), `filetype_icon_alias` (`None`; a folder of
  the disk with its last `/`), `thumbnail_width` and `thumbnail_height` (200, `:10`). The service reads the size of
  the thumbnail only (`src/resumable_service.rs:188`); the application reads the rest back with the getters
  (`src/resumable_config.rs:50-81`). The getter of an endpoint left at `None` answers `ResumableError::Runtime`,
  `<name> is not configured.` — `uploadEndpoint`, `previewEndpoint`, `deleteEndpoint` (`:55-67`, `:107-111`,
  `src/error.rs:23-25`).
- Chunk folder: `<temp alias>/<clean_filename(identifier)>` (`src/resumable_service.rs:220-226`); chunk:
  `<folder>/<filename>.part<n>` (`:228-233`, `:23`).
- `chunk_number` and `total_chunks` are `i64` (`:70`, `:82`, `:107`): the service casts nothing. The strings
  Resumable.js sends are cast by the route — `axum-resumablejs` with `php_integer` of `blackcube-php-compat`, the
  `(int)` of the PHP: `abc` → 0, `1abc` → 1, `1e3` → 1000. A number is written as it is in the name of the chunk: 0 →
  `.part0`, -1 → `.part-1` (`:228-233`).
- The upload of a chunk is the route's, in four calls: `chunk_exists`; `save_chunk` only when it answered `false` — a
  chunk received twice keeps its first copy, `save_chunk` alone writes over (`:77-100`) —; `is_complete`; `assemble`
  when it answered `true`. `axum-resumablejs` answers `{"complete", "finalFilename"}`: `complete` is `finalFilename`
  not null and not empty.
- `is_complete`: every chunk from 1 to `total_chunks`; `total_chunks <= 0` → `Ok(false)` (`:103-118`).
- `assemble`: the entries of the folder that are files (`is_file()`) and whose name starts with `<filename>.part`, in
  the natural order of their names — `php_natsort` of `blackcube-php-compat`, the `natsort` of the PHP: `part10` after
  `part9` (`:130-141`) —, read with `read_stream` and put end to end in a file of `std::env::temp_dir()` (`:255-269`,
  `:282-293`), that file written as one stream with `write_stream` into `<temp alias>/<clean name>` (`:129`,
  `:271-275`) and removed (`:147`), then the folder deleted (`:150`). A chunk that cannot be read to its end, or the
  local file when it cannot be written, is an error — `UnableToReadFile`, `UnableToWriteFile` (`:245`, `:264`) —, and
  the folder of the chunks stays (`:149-150`).
- `delete_tmp_file`: answers `ResumableError::InvalidArgument`, `Can only delete temporary files`
  (`ResumableError::not_temporary()`, `src/error.rs:28-30`), when `FileProvider::is_temp_path(name)` is `false` — the
  name does not start with `<temp alias>/`: another alias, no alias, the alias alone
  (`src/resumable_service.rs:157`, `:165`). Then deletes the file when it exists (`:159-161`): a file of a sub-folder
  is deleted; a missing file and a folder are no error. A path that climbs out (`@bltmp/../x`) answers the error of
  the `FileProvider`: `ResumableError::FileProvider(FileProviderError::PathTraversalDetected(_))`.
- What a deletion answers with a 403 is told by the variant: `ResumableError::InvalidArgument(_)` and
  `ResumableError::FileProvider(FileProviderError::PathTraversalDetected(_))` — the two exceptions the
  `ResumableDeleteHandler` of the PHP answers with a 403. `axum-resumablejs` does the same; the crate has no function
  for it.
- `file_exists`: `can_handle(name)` then `file_exists(name)` of the `FileProvider` — `Ok(false)` for a name without
  one of its aliases (`:170-172`).
- `get_preview(name, original)`: `Ok(None)` when `file_exists` is `false`; else
  `Some(ResumablePreview { stream, mime_type, filename })` — `mime_type` of the `FileProvider`, `filename` the
  basename of the name, the stream `cover(thumbnail_width, thumbnail_height).read_stream(name)` for an image when
  `original` is `false`, `read_stream(name)` otherwise (`:179-203`). `original` has no default: the `false` of the PHP
  is told (`:178`).
- `is_image` / `is_svg`: the extension — `strtolower(pathinfo($name, PATHINFO_EXTENSION))` of the PHP: after the last
  `.` of the basename, the `/` a name ends with aside, its ASCII letters in lower case (`:296-310`) — is in
  `IMAGE_EXTENSIONS` (`png`, `jpg`, `jpeg`, `gif`, `webp`, `avif`) / `SVG_EXTENSIONS` (`svg`) (`:206-213`, `:19-20`).
- The route of the preview — the `ResumablePreviewHandler` of the PHP — is not in the crate.
  `resumable_preview_handler` of `axum-resumablejs`: SVG → `get_preview(name, true)` under `image/svg+xml`; image →
  `get_preview(name, original)`; any other file that exists (`file_exists`) → the icon; else 404. It checks `name`
  (400) and reads `original == "1"`.
- The icon is the route's too: the crate holds the folder of the application, `get_filetype_icon_alias()`
  (`src/resumable_config.rs:71-73`), and reads no icon. `axum-resumablejs` answers the first that reads among
  `<filetype_icon_alias><extension>.png` and `<filetype_icon_alias>file.png`, then `CacheFile::filetype_icon()` of
  `blackcube-fileprovider`: `image/png`, `icon.png`, its length. The PHP answers 404 when the folder of the
  application has neither.
- `clean_filename`: removes `../`, `..\`, `..`, in that order and each over the whole name, then replaces each run of
  characters other than ASCII letters, digits, `_`, `-` and `.` by one `_` (`src/resumable_config.rs:86-104`).
- `ResumableError` carries the errors of the `FileProvider` as they are (`From<FileProviderError>`,
  `src/error.rs:50-54`). `name()` is the name of the exception in the PHP, without its namespace (`:33-39`);
  `message()` its message (`:42-47`), which `Display` writes (`:56-60`).

## Parts

| File | Content | Read when |
|---|---|---|
| `service.md` | Each member of `ResumableService`, the configuration, the paths, the answers. | before writing the routes |
| `protocol.md` | The fields of Resumable.js, the statuses it reads, the client side. | before wiring the client |
| `integration.md` | Installation, the service of the application, routes, build, tests. | before plugging the crate in |
| `extension.md` | Extension points, what does not extend. | before extending |

A bare reference (`:n`) points into the file named last before it.
