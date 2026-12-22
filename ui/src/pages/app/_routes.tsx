import { route } from '@askrjs/askr/router';
import Buckets from './buckets';
import BucketPage from './buckets/bucket';
import BlobPage from './buckets/blob';
import Mailboxes from './mailboxes';
import MailboxPage from './mailboxes/mailbox';
import MailMessagePage from './mailboxes/message';
import TextsPage from './texts';
import TextConversationPage from './texts/conversation';
import TextMessagePage from './texts/message';
import {
  adminBucketsPath,
  adminMailboxesPath,
  adminTextsPath,
  pageTitle,
} from '@/shared/routes';
import {
  blobFileName,
  normalizeStoragePathPrefix,
  storagePathLabel,
} from '@/features/storage';

export function registerAppRoutes(): void {
  route(adminBucketsPath(), Buckets, { title: pageTitle('Buckets') });
  route(
    `${adminBucketsPath()}/{bucketName}`,
    (params) => <BucketPage bucketName={params.bucketName ?? ''} />,
    {
      meta: ({ params }) => ({
        title: pageTitle(params.bucketName ?? '', 'Buckets'),
      }),
    }
  );
  route(
    '/admin/blobs/{bucketName}/{blobId}',
    (params) => (
      <BlobPage
        bucketName={params.bucketName ?? ''}
        blobId={params.blobId ?? ''}
      />
    ),
    {
      meta: ({ params, search }) => ({
        title: pageTitle(
          blobFileName(new URLSearchParams(search).get('key') ?? 'Blob'),
          params.bucketName ?? ''
        ),
      }),
    }
  );
  route(adminMailboxesPath(), Mailboxes, { title: pageTitle('Mailboxes') });
  route(
    `${adminMailboxesPath()}/{mailboxName}`,
    (params) => <MailboxPage mailboxName={params.mailboxName ?? ''} />,
    {
      meta: ({ params }) => ({
        title: pageTitle(params.mailboxName ?? '', 'Mailboxes'),
      }),
    }
  );
  route(
    '/admin/mail/{mailboxName}/{messageId}',
    (params) => (
      <MailMessagePage
        mailboxName={params.mailboxName ?? ''}
        messageId={params.messageId ?? ''}
      />
    ),
    {
      meta: ({ params }) => ({
        title: pageTitle('Message', params.mailboxName ?? ''),
      }),
    }
  );
  route(adminTextsPath(), TextsPage, { title: pageTitle('Texts') });
  route(
    `${adminTextsPath()}/{peer}`,
    (params) => <TextConversationPage peer={params.peer ?? ''} />,
    { meta: ({ params }) => ({ title: pageTitle(params.peer ?? '', 'Texts') }) }
  );
  route(
    '/admin/text/{peer}/{messageId}',
    (params) => (
      <TextMessagePage
        peer={params.peer ?? ''}
        messageId={params.messageId ?? ''}
      />
    ),
    { meta: ({ params }) => ({ title: pageTitle('Text', params.peer ?? '') }) }
  );
  route(
    `${adminBucketsPath()}/{bucketName}/*`,
    (params) => (
      <BucketPage
        bucketName={params.bucketName ?? ''}
        pathPrefix={normalizeStoragePathPrefix(params['*'] ?? '')}
      />
    ),
    {
      meta: ({ params }) => ({
        title: pageTitle(
          storagePathLabel('', params['*'] ?? ''),
          params.bucketName ?? ''
        ),
      }),
    }
  );
}
