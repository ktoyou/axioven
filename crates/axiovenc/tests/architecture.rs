use axiovenc::{Sources, check};
use serde_json::{Value, json};

const POLICY: &str = "architecture Quotes
    layer Contracts
        modules quotes.api
        dependencies none
        effects none
    layer Service
        modules quotes.service
        dependencies Contracts
        effects none
    layer Entry
        modules app
        dependencies Service, Contracts
        effects Console.Write
    composition root app
        bind quotes.api.Quote to quotes.service";
const API: &str = "module quotes.api
pub spec fn Quote(n:Int)->Int{ensures result==n/10;}";
const PROVIDER: &str = "module quotes.service
import quotes.api.Quote
implement Quote(n:Int)->Int{return n/10;}";
const MAIN: &str = "module app
fn main()->Unit effects [Console.Write]{print(8);}";

fn project(policy: &str, api: &str, provider: &str, main: &str) -> Sources {
    let mut s = Sources::default();
    for (name, text) in [
        ("rules.spec.axv", policy),
        ("contract.spec.axv", api),
        ("provider.axv", provider),
        ("app.axv", main),
    ] {
        s.add(name.into(), text.into());
    }
    s
}
fn reject(s: &Sources, code: &str) -> Value {
    let e = check(s).unwrap_err().json(s);
    assert_eq!(e["code"], code, "{e}");
    if code.starts_with("E26") {
        assert_eq!(e["phase"], "architecture");
    }
    e
}

#[test]
fn composition_does_not_reverse_contract_imports() {
    let main = "module app
import quotes.api.Quote
fn main()->Unit effects [Console.Write]{print(Quote(80));}";
    let s = project(POLICY, API, PROVIDER, main);
    let p = check(&s).unwrap();
    let mut out = vec![];
    p.run(&mut out).unwrap();
    assert_eq!(out, b"8\n");
    let r = p.verification(&s);
    let a = &r["architecture"];
    assert_eq!(a["status"], "StaticChecked");
    assert_eq!(a["compositionRoot"], "app");
    assert_eq!(a["modules"]["quotes.service"], "Service");
    let edges = a["edges"].as_array().unwrap();
    assert_eq!(edges.len(), 3);
    assert!(!edges.iter().any(|e| e["from"] == "quotes.api"));
    assert_eq!(a["bindings"][0]["operation"], "quotes.api.Quote");
    assert_eq!(a["bindings"][0]["implementation"]["file"], "provider.axv");
    assert_eq!(r["missingProofs"], 1);
    let legacy = project("", API, PROVIDER, main);
    let before = check(&legacy).unwrap().verification(&legacy);
    assert!(before.get("architecture").is_none());
    assert_eq!(r["requirements"], before["requirements"]);
}

#[test]
fn dependencies_cover_the_whole_path_and_report_the_rule() {
    for (deps, path, edge, file) in [
        (
            "Contracts",
            json!(["app", "quotes.service"]),
            "composition",
            "rules.spec.axv",
        ),
        (
            "Service",
            json!(["app", "quotes.service", "quotes.api"]),
            "import",
            "provider.axv",
        ),
    ] {
        let s = project(
            &POLICY.replace("Service, Contracts", deps),
            API,
            PROVIDER,
            MAIN,
        );
        let e = reject(&s, "E2602");
        assert_eq!(e["details"]["path"], path);
        assert_eq!(e["details"]["transitive"], deps == "Service");
        assert_eq!(e["details"]["edgeKind"], edge);
        assert_eq!(e["location"]["file"], file);
        assert_eq!(e["related"][0]["line"], 12);
        assert_eq!(e["related"][0]["file"], "rules.spec.axv");
    }
}

#[test]
fn even_unused_imports_in_another_file_count_and_shortest_paths_win() {
    let rules = POLICY.replace("Service, Contracts", "Service");
    let mut s = project(&rules, API, PROVIDER, MAIN);
    s.add(
        "unused.axv".into(),
        "module app\nimport quotes.api.Quote".into(),
    );
    let e = reject(&s, "E2602");
    assert_eq!(e["location"]["file"], "unused.axv");
    assert_eq!(e["details"]["path"], json!(["app", "quotes.api"]));
    let mut s = project(&rules, API, PROVIDER, MAIN);
    s.add(
        "unused.axv".into(),
        "module app\nimport quotes.api.Quote".into(),
    );
    assert_eq!(e, reject(&s, "E2602"));
}

#[test]
fn libraries_can_omit_the_root_and_paths_cross_same_layer_edges() {
    let policy = "architecture Tools
    layer Entry
        modules app
        dependencies Middle
        effects none
    layer Middle
        modules b, c
        dependencies Hidden
        effects none
    layer Hidden
        modules hidden
        dependencies none
        effects none";
    let build = |rules: &str| {
        let mut s = project(
            rules,
            "",
            "module b\nimport c.C\npub fn B()->Unit{}",
            "module app\nimport b.B",
        );
        s.add(
            "c.axv".into(),
            "module c\nimport hidden.H\npub fn C()->Unit{}".into(),
        );
        s.add("h.axv".into(), "module hidden\npub fn H()->Unit{}".into());
        s
    };
    let e = reject(&build(policy), "E2602");
    assert_eq!(e["details"]["path"], json!(["app", "b", "c", "hidden"]));
    let s = build(&policy.replace("dependencies Middle", "dependencies Middle, Hidden"));
    let a = check(&s).unwrap().architecture(&s).unwrap();
    assert!(a["compositionRoot"].is_null());
    assert_eq!(a["edges"].as_array().unwrap().len(), 3);
}

#[test]
fn reject_ambiguous_stale_or_malformed_policy() {
    for (from, to) in [
        ("modules app", "modules app, app"),
        ("modules app", "modules app, quotes.api"),
        ("modules app", "modules app, missing"),
        ("modules app", "modules app,"),
        ("modules app", "modules"),
        ("layer Entry", "layer Service"),
        ("effects Console.Write", "effects Network.Send"),
        (
            "effects Console.Write",
            "effects none\n        effects Console.Write",
        ),
        ("effects Console.Write", ""),
        ("dependencies Service, Contracts", "dependencies Unknown"),
        ("dependencies Service, Contracts", "dependencies Entry"),
        (
            "dependencies Service, Contracts",
            "dependencies Contracts, Contracts",
        ),
        (
            "composition root app",
            "composition root app\n    composition root app",
        ),
        ("bind quotes.api.Quote", "bind Quote"),
        (
            "to quotes.service",
            "to quotes.service\n        bind quotes.api.Quote to app",
        ),
        ("modules app", "modules \"app\""),
    ] {
        reject(
            &project(&POLICY.replace(from, to), API, PROVIDER, MAIN),
            "E2601",
        );
    }
    for file in ["extra.spec.axv", "extra.axv"] {
        let mut s = project(POLICY, API, PROVIDER, MAIN);
        s.add(file.into(), POLICY.into());
        assert_eq!(reject(&s, "E2601")["location"]["file"], file);
    }
    for text in ["module extra\nfn f()->Unit{}", "fn f()->Unit{}"] {
        let mut s = project(POLICY, API, PROVIDER, MAIN);
        s.add("extra.axv".into(), text.into());
        assert_eq!(reject(&s, "E2601")["location"]["file"], "extra.axv");
    }
}

#[test]
fn a_root_must_name_each_actual_provider_and_host_main() {
    for policy in [
        POLICY.replace("to quotes.service", "to app"),
        POLICY.replace("composition root app", "composition root missing"),
        POLICY.replace("composition root app", "composition root quotes.service"),
        POLICY
            .split("    composition root")
            .next()
            .unwrap()
            .to_string(),
        POLICY.split("        bind").next().unwrap().to_string(),
        format!("{POLICY}\n        bind quotes.api.Other to quotes.service"),
    ] {
        let e = reject(&project(&policy, API, PROVIDER, MAIN), "E2604");
        assert_eq!(e["related"][0]["file"], "rules.spec.axv");
    }
    let main = format!("{MAIN}\npub fn helper()->Unit{{}}");
    let provider = PROVIDER.replace("import quotes.api", "import app.helper\nimport quotes.api");
    reject(&project(POLICY, API, &provider, &main), "E2604");
    let rules = POLICY.replace("to quotes.service", "to app");
    let main = format!(
        "{}\n{}",
        PROVIDER.replace("quotes.service", "app"),
        MAIN.lines().nth(1).unwrap()
    );
    let s = project(&rules, API, "module quotes.service", &main);
    let a = check(&s).unwrap().architecture(&s).unwrap();
    assert_eq!(a["edges"].as_array().unwrap().len(), 1);
}

#[test]
fn effect_ceilings_cover_contracts_providers_and_unused_permissions() {
    let s = project(
        &POLICY.replace("effects Console.Write", "effects none"),
        API,
        PROVIDER,
        MAIN,
    );
    let e = reject(&s, "E2603");
    assert_eq!(e["details"]["module"], "app");
    assert_eq!(e["details"]["inherited"], false);
    let api = API.replace('}', "effects [Console.Write];}");
    let e = reject(&project(POLICY, &api, PROVIDER, MAIN), "E2603");
    assert_eq!(e["location"]["file"], "contract.spec.axv");
    let rules = POLICY.replacen("effects none", "effects Console.Write", 1);
    let e = reject(&project(&rules, &api, PROVIDER, MAIN), "E2603");
    assert_eq!(e["location"]["file"], "provider.axv");
    assert_eq!(e["details"]["inherited"], true);
    let allowed = rules.replace("effects none", "effects Console.Write");
    check(&project(&allowed, &api, PROVIDER, MAIN)).unwrap();
    let pure = "module app\nimport quotes.api.Quote\nfn main()->Unit{Quote(10);}";
    reject(&project(&allowed, &api, PROVIDER, pure), "E3001");
    reject(
        &project(
            POLICY,
            API,
            PROVIDER,
            &MAIN.replace(" effects [Console.Write]", ""),
        ),
        "E3001",
    );
}

#[test]
fn module_visibility_and_cycles_still_apply() {
    reject(
        &project(POLICY, &API.replace("pub ", ""), PROVIDER, MAIN),
        "E2302",
    );
    let api = API.replace("pub spec", "import quotes.service.extra\npub spec");
    let provider = format!("{PROVIDER}\npub fn extra()->Unit{{}}");
    reject(&project(POLICY, &api, &provider, MAIN), "E2303");
}
