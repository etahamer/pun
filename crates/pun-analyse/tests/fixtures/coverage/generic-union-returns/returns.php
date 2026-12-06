<?php

declare(strict_types=1);

namespace GenericUnionReturns;

/** @template T */
final class Box
{
    /** @param T $value */
    public function __construct(public mixed $value) {}
}

final class A {}
final class B {}

/** @param Box<A>|Box<B> $x */
function p(Box $x): void
{
    \PHPStan\dumpType($x);
}

/** @return Box<A>|Box<B> */
function r(bool $f): Box
{
    \PHPStan\dumpType($f ? new Box(new A()) : new Box(new B()));
    return $f ? new Box(new A()) : new Box(new B());
}

/** @return Box<A>|Box<B> */
function r2(bool $f): Box
{
    if ($f) {
        return new Box(new A());
    }
    return new Box(new B());
}

function caller(): void
{
    \PHPStan\dumpType(r(true));
}

/** @return Box<A>|Box<B>|null */
function rn(bool $f): ?Box
{
    return $f ? new Box(new A()) : null;
}

/** @return Box<A>|Box<B> */
function rnoNative(bool $f)
{
    return $f ? new Box(new A()) : new Box(new B());
}

/** @return Box<A>|Box<B> */
function matched(string $type): Box
{
    return match ($type) {
        'a' => new Box(new A()),
        default => new Box(new B()),
    };
}

/**
 * @return Box<A>|Box<B>
 */
function closures(): Box
{
    $make = function (bool $f): Box {
        return $f ? new Box(new A()) : new Box(new B());
    };

    return $make(true);
}

final class Factory
{
    /** @return Box<A>|Box<B> */
    public function make(bool $f): Box
    {
        return $f ? new Box(new A()) : new Box(new B());
    }
}
