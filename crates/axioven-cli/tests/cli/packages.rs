use super::Project;
use std::fs;

fn library(p: &Project, name: &str, deps: &str, body: &str) {
    fs::create_dir_all(p.0.join(format!("bank/libs/{name}/src"))).unwrap();
    p.write(
        &format!("libs/{name}/axioven.toml"),
        format!("[package]\nname=\"{name}\"\n{deps}"),
    );
    p.write(&format!("libs/{name}/src/lib.axv"), body);
}

#[test]
fn shared_dependency_and_direct_import_authority() {
    let p = Project::new("pkg");
    let root = "[package]\nname = \"bank\" # retained\n\n[metadata]\nnote = \"untouched\"\n";
    p.write("axioven.toml", root);
    let common = "module base\npub fn n()->Int{return 40;}\nfn hidden()->Int{return 0;}";
    library(&p, "base", "", common);
    for name in ["debit", "credit"] {
        library(
            &p,
            name,
            "[dependencies]\nbase=\"../base\"\n",
            &format!("module {name}\nimport base.n\npub fn {name}()->Int{{return n();}}"),
        );
        p.command(&["package", "add", &format!("libs/{name}")], true);
    }
    let report = p.json(&["package", "list", "--format", "json"], true);
    assert_eq!(report["packages"].as_array().unwrap().len(), 4);
    assert_eq!(
        report["packages"][0]["dependencies"],
        serde_json::json!(["credit", "debit"])
    );
    let manifest = || fs::read_to_string(p.0.join("bank/axioven.toml")).unwrap();
    assert!(manifest().contains(root));
    let main = "module app\nimport debit.debit\nimport credit.credit\nfn main()->Unit effects [Console.Write]{print(debit()+credit());}";
    p.write("src/main.axv", main);
    assert_eq!(p.command(&["run"], true).stdout, b"80\n");
    p.command(&["fmt"], true);
    assert_eq!(
        fs::read_to_string(p.0.join("bank/libs/base/src/lib.axv")).unwrap(),
        common
    );
    p.write(
        "src/main.axv",
        main.replace("import debit.debit", "import base.n\nimport debit.debit"),
    );
    let e = p.json(&["check", "--format", "json"], false);
    assert_eq!(e["code"], "E6202");
    assert_eq!(e["location"]["line"], 2);
    p.command(&["package", "add", "libs/base"], true);
    p.command(&["check"], true);
    p.write(
        "src/main.axv",
        "module app\nimport base.hidden\nfn main()->Unit{hidden();}",
    );
    assert_eq!(
        p.json(&["check", "--format", "json"], false)["code"],
        "E2302"
    );
    p.command(&["package", "remove", "base"], true);
    assert!(p.0.join("bank/libs/base/src/lib.axv").is_file());
    p.write("src/main.axv", main);
    assert_eq!(p.command(&["run", "--engine", "ir"], true).stdout, b"80\n");
}

#[test]
fn invalid_manifests_and_edits_do_not_publish() {
    let p = Project::new("packages-invalid");
    let path = p.0.join("bank/axioven.toml");
    let original = fs::read(&path).unwrap();
    library(
        &p,
        "left",
        "[dependencies]\nright=\"../right\"",
        "module left",
    );
    library(
        &p,
        "right",
        "[dependencies]\nleft=\"../left\"",
        "module right",
    );
    for dir in [
        "libs/left",
        "../outside",
        "missing",
        "/absolute",
        "src",
        "specs",
    ] {
        let e = p.json(&["package", "add", dir, "--format", "json"], false);
        assert_eq!(e["code"], "E6201");
        if dir == "libs/left" {
            assert!(e["message"].as_str().unwrap().contains("cycle"));
        }
        assert_eq!(fs::read(&path).unwrap(), original);
    }
    for text in [
        "[package",
        "[package]\nname=0",
        "[package]\nname='bank'\n[dependencies]\nbad='libs/left'",
        "[package]\nname='bank'\n[dependencies]\nleft=4",
    ] {
        p.write("axioven.toml", text);
        assert_eq!(
            p.json(&["check", "--format", "json"], false)["code"],
            "E6201"
        );
    }
    p.write("axioven.toml", "");
    p.command(&["check"], true);
}

#[test]
fn dependency_cannot_take_over_application() {
    let p = Project::new("package-ownership");
    library(
        &p,
        "util",
        "",
        "module util\npub fn helper()->Int{return 1;}",
    );
    p.command(&["package", "add", "libs/util"], true);
    p.write("src/main.axv", "module app\nfn main()->Unit{}");
    for body in [
        "fn helper()->Int{return 1;}",
        "module app\npub fn other()->Unit{}",
        "module util\nfn main()->Unit{}",
    ] {
        p.write("libs/util/src/lib.axv", body);
        let e = p.json(&["check", "--format", "json"], false);
        assert_eq!(e["code"], "E6202", "{e}");
        assert_eq!(e["location"]["file"], "libs/util/src/lib.axv");
    }
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink("libs/util", p.0.join("bank/link")).unwrap();
        let e = p.json(&["package", "add", "link", "--format", "json"], false);
        assert!(
            e["message"]
                .as_str()
                .unwrap()
                .contains("Linked package path")
        );
    }
}
