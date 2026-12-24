import { selector, state } from '@askrjs/askr';
import { For, Show } from '@askrjs/askr/control';
import { Badge } from '@askrjs/themes/components';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeaderCell,
  TableRow,
} from '@askrjs/themes/components';
import { createMutation } from '@askrjs/askr/data';
import { MessageSummary } from '@/adapters/api.g';
import { createCursorList } from '@/shared/cursor-list';
import { createDeleteTarget } from '@/shared/delete-target';
import { mailboxListKey } from '@/features/mailboxes';
import { mailboxMessagesListKey } from '../keys';
import { deleteMessage, listMessagePage } from '../messages.query';
import { formatRelativeTime } from '@/shared/format';
import { mailMessagePath } from '@/shared/routes';
import { statusTone } from '@/shared/status';
import {
  ActionsHeader,
  DeleteCell,
} from '@/components/collections/row-actions';
import MessageLink from '@/components/collections/message-link';
import DataTableSection from '@/components/collections/data-table-section';
import Timestamp from '@/components/data-display/timestamp';
import MessageDeleteDialog from './message-delete-dialog';
import MessageDetails from './message-details';

import { formatAddressList } from '../format';

export default function MessageTable({ mailboxName }: { mailboxName: string }) {
  const [expandedMessageId, setExpandedMessageId] = state<string | null>(null);
  const expanded = selector(expandedMessageId);

  function toggleMessage(id: string) {
    setExpandedMessageId((current) => (current === id ? null : id));
  }

  const list = createCursorList<MessageSummary>(
    mailboxMessagesListKey(mailboxName),
    'search',
    ({ next, search, signal }) =>
      listMessagePage({
        mailbox: mailboxName,
        next,
        search,
        signal,
      })
  );

  const remove = createMutation({
    action: (target: { mailbox: string; messageId: string }, { signal }) =>
      deleteMessage({
        mailbox: target.mailbox,
        messageId: target.messageId,
        signal,
      }),
    affects: () => [mailboxMessagesListKey(mailboxName), mailboxListKey],
    afterSuccess: 'invalidate',
  });

  const remover = createDeleteTarget<{ mailbox: string; messageId: string }>({
    keyOf: (id) => `${id.mailbox}:${id.messageId}`,
    remove: async (id) => {
      await remove.execute(id);
    },
    removeError: 'Message could not be deleted.',
  });

  const messages = list.items();
  const hasSearch = list.search().length > 0;

  return (
    <>
      <DataTableSection
        searchInputId="mail-message-search"
        searchLabel="Search messages"
        list={list}
        emptyTitle={hasSearch ? 'No messages match this search' : 'No messages'}
        emptyDescription={
          hasSearch
            ? 'Try a different subject or sender and retry the search.'
            : 'No captured messages yet for this mailbox.'
        }
        errorTitle="Messages could not load"
      >
        <Table role="table">
          <TableHead role="rowgroup">
            <TableRow>
              <TableHeaderCell>Subject</TableHeaderCell>
              <TableHeaderCell>From</TableHeaderCell>
              <TableHeaderCell>To</TableHeaderCell>
              <TableHeaderCell>Received</TableHeaderCell>
              <TableHeaderCell>State</TableHeaderCell>
              <ActionsHeader />
            </TableRow>
          </TableHead>
          <TableBody role="rowgroup">
            <For each={messages} by={(message) => message.message_id}>
              {(message) => (
                <>
                  <TableRow
                    aria-expanded={expanded(message.message_id)}
                    key={message.message_id}
                  >
                    <MessageLink
                      href={mailMessagePath(mailboxName, message.message_id)}
                      label={message.subject || '(no subject)'}
                      description={`message ${message.message_id}`}
                      expanded={expanded(message.message_id)}
                      onToggle={() => toggleMessage(message.message_id)}
                      detailsId={`mail-message-inline-${message.message_id}`}
                    />
                    <TableCell data-sqrzl-slot="collection-preview">
                      <span data-sqrzl-slot="compact-label">From </span>
                      {formatAddressList([message.from])}
                    </TableCell>
                    <TableCell data-sqrzl-slot="collection-preview">
                      <span data-sqrzl-slot="compact-label">To </span>
                      {formatAddressList(message.to ?? [])}
                    </TableCell>
                    <TableCell>
                      <Timestamp
                        value={message.received_at}
                        relative={formatRelativeTime(message.received_at)}
                      />
                    </TableCell>
                    <TableCell>
                      <Badge variant={statusTone(message.delivery_state)}>
                        {message.delivery_state}
                      </Badge>
                    </TableCell>
                    <DeleteCell
                      label={`Delete message ${message.message_id}`}
                      onDelete={() =>
                        remover.open({
                          mailbox: mailboxName,
                          messageId: message.message_id,
                        })
                      }
                    />
                  </TableRow>
                  <Show when={expanded(message.message_id)}>
                    <TableRow key={`${message.message_id}-details`}>
                      <TableCell
                        data-sqrzl-slot="collection-details"
                        colSpan={6}
                      >
                        <div
                          id={`mail-message-inline-${message.message_id}`}
                          data-sqrzl-slot="inline-message-details"
                        >
                          <MessageDetails
                            mailboxName={mailboxName}
                            messageId={message.message_id}
                          />
                        </div>
                      </TableCell>
                    </TableRow>
                  </Show>
                </>
              )}
            </For>
          </TableBody>
        </Table>
      </DataTableSection>

      <MessageDeleteDialog
        target={remover.target()}
        onCancel={() => remover.cancel()}
        onConfirm={() => remover.confirm()}
      />
    </>
  );
}
