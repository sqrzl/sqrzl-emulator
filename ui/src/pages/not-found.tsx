import { Link } from '@askrjs/askr/router';
import { Button, EmptyState, Page } from '@askrjs/themes/components';
import { ArrowLeftIcon } from '@askrjs/lucide';

export default function NotFoundPage() {
  return (
    <Page center>
      <EmptyState
        title="Page not found"
        description="Check the address or return to Sqrzl."
        action={
          <Button asChild>
            <Link href="/">
              <ArrowLeftIcon aria-hidden="true" /> Return home
            </Link>
          </Button>
        }
      />
    </Page>
  );
}
