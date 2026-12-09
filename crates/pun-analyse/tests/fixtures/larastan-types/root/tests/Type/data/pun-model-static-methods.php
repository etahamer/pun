<?php

namespace PunModelStaticMethods;

use Illuminate\Database\Eloquent\Attributes\Scope;
use Illuminate\Database\Eloquent\Attributes\UseEloquentBuilder;
use Illuminate\Database\Eloquent\Builder;
use Illuminate\Database\Eloquent\Model;
use Illuminate\Database\Eloquent\SoftDeletes;

/** @extends Builder<Article> */
final class ArticleBuilder extends Builder
{
    /** @return $this */
    public function popular(): static
    {
        return $this->where('views', '>', 100);
    }
}

#[UseEloquentBuilder(ArticleBuilder::class)]
final class Article extends Model
{
    use SoftDeletes;

    /** @param  Builder<self>  $query */
    public function scopePublished(Builder $query): void
    {
        $query->whereNotNull('published_at');
    }

    /** @param  Builder<self>  $query */
    #[Scope]
    protected function draft(Builder $query): void
    {
        $query->whereNull('published_at');
    }
}

final class Calls
{
    public function undefined(): void
    {
        Article::publishd();
        Article::popularr();
        Article::drafts();
        Article::doesNotExist();
    }

    public function declared(): void
    {
        Article::published();
        Article::popular();
        Article::draft();
        Article::withTrashed();
        Article::where('id', 1);
        Article::whereNotNull('published_at');
        Article::find(1);
        Article::query();
    }
}
