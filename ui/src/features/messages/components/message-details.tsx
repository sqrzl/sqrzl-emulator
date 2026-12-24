import { state } from '@askrjs/askr';
import { resource } from '@askrjs/askr/resources';
import { DownloadIcon } from '@askrjs/lucide';
import {
  Badge,
  Block,
  Button,
  FieldError,
  Heading,
  Text,
} from '@askrjs/themes/components';
import type { MessageDetail, MessageAttachmentSummary } from '@/adapters/api.g';
import { formatByteCount, formatRelativeTime } from '@/shared/format';
import { saveDownload } from '@/shared/download';
import { statusTone } from '@/shared/status';
import DetailResource from '@/components/data-display/detail-resource';
import DetailSection from '@/components/data-display/detail-section';
import FileTable from '@/components/data-display/file-table';
import SummaryTable from '@/components/data-display/summary-table';
import Timestamp from '@/components/data-display/timestamp';
import { formatAddressList } from '../format';
import {
  downloadMessageAttachment,
  downloadMessageContent,
  getMessageDetail,
} from '../messages.query';
import SesEventsPanel from './ses-events-panel';

export default function MessageDetails({
  mailboxName,
  messageId,
}: {
  mailboxName: string;
  messageId: string;
}) {
  const detail = resource(
    ({ signal }) =>
      getMessageDetail({ mailbox: mailboxName, messageId, signal }),
    [mailboxName, messageId]
  );

  return (
    <DetailResource result={detail} errorTitle="Message could not load">
      {(message) => <MailContent message={message} refresh={detail.refresh} />}
    </DetailResource>
  );
}

function MailContent({
  message,
  refresh,
}: {
  message: MessageDetail;
  refresh: () => void;
}) {
  const [pending, setPending] = state<string | null>(null);
  const [error, setError] = state('');
  const { mailbox, message_id: messageId } = message;

  async function download(attachment?: MessageAttachmentSummary) {
    if (pending() !== null) return;
    const filename = attachment?.filename ?? `${messageId}.eml`;
    setPending(filename);
    setError('');
    try {
      const blob = attachment
        ? await downloadMessageAttachment({ mailbox, messageId, filename })
        : await downloadMessageContent({ mailbox, messageId });
      saveDownload(blob, filename);
    } catch (caught) {
      setError(
        caught instanceof Error
          ? caught.message
          : `Could not download ${filename}.`
      );
    } finally {
      setPending(null);
    }
  }

  return (
    <Block direction="column" gap="lg">
      <Block direction="column" gap="sm">
        <Block direction="row" align="center" gap="sm" wrap>
          <Heading level={2} size="xl" wrap="anywhere">
            {message.subject || '(no subject)'}
          </Heading>
          <Badge variant={statusTone(message.delivery_state)}>
            {message.delivery_state}
          </Badge>
        </Block>
        <Text size="sm" tone="muted" wrap="anywhere">
          {formatAddressList([message.from])} ·{' '}
          <Timestamp
            value={message.received_at}
            relative={formatRelativeTime(message.received_at)}
            detailed
          />
        </Text>
        {message.delivery_detail ? (
          <Text tone="muted" wrap="anywhere">
            {message.delivery_detail}
          </Text>
        ) : null}
      </Block>
      {error() ? <FieldError role="alert">{error()}</FieldError> : null}
      <DetailSection
        id="mail-message-body-title"
        title="Body"
        actions={
          <Button
            variant="secondary"
            disabled={pending() !== null}
            onPress={() => void download()}
          >
            <DownloadIcon aria-hidden="true" />
            {pending() === `${messageId}.eml`
              ? 'Downloading…'
              : 'Download raw content'}
          </Button>
        }
      >
        {message.body_text ? (
          <pre data-sqrzl-slot="text-payload">{message.body_text}</pre>
        ) : null}
        {message.body_html ? (
          <details open={!message.body_text}>
            <summary>HTML source</summary>
            <pre data-sqrzl-slot="text-payload">{message.body_html}</pre>
          </details>
        ) : null}
        {!message.body_text && !message.body_html ? (
          <Text tone="muted">No message body.</Text>
        ) : null}
      </DetailSection>

      <DetailSection id="mail-message-attachments-title" title="Attachments">
        {message.attachments.length > 0 ? (
          <FileTable
            files={message.attachments.map((attachment) => ({
              id: attachment.filename,
              name: attachment.filename,
              contentType: attachment.content_type,
              size: formatByteCount(attachment.size),
              action: (
                <Button
                  variant="secondary"
                  disabled={pending() !== null}
                  onPress={() => void download(attachment)}
                >
                  <DownloadIcon aria-hidden="true" />
                  {pending() === attachment.filename
                    ? 'Downloading…'
                    : 'Download'}
                </Button>
              ),
            }))}
          />
        ) : (
          <Text tone="muted">No attachments.</Text>
        )}
      </DetailSection>

      {message.source_protocol === 'ses' ? (
        <SesEventsPanel
          messageId={messageId}
          configurationSet={message.configuration_set_name}
          onSimulated={refresh}
        />
      ) : null}

      <MailMetadata message={message} />
    </Block>
  );
}

function MailMetadata({ message }: { message: MessageDetail }) {
  const headers = Object.entries(message.headers);
  const tags = message.email_tags ?? [];
  const rows: Array<[string, string]> = [
    ['From', formatAddressList([message.from])],
    ['To', formatAddressList(message.to)],
    ['CC', formatAddressList(message.cc)],
    ['BCC', formatAddressList(message.bcc)],
    ['Mailbox', message.mailbox],
    ['Message ID', message.message_id],
    ['Source protocol', message.source_protocol.toUpperCase()],
    ['Thread ID', message.thread_id ?? '—'],
  ];
  if (message.configuration_set_name) {
    rows.push(['Configuration set', message.configuration_set_name]);
  }

  return (
    <>
      <DetailSection id="mail-message-summary-title" title="Summary">
        <SummaryTable rows={rows} />
      </DetailSection>
      {tags.length > 0 ? (
        <DetailSection id="mail-message-tags-title" title="Email tags">
          <SummaryTable rows={tags.map((tag) => [tag.name, tag.value])} />
        </DetailSection>
      ) : null}
      <DetailSection id="mail-message-headers-title" title="Headers">
        {headers.length > 0 ? (
          <SummaryTable rows={headers} />
        ) : (
          <Text tone="muted">No headers captured.</Text>
        )}
      </DetailSection>
    </>
  );
}
