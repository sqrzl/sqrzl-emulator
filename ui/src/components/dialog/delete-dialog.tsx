import {
  AlertDialog,
  AlertDialogContent,
  AlertDialogOverlay,
  AlertDialogPortal,
  Block,
  Button,
  FieldError,
} from '@askrjs/themes/components';
import DialogFooter from './dialog-footer';
import DialogHeader from './dialog-header';

export default function DeleteDialog({
  title,
  description,
  target,
  confirmLabel = title,
  onCancel,
  onConfirm,
}: {
  title: string;
  description: string;
  target: { deleting: boolean; error: string; pendingCount: boolean } | null;
  confirmLabel?: string;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  return (
    <AlertDialog
      open={Boolean(target)}
      onOpenChange={(open) => {
        if (!open && !target?.deleting) onCancel();
      }}
    >
      <AlertDialogPortal>
        <AlertDialogOverlay />
        <AlertDialogContent>
          <Block direction="column" gap="md">
            <DialogHeader title={title}>
              <p>{description}</p>
            </DialogHeader>
            {target?.error ? (
              <FieldError role="alert">{target.error}</FieldError>
            ) : null}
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
                {target?.deleting ? 'Deleting…' : confirmLabel}
              </Button>
            </DialogFooter>
          </Block>
        </AlertDialogContent>
      </AlertDialogPortal>
    </AlertDialog>
  );
}
