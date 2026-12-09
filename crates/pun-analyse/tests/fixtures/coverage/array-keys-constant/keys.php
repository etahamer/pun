<?php

declare(strict_types=1);

namespace ArrayKeysConstant;

const TYPES = ['a' => 'A', 'b' => 'B', 'c' => 'C'];

/**
 * @param array{x: int, y?: int} $optional
 * @param array<string, int> $map
 */
function types(array $optional, array $map): void
{
    \PHPStan\dumpType(array_keys(TYPES));
    \PHPStan\dumpType(array_keys([10, 20, 30]));
    \PHPStan\dumpType(array_keys(TYPES, 'A'));
    \PHPStan\dumpType(array_keys($optional));
    \PHPStan\dumpType(array_keys($map));
    \PHPStan\dumpType(array_keys([]));
}

/**
 * @return array{a: int, b: int, c: int}
 */
function positions(): array
{
    $positions = [];
    foreach (array_keys(TYPES) as $index => $type) {
        $positions[$type] = $index;
    }

    return $positions;
}
