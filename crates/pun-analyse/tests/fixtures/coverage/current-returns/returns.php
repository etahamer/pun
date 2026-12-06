<?php

declare(strict_types=1);

namespace CurrentReturns;

function report(?int $id): void
{
}

/** @param array<int, int|string> $ids */
function reportSingle(array $ids): void
{
    $ids = array_map('intval', $ids);
    report(count($ids) === 1 ? current($ids) : null);
}

/**
 * @param list<int> $ids
 * @param array{a: int, b?: string} $shape
 * @param array{a?: int} $optional
 * @param array{x: int}|array{y: string} $shapes
 * @param list<int>|non-empty-list<string> $lists
 */
function types(array $ids, array $shape, array $optional, array $shapes, array $lists, object $object): void
{
    \PHPStan\dumpType(current($ids));
    if (count($ids) > 0) {
        \PHPStan\dumpType(current($ids));
    }
    if ($ids !== []) {
        \PHPStan\dumpType(current($ids));
    }
    \PHPStan\dumpType(current([]));
    \PHPStan\dumpType(current([1, 'a', 2.5]));
    \PHPStan\dumpType(current($shape));
    \PHPStan\dumpType(current($optional));
    \PHPStan\dumpType(current($shapes));
    \PHPStan\dumpType(current($lists));
    \PHPStan\dumpType(current($object));
    $maybe = rand(0, 1) === 1 ? [] : [1];
    \PHPStan\dumpType(current($maybe));
}
