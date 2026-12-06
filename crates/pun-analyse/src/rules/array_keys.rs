use std::collections::BTreeMap;

use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::array::TArray;
use mago_codex::ttype::atomic::array::list::TList;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::{get_empty_keyed_array, get_literal_int};

static META: ProviderMeta = ProviderMeta::new(
    "pun-array-keys",
    "pun",
    "PHPStan's array_keys() of a constant array",
);

/// ArrayKeysFunctionDynamicReturnTypeExtension through ConstantArrayType::getKeysArray(): the keys of a constant
/// array are a constant list of them (`array_keys(['a' => 1, 'b' => 2])` is `array{'a', 'b'}`, an optional key an
/// optional entry), so a foreach over them unrolls. A search value or a general array keeps the other providers'
/// type.
pub(super) struct ArrayKeys;

impl Provider for ArrayKeys {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for ArrayKeys {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"array_keys")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        if invocation.get_argument(1, &[b"filter_value"]).is_some() {
            return None;
        }
        let array = context.get_expression_type(invocation.get_argument(0, &[b"array"])?)?;
        let [TAtomic::Array(array)] = array.types.as_ref() else {
            return None;
        };
        let keys: Vec<(bool, TUnion)> = match array {
            TArray::Keyed(keyed) if keyed.parameters.is_none() => keyed
                .known_items
                .as_ref()
                .map(|items| {
                    items
                        .iter()
                        .map(|(key, (optional, _))| (*optional, key.to_union()))
                        .collect()
                })
                .unwrap_or_default(),
            TArray::List(list) if list.element_type.is_never() => list
                .known_elements
                .as_ref()
                .map(|elements| {
                    elements
                        .iter()
                        .map(|(index, (optional, _))| (*optional, get_literal_int(*index as i64)))
                        .collect()
                })
                .unwrap_or_default(),
            _ => return None,
        };
        if keys.is_empty() {
            return Some(get_empty_keyed_array());
        }
        // an optional key before a set one would leave a gap in the list
        if keys.windows(2).any(|pair| pair[0].0 && !pair[1].0) {
            return None;
        }
        let elements: BTreeMap<usize, (bool, TUnion)> = keys.into_iter().enumerate().collect();
        Some(TUnion::from_atomic(TAtomic::Array(TArray::List(
            TList::from_known_elements(elements),
        ))))
    }
}
