//! The routes of the resumable upload, for an axum application — the `Handlers` of `blackcube/resumable`. The
//! application mounts them itself, where it wants and behind the layers it wants; nothing here is mounted for it:
//!
//! ```text
//! Router::new()
//!     .route("/upload", get(resumable_upload_handler).post(resumable_upload_handler))
//!     .route("/upload/delete", delete(resumable_delete_handler))
//!     .with_state(Arc::new(service))
//! ```
//!
//! The state is an `Arc<ResumableService>`, or the state of the application when it gives one (`FromRef`). A chunk is
//! read in memory before it is saved: the body limit of axum (`DefaultBodyLimit`, 2 MiB) is to be raised above the
//! size of a chunk when the application sets a larger one.

use std::collections::HashMap;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::multipart::MultipartError;
use axum::extract::{FromRequest, Multipart, Query, Request, State};
use axum::http::header::CONTENT_TYPE;
use axum::http::{Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use blackcube_fileprovider::FileProviderError;
use blackcube_php_compat::php_integer;

use crate::error::ResumableError;
use crate::resumable_config::ResumableConfig;
use crate::resumable_service::ResumableService;

/// The name of the part that carries the chunk.
const FILE_PARAMETER: &str = "file";

/// Handler for file upload via Resumable.js — `ResumableUploadHandler`.
///   - `GET`: test if a chunk exists (for resume), from the query: `200` present, `204` absent, `400` without
///     `resumableIdentifier`, `resumableFilename` or `resumableChunkNumber`;
///   - any other method: upload a chunk, from a multipart body — the `resumable*` fields of Resumable.js and the
///     chunk as `file`. The chunk is saved when it is not there yet, the file assembled when its last chunk is in:
///     `200` and `{"complete": bool, "finalFilename": string|null}`; `400` when a field or the chunk is missing, or
///     when the body is not a multipart one.
pub async fn resumable_upload_handler(State(service): State<Arc<ResumableService>>, request: Request) -> Response {
    if request.method() == Method::GET {
        let params = query_params(request.uri());

        test_chunk(&service, &params).await
    } else {
        upload_chunk(&service, request).await
    }
}

/// Handler for temporary file deletion — `ResumableDeleteHandler`. Deletes ONLY a file of the temporary store, named
/// by `name` in the query (`@bltmp/<file>`): `204`, the file being there or not; `403` for anything outside the
/// temporary store and for a path that climbs out of it; `400` without `name`.
pub async fn resumable_delete_handler(State(service): State<Arc<ResumableService>>, uri: Uri) -> Response {
    let params = query_params(&uri);
    let status = match params.get("name").filter(|name| name.is_empty() == false) {
        Some(name) => match service.delete_tmp_file(name).await {
            Ok(()) => StatusCode::NO_CONTENT,
            Err(error) if is_refusal(&error) == true => {
                tracing::warn!(name = %name, exception = %error, "Temporary file deletion refused");

                StatusCode::FORBIDDEN
            }
            Err(error) => failure(&error),
        },
        None => StatusCode::BAD_REQUEST,
    };

    status.into_response()
}

async fn test_chunk(service: &ResumableService, params: &HashMap<String, String>) -> Response {
    let status = match (
        resumable_param(params, "Identifier"),
        resumable_param(params, "Filename"),
        resumable_param(params, "ChunkNumber"),
    ) {
        (Some(identifier), Some(filename), Some(chunk_number)) => {
            let filename = ResumableConfig::clean_filename(filename);

            match service
                .chunk_exists(identifier, &filename, php_integer(chunk_number))
                .await
            {
                Ok(true) => StatusCode::OK,
                Ok(false) => StatusCode::NO_CONTENT,
                Err(error) => failure(&error),
            }
        }
        _ => StatusCode::BAD_REQUEST,
    };

    status.into_response()
}

async fn upload_chunk(service: &ResumableService, request: Request) -> Response {
    let parts = match Multipart::from_request(request, &()).await {
        Ok(multipart) => read_parts(multipart).await.map_err(|error| error.status()),
        Err(_) => Err(StatusCode::BAD_REQUEST),
    };

    match parts {
        Ok((params, file)) => match (
            resumable_param(&params, "Identifier"),
            resumable_param(&params, "Filename"),
            resumable_param(&params, "ChunkNumber"),
            resumable_param(&params, "TotalChunks"),
            file,
        ) {
            (Some(identifier), Some(filename), Some(chunk_number), Some(total_chunks), Some(file)) => {
                let filename = ResumableConfig::clean_filename(filename);
                let saved = save_chunk(
                    service,
                    identifier,
                    &filename,
                    php_integer(chunk_number),
                    php_integer(total_chunks),
                    &file,
                )
                .await;

                match saved {
                    Ok(final_filename) => chunk_response(final_filename),
                    Err(error) => failure(&error).into_response(),
                }
            }
            _ => StatusCode::BAD_REQUEST.into_response(),
        },
        Err(status) => status.into_response(),
    }
}

/// The chunk saved when it is not there yet, and the file assembled when all its chunks are: its final name then.
async fn save_chunk(
    service: &ResumableService,
    identifier: &str,
    filename: &str,
    chunk_number: i64,
    total_chunks: i64,
    file: &Bytes,
) -> Result<Option<String>, ResumableError> {
    if service.chunk_exists(identifier, filename, chunk_number).await? == false {
        let mut stream: &[u8] = file;

        service
            .save_chunk(identifier, filename, chunk_number, &mut stream)
            .await?;
    }

    let mut final_filename = None;

    if service.is_complete(identifier, filename, total_chunks).await? == true {
        final_filename = Some(service.assemble(identifier, filename).await?);
    }

    Ok(final_filename)
}

/// The parts of the body as PHP sorts them: the ones without a filename are the fields (the last of a name wins),
/// the one named `file` that has a filename is the chunk.
async fn read_parts(mut multipart: Multipart) -> Result<(HashMap<String, String>, Option<Bytes>), MultipartError> {
    let mut params = HashMap::new();
    let mut file = None;

    while let Some(field) = multipart.next_field().await? {
        let name = field.name().unwrap_or_default().to_string();

        if field.file_name().is_some() == true {
            let contents = field.bytes().await?;

            if name == FILE_PARAMETER {
                file = Some(contents);
            }
        } else {
            params.insert(name, field.text().await?);
        }
    }

    Ok((params, file))
}

/// The answer to an uploaded chunk — the JSON of the PHP, under its content type.
fn chunk_response(final_filename: Option<String>) -> Response {
    let is_complete = final_filename.as_deref().is_some_and(|name| name.is_empty() == false);
    let body = serde_json::json!({
        "complete": is_complete,
        "finalFilename": final_filename,
    });

    ([(CONTENT_TYPE, "application/json; charset=UTF-8")], body.to_string()).into_response()
}

/// The parameters of the query; none when the query cannot be read.
fn query_params(uri: &Uri) -> HashMap<String, String> {
    Query::<HashMap<String, String>>::try_from_uri(uri)
        .map(|Query(params)| params)
        .unwrap_or_default()
}

/// A parameter of Resumable.js: `resumable<Name>`.
fn resumable_param<'a>(params: &'a HashMap<String, String>, name: &str) -> Option<&'a str> {
    params.get(&format!("resumable{name}")).map(String::as_str)
}

/// What the deletion answers with a 403: a file outside the temporary store, a path that climbs out of it.
fn is_refusal(error: &ResumableError) -> bool {
    matches!(
        error,
        ResumableError::InvalidArgument(_) | ResumableError::FileProvider(FileProviderError::PathTraversalDetected(_))
    )
}

/// What the PHP lets through to the error handler of the application: a 500 here, the error in the log.
fn failure(error: &ResumableError) -> StatusCode {
    tracing::error!(name = error.name(), exception = %error, "Resumable upload failed");

    StatusCode::INTERNAL_SERVER_ERROR
}
