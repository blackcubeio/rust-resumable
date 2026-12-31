# Documentation — blackcube-resumablejs

The server side of Resumable.js for a Rust application — the port of `blackcube/resumable` (PHP): the chunks tested,
received and assembled in the temporary storage of `blackcube-fileprovider`, a stored file previewed, the temporary
file deleted on demand. The crate gives the service of the routes; the routes stay the application's. No web
framework: the examples call the service as a route does, any Rust server calls the same methods — and under axum,
`axum-resumablejs` gives the routes ready.

## What this crate gives you

```text
  Resumable.js (@blackcube/aurelia-bridge-resumablejs)
     GET    /upload?resumableChunkNumber=3&…        is chunk 3 there?
     POST   /upload  multipart: resumable* + file   chunk 3
     GET    /upload/preview?name=%40bltmp%2Fcv.pdf  the preview of the file
     DELETE /upload/delete?name=%40bltmp%2Fcv.pdf   the temporary file
            │
            ▼  the routes of the application (its paths, its middlewares, its validation)
  ResumableService
     chunk_exists(identifier, "cv.pdf", 3)          → Ok(true): 200, Ok(false): 204
     save_chunk(identifier, "cv.pdf", 3, stream)    → @bltmp/<identifier>/cv.pdf.part3
     is_complete(identifier, "cv.pdf", total)       → Ok(true) once the last one is there
     assemble(identifier, "cv.pdf")                 → @bltmp/cv.pdf, the chunks deleted
                                                      → Ok("cv.pdf")
     get_preview("@bltmp/cv.pdf", false)            → Some(ResumablePreview { stream, mime_type, filename }):
                                                      a thumbnail, the file
                                                      None: 404
     delete_tmp_file("@bltmp/cv.pdf")               → deleted; an error outside @bltmp: 403
            │
            ▼
  FileProvider (blackcube-fileprovider), the filesystem of @bltmp: local or S3
```

Three parts:

- **The service** — `ResumableService`, built on the application's `FileProvider`: the steps of the routes, and the
  same steps for a file received another way.
- **The configuration** — `ResumableConfig`: the size of a thumbnail; and what the application reads back where it
  renders the upload field or answers a preview — the size of a chunk, its three routes, the folder of its file type
  icons.
- **The routes** — the application's: they read the request, call the service, answer.

## Contents

| File | Topic |
|---|---|
| [installation.md](installation.md) | Install, build the service, write the routes |
| [routes.md](routes.md) | Each route: what it receives, what the service does, what it answers |
| [protocol.md](protocol.md) | What Resumable.js sends, what it reads, the client side (`@blackcube/aurelia-bridge-resumablejs`) |

## When to use what

| You want to… | Use |
|---|---|
| Receive files from Resumable.js | routes with `chunk_exists` (`GET`) and `save_chunk`, `is_complete`, `assemble` (`POST`) |
| Show what was uploaded | `get_preview(name, original)` on a `GET` route: a thumbnail, the file; `is_svg(name)`, `is_image(name)` and `file_exists(name)` tell the route an SVG, an image, a file to answer the icon of its type for |
| Read a stored file as it is, or its thumbnail, elsewhere than in a route | `get_preview(name, original)` |
| Let the client remove a file it uploaded | `delete_tmp_file(name)` on a `DELETE` route, `ResumableError::InvalidArgument` and the `PathTraversalDetected` of the `FileProvider` answered with a 403 |
| Render the upload field | the getters of `ResumableConfig`: the size of a chunk, the three routes |
| Keep the file once the form is posted | `move_file("@bltmp/<name>", "@blfs/…", FileConfig::default())` of the `FileProvider` |
| Assemble a file received in one piece | `save_chunk(identifier, name, 1, &mut stream)`, then `assemble(identifier, name)` |
| Clean a name sent by a browser | `ResumableConfig::clean_filename(name)` |

## Conventions

- **The routes are the application's.** Paths, middlewares, validation, statuses: the crate never declares a route.
- **Everything stored goes through the `FileProvider`.** `@bltmp` is local or S3, as the application configures it.
  One file is written beside it: `assemble` puts the chunks end to end in a file of the temporary folder of the system
  (`std::env::temp_dir()`), writes it to the storage as one stream and removes it.
- **The temporary storage only, to write.** The chunks, the assembled file and the deletions stay in `@bltmp`; the
  application moves what it keeps. A preview reads a file under any alias of the `FileProvider`.
- **A refusal is a `ResumableError`.** The methods that read or write answer a `Result`; a file that is not there is
  no error — `Ok(false)`, `Ok(None)`.
- **The PHP is the reference.** The chunk paths, the clean name, the natural order of the chunks, what a deletion
  deletes and refuses, what a preview answers, the names and the messages of the errors: as in `blackcube/resumable`,
  and tested against what it was measured to answer (`tests/support/php-resumable.json`,
  `tests/support/php-resumable-preview.json`).
