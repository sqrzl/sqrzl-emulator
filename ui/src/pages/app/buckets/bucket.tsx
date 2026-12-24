import { Link } from '@askrjs/askr/router';
import { ArrowLeftIcon, ArrowUpIcon } from '@askrjs/lucide';
import { Button, Page, PageHeader } from '@askrjs/themes/components';
import { BucketBreadcrumbs } from '@/features/buckets';
import { BlobModal, BlobTable } from '@/features/objects';
import {
  normalizeStoragePathPrefix,
  parentStoragePathPrefix,
  storagePathLabel,
} from '@/features/storage';
import { adminBucketsPath, bucketFolderPath } from '@/shared/routes';

export default function Bucket({
  bucketName,
  pathPrefix = '',
}: {
  bucketName: string;
  pathPrefix?: string;
}) {
  const normalizedPrefix = normalizeStoragePathPrefix(pathPrefix);
  const locationLabel = storagePathLabel(bucketName, normalizedPrefix);

  return (
    <Page>
      <BucketBreadcrumbs
        bucketName={bucketName}
        pathPrefix={normalizedPrefix}
      />

      <PageHeader
        data-sqrzl-slot="storage-page-header"
        title={locationLabel}
        actions={
          <>
            <Button variant="secondary" asChild>
              {normalizedPrefix ? (
                <Link
                  href={bucketFolderPath(
                    bucketName,
                    parentStoragePathPrefix(normalizedPrefix)
                  )}
                >
                  <ArrowUpIcon aria-hidden="true" /> Up one level
                </Link>
              ) : (
                <Link href={adminBucketsPath()}>
                  <ArrowLeftIcon aria-hidden="true" /> Back to buckets
                </Link>
              )}
            </Button>
            <BlobModal bucketName={bucketName} pathPrefix={normalizedPrefix} />
          </>
        }
      />

      <BlobTable bucketName={bucketName} pathPrefix={normalizedPrefix} />
    </Page>
  );
}
