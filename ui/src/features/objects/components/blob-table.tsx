import { For } from '@askrjs/askr/control';
import { createMutation } from '@askrjs/askr/data';
import { Link } from '@askrjs/askr/router';
import { FileIcon, FolderIcon } from '@askrjs/lucide';
import { Badge, Block } from '@askrjs/themes/components';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeaderCell,
  TableRow,
} from '@askrjs/themes/components';
import { deleteObject as deleteBlob, loadObjectPage } from '../objects.query';
import { type BlobBrowserRow, splitBlobBrowserRows } from '../blob-browser';
import { createCursorList } from '@/shared/cursor-list';
import { createDeleteTarget } from '@/shared/delete-target';
import { blobListKey } from '../keys';
import { formatByteCount, formatRelativeTime } from '@/shared/format';
import { blobPath, bucketFolderPath } from '@/shared/routes';
import BlobDeleteDialog from './blob-delete-dialog';
import {
  ActionsHeader,
  DeleteCell,
} from '@/components/collections/row-actions';
import DataTableSection from '@/components/collections/data-table-section';
import Timestamp from '@/components/data-display/timestamp';

export default function BlobTable({
  bucketName,
  pathPrefix,
}: {
  bucketName: string;
  pathPrefix: string;
}) {
  const list = createCursorList<BlobBrowserRow>(
    `${blobListKey(bucketName)}:path=${pathPrefix}`,
    'search',
    async ({ search, next, signal }) => {
      const page = await loadObjectPage({
        bucketName,
        next,
        search,
        pathPrefix: pathPrefix || undefined,
        signal,
      });

      return {
        items: [
          ...page.folders.map((folder): BlobBrowserRow => ({
            type: 'folder',
            folder,
          })),
          ...page.items.map((blob): BlobBrowserRow => ({ type: 'blob', blob })),
        ],
        next: page.next,
      };
    }
  );

  const remove = createMutation({
    action: (id: { blobKey: string }, { signal }) =>
      deleteBlob({ bucketName, objectKey: id.blobKey, signal }),
    affects: () => [blobListKey(bucketName)],
    afterSuccess: 'invalidate',
  });

  const remover = createDeleteTarget<{ blobKey: string }>({
    keyOf: (id) => id.blobKey,
    remove: (id) => remove.execute(id),
    removeError: 'Blob could not be deleted.',
  });

  const rows = splitBlobBrowserRows(list.items());
  const hasSearch = list.search().length > 0;

  return (
    <>
      <DataTableSection
        searchInputId="blob-search"
        searchLabel="Search blobs"
        list={list}
        emptyTitle={
          hasSearch
            ? 'No folders or blobs match this search'
            : pathPrefix
              ? 'No blobs in this path'
              : 'No blobs in this bucket'
        }
        emptyDescription={
          hasSearch
            ? 'Try a different blob key or clear the current search.'
            : pathPrefix
              ? 'Upload a file to create the first blob in this path.'
              : 'Upload a file to create the first blob.'
        }
        errorTitle="Path contents could not load"
      >
        <Table role="table">
          <TableHead role="rowgroup">
            <TableRow>
              <TableHeaderCell>Name</TableHeaderCell>
              <TableHeaderCell>Type</TableHeaderCell>
              <TableHeaderCell>Size</TableHeaderCell>
              <TableHeaderCell>Content type</TableHeaderCell>
              <TableHeaderCell>Last modified</TableHeaderCell>
              <ActionsHeader />
            </TableRow>
          </TableHead>
          <TableBody role="rowgroup">
            <For each={rows.folders} by={(folder) => folder.prefix}>
              {(folder) => (
                <TableRow key={folder.prefix}>
                  <TableCell>
                    <Block direction="row" gap="xs" align="center" wrap>
                      <FolderIcon aria-hidden="true" />
                      <Link href={bucketFolderPath(bucketName, folder.prefix)}>
                        {folder.name}
                      </Link>
                    </Block>
                  </TableCell>
                  <TableCell>
                    <Badge variant="secondary">Folder</Badge>
                  </TableCell>
                  <TableCell colSpan={4} data-sqrzl-slot="folder-spacer" />
                </TableRow>
              )}
            </For>
            <For each={rows.blobs} by={(blob) => blob.key}>
              {(blob) => (
                <TableRow key={blob.key}>
                  <TableCell>
                    <Block direction="row" gap="xs" align="center" wrap>
                      <FileIcon aria-hidden="true" />
                      <Link href={blobPath(bucketName, blob.key, blob.key)}>
                        {blob.key.slice(pathPrefix.length)}
                      </Link>
                    </Block>
                  </TableCell>
                  <TableCell>
                    <Badge variant="outline">Blob</Badge>
                  </TableCell>
                  <TableCell>{formatByteCount(blob.size)}</TableCell>
                  <TableCell>
                    {blob.content_type ?? 'application/octet-stream'}
                  </TableCell>
                  <TableCell>
                    <Timestamp
                      value={blob.last_modified}
                      relative={formatRelativeTime(blob.last_modified)}
                    />
                  </TableCell>
                  <DeleteCell
                    label={`Delete blob ${blob.key}`}
                    onDelete={() => remover.open({ blobKey: blob.key })}
                  />
                </TableRow>
              )}
            </For>
          </TableBody>
        </Table>
      </DataTableSection>

      <BlobDeleteDialog
        bucketName={bucketName}
        target={remover.target()}
        onCancel={() => remover.cancel()}
        onConfirm={() => remover.confirm()}
      />
    </>
  );
}
