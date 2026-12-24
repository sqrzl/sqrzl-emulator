import DeleteDialog from '@/components/dialog/delete-dialog';
import type { DeleteTarget } from '@/shared/delete-target';

export type MessageDeleteTarget = DeleteTarget<{
  mailbox: string;
  messageId: string;
}>;

export default function MessageDeleteDialog({
  onCancel,
  onConfirm,
  target,
}: {
  onCancel: () => void;
  onConfirm: () => void;
  target: MessageDeleteTarget | null;
}) {
  return (
    <DeleteDialog
      title="Delete message"
      description={`Delete message ${target?.messageId} from ${target?.mailbox}? This action is permanent.`}
      target={target}
      onCancel={onCancel}
      onConfirm={onConfirm}
    />
  );
}
