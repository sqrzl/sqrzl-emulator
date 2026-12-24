import { Show } from '@askrjs/askr/control';
import {
  Button,
  DataTable,
  EmptyState,
  Spinner,
  Block,
  Text,
} from '@askrjs/themes/components';
import CursorPagination from './cursor-pagination';
import SearchForm from './search-form';

type Collection = {
  items: () => unknown[];
  pending: () => boolean;
  consistency: () => 'fresh' | 'stale' | 'refreshing' | 'pending-write';
  error: () => Error | null;
  refresh: () => void;
  search: () => string;
  setSearch: (value: string) => void;
  hasNext: () => boolean;
  hasPrevious: () => boolean;
  next: () => void;
  previous: () => void;
};

export default function DataTableSection({
  list,
  searchInputId,
  searchLabel,
  emptyTitle,
  emptyDescription,
  errorTitle,
  children,
}: {
  list: Collection;
  searchInputId: string;
  searchLabel: string;
  emptyTitle: string;
  emptyDescription: string;
  errorTitle: string;
  children?: unknown;
}) {
  const empty = list.items().length === 0;
  const loading = list.pending();
  const error = list.error();
  const consistency = list.consistency();
  const refreshing =
    consistency === 'refreshing' || consistency === 'pending-write';

  return (
    <section data-sqrzl-slot="storage-data-section" aria-label={searchLabel}>
      <Block direction="column" gap="md">
        <SearchForm
          inputId={searchInputId}
          label={searchLabel}
          defaultValue={list.search()}
          onSearch={list.setSearch}
          onRefresh={list.refresh}
          busy={loading || refreshing}
        />

        <Show when={error && empty}>
          <EmptyState
            title={errorTitle}
            description={error?.message}
            action={<Button onPress={list.refresh}>Retry</Button>}
          />
        </Show>
        <Show when={error && !empty}>
          <Text tone="danger" role="alert">
            Refresh failed. Showing the last results. {error?.message}
          </Text>
        </Show>
        <Show when={refreshing}>
          <Text tone="muted" size="sm" role="status">
            {consistency === 'pending-write'
              ? 'Saving changes…'
              : 'Updating results…'}
          </Text>
        </Show>
        <Show when={consistency === 'stale' && !error}>
          <Text tone="muted" size="sm" role="status">
            Showing the last results. Refresh to check for updates.
          </Text>
        </Show>
        <Show when={loading}>
          <Block direction="row" justify="center" align="center">
            <Spinner label="Loading results" />
          </Block>
        </Show>
        <Show when={!error && !loading && empty}>
          <EmptyState title={emptyTitle} description={emptyDescription} />
        </Show>
        <Show when={!loading && !empty}>
          <DataTable
            data-sqrzl-slot="storage-table-scroll"
            data-sqrzl-table-width="collection"
          >
            {children}
          </DataTable>
        </Show>

        {/* An emptied last page can still go back. */}
        <Show when={!loading && (list.hasNext() || list.hasPrevious())}>
          <CursorPagination
            hasNext={list.hasNext()}
            hasPrevious={list.hasPrevious()}
            onNext={list.next}
            onPrevious={list.previous}
          />
        </Show>
      </Block>
    </section>
  );
}
