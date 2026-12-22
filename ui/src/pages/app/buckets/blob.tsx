import { resource } from '@askrjs/askr/resources';
import { currentRoute, Link } from '@askrjs/askr/router';
import { ArrowLeftIcon } from '@askrjs/lucide';
import {
  Button,
  EmptyState,
  Page,
  PageHeader,
  Spinner,
  Block,
} from '@askrjs/themes/components';
import {
  BlobBreadcrumbs,
  BlobDetails,
  findObjectByBlobId,
  loadObjectMetadata,
} from '@/features/objects';
import {
  blobFileName,
  blobParentPath,
  blobParentPrefix,
} from '@/features/storage';
import { bucketPath } from '@/shared/routes';

export default function Blob({
  bucketName,
  blobId,
}: {
  bucketName: string;
  blobId: string;
}) {
  const blobKeyFromQuery = currentRoute().query.get('key');

  const resolvedBlob = resource(
    async ({ signal }) => {
      if (blobKeyFromQuery) {
        await loadObjectMetadata({
          bucketName,
          objectKey: blobKeyFromQuery,
          signal,
        });
        return { key: blobKeyFromQuery };
      }

      return findObjectByBlobId({
        bucketName,
        blobId,
        signal,
      });
    },
    [bucketName, blobId, blobKeyFromQuery]
  );

  const resolvedBlobKey = resolvedBlob.value?.key;

  if (resolvedBlob.error && !resolvedBlob.value) {
    return (
      <Page>
        <EmptyState
          title="Blob details could not load"
          description="Retry the admin API call to see the blob details."
          action={<Button onPress={() => resolvedBlob.refresh()}>Retry</Button>}
        />
      </Page>
    );
  }

  if (resolvedBlob.pending && !resolvedBlob.value) {
    return (
      <Page>
        <Block direction="row" justify="center" align="center">
          <Spinner />
        </Block>
      </Page>
    );
  }

  if (!resolvedBlobKey) {
    return (
      <Page>
        <EmptyState
          title="Blob not found"
          description="The blob id does not match any blob in this bucket."
          action={
            <Button variant="secondary" asChild>
              <Link href={bucketPath(bucketName)}>Back to bucket</Link>
            </Button>
          }
        />
      </Page>
    );
  }

  return (
    <Page>
      <BlobBreadcrumbs bucketName={bucketName} blobKey={resolvedBlobKey} />

      <PageHeader
        data-sqrzl-slot="storage-page-header"
        title={blobFileName(resolvedBlobKey)}
        description={resolvedBlobKey}
        actions={
          <Button variant="secondary" asChild>
            <Link href={blobParentPath(bucketName, resolvedBlobKey)}>
              <ArrowLeftIcon aria-hidden="true" />{' '}
              {blobParentPrefix(resolvedBlobKey)
                ? 'Back to folder'
                : 'Back to bucket'}
            </Link>
          </Button>
        }
      />

      <BlobDetails bucketName={bucketName} blobKey={resolvedBlobKey} />
    </Page>
  );
}
