//! PHPStan's `ArrayCurrentDynamicReturnTypeExtension`: `current()` of an array is its value type, without the
//! `false` an empty array gives when the array has at least one element (`count($ids) === 1`, `$ids !== []`), and
//! `false` alone when it is always empty. The stub's `V|false` ignores that the array is non-empty (#246). An argument
//! that is not only arrays keeps the stub's return type.

use mago_analyzer::plugin::context::{InvocationInfo, ProviderContext};
use mago_analyzer::plugin::provider::function::{FunctionReturnTypeProvider, FunctionTarget};
use mago_analyzer::plugin::provider::{Provider, ProviderMeta};
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::combiner::CombinerOptions;
use mago_codex::ttype::union::TUnion;
use mago_codex::ttype::{combine_union_types, get_array_parameters, get_false};

static META: ProviderMeta =
    ProviderMeta::new("pun-current", "pun", "PHPStan's current() return type");

pub(super) struct Current;

impl Provider for Current {
    fn meta() -> &'static ProviderMeta {
        &META
    }
}

impl FunctionReturnTypeProvider for Current {
    fn targets() -> FunctionTarget {
        FunctionTarget::Exact(b"current")
    }

    fn get_return_type(
        &self,
        context: &ProviderContext<'_, '_, '_>,
        invocation: &InvocationInfo<'_, '_, '_>,
    ) -> Option<TUnion> {
        let codebase = context.codebase();
        let argument = context.get_expression_type(invocation.get_argument(0, &[b"array"])?)?;
        let mut value: Option<TUnion> = None;
        let (mut always_filled, mut always_empty) = (true, true);
        for atomic in argument.types.iter() {
            let TAtomic::Array(array) = atomic else {
                return None;
            };
            always_filled &= array.get_minimum_size() > 0;
            always_empty &= array.is_empty();
            let (_, array_value) = get_array_parameters(array, codebase);
            value = Some(match value {
                Some(all) => {
                    combine_union_types(&all, &array_value, codebase, CombinerOptions::default())
                }
                None => array_value,
            });
        }
        if always_empty {
            return Some(get_false());
        }
        let value = value?;
        if always_filled {
            return Some(value);
        }
        Some(combine_union_types(
            &value,
            &get_false(),
            codebase,
            CombinerOptions::default(),
        ))
    }
}
