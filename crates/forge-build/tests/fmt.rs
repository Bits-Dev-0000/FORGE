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
fn formats_all_ember_files_and_skips_broken_ones() {
    let dir = temp_dir("skip");
    let src = dir.join("src");
    fs::create_dir_all(&src).expect("create src");

    let simple = src.join("simple.emb");
    fs::write(&simple, "fn main() {\nlet x=1+2\nprint(x)\n}\n").expect("write simple");
    let composite = src.join("composite.emb");
    let composite_src = "struct Point {\n    x: Int,\n    y: Int,\n}\n\nfn main() {\n    let p = Point { x: 1, y: 2 }\n    print(p.x)\n}\n";
    fs::write(&composite, composite_src).expect("write composite");
    let broken = src.join("broken.emb");
    let broken_src = "fn main( {\n";
    fs::write(&broken, broken_src).expect("write broken");

    let (files, changed, skipped) = forge_build::format_project(&dir).expect("format project");
    assert_eq!((files, changed, skipped), (3, 1, 1));
    assert_eq!(
        fs::read_to_string(&simple).unwrap(),
        "fn main() {\n    let x = 1 + 2\n    print(x)\n}\n"
    );
    assert_eq!(fs::read_to_string(&composite).unwrap(), composite_src);
    assert_eq!(fs::read_to_string(&broken).unwrap(), broken_src);

    fs::remove_dir_all(&dir).expect("remove temp dir");
}

#[test]
fn formats_typed_code_with_var_and_return_types() {
    let dir = temp_dir("typed");
    let src = dir.join("src");
    fs::create_dir_all(&src).expect("create src");

    let typed = src.join("main.emb");
    fs::write(
        &typed,
        "fn add(a: Int, b: Int) -> Int {\nreturn a + b\n}\n\nfn fact(n: Int) -> Int {\nvar acc = 1\nvar i = 2\nwhile i <= n {\nacc = acc * i\ni = i + 1\n}\nreturn acc\n}\n\nfn main() {\nlet total: Int = add(2, 3)\nprint(total)\nprint(fact(5))\n}\n",
    )
    .expect("write typed");

    let (files, changed, skipped) = forge_build::format_project(&dir).expect("format project");
    assert_eq!((files, changed, skipped), (1, 1, 0));
    assert_eq!(
        fs::read_to_string(&typed).unwrap(),
        "fn add(a: Int, b: Int) -> Int {\n    return a + b\n}\n\nfn fact(n: Int) -> Int {\n    var acc = 1\n    var i = 2\n    while i <= n {\n        acc = acc * i\n        i = i + 1\n    }\n    return acc\n}\n\nfn main() {\n    let total: Int = add(2, 3)\n    print(total)\n    print(fact(5))\n}\n"
    );

    fs::remove_dir_all(&dir).expect("remove temp dir");
}

#[test]
fn formats_generic_and_function_types() {
    let dir = temp_dir("generic");
    let src = dir.join("src");
    fs::create_dir_all(&src).expect("create src");

    let typed = src.join("main.emb");
    fs::write(
        &typed,
        "fn apply<T>(f: fn(Int) -> Int, xs: [T], b: Box<Int>) -> Int {\nreturn f(1)\n}\n",
    )
    .expect("write generic");

    let (files, changed, skipped) = forge_build::format_project(&dir).expect("format project");
    assert_eq!((files, changed, skipped), (1, 1, 0));
    assert_eq!(
        fs::read_to_string(&typed).unwrap(),
        "fn apply<T>(f: fn(Int) -> Int, xs: [T], b: Box<Int>) -> Int {\n    return f(1)\n}\n"
    );

    fs::remove_dir_all(&dir).expect("remove temp dir");
}
