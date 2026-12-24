import { For } from '@askrjs/askr/control';
import { Link } from '@askrjs/askr/router';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeaderCell,
  TableRow,
} from '@askrjs/themes/components';
import { createMutation } from '@askrjs/askr/data';
import { MailboxInfo } from '@/adapters/api.g';
import { createCursorList } from '@/shared/cursor-list';
import { createDeleteTarget } from '@/shared/delete-target';
import { mailboxListKey } from '../keys';
import { deleteMailbox, listMailboxPage } from '../mailboxes.query';
import { formatCount, formatRelativeTime } from '@/shared/format';
import { mailboxPath } from '@/shared/routes';
import {
  ActionsHeader,
  DeleteCell,
} from '@/components/collections/row-actions';
import DataTableSection from '@/components/collections/data-table-section';
import Timestamp from '@/components/data-display/timestamp';
import MailboxDeleteDialog from './mailbox-delete-dialog';

export default function MailboxTable() {
  const list = createCursorList<MailboxInfo>(
    mailboxListKey,
    'search',
    ({ next, search, signal }) => listMailboxPage({ next, search, signal })
  );

  const remove = createMutation({
    action: (target: { mailbox: string }, { signal }) =>
      deleteMailbox({ mailbox: target.mailbox, signal }),
    affects: () => [mailboxListKey],
    afterSuccess: 'invalidate',
  });

  const remover = createDeleteTarget<{ mailbox: string }>({
    keyOf: (target) => target.mailbox,
    remove: async (target) => {
      await remove.execute(target);
    },
    removeError: 'Mailbox could not be deleted.',
  });

  const mailboxes = list.items();
  const hasSearch = list.search().length > 0;

  return (
    <>
      <DataTableSection
        searchInputId="mailbox-search"
        searchLabel="Search mailboxes"
        list={list}
        emptyTitle={
          hasSearch ? 'No mailboxes match this search' : 'No mailboxes yet'
        }
        emptyDescription={
          hasSearch
            ? 'Try a different address or clear the current search.'
            : 'Send mail to the emulator to start collecting captured messages.'
        }
        errorTitle="Mailboxes could not load"
      >
        <Table role="table">
          <TableHead role="rowgroup">
            <TableRow>
              <TableHeaderCell>Mailbox</TableHeaderCell>
              <TableHeaderCell>Messages</TableHeaderCell>
              <TableHeaderCell>Last received</TableHeaderCell>
              <ActionsHeader />
            </TableRow>
          </TableHead>
          <TableBody role="rowgroup">
            <For each={mailboxes} by={(mailbox) => mailbox.address}>
              {(mailbox) => (
                <TableRow key={mailbox.address}>
                  <TableCell>
                    <Link href={mailboxPath(mailbox.address)}>
                      {mailbox.address}
                    </Link>
                  </TableCell>
                  <TableCell>
                    {formatCount(mailbox.message_count, 'message')}
                  </TableCell>
                  <TableCell>
                    {mailbox.last_received_at ? (
                      <Timestamp
                        value={mailbox.last_received_at}
                        relative={formatRelativeTime(mailbox.last_received_at)}
                      />
                    ) : (
                      'Never'
                    )}
                  </TableCell>
                  <DeleteCell
                    label={`Delete mailbox ${mailbox.address}`}
                    onDelete={() => remover.open({ mailbox: mailbox.address })}
                  />
                </TableRow>
              )}
            </For>
          </TableBody>
        </Table>
      </DataTableSection>

      <MailboxDeleteDialog
        target={remover.target()}
        onCancel={() => remover.cancel()}
        onConfirm={() => remover.confirm()}
      />
    </>
  );
}
