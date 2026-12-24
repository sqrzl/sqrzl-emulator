import { Page, PageHeader } from '@askrjs/themes/components';
import { MailboxTable } from '@/features/mailboxes';

export default function Mailboxes() {
  return (
    <Page>
      <PageHeader data-sqrzl-slot="storage-page-header" title="Mailboxes" />

      <MailboxTable />
    </Page>
  );
}
