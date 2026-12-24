# Sqrzl Admin UI

## Development

Use the normal development command when the Rust emulator is available on
port 9001. Vite proxies admin API requests to that process:

```bash
npm run dev
```

For UI-only development, run the opt-in stateful mock API instead:

```bash
npm run dev:mock
```

The mock starts signed out. Log in with username `admin` and password
`sqrzl-secret`. Its compact walkthrough fixtures cover storage, mail, and text
messaging, with list pages intentionally capped at three rows. Creates,
uploads, edits, delivery transitions, retries, and deletes remain visible after
browser reloads because state lives in the Vite process. Restarting Vite resets
all state to the same deterministic fixtures. Open the “Delivery notice” email
in `demo@sqrzl.test` to exercise SES destinations and event history. Mock
callbacks are recorded locally without sending requests to providers or receivers.

Mock mode intercepts every `/admin/v1` request. Unknown API routes return a
structured mock `404`; they are never forwarded to the Rust-server proxy.

The Sqrzl admin UI is an Askr SPA for storage, captured email, and text messaging.

Search and manage buckets, browse folders, upload and download blobs, and
inspect metadata. Open a mailbox or text conversation to read messages, review
delivery status, and inspect attachments or callback history.

## Quick Start

```bash
npm ci
npm run gen      # Generate src/adapters/api.g.ts from ../public/openapi.yml
npm run type-check
npm run lint     # Askr rules and Vite+ pedantic checks, with warnings treated as failures
npm run lint:fix
npm run fmt
npm run dev      # Start dev server at http://localhost:5173
npm run build    # Build for production
npm run preview  # Preview production build
npm test         # Run tests with Vitest
```

Real-server browser regressions cover open/protected authentication, create and
delete dialogs, nested uploads, dotted-folder and mailbox reloads, mobile layout,
and unknown-route recovery. They start isolated Rust servers and remove their
owned temporary storage after the processes exit:

```bash
# From the repository root:
cargo build --locked --bin sqrzl-emulator
cd ui
npm run build
npx playwright install chromium
npm run test:e2e
```

The browser harness uses local ports 19000–19003 and 19251/19253 and refuses to
reuse an existing server. CI installs Chromium and runs the same desktop/mobile
journeys. `npm run gen` uses the pinned generator and formats its output; CI fails
when regeneration changes the committed client.

Node 26+ is required. CI and the container build use Node 26.

## Dependencies

The UI uses the Askr component, theme, and router packages, with `@fgrzl/fetch`
as its HTTP transport. Keep `package.json` and `package-lock.json` in sync;
`npm ci` installs the exact dependency tree recorded in the lockfile.

| Package          | Declared version |
| ---------------- | ---------------: |
| `@askrjs/askr`   |          `0.9.0` |
| `@askrjs/auth`   |          `0.9.0` |
| `@askrjs/charts` |          `0.9.0` |
| `@askrjs/lint`   |          `0.9.0` |
| `@askrjs/lucide` |          `0.9.0` |
| `@askrjs/themes` |          `0.9.0` |
| `@askrjs/ui`     |          `0.9.0` |
| `@askrjs/vite`   |          `0.9.0` |
| `@fgrzl/fetch`   |         `^2.0.0` |
| `@fgrzl/fetch-gen` |        `2.0.0` |
| `@playwright/test` |       `1.66.1` |
| `@types/node`    |       `^26.6.12` |
| `jiti`           |         `^2.7.0` |
| `jsdom`          |         `31.3.0` |
| `typescript`     |         `^7.1.2` |
| `vite-plus`      |         `1.12.0` |

## Routes

- `/login` for sign-in
- `/logout` for sign-out
- `/admin/buckets` for the bucket table
- `/admin/buckets/{bucketName}` for a bucket root
- `/admin/buckets/{bucketName}/{path}` for folder-like bucket paths
- `/admin/blobs/{bucketName}/{blobId}` for blob details
- `/admin/mailboxes` and `/admin/mailboxes/{mailboxName}` for mailboxes and their messages
- `/admin/mail/{mailboxName}/{messageId}` for email details
- `/admin/texts` and `/admin/texts/{peer}` for text conversations and their messages
- `/admin/text/{peer}/{messageId}` for text message details

## UI Scope

Everything uses Askr theme and UI primitives as the base. Local CSS is limited
to Sqrzl-owned `data-sqrzl-slot` polish for layout and storage-specific sizing.
See [`../docs/sqrzl-storage-ui-guidelines.md`](../docs/sqrzl-storage-ui-guidelines.md)
for the visual and interaction rules.

## Data Flow

- `src/features/auth/admin-session.ts` owns session resolution and auth helpers.
- `src/features/buckets/buckets.query.ts` loads and creates buckets.
- `src/features/objects/objects.query.ts` loads blob metadata and uploads blob
  content.
- `src/adapters/api.g.ts` remains generated from `../public/openapi.yml`.

## API Boundary

`../public/openapi.yml` is the source of truth. Run `npm run gen` after a
contract change. Pages and features use the configured generated adapter and do
not construct endpoint URLs or call global `fetch`.
