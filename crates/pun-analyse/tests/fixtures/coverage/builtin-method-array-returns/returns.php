<?php

declare(strict_types=1);

namespace BuiltinMethodArrayReturns;

function types(\ZipArchive $zip): void
{
    \PHPStan\dumpType($zip->statIndex(0));
    \PHPStan\dumpType($zip->statName('a.txt'));
}

function single(\ZipArchive $zip): string
{
    $stat = $zip->statIndex(0);

    return $stat === false ? '' : $stat['name'];
}
