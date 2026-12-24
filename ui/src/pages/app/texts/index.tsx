import { Page, PageHeader } from '@askrjs/themes/components';
import { ConversationTable } from '@/features/text-conversations';
import { DestinationDialog, SimulationDialog } from '@/features/texts';

export default function TextsPage() {
  return (
    <Page>
      <PageHeader
        data-sqrzl-slot="storage-page-header"
        title="Texts"
        actions={
          <>
            <DestinationDialog />
            <SimulationDialog />
          </>
        }
      />
      <ConversationTable />
    </Page>
  );
}
