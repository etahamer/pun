<?php

namespace PunRequestValidateMacro;

use Illuminate\Http\Request;

use function PHPStan\Testing\assertType;

function test(Request $request): void
{
    assertType('mixed', $request->validate(['subject' => 'required|string']));
    assertType('mixed', $request->validateWithBag('bag', ['subject' => 'required|string']));
}

/**
 * @param array{subject: string, body: string}|null $template
 */
function render(?array $template): string
{
    return $template['body'] ?? '';
}

function store(Request $request): string
{
    return render($request->validate(['subject' => 'required|string', 'body' => 'required|string']));
}
