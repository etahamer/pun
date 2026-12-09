<?php

namespace RememberedStaticCalls;

use function PHPStan\dumpType;

class Html
{
    public static int $count = 0;

    public static function to(string $character): ?string
    {
        return $character === 'a' ? '&a;' : null;
    }

    public static function first(): ?string
    {
        return null;
    }

    /** @phpstan-impure */
    public static function next(string $character): ?string
    {
        self::$count++;

        return $character === 'a' ? '&a;' : null;
    }

    public function plain(string $character): ?string
    {
        return $character === 'a' ? '&a;' : null;
    }

    public static function reset(): void
    {
        self::$count = 0;
    }

    public function inside(string $character): void
    {
        if (self::to($character) !== null) {
            dumpType(self::to($character));
            dumpType(static::to($character));
        }

        if (static::to($character) !== null) {
            dumpType(static::to($character));
        }

        if (Html::to($character) !== null) {
            dumpType(self::to($character));
        }
    }
}

final class Child extends Html
{
    public function instanceThroughParent(string $character): void
    {
        if (parent::plain($character) !== null) {
            dumpType(parent::plain($character));
        }
    }

    public function parentCall(string $character): void
    {
        if (parent::to($character) !== null) {
            dumpType(parent::to($character));
        }
    }
}

function literal(): void
{
    if (Html::to('a') !== null) {
        dumpType(Html::to('a'));
    }
}

function variable(string $character): void
{
    if (Html::to($character) !== null) {
        dumpType(Html::to($character));
    }
}

function isString(string $character): void
{
    if (is_string(Html::to($character))) {
        dumpType(Html::to($character));
    }
}

function noArguments(): void
{
    if (Html::first() !== null) {
        dumpType(Html::first());
    }
}

function falsy(string $character): void
{
    if (Html::to($character) === null) {
        return;
    }

    dumpType(Html::to($character));
}

function fullyQualified(string $character): void
{
    if (Html::to($character) !== null) {
        dumpType(\RememberedStaticCalls\Html::to($character));
    }
}

function otherArgument(string $character, string $other): void
{
    if (Html::to($character) !== null) {
        dumpType(Html::to($other));
    }
}

function reassigned(string $character): void
{
    if (Html::to($character) !== null) {
        $character = 'b';
        dumpType(Html::to($character));
    }
}

function impure(string $character): void
{
    if (Html::next($character) !== null) {
        dumpType(Html::next($character));
    }
}

function callBetween(string $character): void
{
    if (Html::to($character) !== null) {
        Html::reset();
        dumpType(Html::to($character));
    }
}

/** @param class-string<Html> $class */
function dynamicClass(string $class, string $character): void
{
    if ($class::to($character) !== null) {
        dumpType($class::to($character));
    }
}

function takes(string $form): string
{
    return $form;
}

function argument(string $character): ?string
{
    if (Html::to($character) !== null) {
        return takes(Html::to($character));
    }

    return null;
}
