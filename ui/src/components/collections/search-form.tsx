import { RefreshCwIcon, SearchIcon, XIcon } from '@askrjs/lucide';
import { Show } from '@askrjs/askr/control';
import { resource } from '@askrjs/askr/resources';
import {
  Block,
  Button,
  Field,
  Input,
  InputGroup,
  InputGroupText,
  Label,
} from '@askrjs/themes/components';

export default function SearchForm({
  inputId,
  label,
  defaultValue,
  onSearch,
  onRefresh,
  busy,
}: {
  inputId: string;
  label: string;
  defaultValue: string;
  onSearch: (value: string) => void;
  onRefresh: () => void;
  busy: boolean;
}) {
  let searchInput: HTMLInputElement | null = null;

  resource(() => {
    if (searchInput && searchInput.value.trim() !== defaultValue) {
      searchInput.value = defaultValue;
    }
    return null;
  }, [defaultValue]);

  function clearSearch() {
    if (searchInput) {
      searchInput.value = '';
      searchInput.focus();
    }
    onSearch('');
  }

  return (
    <form
      role="search"
      data-sqrzl-slot="storage-search-form"
      onSubmit={(event) => {
        event.preventDefault();
        onSearch(searchInput?.value.trim() ?? '');
      }}
    >
      <Block direction="row" align="end" gap="sm">
        <Block data-sqrzl-slot="storage-search-field" grow maxWidth="md">
          <Field>
            <Label for={inputId}>{label}</Label>
            <InputGroup>
              <InputGroupText>
                <SearchIcon size={16} aria-hidden="true" />
              </InputGroupText>
              <Input
                id={inputId}
                name={inputId}
                autoComplete="off"
                ref={(node: HTMLInputElement | null) => {
                  searchInput = node;
                  if (node && node.value.trim() !== defaultValue)
                    node.value = defaultValue;
                }}
                onInput={(event: Event) => {
                  if (event.target instanceof HTMLInputElement)
                    onSearch(event.target.value);
                }}
              />
              <Show when={defaultValue}>
                <Button
                  type="button"
                  size="icon"
                  variant="secondary"
                  aria-label="Clear search"
                  title="Clear search"
                  onPress={clearSearch}
                >
                  <XIcon aria-hidden="true" />
                </Button>
              </Show>
            </InputGroup>
          </Field>
        </Block>
        <Button
          type="button"
          variant="secondary"
          size="icon"
          aria-label="Refresh results"
          title="Refresh results"
          disabled={busy}
          onPress={onRefresh}
        >
          <RefreshCwIcon aria-hidden="true" />
        </Button>
      </Block>
    </form>
  );
}
