# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

## [2.0.1] - 2026-12-31

- Documentation: `docs/` for developers and `llm-doc/` for LLMs, shipped in the crate.

## [2.0.0] - 2026-12-24

- **To check when upgrading**: the feature `axum` is gone, with `resumable_upload_handler` and
  `resumable_delete_handler`. They are in the crate `axum-resumablejs`, unchanged, with the route of the preview:
  an axum application depends on it and imports the handlers from there.
- Preview: `ResumableService::get_preview(name, original)` gives a `ResumablePreview` — the content as a stream, the
  MIME type of the stored file, its name. An image is covered to the size of a thumbnail of the configuration, unless
  the original is asked; any other file comes as it is stored.
- Configuration: `ResumableConfig::get_filetype_icon_alias()`, the folder of the file type icons of the application;
  none by default, the icons being the ones of `blackcube-fileprovider`.
- `blackcube-fileprovider` is required in 1.1, for the thumbnails.
- Tested against what the PHP measured in `tests/support`: 88 previews of the service over 22 stored files.

## [1.0.0] - 2026-12-24

Initial release.

- Service: `ResumableService`, the server side of Resumable.js uploads on the temporary store of
  `blackcube-fileprovider`, asynchronous (tokio) — a chunk checked and saved under `@bltmp/<identifier>/`, a file
  complete when all its chunks are in, the chunks assembled in the natural order of their names, a temporary file
  deleted; a name told an image or an SVG by its extension.
- Configuration: `ResumableConfig`, the size of a chunk, the three routes of the application, where the icons of the
  file types are, the size of a thumbnail — under the defaults of the PHP; `clean_filename()`, the name a file is
  stored under.
- Routes: `resumable_upload_handler` (the test of a chunk, the upload of a chunk) and `resumable_delete_handler`, for
  an axum application that mounts them itself, with the feature `axum`.
- Order: the chunks are assembled in the natural order of PHP, `php_natsort()` of `blackcube-php-compat`.
- Errors: `ResumableError`, under the names and with the messages of the PHP.
- Tested on a real folder and, with `FILESYSTEM_TYPE=s3`, on a real bucket, against the Cests of
  `blackcube/resumable` and what its service and its handlers measured in `tests/support`.
