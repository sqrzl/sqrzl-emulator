import DeleteDialog from '@/components/dialog/delete-dialog';
import type { DeleteTarget } from '@/shared/delete-target';

export default function MessageDeleteDialog({
  target,
  onCancel,
  onConfirm,
}: {
  target: DeleteTarget<{ id: string }> | null;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  return (
    <DeleteDialog
      title="Delete message"
      description={`Delete text message ${target?.id}? This action is permanent.`}
      target={target}
      onCancel={onCancel}
      onConfirm={onConfirm}
    />
  );
}
