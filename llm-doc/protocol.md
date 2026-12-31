# blackcube-resumablejs — Protocol

## Requests of Resumable.js

| Request | Fields | Route of the application (axum) | Service |
|---|---|---|---|
| `GET <endpoint>` | query: `resumableChunkNumber`, `resumableChunkSize`, `resumableCurrentChunkSize`, `resumableTotalSize`, `resumableType`, `resumableIdentifier`, `resumableFilename`, `resumableRelativePath`, `resumableTotalChunks` | `get(resumable_upload_handler)` | `chunk_exists` → `Ok(true)`: 200, `Ok(false)`: 204 |
| `POST <endpoint>` | multipart: the same fields, the chunk as `file` | `post(resumable_upload_handler)` | `chunk_exists`, `save_chunk`, `is_complete`, `assemble` → JSON |
| `DELETE <delete-endpoint>` | the full name in the query (`name`), URL-encoded | `delete(resumable_delete_handler)` | `delete_tmp_file(name)` → 204; `ResumableError::InvalidArgument`, `FileProviderError::PathTraversalDetected` → 403 |

The service reads no field: its methods take `identifier`, `filename`, `chunk_number` and `total_chunks`
(`src/resumable_service.rs:66-118`). The handlers of `axum-resumablejs` read the four fields they come from, clean the
name, cast the two numbers, and leave the five others unread; a route of the application whose validated input
refuses unknown fields must declare them. A field missing is a 400 there.

## Request of the preview

Not a request of Resumable.js: the client (`@blackcube/aurelia-bridge-resumablejs`) asks it for each file of its list.

| Request | Fields | Route of the application (axum) | Service |
|---|---|---|---|
| `GET <preview-endpoint>` | query: `name` (the full name, URL-encoded), `original=1` on the link of a file | `get(resumable_preview_handler)` | `is_svg`, `is_image`, `get_preview(name, original)`, `file_exists` → the stream and its headers, or the icon; nothing to answer with: 404; no `name`: 400 |

## Statuses read by Resumable.js

| Request | Status | Effect |
|---|---|---|
| test | 200, 201 | chunk skipped |
| test | other | chunk sent |
| chunk | 200, 201 | next chunk; the last answer completes the file |
| chunk | other | error (the bridge sets no retry) |

## Client: `@blackcube/aurelia-bridge-resumablejs`

| Option | Value |
|---|---|
| `endpoint` | the route of `GET` and `POST` |
| `delete-endpoint` | the `DELETE` route with `__name__`, replaced by `encodeURIComponent('@bltmp/<name>')`: `/upload/delete?name=__name__` |
| `preview-endpoint` | the preview route with `__name__`, replaced the same way: `/upload/preview?name=__name__`; the link of a file appends `&original=1`; none: the list shows the type icon of the page |

- The bridge reads `finalFilename` of the last answer; the field holds `@bltmp/<finalFilename>`.
- The requests of the upload and of the deletion carry the headers of `@blackcube/aurelia-api` and `X-CSRF-Token`, for
  the middlewares of the application.
- The requests of the preview are the browser's — `fetch` for a `.svg`, the `src` of an `<img>` otherwise, the `href`
  of the link: the cookies of the page, no header of `@blackcube/aurelia-api`.
- The three endpoints and the size of a chunk the application gives the client are the ones it keeps in
  `ResumableConfig` (`src/resumable_config.rs:17-24`, `:50-67`).
