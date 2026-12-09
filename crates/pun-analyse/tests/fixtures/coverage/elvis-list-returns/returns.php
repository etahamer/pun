<?php

declare(strict_types=1);

namespace ElvisListReturns;

/**
 * @return list<array<string, mixed>>
 */
function txtRecords(string $host): array
{
    return @dns_get_record($host, DNS_TXT) ?: [];
}

/**
 * @param list<int>|false $listOrFalse
 * @param non-empty-list<int>|false $nonEmptyOrFalse
 */
function types(array|false $listOrFalse, array|false $nonEmptyOrFalse, string $host): void
{
    \PHPStan\dumpType($listOrFalse ?: []);
    \PHPStan\dumpType($nonEmptyOrFalse ?: []);
    \PHPStan\dumpType(dns_get_record($host, DNS_TXT) ?: []);
    \PHPStan\dumpType(@dns_get_record($host, DNS_TXT) ?: []);
    \PHPStan\dumpType(dns_get_record($host, DNS_TXT));
    \PHPStan\dumpType($listOrFalse ?: null);
}
