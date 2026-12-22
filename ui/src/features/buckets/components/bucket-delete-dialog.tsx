import { Button, FieldError, Block } from '@askrjs/themes/components';
import {
  AlertDialog,
  AlertDialogContent,
  AlertDialogOverlay,
  AlertDialogPortal,
} from '@askrjs/themes/components';
import { Show } from '@askrjs/askr/control';
import type { DeleteTarget } from '@/shared/delete-target';
import { formatCount } from '@/shared/format';
import DialogFooter from '@/components/dialog/dialog-footer';
import DialogHeader from '@/components/dialog/dialog-header';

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
  const blobCount = target?.count ?? 0;

  return (
    <AlertDialog
      open={Boolean(target)}
      onOpenChange={(open) => {
        if (!open) {
          onCancel();
        }
      }}
    >
      <AlertDialogPortal>
        <AlertDialogOverlay />
        <AlertDialogContent>
          <Block direction="column" gap="md">
            <DialogHeader title="Delete bucket">
              <p>
                {target?.pendingCount
                  ? 'Checking how many blobs are in this bucket.'
                  : !target
                    ? 'You are going to delete this bucket.'
                    : blobCount > 0
                      ? `You are going to delete ${formatCount(blobCount, 'blob')} from ${target.bucketName}.`
                      : `You are going to delete ${target.bucketName}.`}
              </p>
              <Show when={blobCount > 0}>
                <p>This also removes the bucket itself.</p>
              </Show>
            </DialogHeader>
            <Show when={target?.error}>
              <FieldError role="alert">{target?.error}</FieldError>
            </Show>
            <DialogFooter>
              <Button
                type="button"
                variant="secondary"
                disabled={target?.deleting}
                onPress={onCancel}
              >
                Cancel
              </Button>
              <Button
                type="button"
                variant="destructive"
                disabled={target?.pendingCount || target?.deleting}
                onPress={onConfirm}
              >
                {target?.deleting
                  ? 'Deleting...'
                  : blobCount > 0
                    ? `Delete bucket and ${formatCount(blobCount, 'blob')}`
                    : 'Delete bucket'}
              </Button>
            </DialogFooter>
          </Block>
        </AlertDialogContent>
      </AlertDialogPortal>
    </AlertDialog>
  );
}
