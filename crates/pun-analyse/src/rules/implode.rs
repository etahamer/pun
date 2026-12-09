use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::string::{TString, TStringCasing};
use mago_codex::ttype::union::TUnion;
use mago_word::Word;

static META: ProviderMeta = ProviderMeta::new(
    "pun-implode",
    "pun",
    "PHPStan's implode() and join() return type",
);

/// PHPStan's `InitializerExprTypeResolver::CALCULATE_SCALARS_LIMIT`, the most strings a constant fold may give.
const CALCULATE_SCALARS_LIMIT: usize = 128;

/// ImplodeFunctionReturnTypeExtension: a constant array joined with a constant separator folds to its strings.
/// Otherwise the result is a `string` with the accessories every piece and the separator share: `literal-string`
/// (implode is one of the functions the is_literal RFC blesses), `lowercase-string` and `uppercase-string`, and for
/// a non-empty array `non-falsy-string` or `non-empty-string` when the pieces or the separator are.
pub(super) struct Implode;

impl Provider for Implode {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for Implode {
    fn targets() -> FunctionTarget {
        FunctionTarget::ExactMultiple(&[b"implode", b"join"])
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let (separator, array) = match invocation.get_argument(1, &[b"array"]) {
            Some(array) => (
                context
                    .get_expression_type(invocation.get_argument(0, &[b"separator"])?)?
                    .clone(),
                context.get_expression_type(array)?,
            ),
            None => {
                let array = context
                    .get_expression_type(invocation.get_argument(0, &[b"separator", b"array"])?)?;
                if !array
                    .types
                    .iter()
                    .all(|atomic| matches!(atomic, TAtomic::Array(_)))
                {
                    return None;
                }
                (
                    TUnion::from_atomic(TAtomic::Scalar(TScalar::String(TString::known_literal(
                        mago_word::word(""),
                    )))),
                    array,
                )
            }
        };
        let arrays: Vec<&TArray> = array
            .types
            .iter()
            .map(|atomic| match atomic {
                TAtomic::Array(array) => Some(array),
                _ => None,
            })
            .collect::<Option<_>>()?;
        if arrays.is_empty() {
            return None;
        }
        if let Some(folded) = fold(&arrays, &separator) {
            return Some(folded);
        }
        Some(accessories(&arrays, &separator))
    }
}

/// The strings of a constant array joined with a constant separator (`inferConstantType`), or `None` when an
/// array is unsealed, a value is not a constant scalar, or there would be more than the limit.
fn fold(arrays: &[&TArray], separator: &TUnion) -> Option<TUnion> {
    let separators: Vec<Word> = separator
        .types
        .iter()
        .map(|atomic| match atomic {
            TAtomic::Scalar(TScalar::String(string)) => string.get_known_literal_atom(),
            _ => None,
        })
        .collect::<Option<_>>()?;
    let non_empty = arrays.iter().all(|array| is_non_empty(array));
    let mut strings: Vec<Word> = Vec::new();
    for separator in &separators {
        for array in arrays {
            let items = constant_items(array)?;
            let mut partials: Vec<Vec<Word>> = vec![Vec::new()];
            for (optional, value) in items {
                let scalars = constant_strings(value)?;
                let mut next = Vec::new();
                for partial in &partials {
                    if optional {
                        next.push(partial.clone());
                    }
                    for scalar in &scalars {
                        let mut extended = partial.clone();
                        extended.push(*scalar);
                        next.push(extended);
                    }
                }
                partials = next;
                if partials.len() > CALCULATE_SCALARS_LIMIT {
                    return None;
                }
            }
            for partial in partials {
                if partial.is_empty() && non_empty {
                    continue;
                }
                let joined = partial
                    .iter()
                    .map(|piece| piece.as_bytes())
                    .collect::<Vec<_>>()
                    .join(separator.as_bytes());
                strings.push(mago_word::word(joined));
            }
        }
    }
    if strings.is_empty() {
        return None;
    }
    strings.sort_unstable();
    strings.dedup();
    Some(TUnion::from_vec(
        strings
            .into_iter()
            .map(|string| TAtomic::Scalar(TScalar::String(TString::known_literal(string))))
            .collect(),
    ))
}

/// The items of a sealed constant array, in order, each with whether it is optional.
fn constant_items(array: &TArray) -> Option<Vec<(bool, &TUnion)>> {
    match array {
        TArray::List(list) if list.element_type.is_never() => Some(
            list.known_elements
                .as_ref()
                .map(|elements| {
                    elements
                        .values()
                        .map(|(optional, value)| (*optional, value))
                        .collect()
                })
                .unwrap_or_default(),
        ),
        TArray::Keyed(keyed) if keyed.parameters.is_none() => Some(
            keyed
                .known_items
                .as_ref()
                .map(|items| {
                    items
                        .values()
                        .map(|(optional, value)| (*optional, value))
                        .collect()
                })
                .unwrap_or_default(),
        ),
        _ => None,
    }
}

/// The string each constant scalar of a value turns into, or `None` when one is not a constant scalar.
fn constant_strings(value: &TUnion) -> Option<Vec<Word>> {
    value.types.iter().map(constant_string).collect()
}

fn constant_string(atomic: &TAtomic) -> Option<Word> {
    match atomic {
        TAtomic::Scalar(TScalar::String(string)) => string.get_known_literal_atom(),
        TAtomic::Scalar(TScalar::Integer(integer)) => integer
            .get_literal_value()
            .map(|value| mago_word::word(value.to_string())),
        TAtomic::Scalar(TScalar::Bool(boolean)) if boolean.is_true() => Some(mago_word::word("1")),
        TAtomic::Scalar(TScalar::Bool(boolean)) if boolean.is_false() => Some(mago_word::word("")),
        TAtomic::Null => Some(mago_word::word("")),
        _ => None,
    }
}

/// Whether PHPStan's `isIterableAtLeastOnce()` is yes for the array.
fn is_non_empty(array: &TArray) -> bool {
    match array {
        TArray::List(list) => {
            list.non_empty
                || list
                    .known_elements
                    .as_ref()
                    .is_some_and(|elements| elements.values().any(|(optional, _)| !optional))
        }
        TArray::Keyed(keyed) => {
            keyed.non_empty
                || keyed
                    .known_items
                    .as_ref()
                    .is_some_and(|items| items.values().any(|(optional, _)| !optional))
        }
    }
}

/// The values an array may hold.
fn values(array: &TArray) -> Vec<&TUnion> {
    let mut values = Vec::new();
    match array {
        TArray::List(list) => {
            if !list.element_type.is_never() {
                values.push(list.element_type.as_ref());
            }
            if let Some(elements) = &list.known_elements {
                values.extend(elements.values().map(|(_, value)| value));
            }
        }
        TArray::Keyed(keyed) => {
            if let Some((_, value)) = &keyed.parameters {
                values.push(value.as_ref());
            }
            if let Some(items) = &keyed.known_items {
                values.extend(items.values().map(|(_, value)| value));
            }
        }
    }
    values
}

/// What PHPStan's `toString()` of a value tells about the string: (literal, non-empty, non-falsy, lowercase,
/// uppercase). A type with no string form known here tells nothing.
#[derive(Clone, Copy)]
struct Facts {
    literal: bool,
    non_empty: bool,
    truthy: bool,
    lowercase: bool,
    uppercase: bool,
}

impl Facts {
    const ALL: Facts = Facts {
        literal: true,
        non_empty: true,
        truthy: true,
        lowercase: true,
        uppercase: true,
    };
    const NONE: Facts = Facts {
        literal: false,
        non_empty: false,
        truthy: false,
        lowercase: false,
        uppercase: false,
    };

    fn and(self, other: Facts) -> Facts {
        Facts {
            literal: self.literal && other.literal,
            non_empty: self.non_empty && other.non_empty,
            truthy: self.truthy && other.truthy,
            lowercase: self.lowercase && other.lowercase,
            uppercase: self.uppercase && other.uppercase,
        }
    }

    fn of_string(string: &TString) -> Facts {
        Facts {
            literal: string.is_literal_origin(),
            non_empty: string.is_non_empty(),
            truthy: string.is_truthy(),
            lowercase: string.is_lowercase(),
            uppercase: string.is_uppercase(),
        }
    }

    fn of_atomic(atomic: &TAtomic) -> Facts {
        if let Some(constant) = constant_string(atomic) {
            return Facts::of_string(&TString::known_literal(constant));
        }
        match atomic {
            TAtomic::Scalar(TScalar::String(string)) => Facts::of_string(string),
            // `numeric-string&lowercase-string&uppercase-string`.
            TAtomic::Scalar(TScalar::Integer(_)) => Facts {
                literal: false,
                non_empty: true,
                truthy: false,
                lowercase: true,
                uppercase: true,
            },
            // `'1'|''`.
            TAtomic::Scalar(TScalar::Bool(_)) => Facts {
                literal: true,
                non_empty: false,
                truthy: false,
                lowercase: true,
                uppercase: true,
            },
            _ => Facts::NONE,
        }
    }

    fn of_union(union: &TUnion) -> Facts {
        if union.types.is_empty() {
            return Facts::NONE;
        }
        union.types.iter().fold(Facts::ALL, |facts, atomic| {
            facts.and(Facts::of_atomic(atomic))
        })
    }
}

fn accessories(arrays: &[&TArray], separator: &TUnion) -> TUnion {
    let non_empty = arrays.iter().all(|array| is_non_empty(array));
    let pieces = arrays
        .iter()
        .flat_map(|array| values(array))
        .fold(Facts::ALL, |facts, value| facts.and(Facts::of_union(value)));
    let separator = Facts::of_union(separator);
    let truthy = non_empty && (pieces.truthy || separator.truthy);
    let nonempty = non_empty && (truthy || pieces.non_empty || separator.non_empty);
    let literal = pieces.literal && separator.literal;
    let casing = match (
        pieces.lowercase && separator.lowercase,
        pieces.uppercase && separator.uppercase,
    ) {
        (true, true) => TStringCasing::Both,
        (true, false) => TStringCasing::Lowercase,
        (false, true) => TStringCasing::Uppercase,
        (false, false) => TStringCasing::Unspecified,
    };
    TUnion::from_atomic(TAtomic::Scalar(TScalar::String(if literal {
        TString::unspecified_literal_with_props(false, truthy, nonempty, false, casing)
    } else {
        TString::general_with_props(false, truthy, nonempty, false, casing)
    })))
}
