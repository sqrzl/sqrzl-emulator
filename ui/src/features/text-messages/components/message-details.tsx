import { state } from '@askrjs/askr';
import { For } from '@askrjs/askr/control';
import { createMutation } from '@askrjs/askr/data';
import { resource } from '@askrjs/askr/resources';
import { DownloadIcon, ExternalLinkIcon, RefreshCwIcon } from '@askrjs/lucide';
import {
  Badge,
  Block,
  Button,
  FieldError,
  Text,
} from '@askrjs/themes/components';
import type {
  TextCallbackAttempt,
  TextMedia,
  TextMessageDetail,
} from '@/adapters/api.g';
import { textConversationListKey } from '@/features/text-conversations';
import { textMessageListKey } from '../keys';
import {
  downloadTextMedia,
  getTextMessageDetail,
  retryTextCallback,
  transitionTextDelivery,
} from '../messages.query';
import {
  formatByteCount,
  formatRelativeTime,
  formatTextProvider,
} from '@/shared/format';
import { saveDownload } from '@/shared/download';
import { statusTone } from '@/shared/status';
import DetailResource from '@/components/data-display/detail-resource';
import DetailSection from '@/components/data-display/detail-section';
import FileTable from '@/components/data-display/file-table';
import SummaryTable from '@/components/data-display/summary-table';
import Timestamp from '@/components/data-display/timestamp';

export default function MessageDetails({
  peer,
  messageId,
}: {
  peer: string;
  messageId: string;
}) {
  const detail = resource(
    ({ signal }) => getTextMessageDetail({ peer, messageId, signal }),
    [peer, messageId]
  );
  const [action, setAction] = state('');
  const [error, setError] = state('');
  const delivery = createMutation({
    action: (state: 'delivered' | 'failed', { signal }) =>
      transitionTextDelivery({ messageId, state, signal }),
    affects: () => [textMessageListKey(peer), textConversationListKey],
    afterSuccess: 'invalidate',
  });

  async function run(id: string, operation: () => Promise<void>) {
    if (action()) return;
    setAction(id);
    setError('');
    try {
      await operation();
    } catch (caught) {
      setError(
        caught instanceof Error
          ? caught.message
          : 'The operation could not complete.'
      );
    } finally {
      setAction('');
    }
  }

  function transition(next: 'delivered' | 'failed') {
    return run(next, async () => {
      await delivery.execute(next);
      detail.refresh();
    });
  }

  function retry(attemptId: string) {
    return run(attemptId, async () => {
      await retryTextCallback({ attemptId });
      detail.refresh();
    });
  }

  function download(media: TextMedia) {
    return run(media.media_id, async () => {
      const blob = await downloadTextMedia({
        peer,
        messageId,
        mediaId: media.media_id,
      });
      saveDownload(blob, media.filename);
    });
  }

  return (
    <DetailResource result={detail} errorTitle="Text message could not load">
      {(message) => (
        <>
          {error() ? <FieldError role="alert">{error()}</FieldError> : null}
          <Block direction="row" wrap gap="sm" align="center">
            <Badge variant={statusTone(message.delivery_state)}>
              {message.delivery_state}
            </Badge>
            <Text size="sm" tone="muted">
              {message.direction === 'inbound' ? 'Inbound' : 'Outbound'}{' '}
              {message.channel.toUpperCase()} ·{' '}
              {formatTextProvider(message.provider)}
            </Text>
          </Block>
          <DetailSection
            id="text-body-title"
            title="Body"
            actions={
              message.direction === 'outbound' &&
              message.delivery_state === 'accepted' ? (
                <Block
                  direction="row"
                  gap="sm"
                  wrap
                  data-sqrzl-slot="storage-detail-actions"
                >
                  <Button
                    disabled={Boolean(action()) || detail.pending}
                    onPress={() => void transition('delivered')}
                  >
                    {action() === 'delivered' ? 'Updating…' : 'Mark delivered'}
                  </Button>
                  <Button
                    variant="destructive"
                    disabled={Boolean(action()) || detail.pending}
                    onPress={() => void transition('failed')}
                  >
                    {action() === 'failed' ? 'Updating…' : 'Mark failed'}
                  </Button>
                </Block>
              ) : null
            }
          >
            <pre data-sqrzl-slot="text-payload">
              {message.body || '(empty body)'}
            </pre>
          </DetailSection>

          <MediaSection
            mediaFiles={message.media}
            pending={action()}
            onDownload={download}
          />
          <DetailSection id="text-callback-title" title="Callback attempts">
            <For
              each={message.callback_attempts}
              by={(attempt) => attempt.attempt_id}
              fallback={<Text tone="muted">No callbacks attempted.</Text>}
            >
              {(attempt) => (
                <CallbackAttempt
                  attempt={attempt}
                  pending={action}
                  onRetry={retry}
                />
              )}
            </For>
          </DetailSection>
          <MessageSummary message={message} />
        </>
      )}
    </DetailResource>
  );
}

function MediaSection({
  mediaFiles,
  pending,
  onDownload,
}: {
  mediaFiles: TextMedia[];
  pending: string;
  onDownload: (media: TextMedia) => Promise<void>;
}) {
  return (
    <DetailSection id="text-media-title" title="Media">
      {mediaFiles.length > 0 ? (
        <FileTable
          files={mediaFiles.map((media) => ({
            id: media.media_id,
            name: media.filename,
            contentType: media.content_type,
            size:
              media.size === null || media.size === undefined
                ? 'External'
                : formatByteCount(media.size),
            action: media.external_url ? (
              <Button variant="secondary" asChild>
                <a href={media.external_url} target="_blank" rel="noreferrer">
                  <ExternalLinkIcon aria-hidden="true" /> Open external media
                </a>
              </Button>
            ) : (
              <Button
                variant="secondary"
                disabled={Boolean(pending)}
                onPress={() => void onDownload(media)}
              >
                <DownloadIcon aria-hidden="true" />
                {pending === media.media_id ? 'Downloading…' : 'Download'}
              </Button>
            ),
          }))}
        />
      ) : (
        <Text tone="muted">No media attached.</Text>
      )}
    </DetailSection>
  );
}

function MessageSummary({ message }: { message: TextMessageDetail }) {
  return (
    <DetailSection id="text-summary-title" title="Summary">
      <SummaryTable
        rows={[
          ['From', message.from],
          ['To', message.to],
          [
            'Created',
            <Timestamp
              value={message.created_at}
              relative={formatRelativeTime(message.created_at)}
              detailed
            />,
          ],
          ['Message ID', message.message_id],
          ['Provider message ID', message.provider_message_id],
          ['Batch ID', message.batch_id ?? '—'],
        ]}
      />
    </DetailSection>
  );
}

function CallbackAttempt({
  attempt,
  pending,
  onRetry,
}: {
  attempt: TextCallbackAttempt;
  pending: () => string;
  onRetry: (attemptId: string) => Promise<void>;
}) {
  return (
    <Block
      as="article"
      direction="column"
      gap="sm"
      padding="md"
      border
      radius="lg"
    >
      <Block direction="row" wrap align="center" justify="between" gap="sm">
        <Block direction="row" wrap align="center" gap="sm">
          <Text weight="medium">
            {attempt.kind === 'delivery' ? 'Delivery' : 'Inbound'}
          </Text>
          <Badge variant={statusTone(attempt.state)}>{attempt.state}</Badge>
          <Text size="sm" tone="muted">
            {attempt.response_status
              ? `HTTP ${attempt.response_status}`
              : 'No response'}{' '}
            ·{' '}
            <Timestamp
              value={attempt.attempted_at}
              relative={formatRelativeTime(attempt.attempted_at)}
            />
          </Text>
        </Block>
        <Button
          variant="secondary"
          disabled={Boolean(pending())}
          onPress={() => void onRetry(attempt.attempt_id)}
        >
          <RefreshCwIcon aria-hidden="true" />
          {pending() === attempt.attempt_id ? 'Retrying…' : 'Retry'}
        </Button>
      </Block>
      {attempt.error ? (
        <Text tone="danger" wrap="anywhere">
          {attempt.error}
        </Text>
      ) : null}
      <details>
        <summary>Inspect payload</summary>
        <Block direction="column" gap="sm">
          <Text size="sm" wrap="anywhere">
            {attempt.url}
          </Text>
          <Text size="sm" tone="muted" wrap="anywhere">
            Attempt {attempt.attempt_id}{' '}
            {attempt.retry_of ? `· Retry of ${attempt.retry_of}` : ''}
          </Text>
          <Text weight="medium" size="sm">
            Request
          </Text>
          <pre data-sqrzl-slot="text-payload">{attempt.request_body}</pre>
          <Text weight="medium" size="sm">
            Response
          </Text>
          <pre data-sqrzl-slot="text-payload">
            {attempt.response_body ?? '(no response body)'}
          </pre>
        </Block>
      </details>
    </Block>
  );
}
