import { For } from '@askrjs/askr/control';
import { createMutation } from '@askrjs/askr/data';
import { Link } from '@askrjs/askr/router';
import { Badge, Block } from '@askrjs/themes/components';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeaderCell,
  TableRow,
} from '@askrjs/themes/components';
import type { TextConversation } from '@/adapters/api.g';
import { createCursorList } from '@/shared/cursor-list';
import { createDeleteTarget } from '@/shared/delete-target';
import { textConversationListKey } from '../keys';
import {
  deleteTextConversation,
  listTextConversationPage,
} from '../conversations.query';
import {
  formatCount,
  formatRelativeTime,
  formatTextProvider,
} from '@/shared/format';
import { textConversationPath } from '@/shared/routes';
import {
  ActionsHeader,
  DeleteCell,
} from '@/components/collections/row-actions';
import DataTableSection from '@/components/collections/data-table-section';
import Timestamp from '@/components/data-display/timestamp';
import ConversationDeleteDialog from './conversation-delete-dialog';

export default function ConversationTable() {
  const list = createCursorList<TextConversation>(
    textConversationListKey,
    'search',
    ({ next, search, signal }) =>
      listTextConversationPage({ next, search, signal })
  );
  const remove = createMutation({
    action: (target: { id: string }, { signal }) =>
      deleteTextConversation({ peer: target.id, signal }),
    affects: () => [textConversationListKey],
    afterSuccess: 'invalidate',
  });
  const remover = createDeleteTarget<{ id: string }>({
    keyOf: (target) => target.id,
    remove: async (target) => {
      await remove.execute(target);
    },
    removeError: 'Conversation could not be deleted.',
  });
  const items = list.items();

  return (
    <>
      <DataTableSection
        searchInputId="text-conversation-search"
        searchLabel="Search text conversations"
        list={list}
        emptyTitle={
          list.search()
            ? 'No conversations match this search'
            : 'No text conversations yet'
        }
        emptyDescription={
          list.search()
            ? 'Try another phone number or message body.'
            : 'Send a provider message or simulate an inbound text to begin.'
        }
        errorTitle="Text conversations could not load"
      >
        <Table role="table">
          <TableHead role="rowgroup">
            <TableRow>
              <TableHeaderCell>Peer</TableHeaderCell>
              <TableHeaderCell>Provider</TableHeaderCell>
              <TableHeaderCell>Last message</TableHeaderCell>
              <TableHeaderCell>Updated</TableHeaderCell>
              <TableHeaderCell>Messages</TableHeaderCell>
              <ActionsHeader />
            </TableRow>
          </TableHead>
          <TableBody role="rowgroup">
            <For each={items} by={(item) => item.peer}>
              {(item) => (
                <TableRow key={item.peer}>
                  <TableCell>
                    <Link href={textConversationPath(item.peer)}>
                      {item.peer}
                    </Link>
                  </TableCell>
                  <TableCell>
                    <Badge variant="secondary">
                      {formatTextProvider(item.provider)}
                    </Badge>
                  </TableCell>
                  <TableCell data-sqrzl-slot="collection-preview">
                    <Block direction="row" gap="xs" align="start">
                      <span aria-label={item.last_direction}>
                        {item.last_direction === 'inbound' ? '←' : '→'}
                      </span>{' '}
                      <span data-sqrzl-slot="message-preview">
                        {item.last_message_body || 'No body'}
                      </span>
                    </Block>
                  </TableCell>
                  <TableCell>
                    <Timestamp
                      value={item.last_message_at}
                      relative={formatRelativeTime(item.last_message_at)}
                    />
                  </TableCell>
                  <TableCell>
                    {formatCount(item.message_count, 'message')}
                  </TableCell>
                  <DeleteCell
                    label={`Delete text conversation ${item.peer}`}
                    onDelete={() => remover.open({ id: item.peer })}
                  />
                </TableRow>
              )}
            </For>
          </TableBody>
        </Table>
      </DataTableSection>
      <ConversationDeleteDialog
        target={remover.target()}
        onCancel={() => remover.cancel()}
        onConfirm={() => remover.confirm()}
      />
    </>
  );
}
