<?php

namespace App\Providers;

use Illuminate\Support\ServiceProvider;

class PunUnlistedViewsProvider extends ServiceProvider
{
    public function boot(): void
    {
        $this->loadViewsFrom(__DIR__ . '/../../resources/pun-unlisted', 'pununlisted');
    }
}
