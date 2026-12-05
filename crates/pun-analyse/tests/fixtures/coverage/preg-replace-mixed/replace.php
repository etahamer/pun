<?php

declare(strict_types=1);

namespace PregReplaceMixed;

/**
 * @param array<string, mixed> $valid
 */
function query(array $valid): string
{
    return trim((string) preg_replace('/\s+/u', ' ', $valid['query']));
}

/**
 * @param array<string, mixed> $message
 */
function path(array $message): string
{
    return '$.' . preg_replace(['/^items/', '/^discount_code$/'], ['line_items', 'discounts.codes'], $message['path']);
}

function types(mixed $mixed, string $string, ?string $nullable): void
{
    \PHPStan\dumpType(preg_replace('/a/', 'b', $mixed));
    \PHPStan\dumpType(preg_replace(['/a/'], ['b'], $mixed));
    \PHPStan\dumpType(preg_replace_callback('/a/', fn (array $m): string => 'b', $mixed));
    \PHPStan\dumpType(preg_replace('/a/', 'b', $string));
    \PHPStan\dumpType(preg_replace('/a/', 'b', $nullable));
}
