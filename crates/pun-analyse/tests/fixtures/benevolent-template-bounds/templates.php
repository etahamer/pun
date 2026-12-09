<?php

namespace BenevolentTemplateBounds;

use function PHPStan\dumpType;

/**
 * @template T
 * @param T $value
 * @param T ...$values
 * @return T
 */
function pick(mixed $value, mixed ...$values): mixed
{
    return $value;
}

/**
 * @template T
 * @param T $value
 * @param T $other
 * @return T
 */
function two(mixed $value, mixed $other): mixed
{
    return $value;
}

function takesInt(int $value): void
{
}

function inferred(mixed $a, mixed $b, int $i, float $f, int|string $key): void
{
    dumpType(pick($a + $b));
    dumpType(pick($a + $b, $a + $b));
    dumpType(pick($i, $a + $b));
    dumpType(two(0, $a + $b));
    dumpType(two($a + $b, 0));
    dumpType(pick($i, $key));
    dumpType(max(0, $a + $b));
    dumpType(min($i, $a + $b));
    dumpType(max(0, $a + $b, 1));
    dumpType(max($f, $a - 1));
}

function passed(mixed $a, mixed $b, int $i, int|string $key): void
{
    takesInt(max(0, $a + $b));
    takesInt(min($i, $a - 1));
    takesInt(pick($i, $a + $b));
    takesInt(pick($i, $key));
}

/** @param list<list<mixed>> $areas */
function columns(array $areas): int
{
    $first = 0;

    foreach ($areas[0] ?? [] as $area) {
        $first = max($first, $area->column + $area->columns);
    }

    return $first;
}
