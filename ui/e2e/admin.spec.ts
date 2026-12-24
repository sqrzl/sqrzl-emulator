import { randomUUID } from 'node:crypto';
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';
import { expect, test } from '@playwright/test';

test('open-mode storage journey survives dotted folder reloads', async ({
  page,
}) => {
  const bucket = `browser-${randomUUID()}`;
  await page.goto('/');
  await expect(
    page.getByRole('heading', { name: 'Buckets', exact: true })
  ).toBeVisible();
  await expect(page.locator('main')).toHaveCount(1);
  await page.getByRole('button', { name: 'Add bucket', exact: true }).click();
  await page.getByLabel('Bucket name', { exact: true }).fill(bucket);
  await page
    .getByRole('button', { name: 'Create bucket', exact: true })
    .click();
  await page.getByRole('link', { name: bucket, exact: true }).click();
  await page.getByRole('button', { name: 'Add blob', exact: true }).click();
  await page
    .getByLabel('Blob key', { exact: true })
    .fill('nested/folder.with.dot/sample.txt');
  await page.getByLabel('File', { exact: true }).setInputFiles({
    name: 'sample.txt',
    mimeType: 'text/plain',
    buffer: Buffer.from('browser regression'),
  });
  await page.getByRole('button', { name: 'Upload blob', exact: true }).click();
  await page.getByRole('link', { name: 'nested/', exact: true }).click();
  await page
    .getByRole('link', { name: 'folder.with.dot/', exact: true })
    .click();
  await expect(
    page.getByRole('link', { name: 'sample.txt', exact: true })
  ).toBeVisible();
  await page.reload();
  await expect(
    page.getByRole('link', { name: 'sample.txt', exact: true })
  ).toBeVisible();
  await page.goto(`/admin/buckets/${bucket}/nested%2Ffolder.with.dot/`);
  await expect(
    page.getByRole('link', { name: 'sample.txt', exact: true })
  ).toBeVisible();
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth)
  ).toBeLessThanOrEqual(page.viewportSize()!.width);
  await page.goto('/admin/buckets');
  await page
    .getByRole('button', { name: `Delete bucket ${bucket}`, exact: true })
    .click();
  await expect(page.getByRole('alertdialog')).toBeVisible();
  await page
    .getByRole('button', { name: /^Delete bucket and 1 blob$/u })
    .click();
  await expect(
    page.getByRole('link', { name: bucket, exact: true })
  ).toHaveCount(0);
});

test('mailbox email addresses survive direct navigation and refresh', async ({
  page,
  request,
}) => {
  const mailbox = `browser-${randomUUID()}@example.com`;
  const response = await request.post(
    'http://127.0.0.1:19000/v2/email/outbound-emails',
    {
      data: {
        FromEmailAddress: 'sender@example.com',
        Destination: { ToAddresses: [mailbox] },
        Content: {
          Simple: {
            Subject: { Data: 'Browser mailbox regression' },
            Body: { Text: { Data: 'Captured locally' } },
          },
        },
      },
    }
  );
  expect(response.ok()).toBeTruthy();
  await page.goto(`/admin/mailboxes/${encodeURIComponent(mailbox)}`);
  await expect(
    page.getByText('Browser mailbox regression', { exact: true })
  ).toBeVisible();
  await page.reload();
  await expect(
    page.getByText('Browser mailbox regression', { exact: true })
  ).toBeVisible();
});

test('protected UI signs in and signs out through the real server', async ({
  page,
}) => {
  await page.goto('http://127.0.0.1:19003/admin/buckets');
  await expect(
    page.getByRole('heading', { name: 'Sign in', exact: true })
  ).toBeVisible();
  const card = await page
    .locator('[data-sqrzl-slot="auth-centered"]')
    .boundingBox();
  expect(card!.x + card!.width / 2).toBeCloseTo(
    page.viewportSize()!.width / 2,
    0
  );
  await page.getByLabel('Username', { exact: true }).fill('browser-admin');
  const password = page.getByLabel('Password', { exact: true });
  const position = await password.boundingBox();
  await password.fill('wrong-password');
  await password.press('Enter');
  await expect(page.getByRole('alert')).toBeVisible();
  expect((await password.boundingBox())!.y).toBeCloseTo(position!.y, 0);
  await page
    .getByLabel('Password', { exact: true })
    .fill('browser-test-secret');
  await page.getByRole('button', { name: 'Sign in', exact: true }).click();
  await expect(
    page.getByRole('heading', { name: 'Buckets', exact: true })
  ).toBeVisible();
  await page.goto('http://127.0.0.1:19003/logout');
  await expect(
    page.getByRole('heading', { name: 'Sign in', exact: true })
  ).toBeVisible();
});

test('unknown routes offer a working return-home action', async ({ page }) => {
  await page.goto('/missing-route');
  await expect(
    page.getByRole('heading', { name: 'Page not found', exact: true })
  ).toBeVisible();
  await page.getByRole('link', { name: 'Return home', exact: true }).click();
  await expect(
    page.getByRole('heading', { name: 'Buckets', exact: true })
  ).toBeVisible();
});

test('SES admin configures a destination, simulates delivery and retains history', async ({
  page,
  request,
}) => {
  const callbacks: string[] = [];
  const receiver = createServer(async (req, res) => {
    let body = '';
    for await (const chunk of req) body += chunk;
    callbacks.push(body);
    res.writeHead(200);
    res.end('accepted');
  });
  await new Promise<void>((resolve) => {
    receiver.listen(0, '127.0.0.1', resolve);
  });
  try {
    const port = (receiver.address() as AddressInfo).port;
    const mailbox = `ses-browser-${randomUUID()}@example.com`;
    const response = await request.post(
      'http://127.0.0.1:19000/v2/email/outbound-emails',
      {
        data: {
          FromEmailAddress: 'sender@example.com',
          Destination: { ToAddresses: [mailbox] },
          ConfigurationSetName: 'browser-events',
          Content: {
            Simple: {
              Subject: { Data: 'SES event UI' },
              Body: { Text: { Data: 'Local event test' } },
            },
          },
        },
      }
    );
    expect(response.ok()).toBeTruthy();
    await page.goto(`/admin/mailboxes/${encodeURIComponent(mailbox)}`);
    await page.getByText('SES event UI', { exact: true }).click();
    const panel = page.getByRole('region', { name: 'SES event publishing' });
    await expect(panel).toBeVisible();
    await panel
      .getByLabel('SES callback URL', { exact: true })
      .fill(`http://127.0.0.1:${port}/events`);
    await panel
      .getByRole('button', { name: 'Save destination', exact: true })
      .click();
    await expect(
      panel.getByText('Destination saved.', { exact: true })
    ).toBeVisible();
    await panel
      .getByRole('button', { name: 'Simulate event', exact: true })
      .click();
    await expect(
      panel.getByText('Event recorded.', { exact: true })
    ).toBeVisible();
    await expect(panel.getByText(/Callback: succeeded/u)).toBeVisible();
    await expect(page.getByText('delivered', { exact: true })).toBeVisible();
    expect(callbacks).toHaveLength(1);
    expect(JSON.parse(callbacks[0]).Type).toBe('Notification');
    await panel.getByText('Event payload', { exact: true }).click();
    expect(
      await page.evaluate(() => document.documentElement.scrollWidth)
    ).toBeLessThanOrEqual(page.viewportSize()!.width);
    await page.reload();
    await page.getByText('SES event UI', { exact: true }).click();
    await expect(panel.getByText(/Callback: succeeded/u)).toBeVisible();
    expect(callbacks).toHaveLength(1);
    await panel
      .getByRole('button', { name: 'Remove destination', exact: true })
      .click();
    await expect(page.getByRole('alertdialog')).toBeVisible();
    await page
      .getByRole('button', { name: 'Confirm removal', exact: true })
      .click();
    await expect(
      panel.getByText('No event destination configured.', { exact: true })
    ).toBeVisible();
    await expect(panel.getByText(/Callback: succeeded/u)).toBeVisible();
  } finally {
    await new Promise<void>((resolve, reject) => {
      receiver.close((error) => (error ? reject(error) : resolve()));
    });
  }
});
