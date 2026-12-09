<?php

declare(strict_types=1);

namespace TemplateShapeBounds;

/**
 * @template TBreak of array{min_qty: int|float}
 * @param list<TBreak> $breaks
 * @return list<TBreak>
 */
function withinReach(array $breaks): array
{
    return $breaks;
}

/**
 * @template TRow of array{id: int}
 * @param TRow $row
 * @return TRow
 */
function same(array $row): array
{
    return $row;
}

/**
 * @param list<array{min_qty: int, price: int, label?: string}> $breaks
 * @return list<array{price: int, label: string|null}>
 */
function cards(array $breaks): array
{
    $breaks = withinReach($breaks);

    return array_map(fn (array $break): array => ['price' => $break['price'], 'label' => $break['label'] ?? null], $breaks);
}

/**
 * @param list<array{min_qty: int, price: int, label?: string}> $breaks
 * @param array{id: int, name: string} $named
 */
function types(array $breaks, array $named): void
{
    \PHPStan\dumpType(withinReach($breaks));
    \PHPStan\dumpType(same(['id' => 1, 'name' => 'x']));
    \PHPStan\dumpType(same($named));
    \PHPStan\dumpType(same(['id' => 1]));
    \PHPStan\dumpType(same(['name' => 'x']));
    \PHPStan\dumpType(same(['id' => 'x']));
}
