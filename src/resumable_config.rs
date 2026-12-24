//! The configuration of the resumable upload — `ResumableConfig.php` of `blackcube/resumable`: the size of a chunk,
//! the three routes the application mounts, the size of a thumbnail, and the cleaning of a name a browser sends.

use crate::error::ResumableError;

/// The size of a chunk, in bytes, when the application sets none.
pub const DEFAULT_CHUNK_SIZE: u64 = 524_288;

/// The width and the height of a thumbnail, in pixels, when the application sets none.
pub const DEFAULT_THUMBNAIL_SIZE: u32 = 200;

/// What the application tells the resumable upload — the arguments of the constructor of the PHP, under the same
/// defaults. The endpoints are the routes the application mounts: it sets them here to read them back where it
/// renders the upload field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumableConfig {
    /// The size of a chunk, in bytes: what the client is told to cut the file in.
    pub chunk_size: u64,
    /// The route of the upload (`/upload`).
    pub upload_endpoint: Option<String>,
    /// The route of the preview (`/upload/preview`).
    pub preview_endpoint: Option<String>,
    /// The route of the deletion (`/upload/delete`).
    pub delete_endpoint: Option<String>,
    /// The folder of the disk where the icons of the file types are (`<extension>.png`, `file.png` as a fallback),
    /// read as it is written — the PHP ends it with a `/`: the preview of a file that is not an image answers one.
    /// Without it, the icons are the ones of the file provider, `CacheFile::filetype_icon()`.
    pub filetype_icon_alias: Option<String>,
    /// The width of a thumbnail, in pixels.
    pub thumbnail_width: u32,
    /// The height of a thumbnail, in pixels.
    pub thumbnail_height: u32,
}

impl Default for ResumableConfig {
    fn default() -> ResumableConfig {
        ResumableConfig {
            chunk_size: DEFAULT_CHUNK_SIZE,
            upload_endpoint: None,
            preview_endpoint: None,
            delete_endpoint: None,
            filetype_icon_alias: None,
            thumbnail_width: DEFAULT_THUMBNAIL_SIZE,
            thumbnail_height: DEFAULT_THUMBNAIL_SIZE,
        }
    }
}

impl ResumableConfig {
    pub fn get_chunk_size(&self) -> u64 {
        self.chunk_size
    }

    /// The route of the upload; refused when the application did not set it.
    pub fn get_upload_endpoint(&self) -> Result<&str, ResumableError> {
        endpoint(&self.upload_endpoint, "uploadEndpoint")
    }

    /// The route of the preview; refused when the application did not set it.
    pub fn get_preview_endpoint(&self) -> Result<&str, ResumableError> {
        endpoint(&self.preview_endpoint, "previewEndpoint")
    }

    /// The route of the deletion; refused when the application did not set it.
    pub fn get_delete_endpoint(&self) -> Result<&str, ResumableError> {
        endpoint(&self.delete_endpoint, "deleteEndpoint")
    }

    /// The folder of the icons of the file types the application set; `None` where the PHP answers the folder of
    /// the icons of its file provider (`CacheFile::FILETYPE_ICONS_PATH`): they are in the build here.
    pub fn get_filetype_icon_alias(&self) -> Option<&str> {
        self.filetype_icon_alias.as_deref()
    }

    pub fn get_thumbnail_width(&self) -> u32 {
        self.thumbnail_width
    }

    pub fn get_thumbnail_height(&self) -> u32 {
        self.thumbnail_height
    }

    /// Clean a filename for safe storage: what climbs (`../`, `..\`, `..`) is taken out, in that order and each over
    /// the whole name, then every run of bytes that is neither an ASCII letter, a digit, `_`, `-` nor `.` becomes one
    /// `_` — a letter with an accent is such a run.
    pub fn clean_filename(filename: &str) -> String {
        let filename = filename.replace("../", "").replace("..\\", "").replace("..", "");
        let mut clean = String::with_capacity(filename.len());
        let mut is_replacing = false;

        for character in filename.chars() {
            let is_kept = character.is_ascii_alphanumeric() == true || matches!(character, '_' | '-' | '.');

            if is_kept == true {
                clean.push(character);
            } else if is_replacing == false {
                clean.push('_');
            }

            is_replacing = is_kept == false;
        }

        clean
    }
}

fn endpoint<'a>(configured: &'a Option<String>, name: &str) -> Result<&'a str, ResumableError> {
    configured
        .as_deref()
        .ok_or_else(|| ResumableError::endpoint_not_configured(name))
}
