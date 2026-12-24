//! RESUMABLE — the port of `blackcube/resumable`: the server side of Resumable.js uploads, on the temporary store
//! (`@bltmp`) of `blackcube-fileprovider`. A file comes in chunks; each lands in `@bltmp/<identifier>/`, and once
//! they are all there they are assembled in `@bltmp/<clean name>`. Moving the file out of the temporary store is the
//! application's job.
//!   - [`ResumableService`], the chunks, their assembly, the deletion of a temporary file and the preview of a file
//!     ([`ResumablePreview`]), on a [`FileProvider`](blackcube_fileprovider::FileProvider);
//!   - [`ResumableConfig`], what the application sets — the size of a chunk, its three routes, the size of a
//!     thumbnail, the folder of its file type icons — and `ResumableConfig::clean_filename()`, the name a file is
//!     stored under;
//!   - [`ResumableError`], what is refused, under the names and with the messages of the PHP;
//!   - `resumable_upload_handler` and `resumable_delete_handler`, the two routes for an axum application that mounts
//!     them itself — with the feature `axum`.
//!
//! The chunks are assembled in the natural order of PHP, [`php_natsort`](blackcube_php_compat::php_natsort) of
//! `blackcube-php-compat`.

mod error;
#[cfg(feature = "axum")]
mod handlers;
mod resumable_config;
mod resumable_service;

pub use error::ResumableError;
#[cfg(feature = "axum")]
pub use handlers::{resumable_delete_handler, resumable_upload_handler};
pub use resumable_config::{DEFAULT_CHUNK_SIZE, DEFAULT_THUMBNAIL_SIZE, ResumableConfig};
pub use resumable_service::{ResumablePreview, ResumableService};
