# Mago PHPDoc syntax 1.65.0: maintained patch

## Source

The library source and normalized manifest come from the published `mago-phpdoc-syntax` 1.65.0
package (checksum `c4ed211c2edef6042cfa0c0b825ac69861ec6a796717df6698170a8b85696a13`). Its
`.cargo_vcs_info.json` identifies upstream revision
[`0504138c`](https://github.com/carthage-software/mago/tree/0504138c2116643a55699cf8ab1d5bcb14686880/crates/phpdoc-syntax).
Both license files come from that revision. Registry bookkeeping, the package lockfile, and
external tests are omitted, along with their manifest targets. The `indoc` development dependency
remains because the upstream lexer unit tests use it. Sibling Mago dependencies stay pinned to
`=1.65.0`. The root manifest patches this crate and excludes it from Pun's workspace members.

## Superseded by upstream 1.62.0

- "Quoted shape-key source tokens": upstream's `ShapeKey::String::raw` holds the quoted token, or the value itself
  for a bare key. mago-codex's `ttype/builder.rs` tells them apart by the leading quote.

## Mago 1.61.0 changes rejected for PHPStan parity

- `parser/internal/type/keyword.rs`: upstream 1.61 reads `decimal-int-string` as the `numeric-string` keyword and
  `non-decimal-int-string` as the `string` keyword. PHPStan keeps both as their own accessories
  (`AccessoryDecimalIntegerStringType` and its inverse), so `@param decimal-int-string $s` dumps as
  `decimal-int-string`, not `numeric-string`. The two lookups are removed, as in 1.57.0. The names stay type
  references, and codex's `builder.rs` builds `TString::decimal_integer()` from them (see codex PATCHES.md
  "Decimal-integer string accessories"). `tests/decimal_string_producers.rs` and `tests/refined_isset_keys.rs` check
  this, as does the `levels` case `NonexistentOffsetInArrayDimFetchRuleTest::testUnsealedArrayShapes`.

## A by-reference callable parameter without a name

`parser/internal/type/composite.rs`: an `&` followed by `=`, `,` or `)` ends the type as a by-reference marker, as one
followed by a variable or `...` already did, instead of starting an intersection. PHPStan's lexer reads `&` as
`TOKEN_REFERENCE` before any of these (`&(?=\s*+(?:[.,=)]|\$))`), so `\Closure(string, ?array<string, mixed>&=): bool`
takes its second argument by reference. The intersection failed to parse, the closure type took no argument by
reference, and a method that passed its own by-ref parameter on to it was reported as never assigning it
(shipfastlabs/pun#265). `crates/pun-analyse/tests/closure_by_ref_parameters.rs` covers it against PHPStan 2.3.5.
