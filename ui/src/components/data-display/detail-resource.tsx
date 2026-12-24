import type { ResourceResult } from '@askrjs/askr/resources';
import {
  Block,
  Button,
  EmptyState,
  Spinner,
  Text,
} from '@askrjs/themes/components';

export default function DetailResource<T>({
  result,
  errorTitle,
  children,
}: {
  result: ResourceResult<T>;
  errorTitle: string;
  children: (value: T) => unknown;
}) {
  if (result.value === null) {
    return result.error ? (
      <EmptyState
        title={errorTitle}
        description={result.error.message}
        action={<Button onPress={result.refresh}>Retry</Button>}
      />
    ) : (
      <Block direction="row" justify="center">
        <Spinner label="Loading details" />
      </Block>
    );
  }

  return (
    <Block direction="column" gap="lg" aria-busy={result.pending}>
      {result.pending ? (
        <Text role="status" tone="muted">
          Updating details…
        </Text>
      ) : null}
      {result.error ? (
        <Block direction="row" gap="sm" wrap align="center">
          <Text role="alert" tone="danger">
            Refresh failed. Showing the last details.
          </Text>
          <Button onPress={result.refresh}>Retry</Button>
        </Block>
      ) : null}
      {children(result.value)}
    </Block>
  );
}
