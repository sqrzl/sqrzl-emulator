import { For } from '@askrjs/askr/control';
import { Link } from '@askrjs/askr/router';
import { DatabaseIcon } from '@askrjs/lucide';
import { Badge, Block } from '@askrjs/themes/components';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeaderCell,
  TableRow,
} from '@askrjs/themes/components';
import { createMutation } from '@askrjs/askr/data';
import BucketDeleteDialog from './bucket-delete-dialog';
import {
  ActionsHeader,
  DeleteCell,
} from '@/components/collections/row-actions';
import DataTableSection from '@/components/collections/data-table-section';
import Timestamp from '@/components/data-display/timestamp';
import { createCursorList } from '@/shared/cursor-list';
import { createDeleteTarget } from '@/shared/delete-target';
import { bucketListKey } from '../keys';
import { deleteBucketWithContents, listBucketPage } from '../buckets.query';
import { countBucketObjects } from '@/features/objects';
import { formatRelativeTime } from '@/shared/format';
import { bucketPath } from '@/shared/routes';

type BucketItem = {
  name: string;
  createdAt: string;
  versioningEnabled: boolean;
};

export default function BucketTable() {
  const list = createCursorList<BucketItem>(
    bucketListKey,
    'search',
    ({ next, search, signal }) => listBucketPage({ next, search, signal })
  );

  const remove = createMutation({
    action: (id: { bucketName: string }, { signal }) =>
      deleteBucketWithContents({ bucketName: id.bucketName, signal }),
    affects: () => [bucketListKey],
    afterSuccess: 'invalidate',
  });

  const remover = createDeleteTarget<{ bucketName: string }>({
    keyOf: (id) => id.bucketName,
    precount: (id, signal) =>
      countBucketObjects({ bucketName: id.bucketName, signal }),
    remove: async (id) => {
      await remove.execute(id);
    },
    removeError: 'Bucket could not be deleted.',
    countError: 'Blob count could not be loaded.',
  });

  const buckets = list.items();
  const hasSearch = list.search().length > 0;

  return (
    <>
      <DataTableSection
        searchInputId="bucket-search"
        searchLabel="Search buckets"
        list={list}
        emptyTitle={
          hasSearch ? 'No buckets match this search' : 'No buckets yet'
        }
        emptyDescription={
          hasSearch
            ? 'Try a different name or clear the current search.'
            : 'Create a bucket to start using the emulator.'
        }
        errorTitle="Buckets could not load"
      >
        <Table role="table">
          <TableHead role="rowgroup">
            <TableRow>
              <TableHeaderCell>Bucket</TableHeaderCell>
              <TableHeaderCell>Versioning</TableHeaderCell>
              <TableHeaderCell>Created</TableHeaderCell>
              <ActionsHeader />
            </TableRow>
          </TableHead>
          <TableBody role="rowgroup">
            <For each={buckets} by={(bucket) => bucket.name}>
              {(bucket) => (
                <TableRow key={bucket.name}>
                  <TableCell>
                    <Block direction="row" gap="xs" align="center" wrap>
                      <DatabaseIcon aria-hidden="true" />
                      <Link href={bucketPath(bucket.name)}>{bucket.name}</Link>
                    </Block>
                  </TableCell>
                  <TableCell>
                    <Badge
                      variant={bucket.versioningEnabled ? 'success' : 'outline'}
                    >
                      <span data-sqrzl-slot="compact-label">Versioning </span>
                      {bucket.versioningEnabled ? 'Enabled' : 'Disabled'}
                    </Badge>
                  </TableCell>
                  <TableCell>
                    <Timestamp
                      value={bucket.createdAt}
                      relative={formatRelativeTime(bucket.createdAt)}
                    />
                  </TableCell>
                  <DeleteCell
                    label={`Delete bucket ${bucket.name}`}
                    onDelete={() => remover.open({ bucketName: bucket.name })}
                  />
                </TableRow>
              )}
            </For>
          </TableBody>
        </Table>
      </DataTableSection>

      <BucketDeleteDialog
        target={remover.target()}
        onCancel={() => remover.cancel()}
        onConfirm={() => remover.confirm()}
      />
    </>
  );
}
