import type { DeleteTarget } from '@/shared/delete-target';
import { formatCount } from '@/shared/format';
import DeleteDialog from '@/components/dialog/delete-dialog';

export type BucketDeleteTarget = DeleteTarget<{ bucketName: string }>;

export default function BucketDeleteDialog({
  onCancel,
  onConfirm,
  target,
}: {
  onCancel: () => void;
  onConfirm: () => void;
  target: BucketDeleteTarget | null;
}) {
  const count = target?.count ?? 0;
  const contents = count > 0 ? ` and ${formatCount(count, 'blob')}` : '';
  const countFailed = target?.count === null && Boolean(target.error);
  const description = target?.pendingCount
    ? 'Checking the blob count…'
    : countFailed
      ? `Could not count the blobs in ${target?.bucketName}.`
      : `Delete ${target?.bucketName ?? 'this bucket'}${contents}? This action is permanent.`;

  return (
    <DeleteDialog
      title="Delete bucket"
      description={description}
      confirmLabel={countFailed ? 'Retry count' : `Delete bucket${contents}`}
      target={target}
      onCancel={onCancel}
      onConfirm={onConfirm}
    />
  );
}
