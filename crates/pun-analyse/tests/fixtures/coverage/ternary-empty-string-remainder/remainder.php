<?php

declare(strict_types=1);

namespace TernaryEmptyStringRemainder;

/** @param array{name: string}|false $s */
function a(array|false $s): void
{
    $n = is_array($s) ? 'x' : '';
    if ($n === '') {
        return;
    }
    \PHPStan\dumpType($s);
}

/** @param array{name: string}|false $s */
function b(array|false $s): void
{
    $n = is_array($s) ? $s['name'] : '';
    if ($n === '') {
        return;
    }
    \PHPStan\dumpType($s);
}

/** @param array{name: string}|false $s */
function c(array|false $s): void
{
    $n = is_array($s) ? $s['name'] : null;
    if ($n === null) {
        return;
    }
    \PHPStan\dumpType($s);
}

/**
 * @param array{name: string}|false $s
 */
function d(array|false $s): void
{
    $n = is_array($s) ? $s['name'] : '';
    if ($n !== '') {
        \PHPStan\dumpType($s);
        \PHPStan\dumpType($n);
    }
}
