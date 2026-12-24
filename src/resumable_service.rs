//! The chunked upload of Resumable.js — `ResumableService.php` of `blackcube/resumable`: the chunks of a file land in
//! `@bltmp/<identifier>/`, and once they are all there they are put end to end in `@bltmp/<clean name>` and their
//! directory disappears. Everything goes through the [`FileProvider`] the service is built with: the temporary store
//! is a local folder or a bucket, the service does not know which.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use blackcube_fileprovider::{FileConfig, FileProvider, FileProviderError, FileStream, Filesystem};
use blackcube_php_compat::php_natsort;
use tokio::fs::OpenOptions;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

use crate::error::ResumableError;
use crate::resumable_config::ResumableConfig;

const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "jpeg", "gif", "webp", "avif"];
const SVG_EXTENSIONS: [&str; 1] = ["svg"];

/// What tells a chunk from the file it is a part of: `<filename>.part<chunk number>`.
const CHUNK_SUFFIX: &str = ".part";

static ASSEMBLY_COUNT: AtomicU64 = AtomicU64::new(0);

/// The preview of a file — the array `getPreview()` of the PHP returns: its content as a stream, the MIME type of
/// the stored file and its name.
pub struct ResumablePreview {
    pub stream: FileStream,
    pub mime_type: String,
    pub filename: String,
}

impl fmt::Debug for ResumablePreview {
    /// The stream is left out: a content is not written.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ResumablePreview")
            .field("mime_type", &self.mime_type)
            .field("filename", &self.filename)
            .finish_non_exhaustive()
    }
}

/// Service for handling Resumable.js file uploads: chunk existence check, chunk saving, assembly, temporary file
/// deletion, preview. A clone shares the filesystems of its original.
#[derive(Clone)]
pub struct ResumableService {
    file_provider: FileProvider,
    config: ResumableConfig,
}

impl ResumableService {
    pub fn new(file_provider: FileProvider, config: ResumableConfig) -> ResumableService {
        ResumableService { file_provider, config }
    }

    /// The configuration the service was built with: the PHP injects it beside the service, a handler of the
    /// application reads it here.
    pub fn get_config(&self) -> &ResumableConfig {
        &self.config
    }

    /// Check if a chunk already exists.
    pub async fn chunk_exists(
        &self,
        identifier: &str,
        filename: &str,
        chunk_number: i64,
    ) -> Result<bool, ResumableError> {
        let chunk_path = self.get_chunk_path(identifier, filename, chunk_number);

        Ok(self.file_provider.file_exists(&chunk_path).await?)
    }

    /// Save a chunk to temporary storage; a chunk already there is written over.
    pub async fn save_chunk(
        &self,
        identifier: &str,
        filename: &str,
        chunk_number: i64,
        stream: &mut (dyn AsyncRead + Send + Unpin),
    ) -> Result<(), ResumableError> {
        let chunk_dir = self.get_chunk_dir(identifier);

        if self.file_provider.directory_exists(&chunk_dir).await? == false {
            self.file_provider
                .create_directory(&chunk_dir, FileConfig::default())
                .await?;
        }

        let chunk_path = self.get_chunk_path(identifier, filename, chunk_number);

        self.file_provider
            .write_stream(&chunk_path, stream, FileConfig::default())
            .await?;

        Ok(())
    }

    /// Check if all chunks have been uploaded: from the first to the last. No chunk announced: never complete.
    pub async fn is_complete(
        &self,
        identifier: &str,
        filename: &str,
        total_chunks: i64,
    ) -> Result<bool, ResumableError> {
        let mut is_complete = total_chunks > 0;
        let mut chunk_number = 1;

        while is_complete == true && chunk_number <= total_chunks {
            is_complete = self.chunk_exists(identifier, filename, chunk_number).await?;
            chunk_number += 1;
        }

        Ok(is_complete)
    }

    /// Assemble all chunks into the final file, `@bltmp/<clean name>`, and delete their directory. The chunks are
    /// the files of the directory whose name starts with `<filename>.part`, in the natural order of their names
    /// ([`php_natsort`]): they are put end to end in a file of the local temporary folder — the `php://temp` of the PHP
    /// —, written to the store as one stream.
    ///
    /// Returns the final filename, cleaned.
    pub async fn assemble(&self, identifier: &str, filename: &str) -> Result<String, ResumableError> {
        let chunk_dir = self.get_chunk_dir(identifier);
        let clean_filename = ResumableConfig::clean_filename(filename);
        let final_path = format!("{}/{clean_filename}", self.get_tmp_prefix());
        let chunk_prefix = format!("{filename}{CHUNK_SUFFIX}");
        let mut chunk_files = self
            .file_provider
            .list_contents(&chunk_dir, false)
            .await?
            .iter()
            .filter(|entry| entry.is_file() == true)
            .map(|entry| basename(&entry.path).to_string())
            .filter(|chunk_file| chunk_file.starts_with(&chunk_prefix) == true)
            .collect::<Vec<String>>();

        php_natsort(&mut chunk_files);

        let assembled_path = assembled_path();
        let written = self
            .write_assembled(&assembled_path, &chunk_dir, &chunk_files, &final_path)
            .await;
        let _ = tokio::fs::remove_file(&assembled_path).await;

        written?;
        self.file_provider.delete_directory(&chunk_dir).await?;

        Ok(clean_filename)
    }

    /// Delete a temporary file. Only files of the temporary store can be deleted; a file already gone is no error.
    pub async fn delete_tmp_file(&self, name: &str) -> Result<(), ResumableError> {
        match self.file_provider.is_temp_path(name) {
            true => {
                if self.file_provider.file_exists(name).await? == true {
                    self.file_provider.delete(name).await?;
                }

                Ok(())
            }
            false => Err(ResumableError::not_temporary()),
        }
    }

    /// Check if a file exists: `false` for a path no filesystem of the provider is named in.
    pub async fn file_exists(&self, name: &str) -> Result<bool, ResumableError> {
        Ok(self.file_provider.can_handle(name) == true && self.file_provider.file_exists(name).await? == true)
    }

    /// Get the preview of a file: its content as a stream, the MIME type of the stored file and its name. An image
    /// is covered to the size of a thumbnail of the configuration, unless the original is asked; any other file
    /// comes as it is. `None` when the file does not exist.
    ///
    /// In the PHP, `$original` is `false` by default.
    pub async fn get_preview(&self, name: &str, original: bool) -> Result<Option<ResumablePreview>, ResumableError> {
        match self.file_exists(name).await? {
            true => {
                let mime_type = self.file_provider.mime_type(name).await?;
                let filename = basename(name).to_string();
                let needs_thumbnail = original == false && self.is_image(name) == true;
                let stream = match needs_thumbnail {
                    true => {
                        self.file_provider
                            .cover(self.config.get_thumbnail_width(), self.config.get_thumbnail_height())
                            .read_stream(name)
                            .await?
                    }
                    false => self.file_provider.read_stream(name).await?,
                };

                Ok(Some(ResumablePreview {
                    stream,
                    mime_type,
                    filename,
                }))
            }
            false => Ok(None),
        }
    }

    /// Check if a file is an image, by its extension.
    pub fn is_image(&self, name: &str) -> bool {
        IMAGE_EXTENSIONS.contains(&extension(name).as_str())
    }

    /// Check if a file is an SVG, by its extension.
    pub fn is_svg(&self, name: &str) -> bool {
        SVG_EXTENSIONS.contains(&extension(name).as_str())
    }

    /// Get the temporary prefix: the alias of the temporary store.
    pub fn get_tmp_prefix(&self) -> &str {
        self.file_provider.get_temp_alias()
    }

    fn get_chunk_dir(&self, identifier: &str) -> String {
        format!(
            "{}/{}",
            self.get_tmp_prefix(),
            ResumableConfig::clean_filename(identifier)
        )
    }

    fn get_chunk_path(&self, identifier: &str, filename: &str, chunk_number: i64) -> String {
        format!(
            "{}/{filename}{CHUNK_SUFFIX}{chunk_number}",
            self.get_chunk_dir(identifier)
        )
    }

    /// The chunks put end to end in a local file, then this file written to the store. Where the PHP goes on with a
    /// short copy, a chunk that cannot be read to its end or a local file that cannot be written is an error here:
    /// the one of the file provider for the chunk, for the final file.
    async fn write_assembled(
        &self,
        assembled_path: &Path,
        chunk_dir: &str,
        chunk_files: &[String],
        final_path: &str,
    ) -> Result<(), ResumableError> {
        let unwritten = |error: std::io::Error| FileProviderError::unable_to_write_file(final_path, &error.to_string());
        let mut assembled = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(assembled_path)
            .await
            .map_err(unwritten)?;
        let mut buffer = vec![0; 65_536];

        for chunk_file in chunk_files {
            let chunk_path = format!("{chunk_dir}/{chunk_file}");
            let mut stream = self.file_provider.read_stream(&chunk_path).await?;
            let mut is_read = false;

            while is_read == false {
                let length = stream
                    .read(&mut buffer)
                    .await
                    .map_err(|error| FileProviderError::unable_to_read_file(&chunk_path, &error.to_string()))?;

                assembled.write_all(&buffer[..length]).await.map_err(unwritten)?;
                is_read = length == 0;
            }
        }

        assembled.flush().await.map_err(unwritten)?;
        assembled.rewind().await.map_err(unwritten)?;
        self.file_provider
            .write_stream(final_path, &mut assembled, FileConfig::default())
            .await?;

        Ok(())
    }
}

/// A file of its own in the temporary folder of the system, for one assembly.
fn assembled_path() -> PathBuf {
    let nanoseconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or_default();

    std::env::temp_dir().join(format!(
        "blackcube-resumable-{}-{nanoseconds:x}-{}.tmp",
        std::process::id(),
        ASSEMBLY_COUNT.fetch_add(1, Ordering::SeqCst)
    ))
}

/// `basename()` of PHP: what follows the last `/` of a path, the ones it ends with aside.
fn basename(path: &str) -> &str {
    let path = path.trim_end_matches('/');

    path.rfind('/').map_or(path, |position| &path[position + 1..])
}

/// `strtolower(pathinfo($name, PATHINFO_EXTENSION))` of PHP: what follows the last `.` of the basename, in lower
/// case; empty when it has none.
fn extension(name: &str) -> String {
    let basename = basename(name);

    basename
        .rfind('.')
        .map_or(String::new(), |position| basename[position + 1..].to_ascii_lowercase())
}
