<?php

namespace EmptyGenericArguments;

/**
 * Like Laravel's Collection: TValue is inferred from the optional iterable argument.
 *
 * @template TValue
 */
final class Box
{
    /** @param iterable<TValue> $items */
    public function __construct(public iterable $items = []) {}
}

/** @template TValue */
final class ArrayBox
{
    /** @param array<TValue> $items */
    public function __construct(public array $items = []) {}
}

/**
 * @template T
 *
 * @param  array<T>  $values
 * @return list<T>
 */
function values(array $values): array
{
    return array_values($values);
}

/** @param array<Box<int>> $boxes */
function takesBoxes(array $boxes): void {}

final class Values
{
    /**
     * @template T
     *
     * @param  T  $p
     * @param  value-of<T>  $v
     */
    public function valueOf($p, $v): void {}
}

/** @param array<int, Box<never>> $explicit */
function run(Values $values, array $explicit): void
{
    $boxes = [3 => new Box()];
    \PHPStan\dumpType($boxes);
    $a = array_values($boxes);
    $b = values($boxes);
    takesBoxes($boxes);
    $c = count($boxes);
    $d = array_values([3 => new Box([])]);
    $e = array_values([3 => new ArrayBox()]);
    $f = values([3 => new ArrayBox([])]);
    $g = array_values([3 => new Box([1])]);
    $h = array_values($explicit);
    $i = values([]);
    \PHPStan\dumpType(new ArrayBox());
    $values->valueOf(0, 0);
    $values->valueOf('', 0);
    $values->valueOf([], 0);
    $values->valueOf([1], 0);
}

/**
 * @template K of array-key
 *
 * @param  array<K, mixed>  $array
 * @return K
 */
function firstKey(array $array)
{
    throw new \RuntimeException();
}

function userTemplateFromEmptyArray(): void
{
    firstKey([]);
    \PHPStan\dumpType('unreachable');
}

function builtinTemplateFromEmptyArray(): void
{
    $key = array_rand([]);
    $max = max([]);
    $sum = array_reduce([], fn ($carry, $value) => $value);
    \PHPStan\dumpType('reachable');
}
