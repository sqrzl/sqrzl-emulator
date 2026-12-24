import { TrashIcon } from '@askrjs/lucide';
import {
  Block,
  Button,
  TableCell,
  TableHeaderCell,
} from '@askrjs/themes/components';

export function ActionsHeader() {
  return (
    <TableHeaderCell>
      <Block direction="row" justify="end">
        Actions
      </Block>
    </TableHeaderCell>
  );
}

export function DeleteCell({
  label,
  onDelete,
}: {
  label: string;
  onDelete: () => void;
}) {
  return (
    <TableCell data-sqrzl-slot="collection-action">
      <Block direction="row" justify="end">
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={label}
          title={label}
          onPress={onDelete}
        >
          <TrashIcon aria-hidden="true" />
        </Button>
      </Block>
    </TableCell>
  );
}
