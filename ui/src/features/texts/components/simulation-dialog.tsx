import { state } from '@askrjs/askr';
import { createMutation } from '@askrjs/askr/data';
import { navigate } from '@askrjs/askr/router';
import { MessageSquarePlusIcon } from '@askrjs/lucide';
import {
  Block,
  Button,
  Dialog,
  DialogClose,
  DialogContent,
  DialogOverlay,
  DialogPortal,
  Field,
  FieldError,
  Input,
  Label,
  Textarea,
} from '@askrjs/themes/components';
import type {
  InboundTextSimulationRequest,
  TextProvider,
} from '@/adapters/api.g';
import { simulateInboundText } from '../texts.query';
import { textConversationListKey } from '@/features/text-conversations';
import { textMessageListKey } from '@/features/text-messages';
import { textMessagePath } from '@/shared/routes';
import DialogFooter from '@/components/dialog/dialog-footer';
import DialogForm from '@/components/dialog/dialog-form';
import DialogHeader from '@/components/dialog/dialog-header';
import ProviderField from './provider-field';

async function encodeMedia(file: File) {
  const bytes = new Uint8Array(await file.arrayBuffer());
  let binary = '';
  for (const byte of bytes) binary += String.fromCodePoint(byte);
  return {
    filename: file.name,
    content_type: file.type || 'application/octet-stream',
    content_base64: window.btoa(binary),
  };
}

export default function SimulationDialog() {
  const [open, setOpen] = state(false);
  const [provider, setProvider] = state<TextProvider>('twilio');
  const [error, setError] = state('');
  const create = createMutation({
    action: async (
      input: { payload: InboundTextSimulationRequest; file?: File },
      { signal }
    ) => {
      const media = input.file ? [await encodeMedia(input.file)] : undefined;
      return simulateInboundText({ ...input.payload, media }, signal);
    },
    affects: (_, message) => [
      textConversationListKey,
      textMessageListKey(message.peer),
    ],
    afterSuccess: 'invalidate',
  });

  async function submit(event: Event) {
    event.preventDefault();
    if (create.pending || !(event.target instanceof HTMLFormElement)) return;
    const form = new FormData(event.target);
    const from = String(form.get('from') ?? '').trim();
    const to = String(form.get('to') ?? '').trim();
    const body = String(form.get('body') ?? '');
    const media = form.get('media');
    if (!from || !to) {
      setError('From and to phone numbers are required.');
      return;
    }

    setError('');
    try {
      const message = await create.execute({
        payload: { provider: provider(), from, to, body },
        file: media instanceof File && media.name ? media : undefined,
      });
      setOpen(false);
      navigate(textMessagePath(message.peer, message.message_id));
    } catch (caught) {
      setError(
        caught instanceof Error
          ? caught.message
          : 'Inbound text could not be simulated.'
      );
    }
  }

  return (
    <>
      <Button
        onPress={() => {
          setError('');
          setOpen(true);
        }}
      >
        <MessageSquarePlusIcon aria-hidden="true" /> Simulate inbound
      </Button>
      <Dialog open={open()} onOpenChange={setOpen}>
        <DialogPortal>
          <DialogOverlay />
          <DialogContent>
            <Block direction="column" gap="md">
              <DialogHeader title="Simulate inbound text">
                <p>
                  Receive a text at a local number and trigger its configured
                  callback.
                </p>
              </DialogHeader>
              <DialogForm onSubmit={(event) => void submit(event)}>
                <ProviderField
                  id="text-provider"
                  value={provider()}
                  onChange={setProvider}
                  disabled={create.pending}
                />
                <Block rowFrom="sm" gap="md">
                  <Field data-sqrzl-slot="phone-field">
                    <Label for="text-from">From</Label>
                    <Input
                      id="text-from"
                      name="from"
                      type="tel"
                      required
                      disabled={create.pending}
                      placeholder="+15551234567"
                    />
                  </Field>
                  <Field data-sqrzl-slot="phone-field">
                    <Label for="text-to">To (local number)</Label>
                    <Input
                      id="text-to"
                      name="to"
                      type="tel"
                      required
                      disabled={create.pending}
                      placeholder="+15557654321"
                    />
                  </Field>
                </Block>
                <Field>
                  <Label for="text-body">Body</Label>
                  <Textarea
                    id="text-body"
                    name="body"
                    disabled={create.pending}
                    placeholder="Message body"
                  />
                </Field>
                {provider() === 'twilio' ? (
                  <Field>
                    <Label for="text-media">MMS media (optional)</Label>
                    <Input
                      id="text-media"
                      name="media"
                      type="file"
                      disabled={create.pending}
                    />
                  </Field>
                ) : null}
                {error() ? (
                  <FieldError role="alert">{error()}</FieldError>
                ) : null}
                <DialogFooter>
                  <DialogClose asChild>
                    <Button variant="secondary" disabled={create.pending}>
                      Cancel
                    </Button>
                  </DialogClose>
                  <Button type="submit" disabled={create.pending}>
                    {create.pending ? 'Simulating…' : 'Simulate inbound'}
                  </Button>
                </DialogFooter>
              </DialogForm>
            </Block>
          </DialogContent>
        </DialogPortal>
      </Dialog>
    </>
  );
}
