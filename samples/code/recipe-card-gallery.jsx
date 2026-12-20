/**
 * RecipeCardGallery: a filterable grid of recipe cards for the
 * "Petite Cuisine" cooking site. React 19, function components only.
 *
 * Exercises: JSX with nested expressions, fragments, conditional rendering,
 * render props, a styled-components-like CSS template, GraphQL in a gql tag,
 * and text in several scripts.
 */

import React, { useState, useMemo, useDeferredValue, useId, Suspense, lazy } from 'react';
import { gql, useQuery } from '@apollo/client';

const RatingStars = lazy(() => import('./rating-stars.jsx'));

const RECIPES_QUERY = gql`
  query Recipes($cuisine: Cuisine, $first: Int = 24, $after: String) {
    recipes(filter: { cuisine: $cuisine }, first: $first, after: $after) @connection(key: "gallery") {
      edges {
        node {
          id
          title(locale: AUTO)
          minutes
          tags
          author { displayName avatar(size: 64) }
          ...NutritionFacts
        }
      }
      pageInfo { hasNextPage endCursor }
    }
  }

  fragment NutritionFacts on Recipe {
    calories
    allergens
  }
`;

const css = (strings, ...values) => strings.reduce((out, s, i) => out + s + (values[i] ?? ''), '');

const accent = 'oklch(68% 0.14 35)';
const cardStyles = css`
  .recipe-card {
    border-radius: 14px;
    background: color-mix(in oklch, ${accent} 8%, white);
    &:hover { outline: 2px solid ${accent}; }
    & .title::after { content: "\\2014"; }
  }
`;

const CUISINES = [
  { id: 'all', label: 'All', emoji: '🍽️' },
  { id: 'JAPANESE', label: '和食', emoji: '🍣' },
  { id: 'KOREAN', label: '한식', emoji: '🥘' },
  { id: 'CHINESE', label: '中餐', emoji: '🥟' },
  { id: 'FRENCH', label: 'Cuisine française', emoji: '🥐' },
  { id: 'LEVANTINE', label: 'مطبخ شامي', emoji: '🧆', dir: 'rtl' },
];

/** @param {{ minutes: number }} props */
function CookTime({ minutes }) {
  const h = Math.floor(minutes / 60);
  const m = minutes % 60;
  return (
    <time dateTime={`PT${h ? `${h}H` : ''}${m}M`} className="cook-time">
      ⏱ {h > 0 && <>{h}<abbr title="hours">h</abbr> </>}{m}<abbr title="minutes">m</abbr>
    </time>
  );
}

function RecipeCard({ recipe, onSave, saved, children }) {
  const { title, minutes, tags = [], author, calories, allergens } = recipe;
  return (
    <article className={`recipe-card ${saved ? 'is-saved' : ''}`.trim()} aria-labelledby={`r-${recipe.id}`}>
      <header>
        <h3 id={`r-${recipe.id}`} className="title" lang="auto">{title}</h3>
        <CookTime minutes={minutes} />
      </header>
      <ul className="tags">
        {tags.slice(0, 4).map((tag, i) => (
          <li key={tag} style={{ '--i': i, opacity: 1 - i * 0.15 }}>
            #{tag}
          </li>
        ))}
        {tags.length > 4 && <li className="more">+{tags.length - 4}</li>}
      </ul>
      {allergens?.length ? (
        <p className="allergens" role="note">
          Contains: {allergens.join(', ')}{' '}
          <span aria-hidden="true">{allergens.includes('peanut') ? '🥜' : '⚠️'}</span>
        </p>
      ) : null}
      <footer>
        <img src={author.avatar} alt="" width={32} height={32} loading="lazy" />
        <span>{author.displayName}</span>
        <span className="kcal">{calories?.toLocaleString() ?? '?'} kcal</span>
        <button type="button" onClick={() => onSave(recipe.id)} aria-pressed={saved}>
          {saved ? '★ Saved' : '☆ Save'}
        </button>
      </footer>
      {typeof children === 'function' ? children(recipe) : children}
    </article>
  );
}

export default function RecipeCardGallery({ initialCuisine = 'all' }) {
  const searchId = useId();
  const [cuisine, setCuisine] = useState(initialCuisine);
  const [query, setQuery] = useState('');
  const [saved, setSaved] = useState(() => new Set(JSON.parse(localStorage.getItem('saved-recipes') ?? '[]')));
  const deferredQuery = useDeferredValue(query);

  const { data, loading, error, fetchMore } = useQuery(RECIPES_QUERY, {
    variables: { cuisine: cuisine === 'all' ? null : cuisine },
  });

  const visible = useMemo(() => {
    const needle = deferredQuery.trim().normalize('NFKC').toLocaleLowerCase();
    const escaped = needle.replace(/[.*+?^${}()|[\]\\/]/g, '\\$&');
    const re = new RegExp(escaped, 'iu');
    return (data?.recipes.edges ?? []).map((e) => e.node).filter((r) => !needle || re.test(r.title) || r.tags.some((t) => re.test(t)));
  }, [data, deferredQuery]);

  const toggleSave = (id) =>
    setSaved((prev) => {
      const next = new Set(prev);
      next.has(id) ? next.delete(id) : next.add(id);
      localStorage.setItem('saved-recipes', JSON.stringify([...next]));
      return next;
    });

  if (error) return <p role="alert">Could not load recipes: {error.message}</p>;

  return (
    <section className="gallery">
      <style>{cardStyles}</style>
      <div className="toolbar" role="toolbar" aria-label="Filter recipes">
        <label htmlFor={searchId} className="visually-hidden">Search</label>
        <input id={searchId} type="search" value={query} placeholder="Search: ramen, 김치, ratatouille…" onChange={(e) => setQuery(e.target.value)} />
        <div className="chips">
          {CUISINES.map(({ id, label, emoji, dir }) => (
            <button key={id} type="button" dir={dir} className={id === cuisine ? 'chip active' : 'chip'} onClick={() => setCuisine(id)}>
              <span aria-hidden="true">{emoji}</span> {label}
            </button>
          ))}
        </div>
      </div>

      {loading && !data ? (
        <div className="skeleton-grid" aria-busy="true">{Array.from({ length: 6 }, (_, i) => <div key={i} className="skeleton" />)}</div>
      ) : visible.length === 0 ? (
        <p className="empty">Nothing matches “{deferredQuery}”.</p>
      ) : (
        <div className="grid">
          {visible.map((recipe) => (
            <RecipeCard key={recipe.id} recipe={recipe} saved={saved.has(recipe.id)} onSave={toggleSave}>
              {(r) => (
                <Suspense fallback={<span className="stars-placeholder">☆☆☆☆☆</span>}>
                  <RatingStars recipeId={r.id} />
                </Suspense>
              )}
            </RecipeCard>
          ))}
        </div>
      )}

      {data?.recipes.pageInfo.hasNextPage && (
        <button type="button" className="load-more" onClick={() => fetchMore({ variables: { after: data.recipes.pageInfo.endCursor } })}>
          Load more
        </button>
      )}
    </section>
  );
}
