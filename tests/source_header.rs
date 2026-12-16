/*
 * chrono-push
 * source_header.rs
 *
 * Created by Kimiharu Miyakoshi on 2026/12/16.
 * Copyright © 2003-2026 Chronosystem Co., Ltd. All Rights Reserved.
 */

//! Every Rust file starts with the same header (project convention).

use std::fs;
use std::path::{Path, PathBuf};

fn rust_files(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("the directory is readable") {
        let path = entry.expect("the entry is readable").path();
        if path.is_dir() {
            rust_files(&path, found);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            found.push(path);
        }
    }
}

#[test]
fn every_rust_file_has_the_signature_header() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    for dir in ["src", "tests", "examples"] {
        rust_files(&root.join(dir), &mut files);
    }
    assert!(files.len() > 10, "found only {} files", files.len());
    let mut wrong = Vec::new();
    for file in files {
        let text = fs::read_to_string(&file).expect("the file is readable");
        let name = file
            .file_name()
            .and_then(|name| name.to_str())
            .expect("the name is text");
        let expected = format!(
            "/*\n * chrono-push\n * {name}\n *\n * Created by Kimiharu Miyakoshi on 2026/12/16.\n * Copyright \u{a9} 2003-2026 Chronosystem Co., Ltd. All Rights Reserved.\n */\n"
        );
        if !text.starts_with(&expected) {
            wrong.push(file.display().to_string());
        }
    }
    assert!(wrong.is_empty(), "wrong header: {wrong:?}");
}
