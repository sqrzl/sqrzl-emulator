import { Link } from '@askrjs/askr/router';
import { ArrowLeftIcon } from '@askrjs/lucide';
import { Button, Page, PageHeader } from '@askrjs/themes/components';
import { MessageTable } from '@/features/messages';
import { adminMailboxesPath } from '@/shared/routes';

export default function Mailbox({ mailboxName }: { mailboxName: string }) {
  return (
    <Page>
      <PageHeader
        data-sqrzl-slot="storage-page-header"
        title={mailboxName}
        actions={
          <Button variant="secondary" asChild>
            <Link href={adminMailboxesPath()}>
              <ArrowLeftIcon aria-hidden="true" /> Back to mailboxes
            </Link>
          </Button>
        }
      />

      <MessageTable mailboxName={mailboxName} />
    </Page>
  );
}
