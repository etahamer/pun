<?php

namespace PunTestbenchViews;

final class Views
{
    public function hello(): string
    {
        return view('puntestbench::hello')->render();
    }

    public function nested(): string
    {
        return view('puntestbench::mail.notice')->render();
    }

    public function missing(): string
    {
        return view('puntestbench::missing')->render();
    }

    public function unlisted(): string
    {
        return view('pununlisted::hello')->render();
    }
}
