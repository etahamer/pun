<?php

declare(strict_types=1);

namespace ImplodeReturns;

/**
 * @param literal-string $sql
 */
function raw(string $sql): void
{
}

/**
 * @param list<int> $ids
 */
function placeholders(array $ids, bool $own): void
{
    $column = $own ? 'lower(a.city)' : 'lower(b.city)';
    $in = implode(',', array_fill(0, count($ids), '?'));
    raw($column . ' in (' . $in . ')');
}

/**
 * @param list<literal-string> $literals
 * @param non-empty-list<literal-string> $nonEmptyLiterals
 * @param list<string> $strings
 * @param list<'a'|'b'> $letters
 * @param list<int> $ints
 * @param literal-string $separator
 */
function types(array $literals, array $nonEmptyLiterals, array $strings, array $letters, array $ints, string $separator, string $plain, int $count): void
{
    \PHPStan\dumpType(implode(',', $literals));
    \PHPStan\dumpType(implode(',', $nonEmptyLiterals));
    \PHPStan\dumpType(implode(',', $strings));
    \PHPStan\dumpType(implode($plain, $literals));
    \PHPStan\dumpType(implode($separator, $letters));
    \PHPStan\dumpType(implode(',', $ints));
    \PHPStan\dumpType(implode($literals));
    \PHPStan\dumpType(implode(',', array_fill(0, $count, '?')));
    \PHPStan\dumpType(join(',', $letters));
    \PHPStan\dumpType(implode(',', ['a', 'b']));
}
