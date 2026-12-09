use std::path::Path;

use pun_analyse::{Project, run};
use serde_json::Value;

// A check on a `Name::method()`, `self::`, `static::` or `parent::` call (of an instance method too) narrows the same
// call later, as TypeSpecifier::callIsNotPure() remembers a StaticCall like a MethodCall: by the class as written
// (`self::` is not `Html::`), the method and its arguments, unless the method is `@phpstan-impure` or an argument is
// written. A call on a class-string variable is not remembered. PHPStan 2.3.5's errors on calls.php at level 8
#[test]
fn a_static_call_keeps_its_narrowed_type_until_an_argument_changes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/remembered-static-calls");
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
    assert_eq!(want.len(), 17);
    let mut project = Project::new(vec![root.join("calls.php")], Vec::new());
    project.level = 8;
    let got: Vec<_> = (run(&project).unwrap().into_iter())
        .map(|e| (e.line, e.identifier, e.message))
        .collect();
    assert_eq!(got, want);
}
