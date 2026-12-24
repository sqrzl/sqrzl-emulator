import { mockFetch } from './mock-fetch';
import { setTimeout as delay } from 'node:timers/promises';
import { cleanupApp, createSPA } from '@askrjs/askr/boot';
import { afterEach, describe, expect, it } from 'vite-plus/test';
import { routeRegistry } from '@/pages/_routes';
import { formatByteCount, formatCount } from '@/shared/format';
import { adminSectionOf, pageTitle } from '@/shared/routes';
import { statusTone } from '@/shared/status';

const originalFetch = globalThis.fetch;
let root: HTMLDivElement | undefined;

afterEach(() => {
  if (root) {
    cleanupApp(root);
    root.remove();
    root = undefined;
  }
  globalThis.fetch = originalFetch;
});

function blob(key: string) {
  return {
    key,
    size: 12,
    etag: 'etag',
    last_modified: '2026-05-25T08:30:00.000Z',
    content_type: 'text/plain',
    storage_class: 'standard',
  };
}

function responseFor(path: string, next: string | null): unknown {
  if (path.endsWith('/auth/session')) {
    return { mode: 'open', username: null };
  }
  if (path.endsWith('/objects')) {
    return { items: [blob('a.txt')], folders: [], next };
  }
  if (path.includes('/objects/')) {
    return { ...blob('docs/a.txt'), metadata: {}, version_id: null };
  }
  if (path.endsWith('/m-1')) {
    return {
      mailbox: 'demo@sqrzl.test',
      message_id: 'm-1',
      received_at: '2026-05-25T08:30:00.000Z',
      source_protocol: 'smtp',
      delivery_state: 'bounced',
      subject: 'Hello',
      from: { email: 'from@sqrzl.test' },
      to: [],
      cc: [],
      bcc: [],
      headers: {},
      body_text: 'Hi',
      body_html: null,
      attachments: [],
    };
  }
  throw new Error(`Unexpected request: ${path}`);
}

async function open(path: string, next: string | null = null) {
  mockFetch((request) => {
    const url = new URL(request.url, window.location.origin);
    const body = responseFor(url.pathname, next);
    return new Response(JSON.stringify(body), {
      headers: { 'content-type': 'application/json' },
    });
  });
  root = document.createElement('div');
  document.body.append(root);
  window.history.pushState(null, '', path);
  await createSPA({ root, registry: routeRegistry });
  await delay(25);
  return root;
}

function currentNavLabels(page: HTMLElement): string[] {
  return Array.from(
    page.querySelectorAll('[data-slot="nav-item"][aria-current="page"]')
  ).map((link) => link.textContent?.trim() ?? '');
}

describe('display formatting', () => {
  it('uses singular and plural nouns', () => {
    expect(formatCount(0, 'blob')).toBe('0 blobs');
    expect(formatCount(1, 'blob')).toBe('1 blob');
    expect(formatCount(2, 'blob')).toBe('2 blobs');
  });

  it('shows the exact size once below 1 KiB', () => {
    expect(formatByteCount(1)).toBe('1 byte');
    expect(formatByteCount(12)).toBe('12 bytes');
    expect(formatByteCount(2048)).toContain('(2,048 bytes)');
  });

  it('makes failures stand out from successful deliveries', () => {
    expect(['bounced', 'rejected', 'failed'].map((value) => statusTone(value))).toEqual([
      'danger',
      'danger',
      'danger',
    ]);
    expect(['delivered', 'succeeded'].map((value) => statusTone(value))).toEqual([
      'success',
      'success',
    ]);
    expect(statusTone('accepted')).toBe('secondary');
  });

  it('maps list and detail routes to one section', () => {
    expect(adminSectionOf('/admin/buckets/a')).toBe('buckets');
    expect(adminSectionOf('/admin/blobs/a/b')).toBe('buckets');
    expect(adminSectionOf('/admin/mail/a/b')).toBe('mailboxes');
    expect(adminSectionOf('/admin/text/a/b')).toBe('texts');
    expect(adminSectionOf('/login')).toBeNull();
    expect(pageTitle('', 'Buckets')).toBe('Buckets · Sqrzl');
  });
});

describe('admin page chrome', () => {
  it('keeps the section highlighted and names the blob in the title', async () => {
    const page = await open('/admin/blobs/alpha/id?key=docs%2Fa.txt');
    expect(currentNavLabels(page)).toEqual(['Buckets']);
    expect(document.title).toBe('a.txt · alpha · Sqrzl');
    expect(page.textContent).toContain('Back to folder');
  });

  it('highlights mailboxes on a message page', async () => {
    const page = await open('/admin/mail/demo%40sqrzl.test/m-1');
    expect(currentNavLabels(page)).toEqual(['Mailboxes']);
    expect(page.textContent?.match(/Back to mailbox/gu)).toHaveLength(1);
  });

  it('shows pagination only when there is another page', async () => {
    const single = await open('/admin/buckets/alpha');
    expect(single.textContent).toContain('a.txt');
    expect(single.textContent).not.toContain('Previous');
    cleanupApp(single);
    single.remove();

    const paged = await open('/admin/buckets/beta', 'page-2');
    expect(paged.textContent).toContain('Previous');
    expect(paged.textContent).toContain('Next');
  });
});
