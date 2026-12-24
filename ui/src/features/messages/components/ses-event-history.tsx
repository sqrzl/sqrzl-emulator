import { state } from '@askrjs/askr';
import { For } from '@askrjs/askr/control';
import { resource } from '@askrjs/askr/resources';
import {
  Badge,
  Block,
  Button,
  FieldError,
  Text,
  Toolbar,
} from '@askrjs/themes/components';
import type { SesEventRecord } from '@/adapters/api.g';
import Timestamp from '@/components/data-display/timestamp';
import { formatRelativeTime } from '@/shared/format';
import { statusTone } from '@/shared/status';
import { listSesEvents } from '../ses-events.query';

export default function EventHistory({ messageId }: { messageId: string }) {
  const [cursor, setCursor] = state<string | null>(null);
  const [previous, setPrevious] = state<Array<string | null>>([]);
  const events = resource(
    ({ signal }) => listSesEvents(messageId, signal, cursor() ?? undefined),
    [messageId, cursor()]
  );
  const next = events.value?.next;

  function refreshEvents() {
    setPrevious([]);
    if (cursor() === null) events.refresh();
    else setCursor(null);
  }

  return (
    <Block direction="column" gap="sm">
      <Toolbar
        title="Event history"
        actions={
          <Button
            variant="secondary"
            disabled={events.pending}
            onPress={refreshEvents}
          >
            Refresh events
          </Button>
        }
      />
      {events.error ? (
        <FieldError role="alert">
          Event history could not load. Use Refresh events to retry.
        </FieldError>
      ) : null}
      {events.pending ? <Text role="status">Loading events…</Text> : null}
      {events.value && events.value.items.length === 0 ? (
        <Text tone="muted">No simulated events for this message.</Text>
      ) : null}
      <For each={events.value?.items ?? []} by={(item) => item.event_id}>
        {(item) => <EventRecord item={item} />}
      </For>
      {previous().length > 0 || next ? (
        <Block direction="row" gap="sm" wrap>
          <Button
            variant="secondary"
            disabled={events.pending || previous().length === 0}
            onPress={() => {
              const stack = [...previous()];
              const marker = stack.pop();
              setPrevious(stack);
              setCursor(marker ?? null);
            }}
          >
            Previous events
          </Button>
          <Button
            variant="secondary"
            disabled={events.pending || !next}
            onPress={() => {
              if (!next) return;
              setPrevious([...previous(), cursor()]);
              setCursor(next);
            }}
          >
            Next events
          </Button>
        </Block>
      ) : null}
    </Block>
  );
}

function EventRecord({ item }: { item: SesEventRecord }) {
  const callback = item.callback;
  return (
    <Block
      as="article"
      aria-label={`SES ${item.event_type} ${item.event_id}`}
      direction="column"
      gap="sm"
      padding="md"
      border
      radius="lg"
    >
      <Block direction="row" wrap gap="sm" align="center">
        <Text weight="medium">{item.event_type}</Text>
        <Badge variant={statusTone(item.state ?? 'completed')}>
          {item.state ?? 'completed'}
        </Badge>
        <Text size="sm" tone="muted">
          <Timestamp
            value={item.created_at}
            relative={formatRelativeTime(item.created_at)}
            detailed
          />
        </Text>
      </Block>
      <Text size="sm" tone="muted" wrap="anywhere">
        Event ID: {item.event_id}
      </Text>
      {item.state === 'pending' || callback?.state === 'pending' ? (
        <Text role="status" tone="warning">
          Delivery status is uncertain. Check the receiver before creating
          another event. This callback will not be resent automatically.
        </Text>
      ) : null}
      {callback ? (
        <>
          <Text size="sm" wrap="anywhere">
            Callback: {callback.state} · {callback.url} · HTTP{' '}
            {callback.response_status ?? 'unconfirmed'}
          </Text>
          {callback.error ? <Text tone="danger">{callback.error}</Text> : null}
          <details>
            <summary>Callback request and response</summary>
            <pre data-sqrzl-slot="text-payload">
              {JSON.stringify(
                {
                  headers: callback.request_headers,
                  body: callback.request_body,
                  response: callback.response_body,
                },
                null,
                2
              )}
            </pre>
          </details>
        </>
      ) : null}
      <details>
        <summary>Event payload</summary>
        <pre data-sqrzl-slot="text-payload">
          {JSON.stringify(item.record, null, 2)}
        </pre>
      </details>
    </Block>
  );
}
