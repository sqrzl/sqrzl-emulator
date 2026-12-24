import { Link } from '@askrjs/askr/router';
import { ChevronDownIcon, ChevronRightIcon } from '@askrjs/lucide';
import { Block, Button, TableCell } from '@askrjs/themes/components';

export default function MessageLink({
  href,
  label,
  description,
  expanded,
  onToggle,
  detailsId,
}: {
  href: string;
  label: string;
  description: string;
  expanded: boolean;
  onToggle: () => void;
  detailsId: string;
}) {
  return (
    <TableCell>
      <Block direction="row" align="center" gap="xs">
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={`${expanded ? 'Collapse' : 'Expand'} ${description}`}
          aria-expanded={expanded}
          aria-controls={expanded ? detailsId : undefined}
          onPress={onToggle}
        >
          {expanded ? (
            <ChevronDownIcon aria-hidden="true" />
          ) : (
            <ChevronRightIcon aria-hidden="true" />
          )}
        </Button>
        <Link href={href} data-sqrzl-slot="message-preview">
          {label}
        </Link>
      </Block>
    </TableCell>
  );
}
