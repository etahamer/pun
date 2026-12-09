<?php

namespace App\Providers;

use Illuminate\Support\ServiceProvider;

class PunTestbenchViewsProvider extends ServiceProvider
{
    public function boot(): void
    {
        $this->loadViewsFrom(__DIR__ . '/../../resources/pun-testbench', 'puntestbench');
    }
}
