use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

// A template inferred from an empty array (`new Box()` with an optional `iterable<TValue> $items = []`, like
// Laravel's `new Collection`) is PHPStan's explicit never, since ConstantArrayType's iterable key and value types
// are `new NeverType(true)`. Passing `[3 => new Box()]` to a template parameter (`array_values()`, a `@template`
// function) is no unresolvable type (#317), while `value-of<T>` of a scalar or of `[]` still is. A user function
// returning that template ends the statement; `array_rand([])`, `max([])` and `array_reduce([], ...)`, generic only in
// Mago's prelude, do not. PHPStan 2.3.5's errors on boxes.php at level 5.
#[test]
fn a_template_inferred_from_an_empty_array_is_resolvable() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/empty-generic-arguments");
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
    let mut project = Project::new(vec![root.join("boxes.php")], Vec::new());
    project.level = 5;
    let got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    assert_eq!(got, want);
}
