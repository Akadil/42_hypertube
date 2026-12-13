use sqlx::{PgPool, Postgres, QueryBuilder};

use crate::movies::{
    dto::{MovieQuery, Order, Sort},
    model::{Movie, MovieWithWatched},
};

/// Inserts or refreshes a movie row. Existing rows are updated with the
/// latest source data but keep their enrichment when present.
pub async fn upsert(pool: &PgPool, movie: &Movie) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO movies (id, name, year, rating, cover_url, length_min, summary, genres,
                             cast_members, torrent_url, source, size_bytes, seeders, popularity, subtitle_langs)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
         ON CONFLICT (id) DO UPDATE SET
             name = EXCLUDED.name,
             torrent_url = EXCLUDED.torrent_url,
             source = EXCLUDED.source,
             size_bytes = EXCLUDED.size_bytes,
             seeders = EXCLUDED.seeders,
             popularity = EXCLUDED.popularity,
             year = COALESCE(movies.year, EXCLUDED.year),
             rating = COALESCE(movies.rating, EXCLUDED.rating),
             cover_url = COALESCE(movies.cover_url, EXCLUDED.cover_url),
             length_min = COALESCE(movies.length_min, EXCLUDED.length_min),
             summary = COALESCE(movies.summary, EXCLUDED.summary),
             genres = CASE WHEN movies.genres = '{}' THEN EXCLUDED.genres ELSE movies.genres END,
             cast_members = CASE
                 WHEN movies.cast_members IN ('[]'::jsonb, 'null'::jsonb) THEN EXCLUDED.cast_members
                 ELSE movies.cast_members
             END,
             updated_at = now()",
    )
    .bind(&movie.id)
    .bind(&movie.name)
    .bind(movie.year)
    .bind(movie.rating)
    .bind(&movie.cover_url)
    .bind(movie.length_min)
    .bind(&movie.summary)
    .bind(&movie.genres)
    .bind(&movie.cast)
    .bind(&movie.torrent_url)
    .bind(&movie.source)
    .bind(movie.size_bytes)
    .bind(movie.seeders)
    .bind(movie.popularity)
    .bind(&movie.subtitle_langs)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn by_id(pool: &PgPool, id: &str) -> Result<Option<Movie>, sqlx::Error> {
    sqlx::query_as::<_, Movie>(
        "SELECT id, name, year, rating, cover_url, length_min, summary, genres, cast_members,
                torrent_url, source, size_bytes, seeders, popularity, subtitle_langs
         FROM movies WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn count(pool: &PgPool) -> Result<i64, sqlx::Error> {
    let row: (i64,) = sqlx::query_as("SELECT count(*) FROM movies")
        .fetch_one(pool)
        .await?;
    Ok(row.0)
}

pub async fn comments_count(pool: &PgPool, movie_id: &str) -> Result<i64, sqlx::Error> {
    let row: (i64,) = sqlx::query_as("SELECT count(*) FROM comments WHERE movie_id = $1")
        .bind(movie_id)
        .fetch_one(pool)
        .await?;
    Ok(row.0)
}

/// Searches the local movie table with the library filters. `user_id`
/// adds the per user watched flag. All values are bound parameters; only
/// the ORDER BY fragment comes from a whitelist.
pub async fn search(
    pool: &PgPool,
    query: &MovieQuery,
    sort: Sort,
    order: Order,
    user_id: Option<i64>,
) -> Result<Vec<MovieWithWatched>, sqlx::Error> {
    let mut qb: QueryBuilder<Postgres> = QueryBuilder::new(
        "SELECT m.id, m.name, m.year, m.rating, m.cover_url, m.length_min, m.summary, m.genres,
                m.cast_members, m.torrent_url, m.source, m.size_bytes, m.seeders, m.popularity,
                m.subtitle_langs,
                COALESCE(w.user_id IS NOT NULL, false) AS watched
         FROM movies m
         LEFT JOIN watched w ON w.movie_id = m.id AND w.user_id = ",
    );
    qb.push_bind(user_id);
    qb.push(" WHERE true");

    if let Some(text) = query.trimmed_query() {
        let pattern = format!("%{}%", escape_like(text));
        qb.push(" AND m.name ILIKE ")
            .push_bind(pattern)
            .push(" ESCAPE '\\'");
    }
    if let Some(genre) = query
        .genre
        .as_deref()
        .map(str::trim)
        .filter(|g| !g.is_empty())
    {
        qb.push(" AND EXISTS (SELECT 1 FROM unnest(m.genres) AS g WHERE lower(g) = lower(")
            .push_bind(genre.to_string())
            .push("))");
    }
    if let Some(from) = query.year_from {
        qb.push(" AND m.year >= ").push_bind(from);
    }
    if let Some(to) = query.year_to {
        qb.push(" AND m.year <= ").push_bind(to);
    }
    if let Some(min) = query.rating_min {
        qb.push(" AND m.rating >= ").push_bind(min);
    }
    if let Some(max) = query.rating_max {
        qb.push(" AND m.rating <= ").push_bind(max);
    }

    qb.push(" ORDER BY ");
    qb.push(sort.sql());
    qb.push(" ");
    qb.push(order.sql());
    qb.push(" NULLS LAST, m.id ASC LIMIT ");
    qb.push_bind(query.limit as i64 + 1);
    qb.push(" OFFSET ");
    qb.push_bind(query.offset());

    qb.build_query_as::<MovieWithWatched>()
        .fetch_all(pool)
        .await
}

/// All distinct genres, for the filter dropdown.
pub async fn genres(pool: &PgPool) -> Result<Vec<String>, sqlx::Error> {
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT DISTINCT genre FROM movies, unnest(genres) AS genre ORDER BY genre")
            .fetch_all(pool)
            .await?;
    Ok(rows.into_iter().map(|(genre,)| genre).collect())
}

pub async fn set_watched(pool: &PgPool, user_id: i64, movie_id: &str) -> Result<(), sqlx::Error> {
    sqlx::query(
        "INSERT INTO watched (user_id, movie_id) VALUES ($1, $2)
         ON CONFLICT (user_id, movie_id) DO UPDATE SET watched_at = now()",
    )
    .bind(user_id)
    .bind(movie_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn set_unwatched(
    pool: &PgPool,
    user_id: i64,
    movie_id: &str,
) -> Result<bool, sqlx::Error> {
    let result = sqlx::query("DELETE FROM watched WHERE user_id = $1 AND movie_id = $2")
        .bind(user_id)
        .bind(movie_id)
        .execute(pool)
        .await?;
    Ok(result.rows_affected() > 0)
}

pub async fn watched_by(pool: &PgPool, user_id: i64, movie_id: &str) -> Result<bool, sqlx::Error> {
    let row: Option<(bool,)> =
        sqlx::query_as("SELECT EXISTS(SELECT 1 FROM watched WHERE user_id = $1 AND movie_id = $2)")
            .bind(user_id)
            .bind(movie_id)
            .fetch_optional(pool)
            .await?;
    Ok(row.map(|(exists,)| exists).unwrap_or(false))
}

/// Escapes SQL LIKE wildcards so literal `%`, `_` and `\` in a search query
/// match themselves rather than acting as pattern operators.
fn escape_like(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_like_metacharacters() {
        assert_eq!(escape_like("100%_a\\b"), "100\\%\\_a\\\\b");
    }
}
