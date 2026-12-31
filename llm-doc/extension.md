# blackcube-resumablejs — Extension

## Extension points

| Where | Member | Use |
|---|---|---|
| routes | the routes of the application | any path, middleware, validation, status; another field name for the chunk |
| steps | `chunk_exists`, `save_chunk`, `is_complete`, `assemble` | a file received another way: one `save_chunk`, then `assemble` (`src/resumable_service.rs:66-153`) |
| names | `ResumableConfig::clean_filename` | the same cleaning for names the application builds (`src/resumable_config.rs:86-104`) |
| storage | the options of the `FileProvider` | `@bltmp` local or S3, another `temp_alias` |
| the refusal | `ResumableError` | the status the application answers, told by the variant or by `name()` (`src/error.rs:9-47`) |
| the thumbnail | `thumbnail_width`, `thumbnail_height` | the size of the box an image covers (`src/resumable_config.rs:29-32`, `src/resumable_service.rs:188`) |
| the icons | `filetype_icon_alias` | the folder of the application: `<extension>.png`, `file.png`; kept by the configuration, read by the route (`src/resumable_config.rs:25-28`, `:71-73`) |
| the preview | `get_preview(name, original)`, with `is_svg`, `is_image`, `file_exists` | the stream, the type and the name of any stored file, for a route that answers otherwise than `resumable_preview_handler` of `axum-resumablejs` (`src/resumable_service.rs:170-213`) |
| the upload field | `chunk_size`, `upload_endpoint`, `preview_endpoint`, `delete_endpoint` | what the application gives the client, kept beside the service and read back with `get_config()` (`src/resumable_config.rs:17-24`, `:50-67`, `src/resumable_service.rs:61-63`) |

## Not extensible

| Element | Reason |
|---|---|
| the service | a struct with private fields and no trait (`src/resumable_service.rs:48-52`): a route composes its methods |
| the chunk paths | `get_chunk_dir`, `get_chunk_path` private (`:220-233`); suffix `.part` (`:23`) |
| the storage | always the temporary filesystem of the `FileProvider` (`:129`, `:216-218`) |
| the file of an assembly | always in `std::env::temp_dir()`, under a name of the crate (`:282-293`) |
| the refusal of `delete_tmp_file` | message fixed (`src/error.rs:28-30`) |
| the numbers | `i64`, written as they are in the name of a chunk (`src/resumable_service.rs:228-233`); their cast is the route's |
| the order of assembly | the natural order of the names of the chunks, `php_natsort` (`:141`) |
| what is an image, what is an SVG | the extensions of `IMAGE_EXTENSIONS` and `SVG_EXTENSIONS`, private (`:19-20`) |
| the icons of last resort | not in the crate: `axum-resumablejs` answers the icon of `blackcube-fileprovider` after the folder of the application |
