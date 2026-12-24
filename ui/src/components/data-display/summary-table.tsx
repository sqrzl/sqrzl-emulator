import { For } from '@askrjs/askr/control';
import {
  DataTable,
  Table,
  TableBody,
  TableCell,
  TableHeaderCell,
  TableRow,
} from '@askrjs/themes/components';

export default function SummaryTable({
  rows,
}: {
  rows: Array<[string, unknown]>;
}) {
  return (
    <DataTable
      data-sqrzl-slot="storage-table-scroll"
      data-sqrzl-table-width="summary"
    >
      <Table>
        <TableBody>
          <For each={rows} by={([label]) => label}>
            {([label, value]) => (
              <TableRow>
                <TableHeaderCell scope="row">{label}</TableHeaderCell>
                <TableCell>{value}</TableCell>
              </TableRow>
            )}
          </For>
        </TableBody>
      </Table>
    </DataTable>
  );
}
