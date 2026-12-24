import { state } from '@askrjs/askr';
import { RadioIcon } from '@askrjs/lucide';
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
} from '@askrjs/themes/components';
import type { TextProvider } from '@/adapters/api.g';
import { saveTextDestination } from '../texts.query';
import DialogFooter from '@/components/dialog/dialog-footer';
import DialogForm from '@/components/dialog/dialog-form';
import DialogHeader from '@/components/dialog/dialog-header';
import ProviderField from './provider-field';

export default function DestinationDialog() {
  const [open, setOpen] = state(false);
  const [provider, setProvider] = state<TextProvider>('twilio');
  const [pending, setPending] = state(false);
  const [error, setError] = state('');

  async function submit(event: Event) {
    event.preventDefault();
    if (pending() || !(event.target instanceof HTMLFormElement)) return;
    const form = new FormData(event.target);
    const localNumber = String(form.get('number') ?? '').trim();
    const callbackUrl = String(form.get('url') ?? '').trim();
    if (!localNumber || !callbackUrl) {
      setError('Local number and callback URL are required.');
      return;
    }
    setPending(true);
    setError('');
    try {
      await saveTextDestination({
        provider: provider(),
        localNumber,
        callbackUrl,
      });
      setOpen(false);
    } catch (caught) {
      setError(
        caught instanceof Error
          ? caught.message
          : 'Destination could not be saved.'
      );
    } finally {
      setPending(false);
    }
  }

  return (
    <>
      <Button
        variant="secondary"
        onPress={() => {
          setError('');
          setOpen(true);
        }}
      >
        <RadioIcon aria-hidden="true" /> Configure destination
      </Button>
      <Dialog open={open()} onOpenChange={setOpen}>
        <DialogPortal>
          <DialogOverlay />
          <DialogContent>
            <Block direction="column" gap="md">
              <DialogHeader title="Configure text destination">
                <p>
                  Send inbound texts for this number to an allowed callback URL.
                  Redirects are disabled.
                </p>
              </DialogHeader>
              <DialogForm onSubmit={(event) => void submit(event)}>
                <ProviderField
                  id="destination-provider"
                  value={provider()}
                  onChange={setProvider}
                  disabled={pending()}
                />
                <Field>
                  <Label for="destination-number">
                    Local number or identity
                  </Label>
                  <Input
                    id="destination-number"
                    name="number"
                    type="tel"
                    required
                    disabled={pending()}
                    placeholder="+15557654321"
                  />
                </Field>
                <Field>
                  <Label for="destination-url">Callback URL</Label>
                  <Input
                    id="destination-url"
                    name="url"
                    type="url"
                    required
                    disabled={pending()}
                    placeholder="http://127.0.0.1:8080/texts"
                  />
                </Field>
                {error() ? (
                  <FieldError role="alert">{error()}</FieldError>
                ) : null}
                <DialogFooter>
                  <DialogClose asChild>
                    <Button variant="secondary" disabled={pending()}>
                      Cancel
                    </Button>
                  </DialogClose>
                  <Button type="submit" disabled={pending()}>
                    {pending() ? 'Saving…' : 'Save destination'}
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
