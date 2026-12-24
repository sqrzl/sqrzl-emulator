import { state } from '@askrjs/askr';
import { createQuery, type QueryConsistency } from '@askrjs/askr/data';
import { currentRoute, updateRouteQuery } from '@askrjs/askr/router';
import { resource } from '@askrjs/askr/resources';

export type CursorPage<T> = {
  items: T[];
  next: string | null;
};

export type CursorListController<T> = {
  items: () => T[];
  pending: () => boolean;
  consistency: () => QueryConsistency;
  error: () => Error | null;
  refresh: () => void;
  search: () => string;
  setSearch: (value: string) => void;
  hasNext: () => boolean;
  hasPrevious: () => boolean;
  next: () => void;
  previous: () => void;
};

type CursorListFetch<T> = (opts: {
  signal: AbortSignal;
}) => Promise<CursorPage<T>>;

const fetchByQueryKey = new Map<string, CursorListFetch<unknown>>();
const fetchByQueryKeyLimit = 256;

function cacheFetchForQueryKey<T>(
  key: string,
  fetch: CursorListFetch<T>
): CursorListFetch<T> {
  const cached = fetchByQueryKey.get(key) as CursorListFetch<T> | undefined;
  if (cached) {
    return cached;
  }

  if (fetchByQueryKey.size >= fetchByQueryKeyLimit) {
    const oldestKey = fetchByQueryKey.keys().next().value as string | undefined;
    if (oldestKey !== undefined) {
      fetchByQueryKey.delete(oldestKey);
    }
  }

  fetchByQueryKey.set(key, fetch as CursorListFetch<unknown>);
  return fetch;
}
function currentSearchFromRoute(queryParam: string): string {
  return currentRoute().query.get(queryParam)?.trim() ?? '';
}

function writeSearchParam(queryParam: string, nextValue: string): void {
  const trimmed = nextValue.trim();
  updateRouteQuery({ [queryParam]: trimmed || null }, { history: 'replace' });
}

export function createCursorList<T>(
  keyPrefix: string,
  queryParam: string,
  fetchPage: (opts: {
    next?: string;
    search?: string;
    signal: AbortSignal;
  }) => Promise<CursorPage<T>>
): CursorListController<T> {
  const routeSearch = currentSearchFromRoute(queryParam);
  const [search, setSearchValue] = state(routeSearch);
  const [cursor, setCursor] = state<string | null>(null);
  const [history, setHistory] = state<Array<string | null>>([]);
  const currentSearch = search();
  const currentCursor = cursor();
  const queryKey = `${keyPrefix}:search=${currentSearch}:cursor=${currentCursor ?? ''}`;

  const query = createQuery<CursorPage<T>>({
    key: queryKey,
    fetch: cacheFetchForQueryKey(queryKey, ({ signal }) =>
      fetchPage({
        next: currentCursor ?? undefined,
        search: currentSearch || undefined,
        signal,
      })
    ),
  });

  function setSearch(value: string) {
    const nextValue = value.trim();
    if (nextValue === routeSearch && nextValue === currentSearch) {
      return;
    }

    writeSearchParam(queryParam, nextValue);
    setSearchValue(nextValue);
    setCursor(null);
    setHistory([]);
  }

  resource(() => {
    if (routeSearch === search()) {
      return null;
    }

    setSearchValue(routeSearch);
    setCursor(null);
    setHistory([]);
    return null;
  }, [routeSearch, search()]);

  function next() {
    const token = query.data?.next;
    if (!token) {
      return;
    }
    setHistory((stack) => [...stack, cursor()]);
    setCursor(token);
  }

  function previous() {
    const stack = history();
    if (stack.length === 0) {
      return;
    }
    const previousCursor = stack.at(-1);
    setHistory(stack.slice(0, -1));
    setCursor(previousCursor ?? null);
  }

  return {
    items: () => query.data?.items ?? [],
    pending: () => query.loading,
    consistency: () => query.consistency,
    error: () => (query.error as Error | null) ?? null,
    refresh: () => void query.refresh(),
    search,
    setSearch,
    hasNext: () => Boolean(query.data?.next),
    hasPrevious: () => history().length > 0,
    next,
    previous,
  };
}
