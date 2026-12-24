import { For } from '@askrjs/askr/control';
import {
  Block,
  DataTable,
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeaderCell,
  TableRow,
} from '@askrjs/themes/components';
import { ActionsHeader } from '@/components/collections/row-actions';

type FileRow = {
  id: string;
  name: string;
  contentType: string;
  size: string;
  action: unknown;
};

export default function FileTable({ files }: { files: FileRow[] }) {
  return (
    <DataTable
      data-sqrzl-slot="storage-table-scroll"
      data-sqrzl-table-width="collection"
    >
      <Table role="table">
        <TableHead role="rowgroup">
          <TableRow>
            <TableHeaderCell>Filename</TableHeaderCell>
            <TableHeaderCell>Content type</TableHeaderCell>
            <TableHeaderCell>Size</TableHeaderCell>
            <ActionsHeader />
          </TableRow>
        </TableHead>
        <TableBody role="rowgroup">
          <For each={files} by={(file) => file.id}>
            {(file) => (
              <TableRow>
                <TableCell>{file.name}</TableCell>
                <TableCell>{file.contentType}</TableCell>
                <TableCell>{file.size}</TableCell>
                <TableCell data-sqrzl-slot="file-action">
                  <Block direction="row" justify={{ base: 'start', md: 'end' }}>
                    {file.action}
                  </Block>
                </TableCell>
              </TableRow>
            )}
          </For>
        </TableBody>
      </Table>
    </DataTable>
  );
}
