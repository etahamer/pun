use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

// A template takes the received type itself (TemplateTypeTrait::inferTemplateTypes()), so a benevolent union passed
// whole stays benevolent in the return: `max(0, $a + $b)` is `(array|float|int)` and passes to an `int` parameter,
// while a plain `int|string` doesn't. PHPStan 2.3.5's errors on templates.php at level 8
#[test]
fn a_template_bound_by_a_benevolent_union_stays_benevolent() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/benevolent-template-bounds");
    let oracle: Value =
        serde_json::from_slice(&std::fs::read(root.join("expected-phpstan.json")).unwrap())
            .unwrap();
    let want: Vec<_> = (oracle["errors"].as_array().unwrap().iter())
        .map(|e| {
            (
                e["line"].as_i64().unwrap(),
                e["identifier"].as_str().unwrap().to_owned(),
                e["message"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    assert_eq!(want.len(), 11);
    let mut project = Project::new(vec![root.join("templates.php")], Vec::new());
    project.level = 8;
    let got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    assert_eq!(got, want);
}
