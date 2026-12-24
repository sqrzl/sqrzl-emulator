import DeleteDialog from '@/components/dialog/delete-dialog';
import type { DeleteTarget } from '@/shared/delete-target';

export type BlobDeleteTarget = DeleteTarget<{ blobKey: string }>;

export default function BlobDeleteDialog({
  bucketName,
  onCancel,
  onConfirm,
  target,
}: {
  bucketName: string;
  onCancel: () => void;
  onConfirm: () => void;
  target: BlobDeleteTarget | null;
}) {
  return (
    <DeleteDialog
      title="Delete blob"
      description={`Delete ${target?.blobKey} from ${bucketName}. This action is permanent.`}
      target={target}
      onCancel={onCancel}
      onConfirm={onConfirm}
    />
  );
}
