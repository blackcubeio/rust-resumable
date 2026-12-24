//! THE MEASUREMENT of blackcube/resumable — what its `ResumableConfig` and its `ResumableService` were measured to
//! answer on their edges (`tests/support/php-resumable.json`), played again here case by case, each compared with
//! what the PHP gave: a result, or the name and the message of an error. The measurement was taken on local
//! filesystems, a group of cases on a `@bltmp` and a `@blfs` of its own: so are the cases played.

mod support;

use blackcube_fileprovider::{FileConfig, FileProvider, Filesystem};
use blackcube_php_compat::php_natsort;
use blackcube_resumablejs::{ResumableConfig, ResumableError, ResumableService};
use serde_json::{Value, json};

/// A case of the measurement.
fn measured<'a>(measurement: &'a Value, name: &str) -> &'a Value {
    let case = &measurement["cases"][name];

    assert!(case.is_object() == true, "the case {name} is measured");

    case
}

/// What a case gave, as the measurement writes it: its result, or the name and the message of its error.
fn outcome(actual: Result<Value, ResumableError>) -> Value {
    match actual {
        Ok(result) => json!({ "result": result }),
        Err(error) => json!({ "error": { "name": error.name(), "message": error.message() } }),
    }
}

fn expect(measurement: &Value, name: &str, actual: Result<Value, ResumableError>) {
    assert_eq!(outcome(actual), *measured(measurement, name), "{name}");
}

async fn text(provider: &FileProvider, path: &str) -> Value {
    let contents = provider.read(path).await.expect("the file is read");

    Value::String(String::from_utf8(contents).expect("a text"))
}

async fn write(provider: &FileProvider, path: &str, contents: &str) {
    provider
        .write(path, contents.as_bytes(), FileConfig::default())
        .await
        .expect("the file is written");
}

async fn save(service: &ResumableService, identifier: &str, filename: &str, chunk_number: i64, contents: &str) {
    support::save_chunk(service, identifier, filename, chunk_number, contents.as_bytes()).await;
}

#[test]
fn clean_filename_gives_what_the_php_gives() {
    let measurement = support::measurement();
    let filenames = measurement["cleanFilename"].as_array().expect("the names to clean");

    assert_eq!(filenames.len(), 43);

    for filename in filenames {
        let name = filename["filename"].as_str().expect("a name");

        assert_eq!(
            Value::String(ResumableConfig::clean_filename(name)),
            filename["clean"],
            "{name:?}"
        );
    }
}

/// The order the chunks are assembled in: `php_natsort` of `blackcube-php-compat`, on the names this package measured.
#[test]
fn natsort_sorts_as_the_php_sorts() {
    let measurement = support::measurement();
    let sets = measurement["naturalOrder"].as_array().expect("the sets of names");

    assert_eq!(sets.len(), 4);

    for set in sets {
        let mut names = support::strings(&set["names"]);

        php_natsort(&mut names);

        assert_eq!(names, support::strings(&set["sorted"]), "{}", set["set"]);
    }
}

#[test]
fn is_image_and_is_svg_tell_what_the_php_tells() {
    let measurement = support::measurement();
    let files = support::test_files();
    let service = support::service(&files.create_local_provider("extensions"));
    let names = measurement["extensions"].as_array().expect("the names to tell");

    assert_eq!(names.len(), 26);

    for case in names {
        let name = case["name"].as_str().expect("a name");

        assert_eq!(
            Value::Bool(service.is_image(name)),
            case["isImage"],
            "{name:?} is an image"
        );
        assert_eq!(Value::Bool(service.is_svg(name)), case["isSvg"], "{name:?} is an SVG");
    }
}

#[test]
fn config_answers_as_the_php_answers() {
    let measurement = support::measurement();
    let config = ResumableConfig::default();

    expect(
        &measurement,
        "configDefaults",
        Ok(json!([
            config.get_chunk_size(),
            config.get_thumbnail_width(),
            config.get_thumbnail_height()
        ])),
    );

    // The PHP answers the folder of the icons of its file provider: they are in the build here, no folder is told.
    assert_eq!(config.get_filetype_icon_alias(), None);

    // The PHP goes on with where its configuration is set: the message stops before it here.
    for (name, endpoint) in [
        ("configUploadEndpointMissing", config.get_upload_endpoint()),
        ("configPreviewEndpointMissing", config.get_preview_endpoint()),
        ("configDeleteEndpointMissing", config.get_delete_endpoint()),
    ] {
        let error = endpoint.expect_err("the endpoint is not configured");
        let message = format!("{} Set it in params.php under blackcube/resumable.", error.message());

        assert_eq!(
            json!({ "error": { "name": error.name(), "message": message } }),
            *measured(&measurement, name),
            "{name}"
        );
    }

    let config = ResumableConfig {
        chunk_size: 1_048_576,
        upload_endpoint: Some("/upload".to_string()),
        preview_endpoint: Some("/upload/preview".to_string()),
        delete_endpoint: Some("/upload/delete".to_string()),
        filetype_icon_alias: Some("@app/icons/".to_string()),
        thumbnail_width: 320,
        thumbnail_height: 240,
    };

    expect(
        &measurement,
        "configGetters",
        Ok(json!([
            config.get_chunk_size(),
            config.get_upload_endpoint().expect("the upload endpoint"),
            config.get_preview_endpoint().expect("the preview endpoint"),
            config.get_delete_endpoint().expect("the delete endpoint"),
            config.get_filetype_icon_alias(),
            config.get_thumbnail_width(),
            config.get_thumbnail_height()
        ])),
    );
}

#[tokio::test]
async fn chunks_are_saved_where_the_php_saves_them() {
    let measurement = support::measurement();
    let files = support::test_files();
    let provider = files.create_local_provider("chunks");
    let service = support::service(&provider);
    let tree = || Ok(json!(files.tree("chunks")));
    let exists = |answer: Result<bool, ResumableError>| answer.map(Value::Bool);

    expect(&measurement, "getTmpPrefix", Ok(json!(service.get_tmp_prefix())));
    expect(
        &measurement,
        "chunkExistsMissing",
        exists(service.chunk_exists("id-1", "f.txt", 1).await),
    );

    save(&service, "id-1", "f.txt", 1, "AAA").await;
    expect(&measurement, "saveChunk", tree());
    expect(
        &measurement,
        "chunkExistsPresent",
        exists(service.chunk_exists("id-1", "f.txt", 1).await),
    );
    expect(
        &measurement,
        "chunkExistsOtherNumber",
        exists(service.chunk_exists("id-1", "f.txt", 2).await),
    );
    expect(
        &measurement,
        "chunkExistsOtherFilename",
        exists(service.chunk_exists("id-1", "g.txt", 1).await),
    );

    save(&service, "my id/../x", "f.txt", 1, "B").await;
    expect(&measurement, "saveChunkDirtyIdentifier", tree());
    expect(
        &measurement,
        "chunkExistsDirtyIdentifier",
        exists(service.chunk_exists("my id/../x", "f.txt", 1).await),
    );

    save(&service, "id-2", "f.txt", 0, "Z").await;
    save(&service, "id-2", "f.txt", -1, "N").await;
    expect(&measurement, "saveChunkZeroAndNegative", tree());

    save(&service, "id-1", "f.txt", 1, "CCCC").await;
    expect(
        &measurement,
        "saveChunkOverwrites",
        Ok(text(&provider, "@bltmp/id-1/f.txt.part1").await),
    );

    save(&service, "id-3", "my file (1).txt", 1, "R").await;
    expect(&measurement, "saveChunkRawFilename", tree());

    save(&service, "id-4", "sub/f.txt", 1, "S").await;
    expect(&measurement, "saveChunkFilenameWithSlash", tree());

    save(&service, "id-5", "../escape.txt", 1, "T").await;
    expect(&measurement, "saveChunkFilenameClimbingOnce", tree());

    let mut stream: &[u8] = b"U";
    let climbing = service.save_chunk("id-6", "../../escape.txt", 1, &mut stream).await;
    expect(
        &measurement,
        "saveChunkFilenameClimbingOut",
        climbing.map(|()| Value::Null),
    );
    expect(&measurement, "saveChunkFilenameClimbingOutTree", tree());

    save(&service, "", "f.txt", 1, "E").await;
    expect(&measurement, "saveChunkEmptyIdentifier", tree());
    expect(
        &measurement,
        "chunkExistsEmptyIdentifier",
        exists(service.chunk_exists("", "f.txt", 1).await),
    );
}

#[tokio::test]
async fn is_complete_answers_as_the_php_answers() {
    let measurement = support::measurement();
    let files = support::test_files();
    let service = support::service(&files.create_local_provider("complete"));
    let complete = |answer: Result<bool, ResumableError>| answer.map(Value::Bool);

    expect(
        &measurement,
        "isCompleteZero",
        complete(service.is_complete("c-1", "f.bin", 0).await),
    );
    expect(
        &measurement,
        "isCompleteNegative",
        complete(service.is_complete("c-1", "f.bin", -1).await),
    );
    expect(
        &measurement,
        "isCompleteNothing",
        complete(service.is_complete("c-1", "f.bin", 3).await),
    );

    save(&service, "c-1", "f.bin", 1, "1").await;
    save(&service, "c-1", "f.bin", 2, "2").await;
    expect(
        &measurement,
        "isCompleteTwoOfThree",
        complete(service.is_complete("c-1", "f.bin", 3).await),
    );
    expect(
        &measurement,
        "isCompleteTwoOfTwo",
        complete(service.is_complete("c-1", "f.bin", 2).await),
    );

    save(&service, "c-1", "f.bin", 3, "3").await;
    expect(
        &measurement,
        "isCompleteThreeOfThree",
        complete(service.is_complete("c-1", "f.bin", 3).await),
    );

    save(&service, "c-2", "f.bin", 2, "2").await;
    save(&service, "c-2", "f.bin", 3, "3").await;
    expect(
        &measurement,
        "isCompleteWithoutTheFirst",
        complete(service.is_complete("c-2", "f.bin", 3).await),
    );
    expect(
        &measurement,
        "isCompleteOtherFilename",
        complete(service.is_complete("c-1", "g.bin", 3).await),
    );
}

#[tokio::test]
async fn assemble_gives_what_the_php_gives() {
    let measurement = support::measurement();
    let files = support::test_files();
    let provider = files.create_local_provider("assemble");
    let service = support::service(&provider);
    let tree = || json!(files.tree("assemble"));
    let size = |path: &'static str| {
        let provider = provider.clone();

        async move { json!(provider.file_size(path).await.expect("the size of the file")) }
    };

    save(&service, "ordered-identifier", "ordered.txt", 1, "FIRST-").await;
    save(&service, "ordered-identifier", "ordered.txt", 2, "SECOND-").await;
    save(&service, "ordered-identifier", "ordered.txt", 10, "TENTH").await;
    let assembled = service.assemble("ordered-identifier", "ordered.txt").await;
    let contents = text(&provider, "@bltmp/ordered.txt").await;
    expect(
        &measurement,
        "assembleOrdered",
        assembled.map(|name| json!([name, contents, tree()])),
    );

    save(&service, "shared-identifier", "wanted.txt", 1, "WANTED-1").await;
    save(&service, "shared-identifier", "wanted.txt", 2, "WANTED-2").await;
    save(&service, "shared-identifier", "other.txt", 1, "OTHER-1").await;
    let assembled = service.assemble("shared-identifier", "wanted.txt").await;
    let contents = text(&provider, "@bltmp/wanted.txt").await;
    expect(
        &measurement,
        "assembleIgnoresOther",
        assembled.map(|name| json!([name, contents, tree()])),
    );

    for number in [100, 11, 2, -1, 10, 0, 1, -2, 12, 9, 3] {
        save(&service, "numbers", "n.txt", number, &format!("{number}|")).await;
    }
    let assembled = service.assemble("numbers", "n.txt").await;
    let contents = text(&provider, "@bltmp/n.txt").await;
    expect(
        &measurement,
        "assembleNumbers",
        assembled.map(|name| json!([name, contents])),
    );

    let assembled = service.assemble("nothing", "empty.txt").await;
    let is_there = provider
        .file_exists("@bltmp/empty.txt")
        .await
        .expect("the file is looked for");
    let length = size("@bltmp/empty.txt").await;
    expect(
        &measurement,
        "assembleNoChunks",
        assembled.map(|name| json!([name, is_there, length, tree()])),
    );

    save(&service, "dirty", "my file (1).txt", 1, "MY-").await;
    save(&service, "dirty", "my file (1).txt", 2, "FILE").await;
    let assembled = service.assemble("dirty", "my file (1).txt").await;
    let contents = text(&provider, "@bltmp/my_file_1_.txt").await;
    expect(
        &measurement,
        "assembleDirtyFilename",
        assembled.map(|name| json!([name, contents, tree()])),
    );

    write(&provider, "@bltmp/over.txt", "OLD CONTENT, LONGER THAN THE NEW ONE").await;
    save(&service, "over", "over.txt", 1, "NEW").await;
    let assembled = service.assemble("over", "over.txt").await;
    let contents = text(&provider, "@bltmp/over.txt").await;
    expect(
        &measurement,
        "assembleOverExisting",
        assembled.map(|name| json!([name, contents])),
    );

    save(&service, "share", "a.txt", 1, "A1|").await;
    save(&service, "share", "a.txt", 2, "A2|").await;
    save(&service, "share", "a.txt.part1", 1, "X1|").await;
    save(&service, "share", "a.txt.part1", 2, "X2|").await;
    save(&service, "share", "a.txt.partial", 1, "P1|").await;
    let assembled = service.assemble("share", "a.txt").await;
    let contents = text(&provider, "@bltmp/a.txt").await;
    expect(
        &measurement,
        "assemblePrefixSharing",
        assembled.map(|name| json!([name, contents])),
    );

    save(&service, "slash", "sub/f.txt", 1, "S1").await;
    save(&service, "slash", "sub/f.txt", 2, "S2").await;
    let assembled = service.assemble("slash", "sub/f.txt").await;
    let length = size("@bltmp/sub_f.txt").await;
    expect(
        &measurement,
        "assembleFilenameWithSlash",
        assembled.map(|name| json!([name, length, tree()])),
    );

    let assembled = service.assemble("ordered-identifier", "ordered.txt").await;
    let length = size("@bltmp/ordered.txt").await;
    expect(
        &measurement,
        "assembleTwice",
        assembled.map(|name| json!([name, length])),
    );

    save(&service, "an id/../here", "d.txt", 1, "D1").await;
    let assembled = service.assemble("an id/../here", "d.txt").await;
    let contents = text(&provider, "@bltmp/d.txt").await;
    expect(
        &measurement,
        "assembleDirtyIdentifier",
        assembled.map(|name| json!([name, contents, tree()])),
    );

    let first = (0..=255).collect::<Vec<u8>>();
    let second = (0..=255).rev().collect::<Vec<u8>>();
    support::save_chunk(&service, "binary", "b.bin", 1, &first).await;
    support::save_chunk(&service, "binary", "b.bin", 2, &second).await;
    let assembled = service.assemble("binary", "b.bin").await;
    let contents = provider.read("@bltmp/b.bin").await.expect("the file is read");
    expect(
        &measurement,
        "assembleBinary",
        assembled.map(|name| json!([name, contents == [first, second].concat()])),
    );

    // A name cleaned to nothing: the final file is the temporary store itself, that no filesystem writes. The PHP
    // ends its message with the warning of `file_put_contents()`, the message ends here with what the system
    // answered: the two are compared up to there.
    save(&service, "void", "", 1, "V1").await;
    let error = service
        .assemble("void", "")
        .await
        .expect_err("a file without a name is not written");
    let expected = &measured(&measurement, "assembleEmptyFilename")["error"];
    let head = expected["message"]
        .as_str()
        .and_then(|message| message.split(" file_put_contents(").next())
        .expect("the message of the PHP");

    assert_eq!(json!(error.name()), expected["name"]);
    assert!(error.message().starts_with(head) == true, "{}", error.message());
    expect(&measurement, "assembleEmptyFilenameTree", Ok(tree()));
}

#[tokio::test]
async fn delete_tmp_file_and_file_exists_answer_as_the_php_answers() {
    let measurement = support::measurement();
    let files = support::test_files();
    let provider = files.create_local_provider("delete");
    let service = support::service(&provider);
    let exists = |answer: Result<bool, ResumableError>| answer.map(Value::Bool);
    let deleted = |answer: Result<(), ResumableError>| answer.map(|()| Value::Null);
    let is_there = |path: &'static str| {
        let provider = provider.clone();

        async move { provider.file_exists(path).await.expect("the file is looked for") }
    };

    write(&provider, "@bltmp/present.txt", "here").await;
    write(&provider, "@bltmp/sub/file.txt", "sub").await;
    write(&provider, "@bltmp/dir/inside.txt", "inside").await;
    write(&provider, "@blfs/important.txt", "important").await;
    write(&provider, "@blfs/present.txt", "storage").await;

    for (name, path) in [
        ("fileExistsPresent", "@bltmp/present.txt"),
        ("fileExistsMissing", "@bltmp/missing.txt"),
        ("fileExistsUnknownAlias", "@unknown/present.txt"),
        ("fileExistsWithoutAlias", "present.txt"),
        ("fileExistsAliasAlone", "@bltmp"),
        ("fileExistsDirectory", "@bltmp/dir"),
        ("fileExistsOtherAlias", "@blfs/important.txt"),
        ("fileExistsClimbingOut", "@bltmp/../outside.txt"),
    ] {
        expect(&measurement, name, exists(service.file_exists(path).await));
    }

    let gone = service.delete_tmp_file("@bltmp/present.txt").await;
    let is_present = is_there("@bltmp/present.txt").await;
    expect(&measurement, "deleteTmpFile", gone.map(|()| json!(is_present)));

    for (name, path) in [
        ("deleteTmpFileMissing", "@bltmp/missing.txt"),
        ("deleteTmpFileOtherAlias", "@blfs/important.txt"),
        ("deleteTmpFileWithoutAlias", "present.txt"),
        ("deleteTmpFileAliasAlone", "@bltmp"),
        ("deleteTmpFileAliasAndSlash", "@bltmp/"),
        ("deleteTmpFileLongerAlias", "@bltmpx/present.txt"),
        ("deleteTmpFileUnknownAlias", "@unknown/present.txt"),
        ("deleteTmpFileClimbingOut", "@bltmp/../outside.txt"),
        ("deleteTmpFileEmpty", ""),
    ] {
        expect(&measurement, name, deleted(service.delete_tmp_file(path).await));
    }

    expect(
        &measurement,
        "deleteTmpFileOtherAliasKept",
        Ok(json!(is_there("@blfs/important.txt").await)),
    );
    expect(
        &measurement,
        "deleteTmpFileWithoutAliasKept",
        Ok(json!(is_there("@blfs/present.txt").await)),
    );

    let gone = service.delete_tmp_file("@bltmp/sub/../sub/file.txt").await;
    let is_present = is_there("@bltmp/sub/file.txt").await;
    expect(
        &measurement,
        "deleteTmpFileClimbingInside",
        gone.map(|()| json!(is_present)),
    );

    write(&provider, "@bltmp/sub/other.txt", "other").await;
    let gone = service.delete_tmp_file("@bltmp/sub/other.txt").await;
    let is_present = is_there("@bltmp/sub/other.txt").await;
    expect(
        &measurement,
        "deleteTmpFileInSubfolder",
        gone.map(|()| json!(is_present)),
    );

    let gone = service.delete_tmp_file("@bltmp/dir").await;
    let is_directory = provider
        .directory_exists("@bltmp/dir")
        .await
        .expect("the directory is looked for");
    let is_inside = is_there("@bltmp/dir/inside.txt").await;
    expect(
        &measurement,
        "deleteTmpFileDirectory",
        gone.map(|()| json!([is_directory, is_inside])),
    );

    expect(&measurement, "deleteTree", Ok(json!(files.tree("delete"))));
}
