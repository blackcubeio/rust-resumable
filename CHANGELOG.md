# Changelog

All notable changes to this project will be documented in this file.

## [Unreleased]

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
