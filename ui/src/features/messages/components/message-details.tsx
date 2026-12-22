import { For, Show } from '@askrjs/askr/control';
import { resource } from '@askrjs/askr/resources';
import { state } from '@askrjs/askr';
import { DownloadIcon } from '@askrjs/lucide';
import {
  Badge,
  Button,
  DataTable,
  EmptyState,
  FieldError,
  Spinner,
  Block,
  Text,
  Toolbar,
} from '@askrjs/themes/components';
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeaderCell,
  TableRow,
} from '@askrjs/themes/components';
import {
  MailAddress,
  MessageAttachmentSummary,
  MessageDetail,
  MessageTag,
} from '@/adapters/api.g';
import { formatByteCount, formatRelativeTime } from '@/shared/format';
import { statusTone } from '@/shared/status';
import Timestamp from '@/components/data-display/timestamp';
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
      getMessageDetail({
        mailbox: mailboxName,
        messageId,
        signal,
      }),
    [mailboxName, messageId]
  );

  const [contentDownloadPending, setContentDownloadPending] = state(false);
  const [attachmentDownloadPendingId, setAttachmentDownloadPendingId] = state<
    string | null
  >(null);
  const [downloadError, setDownloadError] = state('');

  function formatMailAddress({ email, name }: MailAddress): string {
    return name ? `${name} <${email}>` : email;
  }

  function formatAddressList(addresses: MailAddress[]): string {
    return addresses.map(formatMailAddress).join(', ') || 'None';
  }

  async function startDownload({
    filename,
    resolve,
  }: {
    filename: string;
    resolve: () => Promise<Blob>;
  }) {
    const blob = await resolve();
    const href = window.URL.createObjectURL(blob);
    const link = document.createElement('a');
    link.href = href;
    link.download = filename;
    document.body.appendChild(link);
    link.click();
    link.remove();
    window.setTimeout(() => {
      window.URL.revokeObjectURL(href);
    }, 0);
  }

  async function downloadContent() {
    if (contentDownloadPending()) {
      return;
    }

    setContentDownloadPending(true);
    setDownloadError('');
    try {
      await startDownload({
        filename: `${messageId}.eml`,
        resolve: () =>
          downloadMessageContent({
            mailbox: mailboxName,
            messageId,
          }),
      });
    } catch (error) {
      setDownloadError(
        error instanceof Error
          ? error.message
          : 'The raw message content could not be downloaded.'
      );
    } finally {
      setContentDownloadPending(false);
    }
  }

  async function downloadAttachment(attachment: MessageAttachmentSummary) {
    if (attachmentDownloadPendingId()) {
      return;
    }

    setAttachmentDownloadPendingId(attachment.filename);
    setDownloadError('');
    try {
      await startDownload({
        filename: attachment.filename,
        resolve: () =>
          downloadMessageAttachment({
            mailbox: mailboxName,
            messageId,
            filename: attachment.filename,
          }),
      });
    } catch (error) {
      setDownloadError(
        error instanceof Error
          ? error.message
          : `The attachment ${attachment.filename} could not be downloaded.`
      );
    } finally {
      setAttachmentDownloadPendingId(null);
    }
  }

  return (
    <Block direction="column" gap="md">
      <Show when={downloadError()}>
        <FieldError role="alert">{downloadError()}</FieldError>
      </Show>

      <Show when={detail.error && !detail.value}>
        <EmptyState
          title="Message could not load"
          description="Retry the admin API call to see message details."
          action={<Button onPress={() => detail.refresh()}>Retry</Button>}
        />
      </Show>

      <Show when={detail.pending && !detail.value}>
        <Block direction="row" justify="center" align="center">
          <Spinner />
        </Block>
      </Show>

      <Show when={detail.value}>
        {(message: MessageDetail) => (
          <Block direction="column" gap="md">
            <section aria-labelledby="mail-message-summary-title">
              <Block direction="column" gap="sm">
                <Toolbar
                  title={<span id="mail-message-summary-title">Summary</span>}
                  actions={
                    <Button
                      onPress={() => void downloadContent()}
                      disabled={contentDownloadPending()}
                    >
                      <DownloadIcon aria-hidden="true" />
                      {contentDownloadPending()
                        ? 'Downloading...'
                        : 'Download raw content'}
                    </Button>
                  }
                />
                <DataTable
                  data-sqrzl-slot="storage-table-scroll"
                  data-sqrzl-table-width="summary"
                >
                  <Table>
                    <TableBody>
                      <TableRow>
                        <TableHeaderCell>Mailbox</TableHeaderCell>
                        <TableCell>{message.mailbox}</TableCell>
                      </TableRow>
                      <TableRow>
                        <TableHeaderCell>Message ID</TableHeaderCell>
                        <TableCell>{message.message_id}</TableCell>
                      </TableRow>
                      <TableRow>
                        <TableHeaderCell>Received</TableHeaderCell>
                        <TableCell>
                          <Timestamp
                            value={message.received_at}
                            relative={formatRelativeTime(message.received_at)}
                            detailed
                          />
                        </TableCell>
                      </TableRow>
                      <TableRow>
                        <TableHeaderCell>From</TableHeaderCell>
                        <TableCell>
                          {formatAddressList([message.from])}
                        </TableCell>
                      </TableRow>
                      <TableRow>
                        <TableHeaderCell>To</TableHeaderCell>
                        <TableCell>{formatAddressList(message.to)}</TableCell>
                      </TableRow>
                      <TableRow>
                        <TableHeaderCell>CC</TableHeaderCell>
                        <TableCell>{formatAddressList(message.cc)}</TableCell>
                      </TableRow>
                      <TableRow>
                        <TableHeaderCell>BCC</TableHeaderCell>
                        <TableCell>{formatAddressList(message.bcc)}</TableCell>
                      </TableRow>
                      <TableRow>
                        <TableHeaderCell>Subject</TableHeaderCell>
                        <TableCell>{message.subject}</TableCell>
                      </TableRow>
                      <TableRow>
                        <TableHeaderCell>Source protocol</TableHeaderCell>
                        <TableCell>{message.source_protocol}</TableCell>
                      </TableRow>
                      <TableRow>
                        <TableHeaderCell>Delivery state</TableHeaderCell>
                        <TableCell>
                          <Badge variant={statusTone(message.delivery_state)}>
                            {message.delivery_state}
                          </Badge>
                        </TableCell>
                      </TableRow>
                      <TableRow>
                        <TableHeaderCell>Delivery detail</TableHeaderCell>
                        <TableCell>{message.delivery_detail ?? '—'}</TableCell>
                      </TableRow>
                      <TableRow>
                        <TableHeaderCell>Thread ID</TableHeaderCell>
                        <TableCell>{message.thread_id ?? '—'}</TableCell>
                      </TableRow>
                      <Show when={Boolean(message.configuration_set_name)}>
                        <TableRow>
                          <TableHeaderCell>Configuration set</TableHeaderCell>
                          <TableCell>
                            {message.configuration_set_name ?? ''}
                          </TableCell>
                        </TableRow>
                      </Show>
                    </TableBody>
                  </Table>
                </DataTable>
              </Block>
            </section>

            <section aria-labelledby="mail-message-headers-title">
              <Block direction="column" gap="sm">
                <Toolbar
                  title={<span id="mail-message-headers-title">Headers</span>}
                />
                <Show
                  when={Object.keys(message.headers).length > 0}
                  fallback={<p>No headers were captured for this message.</p>}
                >
                  <DataTable
                    data-sqrzl-slot="storage-table-scroll"
                    data-sqrzl-table-width="summary"
                  >
                    <Table>
                      <TableHead>
                        <TableRow>
                          <TableHeaderCell>Name</TableHeaderCell>
                          <TableHeaderCell>Value</TableHeaderCell>
                        </TableRow>
                      </TableHead>
                      <TableBody>
                        <For
                          each={Object.entries(message.headers)}
                          by={([name]) => name}
                        >
                          {([name, value]) => (
                            <TableRow key={name}>
                              <TableHeaderCell>{name}</TableHeaderCell>
                              <TableCell>{value}</TableCell>
                            </TableRow>
                          )}
                        </For>
                      </TableBody>
                    </Table>
                  </DataTable>
                </Show>
              </Block>
            </section>

            <Show when={(message.email_tags ?? []).length > 0}>
              <section aria-labelledby="mail-message-tags-title">
                <Block direction="column" gap="sm">
                  <Toolbar
                    title={<span id="mail-message-tags-title">Email tags</span>}
                  />
                  <DataTable
                    data-sqrzl-slot="storage-table-scroll"
                    data-sqrzl-table-width="summary"
                  >
                    <Table>
                      <TableHead>
                        <TableRow>
                          <TableHeaderCell>Name</TableHeaderCell>
                          <TableHeaderCell>Value</TableHeaderCell>
                        </TableRow>
                      </TableHead>
                      <TableBody>
                        <For
                          each={message.email_tags ?? []}
                          by={(tag: MessageTag) => tag.name}
                        >
                          {(tag: MessageTag) => (
                            <TableRow key={tag.name}>
                              <TableHeaderCell>{tag.name}</TableHeaderCell>
                              <TableCell>{tag.value}</TableCell>
                            </TableRow>
                          )}
                        </For>
                      </TableBody>
                    </Table>
                  </DataTable>
                </Block>
              </section>
            </Show>

            <Show when={message.source_protocol === 'ses'}>
              <SesEventsPanel
                messageId={message.message_id}
                configurationSet={message.configuration_set_name}
              />
            </Show>

            <section aria-labelledby="mail-message-body-title">
              <Block direction="column" gap="sm">
                <Toolbar
                  title={<span id="mail-message-body-title">Body</span>}
                />
                <Show when={Boolean(message.body_text)}>
                  <Block direction="column" gap="xs">
                    <Text size="sm" tone="muted">
                      Plain text
                    </Text>
                    <pre data-sqrzl-slot="text-payload">
                      {message.body_text ?? ''}
                    </pre>
                  </Block>
                </Show>
                <Show when={Boolean(message.body_html)}>
                  <Block direction="column" gap="xs">
                    <Text size="sm" tone="muted">
                      HTML source
                    </Text>
                    <pre data-sqrzl-slot="text-payload">
                      {message.body_html ?? ''}
                    </pre>
                  </Block>
                </Show>
                <Show when={!message.body_text && !message.body_html}>
                  <p>No body was captured for this message.</p>
                </Show>
              </Block>
            </section>

            <section aria-labelledby="mail-message-attachments-title">
              <Block direction="column" gap="sm">
                <Toolbar
                  title={
                    <span id="mail-message-attachments-title">Attachments</span>
                  }
                />
                <Show
                  when={message.attachments.length > 0}
                  fallback={<p>No attachments on this message.</p>}
                >
                  <DataTable
                    data-sqrzl-slot="storage-table-scroll"
                    data-sqrzl-table-width="detail"
                  >
                    <Table>
                      <TableHead>
                        <TableRow>
                          <TableHeaderCell>Filename</TableHeaderCell>
                          <TableHeaderCell>Content type</TableHeaderCell>
                          <TableHeaderCell>Size</TableHeaderCell>
                          <TableHeaderCell>
                            <Block direction="row" justify="end">
                              Actions
                            </Block>
                          </TableHeaderCell>
                        </TableRow>
                      </TableHead>
                      <TableBody>
                        <For
                          each={message.attachments}
                          by={(attachment) => attachment.filename}
                        >
                          {(attachment) => (
                            <TableRow key={attachment.filename}>
                              <TableCell>{attachment.filename}</TableCell>
                              <TableCell>{attachment.content_type}</TableCell>
                              <TableCell>
                                {formatByteCount(attachment.size)}
                              </TableCell>
                              <TableCell>
                                <Block direction="row" justify="end">
                                  <Button
                                    variant="secondary"
                                    disabled={
                                      attachmentDownloadPendingId() ===
                                      attachment.filename
                                    }
                                    onPress={() =>
                                      void downloadAttachment(attachment)
                                    }
                                  >
                                    <DownloadIcon aria-hidden="true" />
                                    {attachmentDownloadPendingId() ===
                                    attachment.filename
                                      ? 'Downloading...'
                                      : 'Download'}
                                  </Button>
                                </Block>
                              </TableCell>
                            </TableRow>
                          )}
                        </For>
                      </TableBody>
                    </Table>
                  </DataTable>
                </Show>
              </Block>
            </section>
          </Block>
        )}
      </Show>
    </Block>
  );
}
