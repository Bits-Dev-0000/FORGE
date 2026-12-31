use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "forge-fmt-test-{label}-{}-{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn formats_subset_files_and_skips_others() {
    let dir = temp_dir("skip");
    let src = dir.join("src");
    fs::create_dir_all(&src).expect("create src");

    let simple = src.join("simple.emb");
    fs::write(&simple, "fn main() {\nlet x=1+2\nprint(x)\n}\n").expect("write simple");
    let composite = src.join("composite.emb");
    let composite_src = "struct Point {\n    x: Int,\n    y: Int,\n}\n\nfn main() {\n    let p = Point { x: 1, y: 2 }\n    print(p.x)\n}\n";
    fs::write(&composite, composite_src).expect("write composite");

    let (files, changed, skipped) = forge_build::format_project(&dir).expect("format project");
    assert_eq!((files, changed, skipped), (2, 1, 1));
    assert_eq!(
        fs::read_to_string(&simple).unwrap(),
        "fn main() {\n    let x = 1 + 2;\n    print(x);\n}\n"
    );
    assert_eq!(fs::read_to_string(&composite).unwrap(), composite_src);

    fs::remove_dir_all(&dir).expect("remove temp dir");
}
