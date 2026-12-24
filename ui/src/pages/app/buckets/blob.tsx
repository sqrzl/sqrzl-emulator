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
      const objectKey =
        blobKeyFromQuery ||
        (await findObjectByBlobId({ bucketName, blobId, signal }))?.key;
      return objectKey
        ? loadObjectMetadata({ bucketName, objectKey, signal })
        : null;
    },
    [bucketName, blobId, blobKeyFromQuery]
  );

  const blob = resolvedBlob.value;

  if (resolvedBlob.error) {
    return (
      <Page>
        <EmptyState
          title="Blob details could not load"
          description={resolvedBlob.error.message}
          action={<Button onPress={() => resolvedBlob.refresh()}>Retry</Button>}
        />
      </Page>
    );
  }

  if (resolvedBlob.pending) {
    return (
      <Page>
        <Block direction="row" justify="center" align="center">
          <Spinner label="Loading blob details" />
        </Block>
      </Page>
    );
  }

  if (!blob) {
    return (
      <Page>
        <EmptyState
          title="Blob not found"
          description="This bucket has no blob with that ID."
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
      <BlobBreadcrumbs bucketName={bucketName} blobKey={blob.key} />

      <PageHeader
        data-sqrzl-slot="storage-page-header"
        title={blobFileName(blob.key)}
        actions={
          <Button variant="secondary" asChild>
            <Link href={blobParentPath(bucketName, blob.key)}>
              <ArrowLeftIcon aria-hidden="true" />{' '}
              {blobParentPrefix(blob.key) ? 'Back to folder' : 'Back to bucket'}
            </Link>
          </Button>
        }
      />

      <BlobDetails bucketName={bucketName} blob={blob} />
    </Page>
  );
}
