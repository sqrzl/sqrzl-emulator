import DeleteDialog from '@/components/dialog/delete-dialog';
import type { DeleteTarget } from '@/shared/delete-target';

export type MailboxDeleteTarget = DeleteTarget<{ mailbox: string }>;

export default function MailboxDeleteDialog({
  onCancel,
  onConfirm,
  target,
}: {
  onCancel: () => void;
  onConfirm: () => void;
  target: MailboxDeleteTarget | null;
}) {
  return (
    <DeleteDialog
      title="Delete mailbox"
      description={`Delete ${target?.mailbox} and all messages in this mailbox? This action is permanent.`}
      target={target}
      onCancel={onCancel}
      onConfirm={onConfirm}
    />
  );
}
