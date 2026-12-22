import { For } from '@askrjs/askr/control';
import { Link } from '@askrjs/askr/router';
import {
  Breadcrumb,
  BreadcrumbItem,
  BreadcrumbLink,
  BreadcrumbList,
  BreadcrumbPage,
  BreadcrumbSeparator,
} from '@askrjs/themes/components';
import {
  blobFileName,
  blobParentPrefix,
  storagePathCrumbs,
} from '@/features/storage';
import {
  adminBucketsPath,
  bucketFolderPath,
  bucketPath,
} from '@/shared/routes';

export default function BlobBreadcrumbs({
  blobKey,
  bucketName,
}: {
  blobKey: string;
  bucketName: string;
}) {
  const folders = storagePathCrumbs(blobParentPrefix(blobKey));

  return (
    <Breadcrumb aria-label="Blob path" data-sqrzl-slot="storage-breadcrumbs">
      <BreadcrumbList>
        <BreadcrumbItem>
          <BreadcrumbLink asChild>
            <Link href={adminBucketsPath()}>Buckets</Link>
          </BreadcrumbLink>
        </BreadcrumbItem>
        <BreadcrumbSeparator />
        <BreadcrumbItem>
          <BreadcrumbLink asChild>
            <Link href={bucketPath(bucketName)}>{bucketName}</Link>
          </BreadcrumbLink>
        </BreadcrumbItem>
        <For each={folders} by={(folder) => folder.prefix}>
          {(folder) => (
            <>
              <BreadcrumbSeparator />
              <BreadcrumbItem>
                <BreadcrumbLink asChild>
                  <Link href={bucketFolderPath(bucketName, folder.prefix)}>
                    {folder.label}
                  </Link>
                </BreadcrumbLink>
              </BreadcrumbItem>
            </>
          )}
        </For>
        <BreadcrumbSeparator />
        <BreadcrumbItem>
          <BreadcrumbPage>{blobFileName(blobKey)}</BreadcrumbPage>
        </BreadcrumbItem>
      </BreadcrumbList>
    </Breadcrumb>
  );
}
