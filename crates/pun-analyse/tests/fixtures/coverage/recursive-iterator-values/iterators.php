<?php

declare(strict_types=1);

namespace RecursiveIteratorValues;

/** @return list<string> */
function phpFiles(string $path): array
{
    $files = [];

    foreach (new \RecursiveIteratorIterator(new \RecursiveDirectoryIterator($path, \FilesystemIterator::SKIP_DOTS)) as $key => $entry) {
        \PHPStan\dumpType($key);
        \PHPStan\dumpType($entry);

        if ($entry->isFile() && $entry->getExtension() === 'php') {
            $files[] = $entry->getPathname();
        }
    }

    return $files;
}

function types(string $path): void
{
    $directory = new \RecursiveDirectoryIterator($path);
    foreach ($directory as $key => $value) {
        \PHPStan\dumpType($key);
        \PHPStan\dumpType($value);
    }
    $iterator = new \RecursiveIteratorIterator($directory, \RecursiveIteratorIterator::SELF_FIRST);
    \PHPStan\dumpType($iterator->key());
    \PHPStan\dumpType($iterator->current());
    \PHPStan\dumpType($iterator->getDepth());
    \PHPStan\dumpType(iterator_to_array($iterator));
    foreach (new \RecursiveIteratorIterator(new \RecursiveArrayIterator(['a' => [1, 2]])) as $key => $value) {
        \PHPStan\dumpType($key);
        \PHPStan\dumpType($value);
    }
    foreach (new \IteratorIterator(new \ArrayIterator(['a' => 1])) as $key => $value) {
        \PHPStan\dumpType($key);
        \PHPStan\dumpType($value);
    }
}
