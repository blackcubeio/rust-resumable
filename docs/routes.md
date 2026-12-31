# The routes

The routes are the application's: these are the calls they make and what they answer. Under axum, the handlers of
`axum-resumablejs` make these calls and give these answers.

## Test a chunk — `GET`

Resumable.js asks, before each chunk, whether the server already has it: resuming an upload skips what arrived.

| | |
|---|---|
| Receives | the query: `resumableIdentifier`, `resumableFilename`, `resumableChunkNumber` (strings) |
| Calls | `chunk_exists(identifier, filename, chunk_number)`, the name cleaned with `ResumableConfig::clean_filename()`, the number cast to an `i64`: `Ok(true)` when `@bltmp/<identifier>/<clean name>.part<n>` exists |
| Answers | `200` when `true`, `204` when `false` — any status but 200 and 201 makes Resumable send the chunk; `axum-resumablejs` answers `400` when one of the three fields is missing |

## Upload a chunk — `POST`

| | |
|---|---|
| Receives | a multipart body: the `resumable*` fields, the chunk as `file` |
| Calls | `chunk_exists()`, and `save_chunk(identifier, filename, chunk_number, stream)` when it answers `false`; then `is_complete(identifier, filename, total_chunks)`, and `assemble(identifier, filename)` when it answers `true` |
| Does | saves the chunk when it is missing (a chunk received twice keeps its first copy); when all `resumableTotalChunks` chunks are there, assembles them in the natural order of their names (`part10` after `part9`, the `natsort` of the PHP) into `@bltmp/<clean name>` and deletes the `<identifier>` folder |
| Answers | `{"complete": bool, "finalFilename": string\|null}`: `false` and `null` until the last chunk; then `true` and the clean name `assemble()` returns; `axum-resumablejs` answers `400` when a field or the chunk is missing, or when the body is not a multipart one |

The client reads `finalFilename` of the last answer: the file is `@bltmp/<finalFilename>`.

`resumableChunkNumber` and `resumableTotalChunks` are strings; the service takes an `i64`. `axum-resumablejs` casts
them as `(int)` of the PHP casts them (`php_integer` of `blackcube-php-compat`): `1abc` is 1, `1e3` is 1000, `abc` is
0 — its chunk is `<clean name>.part0`.

`save_chunk()` alone writes over a chunk already there: the first copy is kept because the route asks
`chunk_exists()` first.

A file of the same clean name assembled again lands on the same path.

## Preview a file — `GET`

| | |
|---|---|
| Receives | the query: `name`, the full name of a stored file — `@bltmp/<name>`, or any other alias of the `FileProvider` —, and `original` |
| Calls | `get_preview(name, original)`, `original` being `true` for `original=1` |
| Answers | the stream of the preview, `Content-Type: <mime_type>`, `Content-Disposition: inline; filename="<filename>"`; `404` when the preview is `None`; `400` without `name` — the route's own check |

What the preview is depends on the extension of the name. The route tells the three cases with `is_svg(name)`,
`is_image(name)` and `file_exists(name)`; this is what `resumable_preview_handler` of `axum-resumablejs` answers:

| File | The route answers |
|---|---|
| `svg` | `get_preview(name, true)`: the file as it is, under `Content-Type: image/svg+xml` |
| `png`, `jpg`, `jpeg`, `gif`, `webp`, `avif` | `get_preview(name, original)`: a thumbnail of the size of the configuration (200 × 200 by default), in the format of the image; the image as it is stored when `original` is asked; `mime_type` the type of the stored file |
| any other file that exists | the icon of its extension, read by the route: a PNG, `filename="icon.png"`, `Content-Length` its size |
| a file that does not exist, a name without an alias of the `FileProvider`, a directory | `404`: `get_preview` gives `None`, `file_exists` answers `false` |

- The thumbnail covers the box: resized to fill it, the overflow cut around the centre (`cover()` of
  `blackcube-fileprovider`).
- The icon is not the service's. `axum-resumablejs` reads `<extension>.png` in the folder of the configuration
  (`filetype_icon_alias`), its `file.png` otherwise, then answers the icon of `blackcube-fileprovider`. In that
  folder, a file without an extension, or with one that has no icon, gets `file.png`.
- A file named as an image that is not one makes the thumbnail fail: `get_preview` answers the error of the
  `FileProvider` (`DecoderException`), and gives the file with `original`.
- The name is not encoded in `Content-Disposition`: `été.jpg` is `filename="été.jpg"`, as the PHP sends it.

`get_preview(name, original)` is the step under the route — the stream, the MIME type of the stored file and its name,
whatever the file: no icon, no forced type. It answers an error for a stored file whose type cannot be told — a text
without a known extension (`UnableToRetrieveMetadata`) —, as the PHP raises; the route of `axum-resumablejs` answers
an icon for such a file.

## Delete a temporary file — `DELETE`

| | |
|---|---|
| Receives | the full name, `@bltmp/<name>` — with `axum-resumablejs`, `name` in the query, URL-encoded by the client |
| Calls | `delete_tmp_file(name)` |
| Does | deletes the file, in a sub-folder of `@bltmp` too; a file already gone and a folder are no error, and nothing is deleted |
| Refuses | a name that does not start with `@bltmp/` — another alias, no alias, `@bltmp` alone —: `ResumableError::InvalidArgument`, `Can only delete temporary files` |
| Refuses | a path that climbs out of the storage (`@bltmp/../outside.txt`): the error of the `FileProvider`, `ResumableError::FileProvider(FileProviderError::PathTraversalDetected(_))` |
| Answers | `204`; `403` for the two refusals; any other error is not a refusal — a `500` with `axum-resumablejs`, which also answers `400` without `name` |

This is `deleteTmpFile` of the PHP, and what its `ResumableDeleteHandler` catches
(`\InvalidArgumentException|PathTraversalDetected`): `name()` of the two errors gives these two names. The route is
written out in [installation.md](installation.md#write-the-routes).

## The names

`ResumableConfig::clean_filename(name)` — identical to the PHP: the directory climbs (`../`, `..\`, `..`) removed,
every run of characters other than ASCII letters, digits, `_`, `-` and `.` replaced by one `_`. `résumé 2026.pdf`
becomes `r_sum_2026.pdf`. The identifier sent by Resumable is cleaned the same way for the name of the chunks folder.

## The steps

For a file received another way (a single `POST`, an import), the same methods are called:

| Method | |
|---|---|
| `chunk_exists(identifier, filename, chunk_number)` | |
| `save_chunk(identifier, filename, chunk_number, stream)` | creates the `<identifier>` folder when needed; `stream` is a `&mut (dyn AsyncRead + Send + Unpin)`, a `&mut &[u8]` included |
| `is_complete(identifier, filename, total_chunks)` | every chunk from 1 to `total_chunks`; never with 0 |
| `assemble(identifier, filename)` | the chunks of that file, in the natural order of their names, as one stream; the folder deleted; returns the clean name |

`filename` is clean: `save_chunk("import-1", &clean_name, 1, &mut stream)` with `clean_name` the
`ResumableConfig::clean_filename(name)`, then `assemble("import-1", &clean_name)`.
