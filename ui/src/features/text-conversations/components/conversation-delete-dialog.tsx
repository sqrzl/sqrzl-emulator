import DeleteDialog from '@/components/dialog/delete-dialog';
import type { DeleteTarget } from '@/shared/delete-target';

export default function ConversationDeleteDialog({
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
      title="Delete conversation"
      description={`Delete the conversation with ${target?.id} and all its messages? This action is permanent.`}
      target={target}
      onCancel={onCancel}
      onConfirm={onConfirm}
    />
  );
}
