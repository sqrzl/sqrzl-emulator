import { selector, state } from '@askrjs/askr';
import { For, Show } from '@askrjs/askr/control';
import { createMutation } from '@askrjs/askr/data';
import { Badge } from '@askrjs/themes/components';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeaderCell,
  TableRow,
} from '@askrjs/themes/components';
import type { TextMessage } from '@/adapters/api.g';
import { createCursorList } from '@/shared/cursor-list';
import { createDeleteTarget } from '@/shared/delete-target';
import { textConversationListKey } from '@/features/text-conversations';
import { textMessageListKey } from '../keys';
import { deleteTextMessage, listTextMessagePage } from '../messages.query';
import { formatRelativeTime, formatTextProvider } from '@/shared/format';
import { textMessagePath } from '@/shared/routes';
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

export default function MessageTable({ peer }: { peer: string }) {
  const [expandedMessageId, setExpandedMessageId] = state<string | null>(null);
  const expanded = selector(expandedMessageId);

  function toggleMessage(id: string) {
    setExpandedMessageId((current) => (current === id ? null : id));
  }

  const key = textMessageListKey(peer);
  const list = createCursorList<TextMessage>(
    key,
    'search',
    ({ next, search, signal }) =>
      listTextMessagePage({ peer, next, search, signal })
  );
  const remove = createMutation({
    action: (target: { id: string }, { signal }) =>
      deleteTextMessage({ peer, messageId: target.id, signal }),
    affects: () => [key, textConversationListKey],
    afterSuccess: 'invalidate',
  });
  const remover = createDeleteTarget<{ id: string }>({
    keyOf: (target) => target.id,
    remove: async (target) => {
      await remove.execute(target);
    },
    removeError: 'Text message could not be deleted.',
  });
  const items = list.items();
  return (
    <>
      <DataTableSection
        searchInputId="text-message-search"
        searchLabel="Search messages"
        list={list}
        emptyTitle={
          list.search()
            ? 'No messages match this search'
            : 'No messages in this conversation'
        }
        emptyDescription={
          list.search()
            ? 'Try another sender, recipient, or body.'
            : 'Simulate an inbound text or send through a provider API.'
        }
        errorTitle="Text messages could not load"
      >
        <Table role="table">
          <TableHead role="rowgroup">
            <TableRow>
              <TableHeaderCell>Body</TableHeaderCell>
              <TableHeaderCell>Direction</TableHeaderCell>
              <TableHeaderCell>Time</TableHeaderCell>
              <TableHeaderCell>Provider</TableHeaderCell>
              <TableHeaderCell>Channel</TableHeaderCell>
              <TableHeaderCell>Status</TableHeaderCell>
              <ActionsHeader />
            </TableRow>
          </TableHead>
          <TableBody role="rowgroup">
            <For each={items} by={(item) => item.message_id}>
              {(item) => (
                <>
                  <TableRow
                    aria-expanded={expanded(item.message_id)}
                    key={item.message_id}
                  >
                    <MessageLink
                      href={textMessagePath(peer, item.message_id)}
                      label={item.body || '(no body)'}
                      description={`text message ${item.message_id}`}
                      expanded={expanded(item.message_id)}
                      onToggle={() => toggleMessage(item.message_id)}
                      detailsId={`text-message-inline-${item.message_id}`}
                    />
                    <TableCell>
                      {item.direction === 'inbound'
                        ? 'Inbound ←'
                        : 'Outbound →'}
                    </TableCell>
                    <TableCell>
                      <Timestamp
                        value={item.created_at}
                        relative={formatRelativeTime(item.created_at)}
                      />
                    </TableCell>
                    <TableCell>
                      <Badge variant="secondary">
                        {formatTextProvider(item.provider)}
                      </Badge>
                    </TableCell>
                    <TableCell>
                      <Badge variant="outline">
                        {item.channel.toUpperCase()}
                      </Badge>
                    </TableCell>
                    <TableCell>
                      <Badge variant={statusTone(item.delivery_state)}>
                        {item.delivery_state}
                      </Badge>
                    </TableCell>
                    <DeleteCell
                      label={`Delete text message ${item.message_id}`}
                      onDelete={() => remover.open({ id: item.message_id })}
                    />
                  </TableRow>
                  <Show when={expanded(item.message_id)}>
                    <TableRow key={`${item.message_id}-details`}>
                      <TableCell
                        data-sqrzl-slot="collection-details"
                        colSpan={7}
                      >
                        <div
                          id={`text-message-inline-${item.message_id}`}
                          data-sqrzl-slot="inline-message-details"
                        >
                          <MessageDetails
                            peer={peer}
                            messageId={item.message_id}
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
