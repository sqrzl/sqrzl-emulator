import { state } from '@askrjs/askr';
import { For } from '@askrjs/askr/control';
import { createMutation } from '@askrjs/askr/data';
import { resource } from '@askrjs/askr/resources';
import {
  Block,
  Button,
  Field,
  FieldError,
  Input,
  Label,
  Select,
  SelectTrigger,
  SelectValue,
  SelectPortal,
  SelectContent,
  SelectItem,
  SelectItemText,
  Text,
  Toolbar,
  AlertDialog,
  AlertDialogPortal,
  AlertDialogOverlay,
  AlertDialogContent,
} from '@askrjs/themes/components';
import type { SesEventType, SimulateSesEventRequest } from '@/adapters/api.g';
import DialogHeader from '@/components/dialog/dialog-header';
import DialogFooter from '@/components/dialog/dialog-footer';
import {
  getSesDestination,
  saveSesDestination,
  deleteSesDestination,
  simulateSesEvent,
} from '../ses-events.query';
import EventHistory from './ses-event-history';
import { allMailboxMessagesKey } from '../keys';

const eventTypes: SesEventType[] = [
  'Send',
  'Delivery',
  'Bounce',
  'Complaint',
  'Reject',
  'DeliveryDelay',
  'Rendering Failure',
];

export default function SesEventsPanel({
  messageId,
  configurationSet,
  onSimulated,
}: {
  messageId: string;
  configurationSet?: string | null;
  onSimulated?: () => void;
}) {
  const [eventType, setEventType] = state<SesEventType>('Delivery');
  const [pending, setPending] = state(false);
  const [error, setError] = state('');
  const [notice, setNotice] = state('');
  const [revision, setRevision] = state(0);
  const simulation = createMutation({
    action: (body: SimulateSesEventRequest, { signal }) =>
      simulateSesEvent(body, signal),
    affects: () => [allMailboxMessagesKey],
    afterSuccess: 'invalidate',
  });
  // Reuse the exact request after a lost response to avoid sending a duplicate callback.
  const [retryRequest, setRetryRequest] = state<SimulateSesEventRequest | null>(
    null
  );

  async function run(action: () => Promise<string>) {
    if (pending()) return;
    setPending(true);
    setError('');
    setNotice('');
    try {
      setNotice(await action());
    } catch (caught) {
      setError(
        caught instanceof Error
          ? caught.message
          : 'The operation could not complete.'
      );
    } finally {
      setPending(false);
    }
  }

  function simulate() {
    return run(async () => {
      const body = retryRequest() ?? {
        message_id: messageId,
        event_type: eventType(),
        request_id: crypto.randomUUID(),
      };
      setRetryRequest(body);
      const result = await simulation.execute(body);
      setRetryRequest(null);
      setRevision((value) => value + 1);
      onSimulated?.();
      return result.state === 'pending'
        ? 'Delivery status is uncertain. This event will not be resent automatically.'
        : 'Event recorded.';
    });
  }

  return (
    <section aria-label="SES event publishing" data-sqrzl-slot="detail-section">
      <Block direction="column" gap="md">
        <Toolbar title="SES event publishing" />
        {configurationSet ? (
          <Destination
            messageId={messageId}
            configurationSet={configurationSet}
            pending={pending()}
            error={error()}
            run={run}
          />
        ) : (
          <Text tone="muted" size="sm">
            This message has no configuration set. Events are recorded locally.
          </Text>
        )}
        <Block rowFrom="md" gap="sm" align={{ base: 'stretch', md: 'end' }}>
          <Block grow maxWidth="sm" data-sqrzl-slot="ses-field">
            <Field>
              <Label for={`ses-event-${messageId}`}>Event type</Label>
              <Select
                id={`ses-event-${messageId}`}
                value={eventType()}
                disabled={pending() || Boolean(retryRequest())}
                onValueChange={(value) => setEventType(value as SesEventType)}
              >
                <SelectTrigger aria-label="SES event type">
                  <SelectValue />
                </SelectTrigger>
                <SelectPortal>
                  <SelectContent>
                    <For each={eventTypes} by={(type) => type}>
                      {(type) => (
                        <SelectItem value={type}>
                          <SelectItemText>{type}</SelectItemText>
                        </SelectItem>
                      )}
                    </For>
                  </SelectContent>
                </SelectPortal>
              </Select>
            </Field>
          </Block>
          <Button disabled={pending()} onPress={() => void simulate()}>
            {pending()
              ? 'Working…'
              : retryRequest()
                ? 'Retry same event'
                : 'Simulate event'}
          </Button>
        </Block>
        {retryRequest() && !pending() ? (
          <Text tone="muted" size="sm">
            The previous response was unconfirmed. Retrying reuses the same
            event ID.
          </Text>
        ) : null}
        {error() ? <FieldError role="alert">{error()}</FieldError> : null}
        {notice() ? <Text role="status">{notice()}</Text> : null}
        <EventHistory key={revision()} messageId={messageId} />
      </Block>
    </section>
  );
}

function Destination({
  messageId,
  configurationSet,
  pending,
  error,
  run,
}: {
  messageId: string;
  configurationSet: string;
  pending: boolean;
  error: string;
  run: (action: () => Promise<string>) => Promise<void>;
}) {
  const destination = resource(
    ({ signal }) => getSesDestination(configurationSet, signal),
    [configurationSet]
  );
  const [callbackUrl, setCallbackUrl] = state<string | null>(null);
  const [removeOpen, setRemoveOpen] = state(false);
  const current = destination.value;
  const url = (callbackUrl() ?? current?.callback_url ?? '').trim();

  function save() {
    return run(async () => {
      await saveSesDestination(configurationSet, {
        callback_url: url,
        queue: current?.queue,
        raw_delivery: current?.raw_delivery,
        event_types: current?.event_types ?? eventTypes,
      });
      setCallbackUrl(null);
      destination.refresh();
      return 'Destination saved.';
    });
  }

  function remove() {
    return run(async () => {
      await deleteSesDestination(configurationSet);
      setCallbackUrl(null);
      setRemoveOpen(false);
      destination.refresh();
      return 'Destination removed.';
    });
  }

  if (destination.error) {
    return (
      <Block direction="row" wrap gap="sm" align="center">
        <FieldError role="alert">Destination could not load.</FieldError>
        <Button onPress={destination.refresh}>Retry destination</Button>
      </Block>
    );
  }
  if (destination.pending)
    return <Text role="status">Loading destination…</Text>;

  return (
    <Block direction="column" gap="sm">
      <Text size="sm" tone="muted">
        Configuration set: {configurationSet}
      </Text>
      {current ? (
        <>
          <Text size="sm" wrap="anywhere">
            Current destination: {current.callback_url}{' '}
            {current.queue ? `· SQS queue ${current.queue}` : ''}
          </Text>
          <Text size="sm" tone="muted">
            Subscribed events: {current.event_types.join(', ')}
          </Text>
        </>
      ) : (
        <Text tone="muted" size="sm">
          No event destination configured.
        </Text>
      )}
      <Block rowFrom="md" gap="sm" align={{ base: 'stretch', md: 'end' }}>
        <Block grow maxWidth="md" data-sqrzl-slot="ses-field">
          <Field>
            <Label for={`ses-url-${messageId}`}>SES callback URL</Label>
            <Input
              id={`ses-url-${messageId}`}
              type="url"
              placeholder="http://127.0.0.1:8080/events"
              disabled={pending}
              value={callbackUrl() ?? current?.callback_url ?? ''}
              onInput={(event) =>
                setCallbackUrl((event.target as HTMLInputElement).value)
              }
            />
          </Field>
        </Block>
        <Block direction="row" wrap gap="sm">
          <Button disabled={pending || !url} onPress={() => void save()}>
            Save destination
          </Button>
          {current ? (
            <Button
              variant="destructive"
              disabled={pending}
              onPress={() => setRemoveOpen(true)}
            >
              Remove destination
            </Button>
          ) : null}
        </Block>
      </Block>
      <AlertDialog open={removeOpen()} onOpenChange={setRemoveOpen}>
        <AlertDialogPortal>
          <AlertDialogOverlay />
          <AlertDialogContent>
            <Block direction="column" gap="md">
              <DialogHeader title="Remove SES destination">
                <p>
                  Remove the callback destination for {configurationSet}?
                  Existing event history is retained.
                </p>
              </DialogHeader>
              {error ? <FieldError role="alert">{error}</FieldError> : null}
              <DialogFooter>
                <Button
                  variant="secondary"
                  disabled={pending}
                  onPress={() => setRemoveOpen(false)}
                >
                  Cancel
                </Button>
                <Button
                  variant="destructive"
                  disabled={pending}
                  onPress={() => void remove()}
                >
                  Confirm removal
                </Button>
              </DialogFooter>
            </Block>
          </AlertDialogContent>
        </AlertDialogPortal>
      </AlertDialog>
    </Block>
  );
}
