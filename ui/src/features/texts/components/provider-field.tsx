import { For } from '@askrjs/askr/control';
import {
  Field,
  Label,
  Select,
  SelectContent,
  SelectItem,
  SelectItemText,
  SelectPortal,
  SelectTrigger,
  SelectValue,
} from '@askrjs/themes/components';
import type { TextProvider } from '@/adapters/api.g';
import { formatTextProvider } from '@/shared/format';

const providers: TextProvider[] = ['twilio', 'sns', 'aws-sms-voice-v2', 'acs'];

export default function ProviderField({
  id,
  value,
  onChange,
  disabled,
}: {
  id: string;
  value: TextProvider;
  onChange: (provider: TextProvider) => void;
  disabled: boolean;
}) {
  return (
    <Field>
      <Label for={id}>Provider</Label>
      <Select
        id={id}
        value={value}
        disabled={disabled}
        onValueChange={(next) => onChange(next as TextProvider)}
      >
        <SelectTrigger aria-label="Provider">
          <SelectValue />
        </SelectTrigger>
        <SelectPortal>
          <SelectContent>
            <For each={providers} by={(provider) => provider}>
              {(provider) => (
                <SelectItem value={provider}>
                  <SelectItemText>
                    {formatTextProvider(provider)}
                  </SelectItemText>
                </SelectItem>
              )}
            </For>
          </SelectContent>
        </SelectPortal>
      </Select>
    </Field>
  );
}
