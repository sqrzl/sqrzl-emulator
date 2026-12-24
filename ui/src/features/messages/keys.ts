export const allMailboxMessagesKey = 'mailbox-messages';

export function mailboxMessagesListKey(mailbox: string): string {
  return `${allMailboxMessagesKey}:${mailbox}`;
}
