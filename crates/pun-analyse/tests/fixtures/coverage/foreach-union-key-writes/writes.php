<?php

declare(strict_types=1);

namespace ForeachUnionKeyWrites;

/**
 * @param list<'a'|'b'> $keys
 * @return array<string, int>
 */
function counts(array $keys): array
{
    $values = [];
    foreach ($keys as $key) {
        $values[$key] = 1;
    }
    \PHPStan\dumpType($values);

    return $values;
}

/**
 * @param list<'a'|'b'> $keys
 */
function after(array $keys): int
{
    $values = [];
    foreach ($keys as $key) {
        $values[$key] = 1;
        \PHPStan\dumpType($values);
    }

    return $values['a'] ?? 0;
}

const FIELDS = ['k0', 'k1', 'k2', 'k3', 'k4', 'k5', 'k6', 'k7', 'k8', 'k9', 'k10', 'k11', 'k12', 'k13', 'k14', 'k15', 'k16'];

/**
 * @param array<string, mixed> $input
 */
function fields(array $input): string
{
    $values = [];
    foreach (FIELDS as $field) {
        $values[$field] = is_scalar($input[$field] ?? null) ? (string) $input[$field] : '';
    }

    return strtoupper($values['k0'] ?? '');
}

/**
 * @param list<array{id: int}> $rows
 */
function byId(array $rows): int
{
    $index = [];
    foreach ($rows as $row) {
        $index[$row['id']] = $row;
    }

    return count($index);
}

/**
 * @param array<string, mixed> $query
 * @param list<string> $categories
 */
function selected(array $query, array $categories): ?string
{
    $selected = [];
    foreach (['category' => $categories, 'plan' => ['start', 'grow']] as $param => $allowed) {
        $value = $query[$param] ?? null;
        $selected[$param] = is_string($value) && in_array($value, $allowed, true) ? $value : null;
    }

    return $selected['category'] ?? $selected['plan'];
}
